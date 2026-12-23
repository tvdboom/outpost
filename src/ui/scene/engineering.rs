use bevy::prelude::*;

use super::{
    Painter, lighting, north_angle,
    wall_fracture::{EndProfile, Fractures},
};
use crate::{
    combat::{
        BarrierLineStatus, BarrierSegment, Battle, BroadcastPower, FENCE_PANEL_WIDTH, FencePanel,
        FenceTier, Material, Searchlight, SonicSpeaker, TrapKind, WALL_SIDES, WallEquipment,
        Watchtower,
    },
    outposts::fort::{ANTENNA_POS, FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP, FortTarget, GATE_POS},
    ui::{assets::Art, interface::Interface},
};

const FENCE_GROUP: u8 = 22;
const FENCE_SPRITES_PER_PANEL: u64 = 11;
const EQUIPMENT_GROUP: u8 = 23;
const SPEAKER_GROUP: u8 = 76;
const TRAP_GROUP: u8 = 24;
const PREVIEW_GROUP: u8 = 25;
const TRAP_SPRITES_PER_ITEM: u64 = 8;
const STAKE_POST_SPACING: f32 = 10.;
const ANTENNA_SPARK_GROUP: u8 = 36;
const VALID: Color = Color::srgba(0.69, 0.96, 0.73, 0.87);
const INVALID: Color = Color::srgba(0.99, 0.44, 0.35, 0.68);
const SEARCHLIGHT_LENS_OFFSET: f32 = 26.;
// Project the beam onto the moat below the bridge and its shadow.
const SEARCHLIGHT_BEAM_Z: f32 = -16.7;

pub(super) fn draw(
    p: &mut Painter,
    art: &Art,
    battle: &Battle,
    ui: &Interface,
    tint: Color,
    images: &mut Assets<Image>,
    fractures: &mut Fractures,
) {
    if battle.fence.built {
        let opening = ui
            .expedition_animations
            .front()
            .map_or(0., |animation| animation.gate_open(FENCE_GATE_CLOSE));
        draw_fence(p, art, battle, opening, images, fractures);
    }
    draw_equipment(p, art, battle, ui, tint);
    let paused = ui.game_paused(battle.phase) || ui.overview_open();
    let sale = ui.barrier_sale.as_ref().filter(|_| !paused);
    let mut metal_posts = Vec::new();
    for trap in &battle.traps {
        let color = if sale.is_some_and(|sale| sale.quote.ids.contains(&trap.id)) {
            Color::srgb(1., 0.30, 0.30)
        } else {
            tint.with_alpha(0.52 + 0.48 * trap.condition())
        };
        let sprite = trap_sprite(
            art,
            battle,
            trap.kind,
            trap.pos,
            trap.barrier_segment(),
            color,
        );
        draw_trap(
            p,
            (TRAP_GROUP, trap.id),
            trap.kind,
            trap.pos,
            sprite,
            2.2,
            &mut metal_posts,
        );
    }
    if paused {
        return;
    }
    if let (Some(kind), Some(pos)) = (ui.placement, ui.placement_preview) {
        if kind.is_barrier() {
            if let Some(line) = &ui.barrier_preview {
                let color = if line.status == BarrierLineStatus::Clear {
                    tint.with_alpha(0.86)
                } else {
                    INVALID
                };
                for (index, &segment) in line.segments.iter().enumerate() {
                    let sprite = trap_sprite(art, battle, kind, segment.pos, Some(segment), color);
                    draw_trap(
                        p,
                        (PREVIEW_GROUP, index as u64),
                        kind,
                        segment.pos,
                        sprite,
                        7.6,
                        &mut metal_posts,
                    );
                }
            }
            return;
        }
        let color = if battle.can_place_trap(kind, pos) {
            VALID
        } else {
            INVALID
        };
        let (sprite, angle) = trap_sprite(art, battle, kind, pos, None, color);
        p.image(
            PREVIEW_GROUP,
            0,
            &art.glow,
            Vec2::splat(88.),
            pos,
            2.5,
            0.,
            color.with_alpha(0.52),
        );
        p.sprite(PREVIEW_GROUP, 1, sprite, pos, 7.6, angle);
    }
}

fn draw_fence(
    p: &mut Painter,
    art: &Art,
    battle: &Battle,
    opening: f32,
    images: &mut Assets<Image>,
    fractures: &mut Fractures,
) {
    let fence = &battle.fence;
    let electrical = battle.fence_powered();
    let height = fence.panel_height() + 4.;
    let rail = Color::srgb(0.36, 0.40, 0.38).mix(&Color::srgb(0.53, 0.53, 0.49), battle.light);
    let (rail, rail_opacity) = if electrical {
        (rail.mix(&Color::srgb(0.30, 0.72, 0.86), 0.65), 0.74)
    } else {
        (rail, 0.55)
    };
    for panel in FencePanel::all() {
        let integrity = fence.panel_integrity(panel);
        if integrity == 0. {
            continue;
        }
        let condition = 0.68 + 0.32 * integrity;
        let tint = lighting(battle.light, 0.92, condition);
        let id = panel.index() as u64 * FENCE_SPRITES_PER_PANEL;
        let ends = panel
            .neighbors()
            .map(|neighbor| fence.panel_integrity(neighbor) == 0.);
        let outward = panel.outward();
        let tangent = panel.tangent();
        let angle = north_angle(outward);
        let pos = panel.center();
        let at_gate = outward == Vec2::NEG_Y && (pos.x - GATE_POS.x).abs() < FENCE_PANEL_WIDTH;
        let gap = if at_gate {
            FENCE_GATE_HALF_GAP * opening
        } else {
            0.
        };
        let section = FENCE_PANEL_WIDTH - gap;
        let pos = pos + Vec2::X * (pos.x - GATE_POS.x).signum() * gap * 0.5;
        let size = Vec2::new(section + 1., height);
        let mesh = fractures.fence_texture(images, art, ends, false);
        // Back the translucent mesh with the same texture to give the wires more contrast.
        p.image(
            FENCE_GROUP,
            id + 8,
            &mesh,
            size,
            pos,
            3.79,
            angle,
            tint.with_alpha(0.45 * integrity),
        );
        p.image(FENCE_GROUP, id, &mesh, size, pos, 3.8, angle, tint);
        if fence.tier == FenceTier::Reinforced {
            let reinforcement = fractures.fence_texture(images, art, ends, true);
            p.image(
                FENCE_GROUP,
                id + 1,
                &reinforcement,
                Vec2::new(section + 1., 16.),
                pos - outward * 5.,
                3.81,
                angle,
                tint,
            );
        }
        if fence.tier != FenceTier::Simple && !ends[0] {
            p.image(
                FENCE_GROUP,
                id + 2,
                &art.metal_corner,
                Vec2::new(9., height + 5.),
                pos - tangent * section * 0.5,
                3.82,
                angle,
                tint,
            );
        }
        let rail_pos = pos + outward * height * 0.18;
        let rail_color = rail.with_alpha(condition * rail_opacity);
        let mut straight = [-1., 1.].map(|side| rail_pos + tangent * side * section * 0.5);
        for (index, broken) in ends.into_iter().enumerate() {
            if broken {
                let toward = tangent * (2. * index as f32 - 1.);
                straight[index] -= toward * (size.x * EndProfile::WIRE.inset(index, 0.32));
                let tip = straight[index] + toward * 6. - outward * (4. + index as f32 * 3.);
                fence_rail(p, id + 9 + index as u64, straight[index], tip, rail_color);
            }
        }
        fence_rail(p, id + 7, straight[0], straight[1], rail_color);
        if electrical && panel.slot() % 2 == 0 {
            let phase = (battle.total_time * 1.65
                + panel.side() as f32 * 0.38
                + panel.slot() as f32 * 0.17)
                .fract();
            if phase < 0.48 {
                let progress = phase / 0.48;
                let center = straight[0].lerp(straight[1], 0.5)
                    + tangent
                        * ((progress - 0.5) * (straight[0].distance(straight[1]) - 20.).max(0.));
                let alpha = (progress * std::f32::consts::PI).sin();
                draw_electric_arc(p, art, FENCE_GROUP, id + 3, center, tangent, alpha, 3.84);
            }
        }
    }
}

fn fence_rail(p: &mut Painter, id: u64, start: Vec2, end: Vec2, color: Color) {
    let span = end - start;
    p.sprite(
        FENCE_GROUP,
        id,
        Sprite::from_color(color, Vec2::new(span.length(), 1.15)),
        start.lerp(end, 0.5),
        3.815,
        span.to_angle(),
    );
}

pub(super) fn draw_antenna_spark(p: &mut Painter, art: &Art, power: BroadcastPower, time: f64) {
    let interval = match power {
        BroadcastPower::Off => return,
        BroadcastPower::Low => 1.55,
        BroadcastPower::Medium => 1.16,
        BroadcastPower::High => 0.84,
    };
    const BURST_DURATION: f64 = 0.31;
    let phase = time % interval;
    if phase >= BURST_DURATION {
        return;
    }

    let progress = (phase / BURST_DURATION) as f32;
    // Trace the upper arm from the mast toward the right-hand tip.
    let center = ANTENNA_POS + Vec2::new(1., 28.).lerp(Vec2::new(14., 32.5), progress);
    let flutter = (progress * std::f32::consts::TAU * 2.).sin();
    let tangent = Vec2::from_angle(0.33 + 0.19 * flutter);
    let alpha = (progress * std::f32::consts::PI).sin() * (0.85 + 0.15 * flutter);
    draw_electric_arc(p, art, ANTENNA_SPARK_GROUP, 0, center, tangent, alpha, 1.10);
}

#[allow(clippy::too_many_arguments)]
fn draw_electric_arc(
    p: &mut Painter,
    art: &Art,
    group: u8,
    id: u64,
    pos: Vec2,
    tangent: Vec2,
    alpha: f32,
    depth: f32,
) {
    p.image(
        group,
        id,
        &art.glow,
        Vec2::new(27., 12.),
        pos,
        depth - 0.01,
        tangent.to_angle(),
        Color::srgba(0.32, 0.79, 1., 0.62 * alpha),
    );
    let outward = tangent.perp();
    let points = [
        pos - tangent * 8. - outward * 2.,
        pos - tangent * 2. + outward * 2.,
        pos + tangent * 2. - outward * 1.5,
        pos + tangent * 8. + outward * 1.5,
    ];
    for (index, edge) in points.windows(2).enumerate() {
        let span = edge[1] - edge[0];
        p.sprite(
            group,
            id + 1 + index as u64,
            Sprite::from_color(
                Color::srgba(0.70, 0.94, 1., alpha),
                Vec2::new(span.length() + 1., 1.6),
            ),
            (edge[0] + edge[1]) * 0.5,
            depth,
            span.to_angle(),
        );
    }
}

fn draw_equipment(p: &mut Painter, art: &Art, battle: &Battle, ui: &Interface, tint: Color) {
    let highlighted = |target| {
        ui.hovered == Some(target)
            || ui.selected == Some(target)
            || ui
                .engineering_popover
                .is_some_and(|(open, _)| open == target)
    };
    let tower_image = match battle.material {
        Material::Wood => &art.tower,
        Material::Metal => &art.metal_tower,
        Material::Stone => &art.stone_tower,
    };
    for tower in battle.active_watchtowers() {
        let tile = tower.tile;
        let id = (tile.index() as u64 + 1) << 16;
        let pos = WallEquipment::Watchtower.position(tile);
        let angle = north_angle(tile.outward());
        if highlighted(FortTarget::Watchtower(tile)) {
            p.slot_glow(EQUIPMENT_GROUP, id + 3, art, pos);
        }
        p.image(
            EQUIPMENT_GROUP,
            id,
            &art.shadow,
            Watchtower::SIZE * 1.25,
            pos - Vec2::new(3., 6.),
            0.35,
            angle,
            Color::srgba(0., 0., 0., 0.59),
        );
        p.image(
            EQUIPMENT_GROUP,
            id + 1,
            tower_image,
            Watchtower::SIZE,
            pos,
            5.2,
            angle,
            tint,
        );
    }
    for light in battle.searchlights() {
        if battle.wall_section(light.tile).integrity == 0. {
            continue;
        }
        let id = 2 + light.tile.index() as u64 * 4;
        let pos = light.position();
        let angle = north_angle(light.aim);
        if highlighted(FortTarget::Searchlight(light.tile)) {
            p.slot_glow(EQUIPMENT_GROUP, id + 3, art, pos);
        }
        p.image(
            EQUIPMENT_GROUP,
            id,
            &art.searchlight_overhead,
            Searchlight::SIZE,
            pos,
            5.2,
            angle,
            tint,
        );
        if light.active {
            let range = light.range();
            let lens = pos + light.aim * SEARCHLIGHT_LENS_OFFSET;
            let beam_length = range - SEARCHLIGHT_LENS_OFFSET;
            let clarity = light.clarity().slow as f32;
            let intensity = light.power.range_multiplier();
            p.image(
                EQUIPMENT_GROUP,
                id + 1,
                &art.beam,
                Vec2::new(range * 0.68, beam_length),
                lens + light.aim * (beam_length * 0.5),
                SEARCHLIGHT_BEAM_Z,
                angle,
                Color::srgba(1., 0.88, 0.68, (0.25 + 0.009 * clarity) * intensity),
            );
            p.image(
                EQUIPMENT_GROUP,
                id + 2,
                &art.glow,
                Vec2::new(43., 29.),
                lens,
                5.3,
                angle,
                Color::srgba(1., 0.86, 0.65, (0.35 + 0.006 * clarity) * intensity),
            );
        }
    }
    for speaker in battle.speakers() {
        if battle.wall_section(speaker.tile).integrity == 0. {
            continue;
        }
        let id = (speaker.tile.index() as u64) << 4;
        let pos = speaker.position();
        let angle = north_angle(speaker.tile.outward());
        if highlighted(FortTarget::Speaker(speaker.tile)) {
            p.slot_glow(SPEAKER_GROUP, id + 1, art, pos);
        }
        p.image(
            SPEAKER_GROUP,
            id,
            &art.sonic_speaker_overhead,
            SonicSpeaker::SIZE,
            pos,
            5.2,
            angle,
            tint,
        );
        if speaker.active {
            draw_sound_waves(p, art, speaker, id, angle);
        }
    }
}

fn draw_sound_waves(p: &mut Painter, art: &Art, speaker: SonicSpeaker, id: u64, angle: f32) {
    const WAVE_SPEED: f32 = 240.;
    const PULSE_INTERVAL: f32 = 0.5;
    let range = speaker.range();
    let phase = speaker.wave_age % PULSE_INTERVAL;
    let pos = speaker.position();
    for pulse in 0..6 {
        let age = phase + pulse as f32 * PULSE_INTERVAL;
        let radius = age * WAVE_SPEED;
        if age > speaker.wave_age || radius < 20. || radius >= range {
            continue;
        }
        let progress = radius / range;
        let fade_in = ((radius - 20.) / 45.).min(1.);
        let fade_out = ((1. - progress) * 4.).min(1.);
        let alpha = fade_in * fade_out * (0.65 - 0.3 * progress);
        p.image(
            SPEAKER_GROUP,
            id + 2 + pulse,
            &art.sonic_wave,
            Vec2::splat(2. * radius),
            pos,
            4.8,
            angle,
            Color::srgba(0.65, 0.88, 0.96, alpha),
        );
    }
    // A soft glow at the horn makes its running state visible even between wavefronts.
    let throb = 0.25 + 0.18 * (phase / PULSE_INTERVAL * std::f32::consts::TAU).cos();
    p.image(
        SPEAKER_GROUP,
        id + 8,
        &art.glow,
        Vec2::new(30., 18.),
        pos + speaker.tile.outward() * (SonicSpeaker::SIZE.y * 0.5 - 2.),
        5.3,
        angle,
        Color::srgba(0.60, 0.88, 1., throb),
    );
}

fn draw_trap(
    p: &mut Painter,
    (group, id): (u8, u64),
    kind: TrapKind,
    pos: Vec2,
    (sprite, angle): (Sprite, f32),
    z: f32,
    metal_posts: &mut Vec<Vec2>,
) {
    let first_id = id * TRAP_SPRITES_PER_ITEM;
    if kind == TrapKind::MetalBarrier {
        draw_metal_barrier(p, (group, first_id), sprite, pos, angle, z, metal_posts);
        return;
    }
    if kind != TrapKind::Stakes {
        p.sprite(group, first_id, sprite, pos, z, angle);
        return;
    }

    // Rotate the row of contact points while keeping each planted post upright on screen.
    let width = sprite.custom_size.unwrap().x;
    let posts = ((width / STAKE_POST_SPACING).ceil() as u64).clamp(1, TRAP_SPRITES_PER_ITEM);
    let step = Vec2::from_angle(angle) * (width / posts as f32);
    for index in 0..posts {
        let x = (index % 4) as f32 * 64.;
        let post = Sprite {
            rect: Some(Rect::new(x, 0., x + 64., 80.)),
            custom_size: Some(Vec2::new(13.5, 17.)),
            ..sprite.clone()
        };
        let ground = pos + step * (index as f32 + 0.5 - posts as f32 * 0.5);
        p.sprite(
            group,
            first_id + index,
            post,
            ground + Vec2::Y * 6.,
            z - ground.y * 0.0001,
            0.,
        );
    }
}

fn draw_metal_barrier(
    p: &mut Painter,
    (group, id): (u8, u64),
    sprite: Sprite,
    pos: Vec2,
    angle: f32,
    z: f32,
    posts: &mut Vec<Vec2>,
) {
    // The source is a front view. Rotate the rail and keep the supports upright at its ends.
    const SCALE: f32 = 0.2;
    let post_ground = Vec2::new(44., 65.);
    let rail = Rect::new(78., 7., 162., 36.);
    let length = sprite.custom_size.unwrap().x;
    let part = |rect: Rect, size: Vec2| Sprite {
        rect: Some(rect),
        custom_size: Some(size),
        ..sprite.clone()
    };
    let rail_center = pos + Vec2::Y * ((post_ground.y - rail.center().y) * SCALE);
    p.sprite(
        group,
        id,
        part(rail, Vec2::new(length, rail.height() * SCALE)),
        rail_center,
        z - pos.y * 0.0001,
        angle,
    );

    let half = Vec2::from_angle(angle) * (length * 0.5);
    let post_parts = [Rect::new(17., 0., 62., 42.), Rect::new(0., 42., 78., 74.)];
    for (end, ground) in [pos - half, pos + half].into_iter().enumerate() {
        // Joined rails share one support, including where the preview meets a built line.
        if posts
            .iter()
            .any(|post| post.distance_squared(ground) < 0.01)
        {
            continue;
        }
        posts.push(ground);
        for (index, rect) in post_parts.into_iter().enumerate() {
            let offset = (rect.center() - post_ground) * Vec2::new(SCALE, -SCALE);
            p.sprite(
                group,
                id + 1 + (end * post_parts.len() + index) as u64,
                part(rect, rect.size() * SCALE),
                ground + offset,
                z + 0.006 - ground.y * 0.0001,
                0.,
            );
        }
    }
}

fn trap_sprite(
    art: &Art,
    battle: &Battle,
    kind: TrapKind,
    pos: Vec2,
    barrier: Option<BarrierSegment>,
    color: Color,
) -> (Sprite, f32) {
    let fort_angle = || {
        let side = WALL_SIDES
            .into_iter()
            .max_by(|a, b| pos.dot(*a).total_cmp(&pos.dot(*b)))
            .unwrap();
        north_angle(side)
    };
    let (image, size, angle) = match kind {
        TrapKind::Mine => (&art.mine, Vec2::splat(35.), 0.),
        TrapKind::Pit => (&art.pit, Vec2::splat(73.), 0.),
        TrapKind::Fire => (&art.fire_pot, Vec2::splat(48.), 0.),
        TrapKind::Shock => (
            &art.shock_trap,
            Vec2::splat(52.),
            battle
                .shock_trap_barrier_angle(pos)
                .unwrap_or_else(fort_angle),
        ),
        TrapKind::Stakes | TrapKind::MetalBarrier | TrapKind::StoneBarrier => {
            let angle = barrier.map_or_else(fort_angle, |segment| segment.angle);
            let (image, width, height) = match kind {
                TrapKind::Stakes => (&art.stakes, 44., 22.),
                TrapKind::MetalBarrier => (&art.metal_barrier, 48., 15.),
                _ => (&art.stone, 48., 18.),
            };
            let width = barrier.map_or(width, |segment| segment.length);
            (image, Vec2::new(width, height), angle)
        }
    };
    let angle = angle.rem_euclid(std::f32::consts::PI);
    let angle = if angle > std::f32::consts::FRAC_PI_2 {
        angle - std::f32::consts::PI
    } else {
        angle
    };
    (
        Sprite {
            image: image.clone(),
            custom_size: Some(size),
            color,
            ..default()
        },
        angle,
    )
}

#[cfg(test)]
#[test]
fn shock_traps_and_their_previews_follow_the_barrier_line() {
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy_kira_audio::AudioSource;

    use super::{DrawCache, draw_world, fog::Fog};
    use crate::combat::{FORT, orders::FortOrder};

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<AudioSource>()
        .init_resource::<DrawCache>()
        .init_resource::<Fog>()
        .init_resource::<Interface>()
        .add_systems(Update, draw_world);
    let art = Art::load(app.world().resource::<AssetServer>(), false);
    app.insert_resource(art);
    app.world_mut().spawn(Window::default());

    let check_axis = |app: &App, key, heading: Vec2| {
        let world = app.world();
        let entity = world.resource::<DrawCache>().entities[&key];
        let transform = world.get::<Transform>(entity).unwrap();
        let axis = (transform.rotation * Vec3::X).truncate();
        assert!(axis.dot(heading.normalize()).abs() > 0.999, "{axis:?}");
    };

    let pos = Vec2::Y * (FORT + 122.);
    for heading in [Vec2::Y, Vec2::X, Vec2::new(-1., -1.)] {
        let mut battle = Battle::new(true);
        battle.scrap = 500;
        assert!(battle.place_trap(TrapKind::Shock, pos));
        let trap = battle.traps[0].id;
        let span = heading * 60.;
        assert!(battle.issue_fort(FortOrder::PlaceBarrierLine(
            TrapKind::Stakes,
            pos - span,
            pos + span,
        )));
        app.insert_resource(battle);
        app.update();
        check_axis(&app, (TRAP_GROUP, trap * TRAP_SPRITES_PER_ITEM), heading);

        let mut battle = app.world_mut().resource_mut::<Battle>();
        assert!(battle.issue_fort(FortOrder::SellTrap(trap)));
        assert!(battle.can_place_trap(TrapKind::Shock, pos));
        let mut ui = app.world_mut().resource_mut::<Interface>();
        ui.start_placement(TrapKind::Shock);
        ui.placement_preview = Some(pos);
        app.update();
        check_axis(&app, (PREVIEW_GROUP, 1), heading);
    }
}

#[cfg(test)]
#[test]
fn metal_barrier_rails_turn_and_share_upright_posts() {
    use bevy::ecs::world::CommandQueue;

    use super::DrawCache;

    let mut world = World::new();
    let mut queue = CommandQueue::default();
    let mut cache = DrawCache::default();
    let mut posts = Vec::new();
    let segments = [
        (TRAP_GROUP, Vec2::ZERO, Vec2::new(0., 48.)),
        (PREVIEW_GROUP, Vec2::new(0., 48.), Vec2::new(48., 48.)),
        (PREVIEW_GROUP, Vec2::new(48., 48.), Vec2::new(96., 96.)),
    ];
    {
        let mut commands = Commands::new(&mut queue, &world);
        let mut painter = Painter {
            commands: &mut commands,
            cache: &mut cache,
            used: default(),
            armed_mount_bounds: Vec::new(),
        };
        for (index, (group, start, end)) in segments.into_iter().enumerate() {
            let step = end - start;
            let id = index as u64 * TRAP_SPRITES_PER_ITEM;
            let sprite = Sprite::from_color(Color::WHITE, Vec2::new(step.length(), 15.));
            draw_metal_barrier(
                &mut painter,
                (group, id),
                sprite,
                start.midpoint(end),
                step.to_angle(),
                2.2,
                &mut posts,
            );
        }
    }
    queue.apply(&mut world);

    assert_eq!(cache.entities.len(), 3 + 4 * 2);
    for (&(_, id), &entity) in &cache.entities {
        let transform = world.get::<Transform>(entity).unwrap();
        if id % TRAP_SPRITES_PER_ITEM == 0 {
            let (_, start, end) = segments[(id / TRAP_SPRITES_PER_ITEM) as usize];
            assert!(
                (transform.rotation * Vec3::X)
                    .truncate()
                    .distance((end - start).normalize())
                    < 0.001
            );
        } else {
            assert_eq!(transform.rotation, Quat::IDENTITY);
        }
    }
}
