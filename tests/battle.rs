use super::*;
use crate::expeditions::Route;

fn advance(battle: &mut Battle, seconds: u32) {
    for _ in 0..seconds * 60 {
        battle.tick(1. / 60.);
        battle.sounds.clear();
    }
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
fn an_unarmed_wall_eventually_falls() {
    let mut battle = Battle::new("Test".into(), false);
    for mount in &mut battle.mounts {
        mount.rate = Rate::Hold;
    }
    battle.start_night();
    advance(&mut battle, 90);
    assert_eq!(battle.wall, 0.);
    assert_eq!(battle.ammo, 330);
    assert!(battle.phase == Phase::Lost);
}

#[test]
fn burrower_emerges_inside_the_field_and_mortar_has_an_arc() {
    let mut battle = Battle::new("Test".into(), false);
    battle.spawn(Kind::Burrower, false);
    let enemy = &battle.enemies[0];
    assert!(matches!(enemy.state, EnemyState::Emerging(0.)));
    assert!(enemy.pos.abs().max_element() < FIELD * 0.55);
    advance(&mut battle, 2);
    assert!(battle.enemies[0].available());

    let mut shot = Shot {
        id: 1,
        gun: Gun::Mortar,
        start: Vec2::ZERO,
        end: Vec2::X * 100.,
        elapsed: 0.,
        duration: 1.,
        damage: 70.,
        splash: 75.,
        target: enemy_id(&battle),
        arc: 105.,
    };
    assert_eq!(shot.position(), (Vec2::ZERO, 0.));
    shot.elapsed = 0.5;
    assert_eq!(shot.position(), (Vec2::X * 50., 105.));
    shot.elapsed = 1.;
    assert_eq!(shot.position(), (Vec2::X * 100., 0.));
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
    advance(&mut battle, 2);
    assert_eq!(battle.wall, max);
    assert!(battle.fuel < fuel);
    assert!(battle.fence.health < Perimeter::HP);
    assert!(battle.enemies[0].life < battle.enemies[0].max_life);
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
