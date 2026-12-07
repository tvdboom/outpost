use bevy_egui::egui::{self, Color32, Id, Pos2, Rect, RichText, TextureId};

use crate::{
    battle::{Clarity, DamageKind, Enemy, Kind},
    interface::{ACCENT, MUTED, window_frame},
};

const WIDTH: f32 = 284.;
const PORTRAIT_SIZE: f32 = 84.;
const HEALTH: Color32 = Color32::from_rgb(188, 81, 65);
const COUNTER: Color32 = Color32::from_rgb(167, 193, 128);

pub(super) fn draw(
    ctx: &egui::Context,
    enemy: &Enemy,
    attack_power: f32,
    illumination: Option<Clarity>,
    texture: Option<TextureId>,
) {
    let spec = enemy.kind.spec();
    egui::Popup::new(
        Id::new("enemy-details"),
        ctx.clone(),
        egui::PopupAnchor::Pointer,
        egui::LayerId::background(),
    )
    .kind(egui::PopupKind::Tooltip)
    .interactable(false)
    .sense(egui::Sense::hover())
    .gap(14.)
    .width(WIDTH)
    .frame(window_frame().inner_margin(egui::Margin::same(12)))
    .show(|view| {
        view.set_width(WIDTH);
        view.style_mut().interaction.selectable_labels = false;
        view.spacing_mut().item_spacing = egui::vec2(12., 6.);

        view.horizontal(|view| {
            if let Some(texture) = texture {
                view.add(
                    egui::Image::new((texture, egui::Vec2::splat(PORTRAIT_SIZE)))
                        .uv(portrait_uv(enemy.kind))
                        .corner_radius(5),
                );
            }
            view.vertical(|view| {
                if enemy.boss {
                    view.label(caption("Boss", ACCENT));
                }
                view.label(RichText::new(spec.name).size(20.).strong());
                view.horizontal(|view| {
                    view.label(caption("Health", MUTED));
                    view.label(
                        RichText::new(format!(
                            "{:.0} / {:.0}",
                            enemy.life.ceil(),
                            enemy.max_life.ceil()
                        ))
                        .size(13.),
                    );
                });
                view.add(
                    egui::ProgressBar::new((enemy.life / enemy.max_life).clamp(0., 1.))
                        .desired_width(view.available_width())
                        .desired_height(6.)
                        .fill(HEALTH),
                );
            });
        });

        view.separator();
        egui::Grid::new("enemy-stats")
            .num_columns(2)
            .min_col_width(130.)
            .spacing([12., 6.])
            .show(view, |view| {
                stat(
                    view,
                    "Wall hit",
                    format!(
                        "{:.1} every {:.2} s",
                        enemy.strike_damage(attack_power),
                        spec.interval
                    ),
                );
                stat(view, "Base speed", format!("{:.0} units/s", spec.speed));
                view.end_row();
                stat(view, "Armor", format!("{:.0}%", enemy.kind.armor() * 100.));
                stat(view, "Scrap drop", format!("+{}", enemy.scrap_reward()));
                view.end_row();
            });

        let (threat, tip) = tactics(enemy.kind);
        view.separator();
        if let Some(clarity) = illumination {
            note(
                view,
                "Illuminated",
                ACCENT,
                format!(
                    "−{}% movement speed · +{}% weapon damage taken",
                    clarity.slow, clarity.damage
                ),
            );
        }
        note(view, "Threat", ACCENT, threat);
        if enemy.kind.armor() > 0. {
            let bullets = enemy.kind.damage_multiplier(DamageKind::Bullet) * 100.;
            let fire = enemy.kind.damage_multiplier(DamageKind::Fire) * 100.;
            note(
                view,
                "Resists",
                ACCENT,
                format!("Bullets deal {bullets:.0}% damage. Fire deals {fire:.0}%."),
            );
        }
        let counter = if let Some((weakness, _)) = enemy.kind.weakness() {
            let bonus = (enemy.kind.damage_multiplier(weakness) - 1.) * 100.;
            format!("{} · +{bonus:.0}% damage. {tip}", weakness.name())
        } else {
            tip.to_owned()
        };
        note(view, "Counter", COUNTER, counter);
    });
}

fn portrait_uv(kind: Kind) -> Rect {
    // The atlas has five columns and four rows in Kind::ALL order.
    const COLUMNS: usize = 5;
    const ROWS: usize = 4;
    let index = kind as usize;
    let size = egui::vec2(1. / COLUMNS as f32, 1. / ROWS as f32);
    let origin = Pos2::new(
        (index % COLUMNS) as f32 * size.x,
        (index / COLUMNS) as f32 * size.y,
    );
    Rect::from_min_size(origin, size).shrink2(size / 384.)
}

fn caption(text: &str, color: Color32) -> RichText {
    RichText::new(text.to_ascii_uppercase())
        .monospace()
        .size(10.)
        .color(color)
}

fn stat(view: &mut egui::Ui, label: &str, value: String) {
    view.vertical(|view| {
        view.label(caption(label, MUTED));
        view.label(RichText::new(value).size(14.).strong());
    });
}

fn note(view: &mut egui::Ui, label: &str, color: Color32, text: impl Into<RichText>) {
    view.horizontal_top(|view| {
        view.add_sized([48., 17.], egui::Label::new(caption(label, color)));
        view.add(egui::Label::new(text.into().size(13.)).wrap());
    });
}

fn tactics(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Walker => (
            "Pressures the wall in groups.",
            "Use splash damage on clustered walkers.",
        ),
        Kind::Runner => (
            "Reaches the wall quickly.",
            "Use fast-firing guns or slow it with a pit.",
        ),
        Kind::Hound => (
            "Closes fast and attacks in quick bites.",
            "Use sustained fire before it gets close.",
        ),
        Kind::Husk => ("Takes more punishment than a Walker.", "Use a flak cannon."),
        Kind::Crawler => (
            "Moves slowly but hits harder than a Walker.",
            "Pick it off with long-range guns.",
        ),
        Kind::Feral => (
            "Rushes in and strikes in rapid succession.",
            "Slow it in a pit or focus it with fast guns.",
        ),
        Kind::Bear => (
            "Soaks up damage and hits walls hard.",
            "Focus heavy guns before it reaches the wall.",
        ),
        Kind::Ogre => (
            "Has a deep health pool and devastating wall strikes.",
            "Use heavy artillery during its slow approach.",
        ),
        Kind::Burrower => (
            "Climbs out of disturbed ground near the fort.",
            "Focus fire as soon as it surfaces.",
        ),
        Kind::Warden => (
            "Heavy armor absorbs ordinary gunfire.",
            "Use a cannon to punch through its armor.",
        ),
        Kind::Spitter => (
            "Spits at defenses from outside melee range.",
            "Use longer-range guns to reach it.",
        ),
        Kind::Bloater => (
            "Bursts on death and damages nearby defenses.",
            "Kill it early to keep the blast away from the wall.",
        ),
        Kind::Screamer => (
            "Speeds up nearby advancing enemies by 21%.",
            "Take it out early to slow the group.",
        ),
        Kind::Ravager => (
            "Charges quickly and delivers heavy wall hits.",
            "Slow the charge with a pit and focus fire.",
        ),
        Kind::Mauler => (
            "Combines fast movement with heavy, frequent hits.",
            "Focus heavy fire on it before it reaches the wall.",
        ),
        Kind::Tinderwalker => (
            "Closes faster than an ordinary Walker.",
            "Use a flamethrower or a fire trap.",
        ),
        Kind::RiotHusk => (
            "Riot armor shrugs off standard rounds.",
            "Use a cannon to punch through its armor.",
        ),
        Kind::Blisterback => (
            "Absorbs hits and shrugs off flames.",
            "Use explosive guns or a mine.",
        ),
        Kind::Shardling => (
            "Sprints to the wall and strikes rapidly.",
            "Use a flak cannon.",
        ),
        Kind::Ironback => (
            "Heavy plating protects a large health pool and crushing wall hits.",
            "Focus it with explosive guns.",
        ),
    }
}

#[cfg(test)]
#[test]
fn armored_boss_card_wraps_near_the_window_edge() {
    use crate::battle::EnemyState;
    use bevy::prelude::Vec2;

    let boss = Enemy {
        id: 1,
        pos: Vec2::ZERO,
        facing: Vec2::Y,
        life: 220.,
        max_life: 405.,
        kind: Kind::Ironback,
        boss: true,
        stride: 0.,
        approach: Vec2::NEG_Y,
        damage_flash: 0.,
        slow: 0.,
        burn: 0.,
        state: EnemyState::Advance,
        death_origin: Default::default(),
    };
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(760., 570.));
    let pointer = screen.right_bottom() - egui::vec2(2., 2.);
    let texture = TextureId::User(1);
    for frame in 0..3 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(f64::from(frame) * 0.1),
                events: vec![egui::Event::PointerMoved(pointer)],
                ..Default::default()
            },
            |ui| draw(ui.ctx(), &boss, 1.52, None, Some(texture)),
        );
        output.textures_delta.clear();
        if frame == 2 {
            assert!(
                ctx.tessellate(output.shapes, output.pixels_per_point)
                    .iter()
                    .any(
                        |item| matches!(&item.primitive, egui::epaint::Primitive::Mesh(mesh)
                    if mesh.texture_id == texture && !mesh.is_empty())
                    )
            );
        }
    }
    let card = ctx
        .memory(|memory| memory.area_rect(Id::new("enemy-details")))
        .unwrap();
    assert!(
        screen.contains_rect(card),
        "{card:?} extends outside {screen:?}"
    );
    assert!(card.width() <= WIDTH + 26., "card failed to wrap: {card:?}");
    assert!(!ctx.is_pointer_over_egui());
}
