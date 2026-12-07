use super::*;
use crate::expeditions::Route;

fn advance(battle: &mut Battle, seconds: u32) {
    for _ in 0..seconds * 60 {
        battle.tick(1. / 60.);
        battle.sounds.clear();
    }
}

#[test]
fn cheat_advances_the_next_night_and_preserves_queued_skips_in_a_save() {
    let mut battle = Battle::new("Test".into(), true);
    battle.apply_cheat();
    battle.start_night();
    assert_eq!(battle.night, 2);
    assert_eq!(battle.duration, 30.);

    battle.apply_cheat();
    battle.apply_cheat();
    assert_eq!(battle.night, 2);
    assert_eq!(battle.duration, 30.);
    let saved = ron::to_string(&battle).unwrap();
    let mut battle: Battle = ron::from_str(&saved).unwrap();

    battle.time = battle.duration;
    battle.boss_sent = true;
    battle.next_spawn = battle.time + 1.;
    battle.tick(1. / 60.);
    assert!(battle.phase == Phase::Day);
    assert_eq!(battle.night, 5);
    assert_eq!(battle.queued_night_skips, 0);

    battle.start_night();
    assert_eq!(battle.duration, 36.);
}

#[test]
fn surface_enemies_advance_into_view_from_the_battlefield_edge() {
    let mut battle = Battle::new("Test".into(), true);
    battle.start_night();
    assert!(battle.enemies.is_empty());
    battle.tick(0.16);
    assert_eq!(battle.enemies.len(), 1);
    let enemy = &battle.enemies[0];
    assert!(enemy.pos.dot(enemy.approach) > FIELD - 50.);
    assert!(!battle.can_see(enemy.pos));
    for _ in 0..7 * 60 {
        battle.move_enemies(1. / 60.);
    }
    assert!(battle.can_see(battle.enemies[0].pos));

    battle.time = battle.duration - 5.2;
    battle.spawn_wave();
    let boss = battle.enemies.iter().find(|enemy| enemy.boss).unwrap();
    assert!(boss.pos.dot(boss.approach) >= FIELD - 24.);
    assert!(!battle.can_see(boss.pos));
}

#[test]
fn rangefinders_and_the_watchtower_extend_battlefield_sight() {
    let mut battle = Battle::new("Test".into(), true);
    let farther = Vec2::X * 850.;
    assert!(!battle.can_see(farther));
    battle.research_points = 6;
    battle.complete_research(Research::Rangefinders);
    assert!(battle.can_see(farther));
    let farthest = Vec2::X * 980.;
    assert!(!battle.can_see(farthest));
    let tower = WallEquipment::Watchtower;
    let tile = WallEquipment::tiles().next().unwrap();
    assert!(battle.place_wall_equipment(tower, tile));
    assert!(battle.can_see(farthest));
    assert!(!battle.can_see(Vec2::X * (FIELD - 24.)));
}

#[test]
fn research_upgrades_require_their_foundations_and_survive_a_save() {
    let mut battle = Battle::new("Test".into(), true);
    battle.research_points = 100;
    battle.scrap = 1_000;
    let starting = battle.production().supplies;

    for research in [
        Research::SurveyOptics,
        Research::ClosedLoopStills,
        Research::ReclamationBench,
        Research::CommunityOutreach,
        Research::RadioNetwork,
    ] {
        assert!(!battle.can_research(research));
        battle.complete_research(research);
    }
    assert_eq!((battle.research_points, battle.scrap), (100, 1_000));

    battle.complete_research(Research::Rangefinders);
    let legacy = ron::to_string(&battle).unwrap();
    assert!(!legacy.contains("research_upgrades"));
    let mut battle: Battle = ron::from_str(&legacy).unwrap();
    assert!(battle.researched(Research::Rangefinders));
    assert!(battle.can_research(Research::SurveyOptics));

    let optics = Research::SurveyOptics.spec();
    let resources = (battle.research_points, battle.scrap);
    battle.complete_research(Research::SurveyOptics);
    battle.complete_research(Research::SurveyOptics);
    assert_eq!(
        (battle.research_points, battle.scrap),
        (resources.0 - optics.points, resources.1 - optics.scrap)
    );
    for research in [
        Research::FuelRecovery,
        Research::ClosedLoopStills,
        Research::SalvageSorting,
        Research::ReclamationBench,
        Research::CommunityOutreach,
        Research::RadioNetwork,
    ] {
        battle.complete_research(research);
    }

    let mut restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    assert!(
        Research::ALL
            .into_iter()
            .all(|research| restored.researched(research))
    );
    assert_eq!(restored.sight_range(), 990.);
    assert_eq!(restored.weapon_range_bonus(), 85.);
    let [ammo, fuel, scrap] = starting;
    assert_eq!(
        restored.production().supplies,
        [ammo, fuel + fuel / 2, scrap + scrap / 2]
    );
    finish_quiet_night(&mut restored);
    assert_eq!(restored.arrivals, 8);
}

fn finish_quiet_night(battle: &mut Battle) {
    battle.start_night();
    battle.time = battle.duration;
    battle.boss_sent = true;
    battle.next_spawn = battle.time + 1.;
    battle.tick(1. / 60.);
    assert_eq!(battle.phase, Phase::Day);
}

#[test]
fn shelter_allocates_people_once_and_pays_for_the_night_before_crews_return() {
    let mut battle = Battle::new("Test".into(), true);
    let initial_fuel = battle.production().supplies[1];
    battle.assign(Job::Soldiers, 100);
    assert_eq!(battle.assigned(Job::Soldiers), 4);
    assert_eq!(battle.unassigned(), 0);
    assert_eq!(battle.expedition_crew(), 2);
    assert!(!battle.quote_expedition(Route::Convoy).0);
    assert!(battle.launch_expedition(Route::Scout));
    assert_eq!(battle.assigned(Job::Expeditions), 0);
    assert_eq!(battle.population, 14);
    assert_eq!(battle.production().supplies[1], initial_fuel - 20);
    assert_eq!(battle.assigned(Job::Armory), 4);
    let income = battle.production();

    battle.start_night();
    battle.assign(Job::Research, 0);
    assert_eq!(battle.assigned(Job::Research), 3);
    assert_eq!(battle.guards.len(), 4);
    finish_quiet_night(&mut battle);

    assert_eq!(battle.last_production, income.supplies);
    assert_eq!(battle.last_research, 6);
    assert_eq!(battle.research_points, income.research);
    assert!(battle.guards.is_empty());
    assert_eq!(
        battle.unassigned(),
        battle.arrivals
            + battle.expeditions.recent[0].returning
            + battle.expeditions.recent[0].recruits
    );
}

#[test]
fn legacy_work_focus_migrates_to_staff_without_spending_recovered_technology() {
    let mut battle = Battle::new("Test".into(), true);
    battle.workforce = None;
    battle.expeditions.technology = 7;
    let legacy = ron::to_string(&battle)
        .unwrap()
        .replacen("workforce:None,", "work:Fuel,", 1);
    let mut restored: Battle = ron::from_str(&legacy).unwrap();
    restored.restore_legacy_workforce();

    assert_eq!(restored.assigned(Job::Expeditions), 5);
    assert_eq!(restored.unassigned(), 4);
    assert_eq!(restored.research_points, 7);
    assert_eq!(restored.expeditions.technology, 7);
    assert_eq!(restored.assigned(Job::Soldiers), 0);
}

#[test]
fn guards_move_to_posts_and_shoot_a_zombie_crossing_an_open_breach() {
    let mut battle = Battle::new("Test".into(), true);
    battle.assign(Job::Soldiers, 1);
    battle.start_night();
    let muster = battle.guards[0].pos;
    battle.tick_guards(0.05);
    assert_ne!(battle.guards[0].pos, muster);
    for _ in 0..50 {
        battle.tick_guards(0.05);
    }
    let before_breach = battle.guards[0].pos;
    assert!(before_breach.y > FORT - 30.);

    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    battle.hit_wall(tile, tile.center(), 99.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    battle.spawn(Kind::Walker, false);
    let enemy = battle.enemies.last_mut().unwrap();
    enemy.pos = tile.exit();
    enemy.life = 1.;
    enemy.state = EnemyState::Breach {
        tile,
        crossing: true,
    };
    let ammo = battle.ammo;
    battle.tick_guards(0.05);
    assert!(battle.guards[0].pos.y < before_breach.y);
    assert_eq!(battle.ammo, ammo - 1);
    assert_eq!(battle.night_kills, 1);
}

#[test]
fn a_controlled_soldier_can_move_and_fire_through_a_breach() {
    let mut battle = Battle::new("Test".into(), true);
    battle.assign(Job::Soldiers, 1);
    battle.start_night();
    battle.guards[0].pos = Vec2::Y * 90.;
    let aim = Vec2::Y * (FORT + 42.);
    battle.spawn(Kind::Walker, false);
    let enemy = battle.enemies.last_mut().unwrap();
    enemy.pos = aim;
    enemy.life = 1.;
    battle.guard_input = Some(GuardInput {
        movement: Vec2::Y,
        aim: Some(aim),
        fire: true,
    });
    battle.tick_guards(0.05);
    assert!(battle.guards[0].pos.y > 90.);
    assert_eq!(battle.enemies[0].life, 1.);
    assert_eq!(battle.ammo, 329);

    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    battle.hit_wall(tile, tile.center(), 99.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    battle.guard_input.as_mut().unwrap().movement = Vec2::ZERO;
    battle.tick_guards(1.);
    assert_eq!(battle.night_kills, 1);
    assert_eq!(battle.ammo, 328);
}

#[test]
fn wall_structures_use_free_slots_and_survive_a_save() {
    let mut battle = Battle::new("Test".into(), true);
    let [tower, light] = [WallEquipment::Watchtower, WallEquipment::Searchlight];
    let [tower_tile, light_tile] = [tower.legacy_tile(), light.legacy_tile()];
    let weapon_tile = WallTile::at(Vec2::Y, Vec2::Y * FORT);
    assert!(WallEquipment::tile_at(Vec2::ZERO).is_none());
    assert!(WallEquipment::tile_at(GATE_POS).is_none());
    assert!(!battle.place_wall_equipment(tower, weapon_tile));
    assert!(!battle.place_wall_equipment(light, WallTile::at(Vec2::NEG_Y, GATE_POS)));
    assert!(battle.place_wall_equipment(tower, tower_tile));
    assert!(!battle.place_wall_equipment(light, tower_tile));
    assert!(battle.place_wall_equipment(light, light_tile));
    assert_eq!(battle.scrap, 155 - tower.cost() - light.cost());

    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    assert!(restored.watchtower_tile() == Some(tower_tile));
    assert!(
        restored
            .searchlights()
            .any(|light| light.tile == light_tile)
    );
    restored.hit_wall(tower_tile, tower_tile.center(), 1000.);
    assert!(restored.active_watchtower_tile().is_none());
    restored.repair();
    assert!(restored.active_watchtower_tile() == Some(tower_tile));
}

#[test]
fn searchlights_have_one_slot_per_wall_and_independent_upgrades() {
    let mut battle = Battle::new("Test".into(), true);
    battle.scrap = 500;
    let equipment = WallEquipment::Searchlight;
    let north = equipment.legacy_tile();
    for (side, outward) in WALL_SIDES.into_iter().enumerate() {
        let tile = WallEquipment::tiles()
            .find(|tile| tile.side() == side && tile.center().dot(tile.tangent()) > 0.)
            .unwrap();
        assert!(battle.place_wall_equipment(equipment, tile));
        let other_slot = WallTile::at(outward, -tile.center());
        assert!(!battle.place_wall_equipment(equipment, other_slot));
    }
    assert_eq!(battle.scrap, 500 - 4 * equipment.cost());

    for _ in 0..2 {
        assert!(battle.upgrade_searchlight(north, SearchlightUpgrade::Range));
        assert!(battle.upgrade_searchlight(north, SearchlightUpgrade::Clarity));
    }
    assert!(!battle.upgrade_searchlight(north, SearchlightUpgrade::Range));
    assert!(!battle.upgrade_searchlight(north, SearchlightUpgrade::Clarity));
    assert_eq!(battle.scrap, 500 - 4 * equipment.cost() - 34 - 56 - 40 - 64);
    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    let lights: Vec<_> = restored.searchlights().collect();
    assert_eq!(lights.len(), 4);
    assert_eq!(lights[0].range(), 925.);
    assert_eq!(lights[0].clarity().slow, 35);
    assert_eq!(lights[0].clarity().damage, 34);
    assert_eq!(lights[1].range(), 605.);
    assert_eq!(lights[1].clarity().slow, 15);
    restored.start_night();
    assert!(!restored.upgrade_searchlight(lights[1].tile, SearchlightUpgrade::Range));
}

#[test]
fn searchlights_only_slow_and_reveal_enemies_in_the_powered_cone() {
    let mut battle = Battle::new("Test".into(), true);
    let equipment = WallEquipment::Searchlight;
    let north = equipment.legacy_tile();
    let position = equipment.position(north);
    assert!(battle.place_wall_equipment(equipment, north));
    assert!(battle.upgrade_searchlight(north, SearchlightUpgrade::Range));
    assert!(battle.upgrade_searchlight(north, SearchlightUpgrade::Clarity));
    battle.start_night();
    for (side, pos) in [
        (Vec2::Y, position + Vec2::Y * 690.),
        (Vec2::Y, position + Vec2::new(245., 678.)),
        (Vec2::NEG_Y, position - Vec2::Y * 700.),
    ] {
        battle.spawn_from(Kind::Walker, false, side);
        battle.enemies.last_mut().unwrap().pos = pos;
    }
    let inside = battle.enemies[0].pos;
    let outside = battle.enemies[1].pos;
    assert!(!battle.can_see(inside));
    battle.fuel = 1;
    battle.tick_searchlights(0.01);
    assert_eq!(battle.fuel, 0);
    assert!(battle.can_see(inside));
    assert!(!battle.can_see(outside));
    assert!(battle.searchlight_clarity(battle.enemies[2].pos).is_none());
    let clarity = battle.searchlight_clarity(inside).unwrap();
    assert!((clarity.damage_multiplier() - 1.26).abs() < 0.0001);

    battle.move_enemies(0.1);
    let expected = 0.1 * Kind::Walker.spec().speed;
    assert!((inside.distance(battle.enemies[0].pos) - 0.75 * expected).abs() < 0.001);
    assert!((outside.distance(battle.enemies[1].pos) - expected).abs() < 0.001);
    battle.tick_searchlights(4.);
    battle.tick_searchlights(0.01);
    assert!(!battle.can_see(inside));
}

#[test]
fn searchlights_track_each_wall_using_their_own_fuel() {
    let mut battle = Battle::new("Test".into(), true);
    let equipment = WallEquipment::Searchlight;
    let north = equipment.legacy_tile();
    let south = WallEquipment::tiles()
        .find(|tile| tile.outward() == Vec2::NEG_Y)
        .unwrap();
    for tile in [north, south] {
        assert!(battle.place_wall_equipment(equipment, tile));
    }
    battle.start_night();
    for tile in [north, south] {
        let outward = tile.outward();
        battle.spawn_from(Kind::Walker, false, outward);
        battle.enemies.last_mut().unwrap().pos = equipment.position(tile) + outward * 400.;
    }

    battle.fuel = 1;
    battle.tick_searchlights(0.05);
    assert_eq!(battle.fuel, 0);
    assert!(battle.searchlight_clarity(battle.enemies[0].pos).is_some());
    assert!(battle.searchlight_clarity(battle.enemies[1].pos).is_none());

    battle.fuel = 1;
    battle.tick_searchlights(0.05);
    assert_eq!(battle.fuel, 0);
    assert!(
        battle
            .enemies
            .iter()
            .all(|enemy| battle.searchlight_clarity(enemy.pos).is_some())
    );
}

#[test]
fn overlapping_searchlights_apply_only_the_strongest_clarity() {
    let mut battle = Battle::new("Test".into(), true);
    let equipment = WallEquipment::Searchlight;
    let center = Vec2::splat(380.);
    let north = equipment.legacy_tile();
    let east = WallEquipment::tiles()
        .find(|tile| tile.outward() == Vec2::X)
        .unwrap();
    for tile in [north, east] {
        assert!(battle.place_wall_equipment(equipment, tile));
    }
    assert!(battle.upgrade_searchlight(east, SearchlightUpgrade::Clarity));
    for light in battle.searchlights.iter_mut().flatten() {
        light.aim = (center - light.position()).normalize();
        light.active = true;
        assert!(light.covers(center));
    }
    assert_eq!(battle.searchlight_clarity(center).unwrap().damage, 26);
    battle.hit_wall(east, east.center(), 1000.);
    assert_eq!(battle.searchlight_clarity(center).unwrap().damage, 18);
}

#[test]
fn searchlights_boost_weapon_damage_for_each_illuminated_splash_target() {
    let mut battle = Battle::new("Test".into(), true);
    let equipment = WallEquipment::Searchlight;
    let tile = equipment.legacy_tile();
    assert!(battle.place_wall_equipment(equipment, tile));
    assert!(battle.upgrade_searchlight(tile, SearchlightUpgrade::Clarity));
    let light = battle.searchlights[tile.side()].as_mut().unwrap();
    light.active = true;
    let center = light.position() + Vec2::Y * 300.;
    let radius = 130.;
    let offset = 105.;
    for pos in [center - Vec2::Y * offset, center + Vec2::X * offset] {
        battle.spawn_from(Kind::Walker, false, Vec2::Y);
        battle.enemies.last_mut().unwrap().pos = pos;
    }
    assert!(battle.searchlight_clarity(battle.enemies[0].pos).is_some());
    assert!(battle.searchlight_clarity(battle.enemies[1].pos).is_none());
    battle.shots.push(Shot {
        id: 0,
        gun: Gun::Mortar,
        start: Vec2::ZERO,
        end: center,
        elapsed: 0.,
        duration: 1.,
        damage: 20.,
        searchlight_bonus_at_impact: true,
        splash: radius,
        target: 0,
        arc: 0.,
    });
    battle.projectiles(1.);
    let [lit, unlit] = battle.enemies.as_slice() else {
        panic!("expected two targets")
    };
    let damage = unlit.max_life - unlit.life;
    assert!(damage > 0.);
    assert!((lit.max_life - lit.life - damage * 1.26).abs() < 0.001);
}

#[test]
fn practice_night_reaches_dawn_after_the_boss() {
    let mut battle = Battle::new("Test".into(), true);
    assert!(battle.install(0, Gun::Rotary));
    battle.start_night();
    assert!(!battle.install(2, Gun::Cannon));
    advance(&mut battle, 65);
    assert_eq!(battle.night, 2);
    assert!(battle.phase == Phase::Day);
    assert!(battle.kills >= 18);
    assert!(!battle.enemies.iter().any(Enemy::available));
}

#[test]
fn an_unarmed_outpost_loses_when_an_infected_enters_through_a_breach() {
    let mut battle = Battle::new("Test".into(), false);
    for mount in &mut battle.mounts {
        mount.rate = Rate::Hold;
    }
    battle.start_night();
    advance(&mut battle, 90);
    assert!(WallTile::all().any(|tile| battle.wall_section(tile).open()));
    assert!(battle.wall > 0.);
    assert_eq!(battle.ammo, 330);
    assert!(battle.phase == Phase::Lost);
    assert!(battle.enemies.iter().any(Enemy::inside_breach));
}

#[test]
fn a_strike_damages_one_section_and_nearby_infected_enter_only_when_it_opens() {
    let mut battle = Battle::new("Test".into(), false);
    battle.start_night();
    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    let adjacent = WallTile::at(Vec2::Y, Vec2::X * WALL_TILE_WIDTH);
    let opposite = WallTile::at(Vec2::NEG_Y, Vec2::ZERO);
    for (approach, pos) in [
        (Vec2::Y, tile.center() + Vec2::Y * 52.),
        (Vec2::Y, adjacent.center() + Vec2::Y * 42.),
        (Vec2::Y, tile.center() + Vec2::Y * 425.),
    ] {
        battle.spawn(Kind::Walker, false);
        let enemy = battle.enemies.last_mut().unwrap();
        enemy.approach = approach;
        enemy.pos = pos;
        enemy.facing = -approach;
    }
    battle.enemies[0].state = EnemyState::Attack {
        time: Kind::Walker.spec().interval * ATTACK_IMPACT - 0.01,
        landed: false,
        barrier: Barrier::Wall,
    };
    battle.move_enemies(0.02);
    assert!(battle.wall_section(tile).integrity < 1.);
    assert_eq!(battle.wall_section(adjacent).integrity, 1.);
    assert_eq!(battle.wall_section(opposite).integrity, 1.);

    battle.hit_wall(tile, tile.center(), 99.);
    battle.move_enemies(0.02);
    assert!(!battle.wall_section(tile).open());
    assert_eq!(battle.phase, Phase::Night);
    assert!(
        !battle
            .enemies
            .iter()
            .any(|enemy| matches!(enemy.state, EnemyState::Breach { .. }))
    );
    battle.tick_wall(WALL_COLLAPSE_TIME);
    battle.move_enemies(0.02);
    assert!(battle.wall_section(tile).open());
    assert_eq!(battle.phase, Phase::Night);
    assert!(battle.enemies[..2].iter().all(|enemy| matches!(
        enemy.state, EnemyState::Breach { tile: destination, .. } if tile == destination
    )));
    assert!(matches!(battle.enemies[2].state, EnemyState::Advance));

    let snapshot = ron::to_string(&battle).unwrap();
    let mut battle: Battle = ron::from_str(&snapshot).unwrap();
    assert!(battle.wall_section(tile).open());
    for _ in 0..180 {
        battle.move_enemies(1. / 60.);
        if battle.phase == Phase::Lost {
            break;
        }
    }
    assert_eq!(battle.phase, Phase::Lost);
    assert!(battle.enemies[0].pos.y < FORT);
}

#[test]
fn daylight_repair_rebuilds_an_open_section_and_restores_its_mount() {
    let mut battle = Battle::new("Test".into(), false);
    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    let adjacent = WallTile::at(Vec2::Y, Vec2::X * WALL_TILE_WIDTH);
    battle.hit_wall(tile, tile.center(), 99.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    assert!(battle.wall_section(tile).open());
    assert!(!battle.mount_supported(&battle.mounts[1]));
    assert!(battle.mount_supported(&battle.mounts[0]));
    battle.repair();
    assert_eq!(battle.wall_section(tile).integrity, 1.);
    assert_eq!(battle.wall_section(adjacent).integrity, 1.);
    assert!(battle.mount_supported(&battle.mounts[1]));
    assert_eq!(battle.scrap, 91);
}

#[test]
fn ground_spawns_walk_toward_the_wall_after_emerging() {
    let mut battle = Battle::new("Test".into(), false);
    battle.moat = true;
    for (kind, side) in Kind::GROUND_SPAWNS.into_iter().zip(WALL_SIDES) {
        battle.spawn_emerging(kind, side);
        let enemy = battle.enemies.last().unwrap();
        assert_eq!(enemy.kind, kind);
        assert!(!enemy.available());
        assert!(enemy.pos.dot(side) > MOAT_OUTER);
        assert!(battle.can_see(enemy.pos));
    }
    let positions: Vec<_> = battle.enemies.iter().map(|enemy| enemy.pos).collect();

    battle.spawn_from(Kind::Walker, false, Vec2::X);
    assert!(!battle.can_see(battle.enemies.last().unwrap().pos));
    battle.tick(EMERGE_TIME - 0.01);
    assert!(
        battle.enemies[..positions.len()]
            .iter()
            .all(|enemy| !enemy.available())
    );
    battle.tick(0.02);
    assert_eq!(
        battle
            .effects
            .iter()
            .filter(|fx| matches!(fx.kind, FxKind::DisturbedGround))
            .count(),
        positions.len()
    );
    for (enemy, &opening) in battle.enemies.iter().zip(&positions) {
        assert!(matches!(enemy.state, EnemyState::Advance));
        assert_eq!(enemy.stride, 0.);
        assert_eq!(enemy.pos, opening);
    }
    battle.tick(1. / 60.);
    for (enemy, opening) in battle.enemies.iter().zip(positions) {
        assert!(enemy.stride > 0.);
        assert!(enemy.pos.dot(enemy.approach) < opening.dot(enemy.approach));
    }
}

#[test]
fn mortar_has_an_arc() {
    let mut shot = Shot {
        id: 1,
        gun: Gun::Mortar,
        start: Vec2::ZERO,
        end: Vec2::X * 100.,
        elapsed: 0.,
        duration: 1.,
        damage: 70.,
        searchlight_bonus_at_impact: true,
        splash: 75.,
        target: 1,
        arc: 105.,
    };
    assert_eq!(shot.position(0.), (Vec2::ZERO, 0.));
    shot.elapsed = 0.5;
    assert_eq!(shot.position(0.5), (Vec2::X * 50., 105.));
    let (screen, angle) = shot.screen_flight(0.);
    assert_eq!(screen, Vec2::new(50., 0.) + Vec2::new(0.31, 0.42) * 105.);
    assert_eq!(angle, 0.);
    assert_eq!(shot.position(1.), (Vec2::X * 100., 0.));
}

fn enemy_id(battle: &Battle) -> u64 {
    battle.enemies[0].id
}

#[test]
fn defenses_have_costs_and_electric_fence_keeps_damage_off_the_wall() {
    let mut battle = Battle::new("Test".into(), true);
    battle.scrap = 500;
    battle.build_fence();
    battle.electrify();
    battle.upgrade_material();
    assert!(battle.material == Material::Stone);
    assert_eq!(battle.wall_max, 1040.);
    assert_eq!(battle.scrap, 327);
    let max = battle.wall;
    let fuel = battle.fuel;
    battle.start_night();
    for mount in &mut battle.mounts {
        mount.rate = Rate::Hold;
    }
    battle.spawn(Kind::Ogre, false);
    battle.enemies[0].pos = Vec2::new(0., FENCE + 24.);
    battle.enemies[0].approach = Vec2::Y;
    advance(&mut battle, 2);
    assert_eq!(battle.wall, max);
    assert!(battle.fuel < fuel);
    assert!(battle.fence.health < battle.fence.max_health());
    assert!(battle.enemies[0].life < battle.enemies[0].max_life);
}

#[test]
fn fence_tiers_raise_capacity_and_keep_electrification() {
    let mut battle = Battle::new("Test".into(), true);
    battle.scrap = 300;
    battle.upgrade_fence();
    assert_eq!(battle.scrap, 300);
    battle.build_fence();
    battle.electrify();
    for (tier, capacity) in [(FenceTier::Tall, 460.), (FenceTier::Reinforced, 720.)] {
        battle.upgrade_fence();
        assert_eq!(battle.fence.tier, tier);
        assert_eq!(battle.fence.health, capacity);
        assert!(battle.fence.electric);
    }
    battle.upgrade_fence();
    assert_eq!(battle.scrap, 300 - 39 - 49 - 48 - 75);
    battle.fence.health = 0.;
    battle.repair_fence();
    assert_eq!(battle.fence.health, 720.);

    let old_fence: Perimeter =
        ron::from_str("(health:200.,built:true,electric:false,charge:0.)").unwrap();
    assert_eq!(old_fence.tier, FenceTier::Simple);
    assert_eq!(old_fence.health, 200.);
}

#[test]
fn a_moat_slows_crossing_enemies_and_keeps_new_traps_on_dry_ground() {
    let mut battle = Battle::new("Test".into(), true);
    let water = Vec2::Y * ((MOAT_INNER + MOAT_OUTER) * 0.5);
    assert!(battle.can_place_trap(TrapKind::Mine, water));
    battle.dig_moat();
    assert_eq!(battle.scrap, 155 - Battle::MOAT_COST);
    assert!(!battle.can_place_trap(TrapKind::Mine, water));
    assert!(battle.can_place_trap(TrapKind::Mine, water - Vec2::Y * 55.));
    battle.start_night();
    battle.spawn(Kind::Walker, false);
    battle.enemies[0].pos = water;
    battle.enemies[0].approach = Vec2::Y;
    battle.move_enemies(0.1);
    let wet_distance = water.y - battle.enemies[0].pos.y;
    battle.moat = false;
    battle.enemies[0].pos = water;
    battle.move_enemies(0.1);
    assert!(wet_distance > 0. && wet_distance < water.y - battle.enemies[0].pos.y);
}

#[test]
fn approaches_keep_large_enemies_outside_the_walls() {
    for kind in [Kind::Bear, Kind::Ogre, Kind::Ravager] {
        let mut battle = Battle::new("Test".into(), false);
        battle.spawn(kind, true);
        let start = &battle.enemies[0];
        let start_lane = start.pos.reject_from(start.approach);
        for _ in 0..20 * 60 {
            battle.move_enemies(1. / 60.);
            if matches!(battle.enemies[0].state, EnemyState::Attack { .. }) {
                break;
            }
        }
        let enemy = &battle.enemies[0];
        assert!(matches!(
            enemy.state,
            EnemyState::Attack {
                barrier: Barrier::Wall,
                ..
            }
        ));
        assert!((enemy.pos.reject_from(enemy.approach) - start_lane).length() < 0.01);
        assert!(start_lane.length() <= APPROACH_WIDTH + 0.01);
        assert!(enemy.pos.dot(enemy.approach) >= FORT + enemy.stand_off() - 0.11);
    }
}

#[test]
fn first_night_has_an_emergence_and_later_waves_add_pressure_and_variety() {
    fn wave(night: u32) -> Battle {
        let mut battle = Battle::new("Test".into(), false);
        battle.night = night;
        battle.start_night();
        for frame in 1..=1200 {
            battle.time = frame as f32 / 60.;
            battle.spawn_wave();
        }
        battle
    }
    let first = wave(1);
    let fifth = wave(5);
    let ground_spawns = |battle: &Battle| {
        battle
            .enemies
            .iter()
            .filter(|enemy| matches!(enemy.state, EnemyState::Emerging(_)))
            .map(|enemy| enemy.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(ground_spawns(&first), [Kind::Burrower]);
    assert_eq!(ground_spawns(&fifth), [Kind::Walker, Kind::Husk]);
    assert!(fifth.enemies.len() > first.enemies.len() * 3);
    for kind in [
        Kind::Ravager,
        Kind::Mauler,
        Kind::Bloater,
        Kind::Screamer,
        Kind::Spitter,
        Kind::Tinderwalker,
        Kind::RiotHusk,
        Kind::Blisterback,
        Kind::Shardling,
        Kind::Ironback,
    ] {
        assert!(
            fifth.enemies.iter().any(|enemy| enemy.kind == kind),
            "{kind:?}"
        );
    }
}

#[test]
fn each_night_spawns_more_enemies_and_later_finales_attack_from_multiple_sides() {
    for practice in [false, true] {
        let mut previous = 0;
        for night in 1..=21 {
            let mut battle = Battle::new("Test".into(), practice);
            battle.night = night;
            battle.start_night();
            for frame in 1..=((battle.duration - 5.3) * 60.) as u32 {
                battle.time = frame as f32 / 60.;
                battle.spawn_wave();
            }
            let regulars = battle.enemies.len();
            assert!(
                regulars > previous,
                "night {night} had {regulars} enemies after {previous}"
            );
            assert!(battle.enemies.iter().all(|enemy| !enemy.boss));
            previous = regulars;

            battle.time = battle.duration - 5.2;
            battle.spawn_wave();
            battle.spawn_wave();
            let bosses = &battle.enemies[regulars..];
            assert_eq!(bosses.len(), (1 + (night - 1) / 3).min(5) as usize);
            assert!(bosses.iter().all(|enemy| enemy.boss));
            if bosses.len() > 1 {
                assert_ne!(bosses[0].approach, bosses[1].approach);
            }
        }
        assert!(previous > 1_000);
    }
}

#[test]
fn each_weapon_emits_its_own_firing_sound() {
    for gun in Gun::ALL {
        let mut battle = Battle::new("Test".into(), true);
        let slot = if gun.indirect() {
            WALL_MOUNT_COUNT + 1
        } else {
            0
        };
        assert!(battle.install(slot, gun));
        for mount in &mut battle.mounts {
            mount.rate = Rate::Hold;
        }
        battle.mounts[slot].rate = Rate::Normal;
        let mount = battle.mounts[slot];
        battle.spawn_from(Kind::Walker, false, mount.outward);
        battle.enemies[0].pos = mount.pos + mount.outward * 150.;

        battle.fire(1. / 60.);

        assert!(
            matches!(battle.sounds.as_slice(), [Sound::Fire(fired)] if *fired == gun),
            "expected one firing sound for {gun:?}"
        );
    }
}

#[test]
fn camp_weapons_fire_over_the_wall_in_any_direction() {
    let mut battle = Battle::new("Test".into(), true);
    assert_eq!(battle.mounts.len(), MOUNT_COUNT);
    assert_eq!(battle.mounts[WALL_MOUNT_COUNT].gun, Some(Gun::Mortar));
    let slot = WALL_MOUNT_COUNT + 1;
    for gun in Gun::ALL {
        assert_eq!(battle.can_install(0, gun), !gun.indirect());
        assert_eq!(battle.can_install(slot, gun), gun.indirect());
    }

    battle.start_night();
    for mount in &mut battle.mounts {
        mount.rate = Rate::Hold;
    }
    let position = battle.mounts[slot].pos;
    let wall_pos = Vec2::NEG_X * FORT + Vec2::Y * position.y;
    let tile = WallTile::at(Vec2::NEG_X, wall_pos);
    battle.hit_wall(tile, wall_pos, 1000.);
    assert_eq!(battle.wall_section(tile).integrity, 0.);
    assert!(battle.mount_supported(&battle.mounts[slot]));

    battle.spawn_from(Kind::Walker, false, Vec2::X);
    battle.enemies[0].pos = position + Vec2::X * 505.;
    for gun in Gun::ALL.into_iter().filter(|gun| gun.indirect()) {
        battle.mounts[slot] = Mount::new(position, Vec2::NEG_X, Some(gun));
        for _ in 0..60 {
            battle.fire(1. / 60.);
        }
        let shot = battle.shots.pop().expect("camp weapon should fire east");
        assert_eq!(shot.gun, gun);
        assert!(shot.start.x > position.x);
        assert!(shot.arc > 0.);
    }
}

#[test]
fn projectiles_use_each_targets_weakness_and_armor() {
    fn impact(gun: Gun, kinds: &[Kind]) -> Vec<f32> {
        let mut battle = Battle::new("Test".into(), false);
        for &kind in kinds {
            battle.spawn(kind, false);
            battle.enemies.last_mut().unwrap().pos = Vec2::ZERO;
        }
        battle.shots.push(Shot {
            id: 0,
            gun,
            start: Vec2::ZERO,
            end: Vec2::ZERO,
            elapsed: 0.,
            duration: 1.,
            damage: 20.,
            searchlight_bonus_at_impact: true,
            splash: gun.spec().splash,
            target: enemy_id(&battle),
            arc: 0.,
        });
        battle.projectiles(1.);
        battle
            .enemies
            .iter()
            .map(|enemy| enemy.max_life - enemy.life)
            .collect()
    }

    let fire = impact(
        Gun::Flamethrower,
        &[Kind::Walker, Kind::Tinderwalker, Kind::Blisterback],
    );
    assert_eq!(fire[0], 20.);
    assert!(fire[1] > fire[0] && fire[2] < fire[0]);

    let cannon = impact(Gun::Cannon, &[Kind::RiotHusk, Kind::RiotHusk]);
    let bullets = impact(Gun::MachineGun, &[Kind::RiotHusk, Kind::RiotHusk]);
    assert!(cannon[0] > 20. && bullets[0] < 20.);
    assert_eq!(cannon[1], 0.);
    assert_eq!(bullets[1], 0.);

    let explosives = impact(
        Gun::Mortar,
        &[Kind::Walker, Kind::Blisterback, Kind::Ironback],
    );
    assert!(explosives[1] > explosives[0] && explosives[2] > explosives[0]);
    let fragments = impact(Gun::Flak, &[Kind::Walker, Kind::Shardling]);
    assert!(fragments[1] > fragments[0]);
}

#[test]
fn fire_trap_damage_uses_the_same_weakness_as_the_flamethrower() {
    let mut battle = Battle::new("Test".into(), true);
    let fire = Vec2::new(0., FORT + 66.);
    assert!(battle.place_trap(TrapKind::Fire, fire));
    battle.start_night();
    for kind in [Kind::Walker, Kind::Tinderwalker, Kind::Blisterback] {
        battle.spawn(kind, false);
        battle.enemies.last_mut().unwrap().pos = fire;
    }
    battle.defenses(1. / 60.);
    battle.move_enemies(0.5);
    let damage = |idx: usize| battle.enemies[idx].max_life - battle.enemies[idx].life;
    assert!(damage(1) > damage(0) && damage(2) < damage(0));
}

#[test]
fn traps_require_clear_daytime_ground_and_mines_trigger_once() {
    let mut battle = Battle::new("Test".into(), true);
    let pos = Vec2::new(0., FORT + 66.);
    assert!(!battle.place_trap(TrapKind::Mine, Vec2::ZERO));
    assert!(battle.place_trap(TrapKind::Mine, pos));
    assert_eq!(battle.ammo, 326);
    assert!(!battle.place_trap(TrapKind::Pit, pos));
    battle.start_night();
    assert!(!battle.place_trap(TrapKind::Fire, Vec2::new(0., -FORT - 70.)));
    battle.spawn(Kind::Walker, false);
    battle.enemies[0].pos = pos;
    battle.defenses(1. / 60.);
    assert_eq!(battle.traps.len(), 0);
    assert_eq!(battle.kills, 1);
}

#[test]
fn pits_slow_and_fire_traps_burn_their_targets() {
    let mut battle = Battle::new("Test".into(), true);
    let pit = Vec2::new(0., FORT + 66.);
    let fire = Vec2::new(0., -FORT - 66.);
    assert!(battle.place_trap(TrapKind::Pit, pit));
    assert!(battle.place_trap(TrapKind::Fire, fire));
    battle.start_night();
    for pos in [pit, fire] {
        battle.spawn(Kind::Walker, false);
        battle.enemies.last_mut().expect("spawned enemy").pos = pos;
    }
    battle.defenses(1. / 60.);
    assert!(battle.enemies[0].slow > 0.);
    assert!(battle.enemies[1].burn > 0.);
    assert_eq!(battle.traps.len(), 1);
    assert_eq!(battle.traps[0].charges, 4);
}

#[test]
fn stakes_and_shock_traps_spend_charges_on_distinct_effects() {
    let mut battle = Battle::new("Test".into(), true);
    let stakes = Vec2::new(0., FORT + 66.);
    let shock = -stakes;
    assert!(battle.place_trap(TrapKind::Stakes, stakes));
    assert!(battle.place_trap(TrapKind::Shock, shock));
    battle.start_night();
    for pos in [stakes, shock, shock + Vec2::X * 50.] {
        battle.spawn(Kind::Ogre, false);
        battle.enemies.last_mut().unwrap().pos = pos;
    }
    battle.defenses(1. / 60.);
    assert!(
        battle
            .enemies
            .iter()
            .all(|enemy| enemy.life < enemy.max_life)
    );
    assert_eq!(battle.enemies[0].slow, 0.);
    assert!(battle.enemies[1..].iter().all(|enemy| enemy.slow > 0.));
    assert_eq!(battle.traps[0].charges, 3);
    assert_eq!(battle.traps[1].charges, 1);
}

#[test]
fn expedition_slots_hold_away_crew_until_due_and_track_jeeps() {
    let mut battle = Battle::new("Test".into(), true);
    battle.population = 36;
    battle.fuel = 260;
    battle.expeditions.technology = 7;
    battle.repair_jeep();
    assert_eq!(battle.expeditions.available_jeeps(), 1);
    assert!(battle.launch_expedition(Route::Scout));
    assert!(battle.launch_expedition(Route::Convoy));
    assert!(battle.launch_expedition(Route::Recon));
    assert!(!battle.launch_expedition(Route::Scout));
    assert_eq!(battle.population, 24);
    assert_eq!(battle.fuel, 61);
    assert_eq!(battle.expeditions.available_jeeps(), 0);
    battle.resolve_expeditions();
    assert!(battle.expeditions.recent.is_empty());
    battle.night = 2;
    battle.resolve_expeditions();
    assert_eq!(battle.expeditions.recent.len(), 1);
    assert!(battle.expeditions.routes[0].is_none());
    assert!(battle.expeditions.routes[1].is_some());
    assert!(battle.expeditions.routes[2].is_some());
    battle.night = 4;
    battle.resolve_expeditions();
    assert_eq!(battle.expeditions.recent.len(), 3);
    assert!(battle.expeditions.routes.iter().all(Option::is_none));
}
