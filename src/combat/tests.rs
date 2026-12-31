use super::*;
use crate::outposts::expeditions::Route;

impl Battle {
    pub(crate) fn grant_blueprint_for_test(&mut self, gun: Gun) {
        if let Some(project) = gun.blueprint() {
            self.research_upgrades.push(project);
        }
    }
}

fn advance(battle: &mut Battle, seconds: u32) {
    for _ in 0..seconds * 60 {
        battle.tick(1. / 60.);
        battle.sounds.clear();
    }
}

#[test]
fn each_brood_and_boss_uses_its_own_base_stats_on_every_night() {
    let mut battle = Battle::new(false);
    for night in [1, 10, 25] {
        battle.night = night;
        for kind in Kind::HIVE {
            for boss in [false, true] {
                battle.spawn_from(kind, boss, Vec2::Y);
                let enemy = battle.enemies.last().unwrap();
                let stats = kind.stats(boss);
                assert_eq!(enemy.max_life, stats.health);
                assert_eq!(enemy.strike_damage(), stats.damage);
                assert_eq!(enemy.size(), stats.size);
            }
        }
    }

    let bark = Kind::WoodAnt.stats(false);
    let iron = Kind::RhinoBeetle.stats(false);
    let crown = Kind::CrownTarantula.stats(false);
    assert!(iron.health > 10. * bark.health && iron.damage > 10. * bark.damage);
    assert!(crown.health > iron.health && crown.damage > 4. * iron.damage);
    assert_eq!(bark.health, 50.6);
    assert_eq!(Kind::StagBeetle.stats(false).health, 273.);
    assert_eq!(iron.health, 2550.);
    assert_eq!(bark.size, 33.);
    assert_eq!(crown.size, 120.);
    assert_eq!(Kind::CrownTarantula.stats(true).size, 174.);
    assert_eq!(Kind::CrownTarantula.stats(true).health, 20000.);
    assert_eq!(Kind::CrownTarantula.stats(true).damage, 1520.);
}

#[test]
fn brood_sounds_follow_emergence_steps_and_wall_strikes() {
    let mut battle = Battle::new(true);
    battle.start_night();
    battle.material = Material::Stone;
    battle.sounds.clear();
    let start = Vec2::new(0., FORT + 70.);
    battle.spawn_enemy(Kind::WoodAnt, false, start, EnemyState::Emerging(0.));
    assert!(matches!(
        battle.sounds.as_slice(),
        [Sound::BroodEmerge { pos, .. }] if *pos == battle.enemies[0].emergence_pos()
    ));

    battle.sounds.clear();
    battle.move_enemies(EMERGE_TIME);
    assert!(battle.sounds.is_empty());
    battle.enemies[0].stride = 0.99;
    battle.move_enemies(0.05);
    assert!(matches!(
        battle.sounds.as_slice(),
        [Sound::BroodMove { pos, movement: EnemyMovement::Walking, .. }]
            if *pos == battle.enemies[0].pos && *pos != start
    ));

    battle.sounds.clear();
    let enemy = &mut battle.enemies[0];
    enemy.pos = Vec2::Y * (FORT + enemy.stand_off());
    enemy.state = EnemyState::Attack {
        time: enemy.kind.spec().interval * ATTACK_IMPACT - 0.06,
        landed: false,
        barrier: Barrier::Wall,
    };
    battle.move_enemies(0.04);
    assert!(battle.sounds.is_empty());
    battle.move_enemies(0.04);
    battle.move_enemies(0.04);
    assert!(matches!(
        battle.sounds.as_slice(),
        [Sound::WallImpact { pos, material: Material::Stone, acid: false }]
            if pos.distance(Vec2::Y * FORT) < 0.001
    ));
}

pub(super) fn finish_guard_deployment(battle: &mut Battle) {
    for _ in 0..240 {
        battle.tick_guards(0.05);
        if battle.armory_door_opening() == 0. {
            return;
        }
    }
    panic!("soldiers did not finish deploying");
}

#[test]
fn new_games_start_with_only_four_machine_guns() {
    let gun = Gun::MachineGun;
    for practice in [false, true] {
        let battle = Battle::new(practice);
        let spec = battle.gun_spec(gun);
        assert_eq!(battle.mounts.len(), MOUNT_COUNT);
        let (wall_mounts, _) =
            battle.mounts[..WALL_MOUNT_COUNT].as_chunks::<WALL_MOUNTS_PER_SIDE>();
        for (outward, mounts) in WALL_SIDES.into_iter().zip(wall_mounts) {
            assert_eq!(mounts[1].pos, outward * FORT);
            assert_eq!(mounts[1].gun, Some(gun));
            assert_eq!(mounts[1].shot_interval(gun, &spec), Some(0.5));
            assert!(mounts[0].gun.is_none());
            assert!(mounts[2].gun.is_none());
        }
        assert!(
            battle.mounts[WALL_MOUNT_COUNT..]
                .iter()
                .all(|mount| mount.gun.is_none())
        );
    }
}

#[test]
fn cheat_advances_the_next_night_and_preserves_queued_skips_in_a_save() {
    let mut battle = Battle::new(true);
    battle.apply_cheat(false);
    battle.start_night();
    assert_eq!(battle.night, 2);
    assert_eq!(battle.duration, 40.);

    battle.apply_cheat(false);
    battle.apply_cheat(false);
    assert_eq!(battle.night, 2);
    assert_eq!(battle.duration, 40.);
    let saved = ron::to_string(&battle).unwrap();
    let mut battle: Battle = ron::from_str(&saved).unwrap();

    battle.time = battle.duration;
    battle.boss_sent = true;
    battle.next_spawn = battle.time as f32 + 1.;
    battle.tick(1. / 60.);
    assert!(battle.phase == Phase::Day);
    assert_eq!(battle.night, 5);
    assert_eq!(battle.queued_night_skips, 0);

    battle.start_night();
    assert_eq!(battle.duration, 40.);
}

#[test]
fn the_night_stops_spawning_at_forty_seconds_and_waits_for_the_last_kill() {
    for practice in [false, true] {
        let mut battle = Battle::new(practice);
        battle.start_night();
        battle.time = 39.5;
        battle.boss_sent = true;
        battle.next_spawn = 39.75;
        battle.next_emergence = 40.;

        for _ in 0..14 {
            battle.tick(1. / 60.);
        }
        assert_eq!(battle.phase, Phase::Night);
        assert_eq!(battle.hostiles(), 0);

        for _ in 14..29 {
            battle.tick(1. / 60.);
        }
        assert_eq!(battle.hostiles(), 1);

        // A boss that is still pending at the cutoff must stay unspawned.
        battle.boss_sent = false;
        battle.finale_time = Some(battle.duration);
        battle.spawn_from(Kind::RhinoBeetle, true, Vec2::X);
        let spawn_id = battle.next_id;
        battle.tick(1. / 60.);

        assert_eq!(battle.time, 40.);
        assert_eq!(battle.phase, Phase::Night);
        assert_eq!(battle.night, 1);
        assert_eq!(battle.hostiles(), 2);

        let pos = battle.enemies[1].pos;
        assert!(hit_enemy(&mut battle.enemies[0], f32::MAX));
        battle.tick(0.05);
        assert_eq!(battle.time, 40.);
        assert_eq!(battle.phase, Phase::Night);
        assert_eq!(battle.hostiles(), 1);
        assert_eq!(battle.enemies[1].pos, pos);
        assert_eq!(battle.next_id, spawn_id);

        battle.tick(f64::from(EMERGE_TIME));
        battle.tick(0.05);
        assert_ne!(battle.enemies[1].pos, pos);
        assert_eq!(battle.enemies.len(), 2);

        assert!(hit_enemy(&mut battle.enemies[1], f32::MAX));
        battle.tick(0.05);
        assert_eq!(battle.phase, Phase::Day);
        assert_eq!(battle.night, 2);
        assert_eq!(battle.hostiles(), 0);
        assert_eq!(battle.enemies.len(), 2);
    }
}

#[test]
fn a_player_hive_reaches_dawn_as_soon_as_the_last_brood_dies() {
    use crate::hive::{Approach, Hatch, Order, Side};

    for (side, lan) in [
        (Side::Hive, false),
        (Side::Hive, true),
        (Side::Outpost, true),
    ] {
        let mut battle = Battle::siege(side);
        battle.lan = lan;
        battle.hive = Some(Default::default());
        let ant = Hatch {
            kind: Kind::WoodAnt,
            approach: Approach::West,
        };
        let hive = battle.hive.as_mut().unwrap();
        assert!(hive.apply(Order::AddBrood(ant, 2), false, 0.));
        battle.start_night();

        battle.tick(MAX_STEP);
        for _ in 0..2 {
            assert_eq!(battle.phase, Phase::Night);
            assert_eq!(battle.hostiles(), 0);
            battle.time = battle.hive.as_ref().unwrap().next_hatch;
            battle.tick(MAX_STEP);
            assert_eq!(battle.phase, Phase::Night);
            assert!(battle.time < battle.duration);
            assert_eq!(battle.hostiles(), 1);
            assert!(hit_enemy(battle.enemies.last_mut().unwrap(), f32::MAX));
            battle.tick(MAX_STEP);
        }
        assert_eq!(battle.phase, Phase::Day);
        assert_eq!(battle.time, battle.duration);
        assert_eq!(battle.night, 2);
        assert_eq!(battle.night_reports().len(), 1);
    }
}

#[test]
fn regular_waves_and_bosses_emerge_in_sight() {
    let mut battle = Battle::new(true);
    battle.start_night();
    assert!(battle.enemies.is_empty());
    battle.tick(0.16);
    assert_eq!(battle.enemies.len(), 1);
    let enemy = &battle.enemies[0];
    assert!(enemy.pos.length() > CLOSE_HATCH_RADIUS);
    assert!(battle.can_see(enemy.emergence_pos()));

    battle.time = battle.duration * FINALE_END;
    battle.finale_time = Some(battle.time);
    battle.spawn_wave();
    let boss = battle.enemies.iter().find(|enemy| enemy.boss).unwrap();
    assert!(battle.can_see(boss.emergence_pos()));
}

#[test]
fn rangefinders_and_the_watchtower_extend_battlefield_sight() {
    let mut battle = Battle::new(true);
    let farther = Vec2::X * 850.;
    assert!(!battle.can_see(farther));
    battle.research_points = 6;
    let starting_sight = battle.sight_range();
    let starting_weapon_range_bonus = battle.weapon_range_bonus();
    battle.complete_research(Research::Rangefinders);
    assert!(battle.can_see(farther));
    assert_eq!(battle.sight_range(), starting_sight + meters_to_world(20.));
    assert_eq!(battle.weapon_range_bonus(), starting_weapon_range_bonus);
    assert_eq!(Research::Rangefinders.spec().effect, "Sight range +20 m.");
    let farthest = Vec2::X * 980.;
    assert!(!battle.can_see(farthest));
    let tower = WallEquipment::Watchtower;
    let tile = WallEquipment::tiles()
        .find(|tile| tile.outward() == Vec2::X)
        .unwrap();
    battle.mark_researched(Research::GuardTowers);
    assert!(battle.place_wall_equipment(tower, tile));
    assert!(battle.can_see(farthest));
    assert!(!battle.can_see(Vec2::X * (FIELD - 5.)));
    let wooden_range = battle.weapon_range_bonus();
    battle.scrap = 215;
    battle.upgrade_material();
    assert!(battle.material == Material::Metal);
    assert_eq!(battle.weapon_range_bonus(), wooden_range + 25.);
    battle.upgrade_material();
    assert!(battle.material == Material::Stone);
    assert_eq!(battle.weapon_range_bonus(), wooden_range + 50.);
    assert_eq!(battle.scrap, 0);
    battle.start_night();
    assert!(battle.can_see(farthest));
    assert!(!battle.can_see(-farthest));
    battle.hit_wall(tile, tile.center(), 1000.);
    assert!(!battle.can_see(farthest));
}

#[test]
fn research_upgrades_require_their_foundations_and_survive_a_save() {
    let mut battle = Battle::new(true);
    battle.research_points = 110;
    battle.scrap = 1_000;
    let starting = battle.production().supplies;

    for research in [
        Research::SurveyOptics,
        Research::FuelRecovery,
        Research::SalvageSorting,
        Research::RadioNetwork,
        Research::Bazookas,
    ] {
        assert!(!battle.can_research(research));
        battle.complete_research(research);
    }
    assert_eq!((battle.research_points, battle.scrap), (110, 1_000));

    battle.complete_research(Research::Rangefinders);
    assert!(!battle.can_research(Research::ExplosiveOrdnance));
    let legacy = ron::to_string(&battle).unwrap();
    assert!(!legacy.contains("research_upgrades"));
    let mut battle: Battle = ron::from_str(&legacy).unwrap();
    assert!(battle.researched(Research::Rangefinders));
    assert!(battle.can_research(Research::SurveyOptics));

    let optics = Research::SurveyOptics.spec();
    assert_eq!(optics.effect, "Sight range +15 m.");
    let resources = (battle.research_points, battle.scrap);
    battle.complete_research(Research::SurveyOptics);
    battle.complete_research(Research::SurveyOptics);
    assert_eq!(
        (battle.research_points, battle.scrap),
        (resources.0 - optics.points, resources.1 - optics.scrap)
    );
    let upgrades = [
        Research::WorkshopMethods,
        Research::SalvageSorting,
        Research::FuelRecovery,
        Research::Jeep,
        Research::CommunityOutreach,
        Research::RadioNetwork,
        Research::CannonBlueprints,
        Research::ExplosiveOrdnance,
        Research::Bazookas,
    ];
    for research in upgrades {
        assert!(battle.can_research(research));
        battle.complete_research(research);
    }

    let mut restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    assert!(
        upgrades
            .into_iter()
            .all(|research| restored.researched(research))
    );
    assert!(restored.researched(Research::Rangefinders));
    assert!(restored.researched(Research::SurveyOptics));
    assert_eq!(
        restored.sight_range(),
        BASE_SIGHT_RADIUS + meters_to_world(35.)
    );
    assert_eq!(restored.weapon_range_bonus(), 0.);
    let [ammo, fuel, scrap] = starting;
    assert_eq!(
        restored.production().supplies,
        [
            ammo,
            fuel + 2 * restored.assigned(Job::Expeditions),
            scrap + 2 * restored.assigned(Job::Engineering),
        ]
    );
    let arrivals = restored.next_dawn_arrivals_range();
    assert_eq!(arrivals, 6..=8);
    finish_quiet_night(&mut restored);
    assert!(arrivals.contains(&restored.arrivals));
}

fn finish_quiet_night(battle: &mut Battle) {
    battle.start_night();
    if let Some(hive) = &mut battle.hive {
        hive.spawned = hive.wave.len();
    }
    battle.time = battle.duration;
    battle.boss_sent = true;
    battle.next_spawn = battle.time as f32 + 1.;
    battle.tick(1. / 60.);
    assert_eq!(battle.phase, Phase::Day);
}

#[test]
fn legacy_night_report_preserves_the_stats_it_recorded() {
    let report: NightReport = ron::from_str(
        "(night:1,weapons:[],enemies:[(WoodAnt,(killed:2,structure_damage:30.0,soldiers_killed:1))])",
    )
    .unwrap();
    assert!(!report.has_brood_stats);
    let tally = &report.enemies[0].1;
    assert_eq!((tally.spawned, tally.soldier_damage), (0, 0.));
    assert_eq!(
        (tally.killed, tally.structure_damage, tally.soldiers_killed),
        (2, 30., 1)
    );
}

#[test]
fn night_report_tracks_damage_without_overkill_and_survives_saving() {
    let mut battle = Battle::new(false);
    battle.research_upgrades.push(Research::Bazookas);
    battle.start_night();
    battle.ammo = 0;
    for (kind, pos, gun, guard_weapon, health) in [
        (Kind::StagBeetle, Vec2::Y * FORT, Gun::MachineGun, None, 20.),
        (
            Kind::WoodAnt,
            -Vec2::Y * (FORT + 120.),
            Gun::Missile,
            Some(GuardWeapon::Bazooka),
            12.,
        ),
    ] {
        battle.spawn_enemy(kind, false, pos, EnemyState::Advance);
        let enemy = battle.enemies.last_mut().unwrap();
        enemy.life = health;
        if kind == Kind::StagBeetle {
            enemy.state = EnemyState::Attack {
                time: kind.spec().interval * ATTACK_IMPACT - 0.05,
                landed: false,
                barrier: Barrier::Wall,
            };
        }
        battle.shots.push(Shot {
            id: 0,
            gun,
            guard_weapon,
            guard_marine: false,
            start: Vec2::ZERO,
            end: pos,
            elapsed: 0.,
            launch_ammo: None,
            duration: 0.1,
            damage: 1_000.,
            penetration: None,
            splash: 0.,
            target: enemy.id,
            arc: 0.,
        });
    }
    battle.time = battle.duration;
    let wall_before = battle.wall;
    let damage_to_wall = battle.enemies[0].strike_damage() * battle.material.protection();
    battle.tick(0.1);
    assert_eq!(battle.phase, Phase::Day);
    assert!(battle.wall < wall_before);

    let bytes = crate::platform::save::encode_binary("Night history", &battle).unwrap();
    let mut restored = crate::platform::save::load_bytes(&bytes).unwrap();
    restored.research_upgrades.push(Research::Marines);
    finish_quiet_night(&mut restored);
    let bytes = crate::platform::save::encode_binary("Night history", &restored).unwrap();
    let restored = crate::platform::save::load_bytes(&bytes).unwrap();
    let [first, second] = restored.night_reports() else {
        panic!("expected two reports after finishing two nights");
    };
    assert_eq!([first.night, second.night], [1, 2]);
    assert!(first.has_brood_stats);
    let machine_guns = first
        .weapons
        .iter()
        .find(|row| row.source == WeaponSource::Mount(Gun::MachineGun))
        .unwrap();
    assert_eq!(machine_guns.count, 4);
    assert_eq!(machine_guns.damage, 20.);
    assert_eq!(machine_guns.damage_per_weapon(), 5.);
    assert!(first.weapons.iter().any(|row| {
        row.source == WeaponSource::Guard(GuardWeapon::Bazooka) && row.damage == 12.
    }));
    let beetle = &first
        .enemies
        .iter()
        .find(|(kind, _)| *kind == Kind::StagBeetle)
        .unwrap()
        .1;
    assert_eq!(beetle.spawned, 1);
    assert_eq!(beetle.killed, 1);
    assert!((beetle.structure_damage - damage_to_wall).abs() < 0.001);
    assert_eq!(
        first.enemies.iter().map(|(_, row)| row.killed).sum::<u32>(),
        2
    );
    assert!(second.enemies.is_empty());
    assert!(second.weapons.iter().all(|row| row.damage == 0.));
    for weapon in [GuardWeapon::Rifle, GuardWeapon::Bazooka] {
        assert!(
            second
                .weapons
                .iter()
                .any(|row| row.source == WeaponSource::Marine(weapon) && row.count > 0)
        );
    }
}

#[test]
fn broadcast_antenna_requires_radio_and_pays_for_recruits_once_at_dawn() {
    use BroadcastPower::*;
    use Research::*;

    let mut battle = Battle::new(false);
    battle.research_points = 1_000;
    battle.scrap = 1_000;
    assert!(!battle.can_research(BroadcastAntenna));
    battle.set_broadcast_power(High);
    assert_eq!(battle.broadcast_power(), Off);

    assert_eq!(battle.next_dawn_arrivals_range(), 2..=4);
    battle.complete_research(CommunityOutreach);
    assert_eq!(battle.next_dawn_arrivals_range(), 4..=6);
    battle.complete_research(RadioNetwork);
    battle.complete_research(BroadcastAntenna);
    assert!(battle.has_broadcast_antenna());
    assert_eq!(battle.broadcast_power(), Off);
    assert_eq!(battle.next_dawn_arrivals_range(), 6..=8);
    let income = battle.production().supplies[1];
    battle.fuel = 140 - income;
    let mut baseline: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    finish_quiet_night(&mut baseline);
    assert_eq!(baseline.fuel, 140);
    assert!((6..=8).contains(&baseline.arrivals));

    for (power, cost, bonus, forecast) in [
        (Low, 30, 1..=3, 7..=11),
        (Medium, 70, 2..=5, 8..=13),
        (High, 140, 4..=6, 10..=14),
    ] {
        battle.set_broadcast_power(power);
        assert_eq!(battle.next_dawn_arrivals_range(), forecast.clone());
        assert_eq!(battle.fuel, 140 - income);

        let mut funded: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
        assert_eq!(funded.broadcast_power(), power);
        funded.start_night();
        funded.set_broadcast_power(Off);
        finish_quiet_night(&mut funded);
        assert_eq!(funded.fuel, 140 - cost);
        assert!(forecast.contains(&funded.arrivals));
        assert!(bonus.contains(&(funded.arrivals - baseline.arrivals)));
        assert_eq!(funded.broadcast_power(), power);
        funded.tick(1. / 60.);
        assert_eq!(funded.fuel, 140 - cost);
    }

    let mut short: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    short.fuel -= 1;
    assert_eq!(short.next_dawn_arrivals_range(), 6..=8);
    finish_quiet_night(&mut short);
    assert_eq!(short.fuel, 139);
    assert!((6..=8).contains(&short.arrivals));
    assert_eq!(short.broadcast_power(), High);
}

#[test]
fn machine_guns_are_available_at_start_and_other_weapons_require_research() {
    fn research_project(battle: &mut Battle, project: Research) {
        if let Some(parent) = project.prerequisite() {
            research_project(battle, parent);
        }
        battle.complete_research(project);
        assert!(battle.researched(project));
    }

    for gun in Gun::ALL {
        let mut battle = Battle::new(false);
        let slot = if gun.fires_salvos() {
            WALL_MOUNT_COUNT + 1
        } else {
            0
        };
        if let Some(project) = gun.blueprint() {
            battle.research_points = 1_000;
            battle.scrap = 1_000;
            assert!(!battle.install(slot, gun), "{gun:?}");
            assert_eq!(battle.scrap, 1_000);
            research_project(&mut battle, project);
        } else {
            assert_eq!(gun, Gun::MachineGun);
        }
        assert!(battle.install(slot, gun), "{gun:?}");
        assert_eq!(battle.mounts[slot].gun, Some(gun));
    }
}

#[test]
fn cannon_research_opens_the_ordnance_branch_in_order() {
    use Research::*;

    let mut battle = Battle::new(true);
    battle.research_points = 100;
    battle.scrap = 500;
    battle.complete_research(Rangefinders);

    for (prerequisite, project) in [
        (CannonBlueprints, ExplosiveOrdnance),
        (ExplosiveOrdnance, BlastEngineering),
        (BlastEngineering, MortarBlueprints),
        (MortarBlueprints, MissileBlueprints),
    ] {
        assert!(matches!(
            battle.research_blocker(project),
            Some(ResearchBlocker::Prerequisite(required)) if required == prerequisite
        ));
        battle.complete_research(prerequisite);
        assert!(battle.can_research(project));
    }

    assert!(battle.can_research(Bazookas));
}

#[test]
fn weapon_tiers_follow_damage_output_and_build_cost() {
    assert!(Gun::ALL.into_iter().enumerate().all(|(index, gun)| {
        // Sprite and sound lookups use the enum variant as an index.
        index == gun as usize
    }));
    assert!(
        Gun::ALL
            .into_iter()
            .map(Gun::spec)
            .is_sorted_by(|weaker, stronger| weaker.build < stronger.build)
    );
    let camp_weapons = [Gun::Artillery, Gun::Mortar, Gun::Turret, Gun::Missile];
    assert!(Gun::ALL.ends_with(&camp_weapons));

    for level in 1..=MAX_GUN_LEVEL {
        let tiers = if level == 1 {
            &Gun::ALL[..]
        } else {
            &camp_weapons
        };
        assert!(
            tiers
                .iter()
                .copied()
                .map(|gun| {
                    let spec = gun.spec_at_level(level);
                    let mount = Mount::new(Vec2::ZERO, Vec2::Y, Some(gun));
                    let projectiles = match gun {
                        Gun::Missile => spec.max_salvo_size,
                        Gun::Mortar => mount.shots_per_salvo(&spec),
                        _ => 1,
                    };
                    let accuracy = if gun == Gun::Cannon {
                        1. - CannonRange::Standard.miss_chance()
                    } else {
                        1.
                    };
                    let interval = mount.shot_interval(gun, &spec).unwrap();
                    spec.damage * f32::from(projectiles) * accuracy / interval
                })
                .is_sorted_by(|weaker, stronger| weaker < stronger),
            "weapon damage output is out of tier order at level {level}"
        );
    }
}

#[test]
fn armory_upgrades_change_damage_and_range_on_existing_and_new_mounts() {
    let mut battle = Battle::new(true);
    let gun = Gun::MachineGun;
    let mut starter = battle.mounts[1];
    let beyond_starting_range = starter.pos + starter.outward * 200.;
    battle.spawn_enemy(
        Kind::WoodAnt,
        false,
        beyond_starting_range,
        EnemyState::Advance,
    );
    battle.fire_mount(&mut starter, gun, 0., 1. / 60.);
    assert!(battle.shots.is_empty());
    battle.enemies[0].pos = starter.pos + starter.outward * 150.;
    battle.fire_mount(&mut starter, gun, 0., 1. / 60.);
    assert_eq!(battle.shots.pop().unwrap().damage, 24.);

    let scrap = battle.scrap;
    battle.upgrade_gun(gun);
    assert_eq!(battle.scrap, scrap - gun.spec().build);
    assert_eq!(battle.gun_level(gun), 2);
    assert_eq!(battle.gun_level(Gun::HeavyMachineGun), 1);
    assert!(battle.install(0, gun));

    for slot in [0, 1, 4, 7, 10] {
        let mut mount = battle.mounts[slot];
        assert_eq!(mount.gun, Some(gun));
        battle.enemies[0].pos = mount.pos + mount.outward * 200.;
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        let shot = battle
            .shots
            .pop()
            .expect("target within the upgraded range");
        assert_eq!(shot.damage, 28.);
    }
    let max = gun.spec_at_level(MAX_GUN_LEVEL);
    assert_eq!((max.damage, max.range), (40., 360.));
}

#[test]
fn mounted_weapons_spend_supplies_only_when_firing() {
    for gun in Gun::ALL {
        let mut battle = Battle::new(true);
        let spec = battle.gun_spec(gun);
        let mut mount = Mount::new(Vec2::Y * FORT, Vec2::Y, Some(gun));
        let supplies = [battle.ammo, battle.fuel];
        battle.fire_mount(&mut mount, gun, 0., 1.);
        assert!(battle.shots.is_empty(), "{gun:?}");
        assert_eq!([battle.ammo, battle.fuel], supplies, "{gun:?}");

        let kind = if gun == Gun::HeavyMachineGun {
            Kind::FireWasp
        } else {
            Kind::WoodAnt
        };
        battle.spawn_enemy(kind, false, mount.pos + Vec2::Y * 90., EnemyState::Advance);
        battle.enemies[0].facing = Vec2::ZERO;
        battle.fire_mount(&mut mount, gun, 0., 1.);
        assert!(!battle.shots.is_empty(), "{gun:?}");
        let price = mount.shot_supply(&spec);
        let expected = if gun == Gun::Flamethrower {
            [supplies[0], supplies[1] - price]
        } else {
            [supplies[0] - price, supplies[1]]
        };
        assert_eq!([battle.ammo, battle.fuel], expected, "{gun:?}");

        battle.shots.clear();
        FiringSetting::Hold.apply(&mut mount, gun, &spec);
        mount.cooldown = 0.;
        battle.fire_mount(&mut mount, gun, 0., 1.);
        assert!(battle.shots.is_empty(), "{gun:?}");
        assert_eq!([battle.ammo, battle.fuel], expected, "{gun:?}");
    }
}

#[test]
fn ranged_weapons_start_above_the_soldier_rifle() {
    let rifle = GuardWeapon::Rifle.damage(false);
    for gun in Gun::ALL {
        let spec = gun.spec();
        assert!(spec.damage > rifle, "{gun:?}");
        if gun != Gun::Flamethrower {
            assert!(spec.supply > GuardWeapon::Rifle.ammo(), "{gun:?}");
        }
    }
}

#[test]
fn weapon_upgrades_preserve_the_cost_of_saved_settings() {
    let mut battle = Battle::new(true);
    battle.scrap = 10_000;
    for (gun, setting, cost) in [
        (Gun::MachineGun, FiringSetting::Speed(1.), 2),
        (
            Gun::Cannon,
            FiringSetting::CannonRange(CannonRange::Close),
            2,
        ),
        (Gun::HeavyMachineGun, FiringSetting::Speed(3.5), 4),
        (Gun::Flamethrower, FiringSetting::FlamePower(1), 2),
        (Gun::Artillery, FiringSetting::Speed(1.), 4),
        (Gun::Mortar, FiringSetting::SalvoSize(2), 5),
        (Gun::Turret, FiringSetting::Cadence(Cadence::Half), 8),
        (Gun::Missile, FiringSetting::SalvoSize(3), 7),
    ] {
        battle.grant_blueprint_for_test(gun);
        let mut mount = Mount::new(Vec2::ZERO, Vec2::Y, Some(gun));
        setting.apply(&mut mount, gun, &gun.spec());
        for level in 1..=MAX_GUN_LEVEL {
            assert_eq!(battle.gun_level(gun), level, "{gun:?}");
            let spec = battle.gun_spec(gun);
            assert_eq!(mount.shot_supply(&spec), cost, "{gun:?} at level {level}");
            battle.upgrade_gun(gun);
        }
    }
}

#[test]
fn each_salvo_size_has_one_price_at_every_level_that_supports_it() {
    for (gun, base_cost) in [(Gun::Mortar, 4), (Gun::Missile, 5)] {
        let mut mount = Mount::new(Vec2::ZERO, Vec2::Y, Some(gun));
        for level in 1..=MAX_GUN_LEVEL {
            let spec = gun.spec_at_level(level);
            for size in 1..=spec.max_salvo_size {
                FiringSetting::SalvoSize(size).apply(&mut mount, gun, &spec);
                assert_eq!(
                    mount.shot_supply(&spec),
                    base_cost + u32::from(size) - 1,
                    "{gun:?} at level {level} with a salvo of {size}"
                );
            }
        }
    }
}

#[test]
fn weapon_fire_rate_sliders_preserve_the_saved_cadence_and_ammo_cost() {
    let slot = 1;
    for (gun, input, speed, expected_shots, ammo_per_shot) in [
        (Gun::MachineGun, 0., 0., 0, 0),
        (Gun::MachineGun, 1., 1., 10, 2),
        (Gun::MachineGun, 2.4, 2., 20, 3),
        (Gun::MachineGun, 2.5, 3., 30, 4),
        (Gun::MachineGun, 4., 4., 40, 5),
        (Gun::MachineGun, 5., 5., 50, 6),
        (Gun::Artillery, 0., 0., 0, 0),
        (Gun::Artillery, 0.5, 1., 10, 4),
        (Gun::Artillery, 1.1, 1., 10, 4),
        (Gun::Artillery, 1.5, 2., 20, 5),
        (Gun::Artillery, 2.5, 3., 30, 6),
        (Gun::Artillery, 3., 3., 30, 6),
    ] {
        let mut battle = Battle::new(true);
        if gun == Gun::Artillery {
            battle.grant_blueprint_for_test(gun);
            assert!(battle.install(slot, gun));
        }
        let spec = gun.spec();
        let limit = gun.max_firing_speed().unwrap();
        battle.mounts[slot].rate = Rate::Hold;
        let serialized = ron::to_string(&battle.mounts[slot]).unwrap();
        let mut mount: Mount = ron::from_str(&serialized).unwrap();
        assert_eq!(mount.firing_speed(&spec, limit), 0.);
        mount.set_firing_speed(&spec, limit, input);
        assert_eq!(mount.firing_speed, Some(speed));
        // Simulate an older save that stored rates between the current slider steps.
        mount.firing_speed = Some(input);
        let mut serialized = ron::to_string(&mount).unwrap();
        if gun == Gun::MachineGun {
            serialized = serialized.replace("firing_speed", "machine_gun_firing_speed");
        }
        battle.mounts[slot] = ron::from_str(&serialized).unwrap();
        assert_eq!(battle.mounts[slot].firing_speed(&spec, limit), speed);
        assert_eq!(battle.mounts[slot].shot_supply(&spec), ammo_per_shot);

        let ammo = 1_000;
        battle.ammo = ammo;
        battle.fire(0.037);
        assert!(battle.shots.is_empty());
        assert_eq!(battle.ammo, ammo);
        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            mount.pos + mount.outward * 90.,
            EnemyState::Advance,
        );
        for _ in 0..250 {
            battle.fire(0.037);
            battle.fire(0.003);
        }
        assert_eq!(
            battle.shots.len(),
            expected_shots,
            "{gun:?} at {speed} shots/sec"
        );
        assert_eq!(battle.ammo, ammo - expected_shots as u32 * ammo_per_shot);
        assert!(
            battle
                .shots
                .iter()
                .all(|shot| shot.arc == 0. && shot.splash == 0.)
        );

        if expected_shots > 0 {
            battle.shots.clear();
            battle.ammo = ammo_per_shot - 1;
            battle.fire(1.);
            assert!(battle.shots.is_empty());
            assert_eq!(battle.ammo, ammo_per_shot - 1);

            battle.ammo = ammo_per_shot;
            battle.fire(1.);
            assert_eq!(battle.shots.len(), 1);
            assert_eq!(battle.ammo, 0);
        }
    }
}

#[test]
fn artillery_upgrades_reach_searchlight_targets_and_pierce_more_armor() {
    let gun = Gun::Artillery;
    let kind = Kind::RhinoBeetle;
    let equipment = WallEquipment::Searchlight;
    let tile = equipment.legacy_tile();
    let target = equipment.position(tile) + tile.outward() * 875.;
    for level in 1_u8..=3 {
        let mut battle = Battle::new(true);
        battle.scrap = 400;
        battle.grant_blueprint_for_test(gun);
        battle.research_upgrades.push(Research::SearchlightDesign);
        let slot = WALL_MOUNT_COUNT;
        assert!(battle.install(slot, gun));
        assert!(battle.place_wall_equipment(equipment, tile));
        battle.set_searchlight_power(Some(tile), SearchlightPower::High);
        for _ in 1..level {
            battle.upgrade_gun(gun);
        }
        let mut mount = battle.mounts[slot];
        mount.aim = (target - mount.pos).normalize();
        let expected_damage = gun.spec().damage * (1. + 0.05 * f32::from(level - 1));
        assert_eq!(battle.gun_spec(gun).damage, expected_damage);
        battle.start_night();
        battle.spawn_enemy(kind, false, target, EnemyState::Advance);
        battle.enemies[0].facing = Vec2::ZERO;

        assert!(!battle.can_see(target));
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        assert!(battle.shots.is_empty());
        battle.tick_searchlights(1. / 60.);
        assert!(battle.can_see(target));
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        if level < 3 {
            assert!(battle.shots.is_empty());
            continue;
        }

        assert_eq!(battle.shots.len(), 1);
        let spec = battle.gun_spec(gun);
        assert_eq!(battle.shots[0].penetration, Some(spec.penetration));
        assert_eq!(battle.shots[0].arc, 0.);
        assert_eq!(battle.shots[0].end, target);
        let expected =
            spec.damage * gun.damage_multiplier_with_penetration(kind, false, spec.penetration);
        assert!(expected > spec.damage * gun.damage_multiplier(kind, false));
        let health = battle.enemies[0].life;
        battle.projectiles(1.);
        assert!((battle.enemies[0].life - (health - expected)).abs() < 0.001);
    }
}

#[test]
fn anti_air_picks_the_closest_enemy_allowed_by_its_mode() {
    let mut battle = Battle::new(true);
    let gun = Gun::HeavyMachineGun;
    let mut mount = Mount::new(Vec2::Y * FORT, Vec2::Y, Some(gun));
    mount.set_anti_air_mode(AntiAirMode::Ground, &gun.spec());
    mount.target = Target::HeaviestArmor;

    for (kind, distance) in [
        (Kind::FireWasp, 40.),
        (Kind::RhinoBeetle, 50.),
        (Kind::RhinoBeetle, 100.),
    ] {
        battle.spawn_enemy(
            kind,
            false,
            mount.pos + Vec2::Y * distance,
            EnemyState::Advance,
        );
    }

    battle.fire_mount(&mut mount, gun, 0., 1. / 60.);

    assert_eq!(battle.shots.len(), 1);
    assert_eq!(battle.shots[0].target, battle.enemies[1].id);
}

#[test]
fn upgraded_anti_air_fires_at_the_selected_speed_in_each_target_mode() {
    use super::orders::FortOrder;

    let gun = Gun::HeavyMachineGun;
    let slot = 1;
    for (mode, kind, speed, expected, price) in [
        (AntiAirMode::Airborne, Kind::FireWasp, 3.5, 35, 3),
        (AntiAirMode::Airborne, Kind::FireWasp, 4., 40, 3),
        (AntiAirMode::Airborne, Kind::FireWasp, 4.5, 45, 3),
        (AntiAirMode::Airborne, Kind::FireWasp, 5., 50, 4),
        (AntiAirMode::Airborne, Kind::FireWasp, 5.5, 55, 4),
        (AntiAirMode::Airborne, Kind::FireWasp, 6., 60, 5),
        (AntiAirMode::Airborne, Kind::FireWasp, 6.5, 65, 5),
        (AntiAirMode::Airborne, Kind::FireWasp, 7., 70, 5),
        (AntiAirMode::Ground, Kind::WoodAnt, 2.5, 25, 2),
        (AntiAirMode::Ground, Kind::WoodAnt, 5., 50, 4),
        (AntiAirMode::All, Kind::WoodAnt, 3.5, 35, 3),
        (AntiAirMode::All, Kind::WoodAnt, 4., 40, 3),
    ] {
        let mut battle = Battle::new(true);
        battle.mounts.iter_mut().for_each(|mount| mount.gun = None);
        battle.grant_blueprint_for_test(gun);
        assert!(battle.install(slot, gun));
        battle.gun_levels.insert(gun, MAX_GUN_LEVEL);
        assert!(battle.issue_fort(FortOrder::Firing(gun, FiringSetting::AntiAir(mode))));
        assert!(battle.issue_fort(FortOrder::Firing(gun, FiringSetting::Speed(speed))));
        let spec = battle.gun_spec(gun);
        let mount = battle.mounts[slot];
        assert_eq!(mount.shot_interval(gun, &spec), Some(speed.recip()));
        battle.spawn_enemy(
            kind,
            false,
            mount.pos + mount.outward * 90.,
            EnemyState::Advance,
        );
        let ammo = 1_200;
        battle.ammo = ammo;

        for _ in 0..250 {
            battle.fire(0.037);
            battle.fire(0.003);
        }

        assert_eq!(
            battle.shots.len(),
            expected,
            "{mode:?} at {speed} shots/sec"
        );
        assert_eq!(
            battle.ammo,
            ammo - expected as u32 * price,
            "{mode:?} at {speed} shots/sec"
        );
    }
}

#[test]
fn machine_gun_focus_uses_enemy_health_and_can_resume_after_saving_on_hold() {
    let mut battle = Battle::new(true);
    let gun = Gun::MachineGun;
    let spec = battle.gun_spec(gun);
    let mut mount = Mount::new(Vec2::Y * FORT, Vec2::Y, Some(gun));
    for (distance, life, max_life) in [(50., 30., 50.), (80., 5., 100.), (110., 50., 200.)] {
        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            mount.pos + mount.outward * distance,
            EnemyState::Advance,
        );
        let enemy = battle.enemies.last_mut().unwrap();
        enemy.life = life;
        enemy.max_life = max_life;
    }

    FiringSetting::Target(Target::Weakest).apply(&mut mount, gun, &spec);
    FiringSetting::Hold.apply(&mut mount, gun, &spec);
    FiringSetting::Speed(4.).apply(&mut mount, gun, &spec);
    let mut mount: Mount = ron::from_str(&ron::to_string(&mount).unwrap()).unwrap();
    assert_eq!(mount.target, Target::Weakest);
    assert_eq!(ron::from_str::<Target>("Weakest").unwrap(), Target::Closest);
    assert_eq!(
        FiringSetting::tuning(mount, gun, &spec),
        FiringSetting::Speed(4.)
    );
    battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
    assert!(battle.shots.is_empty());

    for (target, index) in [
        (Target::Weakest, 1),
        (Target::Closest, 0),
        (Target::Strongest, 2),
    ] {
        FiringSetting::Target(target).apply(&mut mount, gun, &spec);
        assert_eq!(mount.shot_interval(gun, &spec), Some(0.25));
        mount.cooldown = 0.;
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        assert_eq!(
            battle.shots.last().unwrap().target,
            battle.enemies[index].id
        );
    }
    assert_eq!(battle.shots.len(), 3);
}

#[test]
fn heavy_machine_gun_and_flamethrower_gain_their_upgraded_combat_stats() {
    for level in 2..=MAX_GUN_LEVEL {
        let gun = Gun::HeavyMachineGun;
        let previous = gun.spec_at_level(level - 1);
        let current = gun.spec_at_level(level);
        assert!(current.damage > previous.damage && current.interval < previous.interval);

        let gun = Gun::Flamethrower;
        let previous = gun.spec_at_level(level - 1);
        let current = gun.spec_at_level(level);
        assert!(current.damage > previous.damage && current.splash > previous.splash);
    }
}

#[test]
fn turret_upgrades_increase_damage_range_and_firing_speed() {
    let mut battle = Battle::new(true);
    let gun = Gun::Turret;
    battle.scrap = 2_000;
    battle.grant_blueprint_for_test(gun);
    assert!(battle.install(0, gun));
    let starter = battle.mounts[0];
    battle.spawn_enemy(
        Kind::WoodAnt,
        false,
        starter.pos + starter.outward * 90.,
        EnemyState::Advance,
    );

    let mut previous = battle.gun_spec(gun);
    for level in 2..=MAX_GUN_LEVEL {
        battle.upgrade_gun(gun);
        let current = battle.gun_spec(gun);
        let mut mount = starter;
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        assert!(
            battle.shots.pop().unwrap().damage > previous.damage,
            "level {level}"
        );
        assert!(current.range > previous.range, "level {level}");
        assert!(mount.cooldown < previous.interval, "level {level}");
        previous = current;
    }
}

#[test]
fn searchlights_let_turrets_engage_beyond_passive_sight() {
    let mut battle = Battle::new(true);
    let gun = Gun::Turret;
    battle.population = 40;
    battle.scrap = 2_000;
    battle.research_points = 100;
    for research in [
        Research::Rangefinders,
        Research::SurveyOptics,
        Research::WorkshopMethods,
        Research::SalvageSorting,
        Research::SonicSpeakerDesign,
        Research::SearchlightDesign,
        Research::GuardTowers,
    ] {
        battle.complete_research(research);
    }
    battle.upgrade_material();
    battle.upgrade_material();
    let light = WallEquipment::Searchlight;
    let light_tile = light.legacy_tile();
    let lit_side = light_tile.outward();
    for direction in WALL_SIDES.into_iter().filter(|&side| side != lit_side) {
        let tile = WallEquipment::tiles()
            .find(|tile| tile.outward() == direction)
            .unwrap();
        assert!(battle.place_wall_equipment(WallEquipment::Watchtower, tile));
    }
    assert!(battle.place_wall_equipment(light, light_tile));
    battle.set_searchlight_power(Some(light_tile), SearchlightPower::High);

    battle.grant_blueprint_for_test(gun);
    let slot = 2;
    assert!(battle.install(slot, gun));
    for _ in 1..MAX_GUN_LEVEL {
        battle.upgrade_gun(gun);
    }
    let target = light.position(light_tile) + lit_side * 900.;
    battle.mounts[slot].aim = (target - battle.mounts[slot].pos).normalize();
    battle.start_night();
    battle.spawn_enemy(Kind::WoodAnt, false, target, EnemyState::Advance);
    battle.enemies[0].facing = Vec2::ZERO;

    assert!(
        WALL_SIDES
            .into_iter()
            .filter(|&side| side != lit_side)
            .all(|side| battle.can_see(side * 1320.))
    );
    assert!(!battle.can_see(target));
    battle.fire(1. / 60.);
    assert!(battle.shots.is_empty());

    battle.tick_searchlights(1. / 60.);
    assert!(battle.can_see(target));
    battle.fire(1. / 60.);
    assert_eq!(battle.shots.len(), 1);
    assert_eq!(battle.shots[0].target, battle.enemies[0].id);
    battle.projectiles(1.);
    assert_eq!(battle.enemies[0].life, 0.);
}

#[test]
fn launcher_upgrades_change_range_damage_and_salvo_capacity() {
    let mut battle = Battle::new(true);
    battle.scrap = 2_000;
    let mortar = Gun::Mortar;
    let missile = Gun::Missile;
    battle.grant_blueprint_for_test(mortar);
    battle.grant_blueprint_for_test(missile);
    let mut previous_mortar = battle.gun_spec(mortar);
    let mut previous_missile = battle.gun_spec(missile);
    let mut mortar_mount = Mount::new(Vec2::ZERO, Vec2::Y, Some(mortar));
    mortar_mount.salvo_size = Some(5);
    assert_eq!(previous_mortar.max_salvo_size, 3);
    assert_eq!(mortar_mount.shots_per_salvo(&previous_mortar), 3);
    assert_eq!(previous_missile.max_salvo_size, 3);

    for (mortar_capacity, missile_capacity) in [(4, 4), (4, 6), (5, 8), (5, 10)] {
        battle.upgrade_gun(mortar);
        battle.upgrade_gun(missile);
        let current_mortar = battle.gun_spec(mortar);
        let current_missile = battle.gun_spec(missile);
        assert!(current_mortar.range > previous_mortar.range);
        assert!(current_mortar.damage > previous_mortar.damage);
        assert_eq!(current_mortar.max_salvo_size, mortar_capacity);
        assert_eq!(
            mortar_mount.shots_per_salvo(&current_mortar),
            mortar_capacity
        );
        assert!(current_missile.range > previous_missile.range);
        assert_eq!(current_missile.damage, previous_missile.damage);
        assert_eq!(current_missile.max_salvo_size, missile_capacity);
        previous_mortar = current_mortar;
        previous_missile = current_missile;
    }
}

#[test]
fn armory_upgrades_scale_with_build_cost_and_stop_at_level_five() {
    for gun in Gun::ALL {
        let mut battle = Battle::new(true);
        let build_cost = gun.spec().build;
        battle.scrap = build_cost;
        if gun.blueprint().is_some() {
            battle.upgrade_gun(gun);
            assert_eq!(battle.gun_level(gun), 1);
            assert_eq!(battle.scrap, build_cost);
        }
        battle.grant_blueprint_for_test(gun);

        for level in 1..MAX_GUN_LEVEL {
            let cost = build_cost * u32::from(level);
            assert_eq!(battle.gun_upgrade_cost(gun), Some(cost));

            battle.scrap = cost - 1;
            battle.upgrade_gun(gun);
            assert_eq!(battle.gun_level(gun), level);
            assert_eq!(battle.scrap, cost - 1);

            battle.scrap = cost;
            battle.upgrade_gun(gun);
            assert_eq!(battle.gun_level(gun), level + 1);
            assert_eq!(battle.scrap, 0);
        }

        battle.scrap = 1_000;
        assert_eq!(battle.gun_upgrade_cost(gun), None);
        battle.upgrade_gun(gun);
        assert_eq!(battle.gun_level(gun), MAX_GUN_LEVEL);
        assert_eq!(battle.scrap, 1_000);
    }
}

#[test]
fn production_upgrades_scale_with_each_assigned_worker() {
    use Research::*;

    let mut battle = Battle::new(false);
    battle.research_points = 1_000;
    battle.scrap = 2_000;
    for project in [AmmunitionWorks, FuelRecovery, SalvageSorting] {
        assert!(matches!(
            battle.research_blocker(project),
            Some(ResearchBlocker::Prerequisite(WorkshopMethods))
        ));
    }
    let supply_jobs = [Job::Armory, Job::Expeditions, Job::Engineering];
    for job in supply_jobs {
        battle.assign(job, 0);
    }
    assert_eq!(battle.production().supplies, [0; 3]);

    for (job, count) in supply_jobs.into_iter().zip([1, 2, 3]) {
        battle.assign(job, count);
    }
    let before = battle.production();
    assert_eq!(before.supplies, [23, 16, 27]);

    battle.complete_research(WorkshopMethods);
    for project in [AmmunitionWorks, FuelRecovery, SalvageSorting] {
        assert!(battle.can_research(project));
        battle.complete_research(project);
    }

    let income = battle.production();
    assert_eq!(income.supplies, [29, 20, 33]);
    assert_eq!(
        income.research,
        before.research + battle.assigned(Job::Research)
    );
    finish_quiet_night(&mut battle);
    assert_eq!(battle.last_production, income.supplies);
    assert_eq!(battle.last_research, income.research);

    for job in supply_jobs {
        battle.assign(job, 0);
    }
    assert_eq!(battle.production().supplies, [0; 3]);
    let stockpile = [battle.ammo, battle.fuel, battle.scrap];
    finish_quiet_night(&mut battle);
    assert_eq!(battle.last_production, [0; 3]);
    assert_eq!([battle.ammo, battle.fuel, battle.scrap], stockpile);
}

#[test]
fn hive_and_outpost_production_upgrades_give_the_same_per_worker_gains() {
    use crate::hive::{Evolution::*, Hive, Order, WorkerRole};

    let mut battle = Battle::new(false);
    battle.research_points = 100;
    battle.scrap = 1_000;
    let mut hive = Hive::default();
    hive.apply_cheat(false);
    let before = battle.production();
    let initial = hive.income();
    for (research, evolution) in [
        (Research::WorkshopMethods, EggStudies),
        (Research::AmmunitionWorks, ScavengerCastes),
        (Research::FuelRecovery, ResinForaging),
        (Research::SalvageSorting, EssenceForaging),
    ] {
        battle.complete_research(research);
        assert!(hive.apply(Order::Research(evolution), false, 0.));
    }
    let after = battle.production();
    assert_eq!(
        hive.evolution_income() / hive.assigned(WorkerRole::Evolution),
        after.research / battle.assigned(Job::Research)
    );
    for (index, job) in [Job::Armory, Job::Expeditions, Job::Engineering]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            (hive.income()[index] - initial[index]) / hive.assigned(WorkerRole::FORAGERS[index]),
            (after.supplies[index] - before.supplies[index]) / battle.assigned(job)
        );
    }
}

#[test]
fn recruitment_continues_above_the_old_camp_capacity() {
    use Research::*;

    let mut battle = Battle::new(false);
    battle.population = 144;
    battle.research_points = 1_000;
    battle.scrap = 1_000;
    assert!(!battle.can_research(ExtraBunks));
    assert!(battle.launch_expedition(Route::Scout));
    let arrivals = battle.next_dawn_arrivals_range();
    finish_quiet_night(&mut battle);
    assert!(arrivals.contains(&battle.arrivals) && battle.arrivals > 0);
    let recruits = battle.expeditions.returns[0].recruits;
    assert!(recruits > 0);
    assert_eq!(battle.population, 144 + battle.arrivals + recruits);
}

#[test]
fn retired_resource_research_preserves_earned_bonuses_in_saves() {
    use Research::*;

    let mut battle = Battle::new(false);
    battle.research_points = 1_000;
    battle.scrap = 1_000;
    battle.complete_research(WorkshopMethods);
    assert!(!battle.can_research(LabEquipment));
    battle
        .research_upgrades
        .extend([ResearchLab, ElectronicsRecovery, CampExpansion]);
    let restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    assert_eq!(
        restored.production().research,
        5 * restored.assigned(Job::Research)
    );
    assert!((restored.expedition_tech_chance(Route::Scout) - 0.44).abs() < 0.001);
    assert!(restored.researched(CampExpansion));
}

#[test]
fn field_recovery_improves_the_chance_of_one_discovery() {
    use Research::*;

    for recover_tech in [false, true] {
        let mut battle = Battle::new(false);
        battle.scrap = 200;
        battle.research_points = 30;
        assert!(!battle.can_research(RouteMapping));
        battle.complete_research(Jeep);
        assert!(!battle.can_research(FieldRecovery));
        battle.complete_research(RouteMapping);
        assert!(battle.can_research(FieldRecovery));
        if recover_tech {
            battle.complete_research(FieldRecovery);
        }
        assert!(battle.launch_expedition(Route::Scout));
        battle.night = battle.expeditions.routes[Route::Scout as usize]
            .as_ref()
            .unwrap()
            .return_day;
        // The crew returns and rolls about 42.5%, between the base and boosted odds.
        battle.random = 0x7c3c_1188_e50e_6b1e;
        battle.resolve_expeditions();
        let discovery = battle.expeditions.returns[0].technology;
        assert_eq!(discovery.is_some(), recover_tech);
        assert!(discovery.is_none_or(|project| battle.researched(project)));
        assert_eq!(battle.expeditions.technology, 0);
    }
}

#[test]
fn every_route_discovers_at_most_one_eligible_technology_and_keeps_it_in_saves() {
    use Research::*;

    for route in Route::ALL {
        let mut battle = Battle::new(false);
        battle.population = 36;
        battle.fuel = 260;
        for project in Research::ALL {
            if project.available_in_workshop()
                && !matches!(project, PrecisionBallistics | HardenedCores)
            {
                battle.mark_researched(project);
            }
        }

        for expected in [Some(PrecisionBallistics), None] {
            assert!(battle.launch_expedition(route));
            battle.night = battle.expeditions.routes[route as usize]
                .as_ref()
                .unwrap()
                .return_day;
            // The crew survives and the discovery roll is below the base odds of all routes.
            battle.random = 0x6a99_b4b1_f77d_d0fc;
            let (scrap, points) = (battle.scrap, battle.research_points);
            battle.resolve_expeditions();
            let result = battle.expeditions.returns.pop().unwrap();
            assert!(result.technology == expected);
            assert!(battle.researched(PrecisionBallistics));
            assert_eq!(battle.scrap, scrap + result.resources[2]);
            assert_eq!(battle.research_points, points);

            if expected.is_some() {
                assert!(!battle.researched(HardenedCores));
                let save = crate::platform::save::encode_binary("Discovery", &battle).unwrap();
                battle = crate::platform::save::load_bytes(&save).unwrap();
                assert!(battle.researched(PrecisionBallistics));
                battle.mark_researched(HardenedCores);
                assert_eq!(battle.expedition_tech_chance(route), 0.);
            }
        }
    }
}

#[test]
fn expedition_report_keeps_the_discounted_fuel_cost_after_loading() {
    let mut battle = Battle::new(false);
    battle.scrap = 200;
    battle.research_points = 30;
    battle.complete_research(Research::Jeep);
    battle.complete_research(Research::RouteMapping);

    let fuel_before_dispatch = battle.fuel;
    assert!(battle.launch_expedition(Route::Scout));
    let fuel_spent = fuel_before_dispatch - battle.fuel;
    assert_eq!(fuel_spent, 27);

    let save = crate::platform::save::encode_binary("Road scouts", &battle).unwrap();
    let mut restored = crate::platform::save::load_bytes(&save).unwrap();
    finish_quiet_night(&mut restored);
    assert_eq!(restored.expeditions.returns[0].fuel_spent, Some(fuel_spent));
}

#[test]
fn shelter_allocates_people_once_and_pays_for_the_night_before_crews_return() {
    let mut battle = Battle::new(true);
    let initial_fuel = battle.production().supplies[1];
    assert_eq!(battle.assigned(Job::Soldiers), 4);
    battle.assign(Job::Research, 4);
    assert_eq!(battle.assigned(Job::Soldiers), 3);
    assert_eq!(battle.expedition_crew(), 2);
    assert!(!battle.quote_expedition(Route::Convoy).0);
    assert!(battle.launch_expedition(Route::Scout));
    assert_eq!(battle.assigned(Job::Expeditions), 2);
    assert_eq!(battle.population, 14);
    assert_eq!(battle.expedition_crew(), 0);
    assert_eq!(battle.production().supplies[1], initial_fuel);
    assert_eq!(battle.assigned(Job::Armory), 4);
    let income = battle.production();

    battle.start_night();
    battle.assign(Job::Research, 0);
    assert_eq!(battle.assigned(Job::Research), 4);
    assert_eq!(battle.guards.len(), 1);
    finish_quiet_night(&mut battle);

    assert_eq!(battle.last_production, income.supplies);
    assert_eq!(battle.last_research, 8);
    assert_eq!(battle.research_points, income.research);
    assert_eq!(battle.guards.len(), 1);
    assert_eq!(
        battle.assigned(Job::Soldiers),
        1 + battle.arrivals + Route::Scout.spec().crew + battle.expeditions.returns[0].recruits
    );
}

#[test]
fn legacy_work_focus_migrates_to_staff_without_spending_recovered_technology() {
    let mut battle = Battle::new(true);
    battle.workforce = None;
    battle.expeditions.technology = 7;
    let legacy = ron::to_string(&battle)
        .unwrap()
        .replacen("workforce:None,", "work:Fuel,", 1);
    let mut restored: Battle = ron::from_str(&legacy).unwrap();
    restored.restore_workforce();

    assert_eq!(restored.assigned(Job::Expeditions), 5);
    assert_eq!(restored.research_points, 7);
    assert_eq!(restored.expeditions.technology, 7);
    assert_eq!(restored.assigned(Job::Soldiers), 4);
}

#[test]
fn guards_deploy_on_each_wall_and_shoot_a_brood_crossing_an_open_breach() {
    let mut battle = Battle::new(true);
    assert!(battle.guards.is_empty());
    battle.start_night();
    finish_guard_deployment(&mut battle);
    assert_eq!(battle.guards.len(), WALL_SIDES.len());
    for (guard, outward) in battle.guards.iter().zip(WALL_SIDES) {
        assert_eq!(guard.pos.dot(outward), FORT - 17.);
        assert!(guard.pos.perp_dot(outward).abs() >= 42.);
    }

    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    battle.hit_wall(tile, tile.center(), 99.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    battle.spawn(Kind::WoodAnt, false);
    let enemy = battle.enemies.last_mut().unwrap();
    enemy.pos = tile.exit();
    enemy.life = 1.;
    enemy.state = EnemyState::Breach {
        tile,
        crossing: true,
    };
    let (ammo, scrap) = (battle.ammo, battle.scrap);
    battle.tick_guards(0.05);
    assert_eq!(battle.ammo, ammo - 1);
    assert_eq!(battle.scrap, scrap);
    assert_eq!(battle.night_kills, 1);
}

#[test]
fn a_soldier_in_the_yard_fires_through_a_breach() {
    let mut battle = Battle::new(true);
    battle.assign(Job::Research, 6);
    battle.start_night();
    finish_guard_deployment(&mut battle);
    battle.guards[0].pos = Vec2::Y * 90.;
    let aim = Vec2::Y * (FORT + 42.);
    battle.spawn_enemy(Kind::WoodAnt, false, aim, EnemyState::Advance);
    let enemy = battle.enemies.last_mut().unwrap();
    enemy.life = 1.;
    let ammo = battle.ammo;
    battle.tick_guards(0.05);
    assert_eq!(battle.enemies[0].life, 1.);
    assert_eq!(battle.ammo, ammo);

    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    battle.hit_wall(tile, tile.center(), 99.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    battle.tick_guards(0.05);
    assert_eq!(battle.night_kills, 1);
    assert_eq!(battle.ammo, ammo - 1);
}

#[test]
fn soldiers_and_surviving_wall_guns_fire_on_brood_inside_a_breach() {
    let mut battle = Battle::new(true);
    battle.start_night();
    finish_guard_deployment(&mut battle);
    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    let neighboring_mount = 2;
    battle.mounts[neighboring_mount].gun = Some(Gun::MachineGun);
    battle.hit_wall(tile, tile.center(), 99.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    assert_eq!(battle.mounts[1].gun, None);

    let pos = Vec2::new(0., FORT - 38.);
    battle.spawn_enemy(
        Kind::WoodAnt,
        false,
        pos,
        EnemyState::Assault { tile, attack: None },
    );
    let life = battle.enemies[0].life;
    let id = battle.enemies[0].id;
    battle.mounts[neighboring_mount].aim = (pos - battle.mounts[neighboring_mount].pos).normalize();

    battle.tick_guards(0.05);
    assert!(battle.enemies[0].life < life);
    assert!(battle.ammo >= 3);

    battle.fire(0.05);

    assert!(
        battle
            .shots
            .iter()
            .any(|shot| { shot.gun == Gun::MachineGun && shot.target == id && shot.end == pos })
    );
}

#[test]
fn only_approved_mounted_weapons_fire_at_brood_in_the_yard() {
    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    for (gun, allowed) in [
        (Gun::MachineGun, true),
        (Gun::HeavyMachineGun, true),
        (Gun::Turret, true),
        (Gun::Artillery, true),
        (Gun::Cannon, false),
        (Gun::Mortar, false),
        (Gun::Missile, false),
        (Gun::Flamethrower, false),
    ] {
        let mut battle = Battle::new(true);
        let pos = Vec2::Y * if gun.fires_salvos() { FORT - 20. } else { FORT };
        let mut mount = Mount::new(pos, Vec2::Y, Some(gun));
        mount.aim = Vec2::NEG_Y;
        if gun == Gun::HeavyMachineGun {
            mount.set_anti_air_mode(AntiAirMode::Ground, &gun.spec());
        }
        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            pos - Vec2::Y * 55.,
            EnemyState::Assault { tile, attack: None },
        );

        battle.fire_mount(&mut mount, gun, 0., 1.);

        assert_eq!(!battle.shots.is_empty(), allowed, "{gun:?}");
    }
}

#[test]
fn a_field_gun_can_fire_into_the_yard_once_the_wall_opens() {
    let mut battle = Battle::new(true);
    let gun = Gun::MachineGun;
    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    let mut mount = Mount::new(Vec2::Y * (FORT + 100.), Vec2::Y, Some(gun));
    mount.aim = Vec2::NEG_Y;
    battle.spawn_enemy(
        Kind::WoodAnt,
        false,
        tile.exit(),
        EnemyState::Assault { tile, attack: None },
    );

    battle.fire_mount(&mut mount, gun, 0., 0.05);
    assert!(battle.shots.is_empty());
    battle.hit_wall(tile, tile.center(), 99.);
    battle.fire_mount(&mut mount, gun, 0., 0.05);
    assert!(battle.shots.is_empty());

    battle.tick_wall(WALL_COLLAPSE_TIME);
    battle.fire_mount(&mut mount, gun, 0., 0.05);
    assert_eq!(battle.shots.len(), 1);
    assert_eq!(battle.shots[0].target, battle.enemies[0].id);
}

#[test]
fn wall_structures_use_free_slots_and_survive_a_save() {
    use orders::FortOrder;

    let mut battle = Battle::new(true);
    let [tower, light] = [WallEquipment::Watchtower, WallEquipment::Searchlight];
    let [tower_tile, light_tile] = [tower.legacy_tile(), light.legacy_tile()];
    let weapon_tile = WallTile::at(Vec2::Y, Vec2::Y * FORT);
    assert!(matches!(
        battle.research_blocker(Research::GuardTowers),
        Some(ResearchBlocker::Prerequisite(Research::SonicSpeakerDesign))
    ));
    assert!(matches!(
        battle.wall_equipment_blocker(tower, tower_tile),
        Some(EngineeringBlocker::Research(Research::GuardTowers))
    ));
    assert!(!battle.issue_fort(FortOrder::WallEquipment(tower, tower_tile)));
    assert!(!battle.place_wall_equipment(light, light_tile));
    battle.mark_researched(Research::SearchlightDesign);
    battle.mark_researched(Research::SonicSpeakerDesign);
    assert!(!battle.issue_fort(FortOrder::WallEquipment(tower, tower_tile)));

    let spec = Research::GuardTowers.spec();
    battle.scrap += spec.scrap;
    battle.research_points = spec.points;
    battle.complete_research(Research::GuardTowers);
    assert!(!battle.place_wall_equipment(tower, weapon_tile));
    assert!(!battle.place_wall_equipment(light, WallTile::at(Vec2::NEG_Y, GATE_POS)));
    assert!(battle.place_wall_equipment(tower, tower_tile));
    assert!(!battle.place_wall_equipment(light, tower_tile));
    assert!(battle.place_wall_equipment(light, light_tile));
    assert_eq!(battle.scrap, 155 - tower.cost() - light.cost());

    let second_tile = WallEquipment::tiles()
        .find(|tile| tile.side() != tower_tile.side())
        .unwrap();
    assert!(matches!(
        battle.wall_equipment_blocker(tower, second_tile),
        Some(EngineeringBlocker::TowerCrew(1))
    ));
    assert!(!battle.place_wall_equipment(tower, second_tile));
    battle.assign(Job::Research, 2);
    assert!(battle.place_wall_equipment(tower, second_tile));
    assert_eq!(battle.watchtower_crew(), 4);
    battle.scrap = 300;
    battle.upgrade_material();
    battle.upgrade_material();

    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    let towers: Vec<_> = restored.watchtowers().map(|tower| tower.tile).collect();
    assert_eq!(towers, [tower_tile, second_tile]);
    assert!(restored.material == Material::Stone);
    assert_eq!(restored.weapon_range_bonus(), 142.);
    assert!(
        restored
            .searchlights()
            .any(|light| light.tile == light_tile)
    );
    restored.hit_wall(tower_tile, tower_tile.center(), 1000.);
    assert_eq!(restored.active_watchtowers().count(), 1);
    assert!(restored.active_watchtowers().next().unwrap().tile == second_tile);
    restored.repair();
    assert_eq!(restored.active_watchtowers().count(), 2);
    restored.start_night();
    assert!(restored.can_see(tower_tile.outward() * 950.));
    assert!(restored.can_see(second_tile.outward() * 950.));
    let unguarded = WALL_SIDES
        .into_iter()
        .find(|&side| side != tower_tile.outward() && side != second_tile.outward())
        .unwrap();
    assert!(!restored.can_see(unguarded * 800.));
}

#[test]
fn tower_crew_are_automatically_reserved_and_defend_from_the_platform() {
    let mut battle = Battle::new(true);
    battle.scrap = 300;
    let tower = WallEquipment::Watchtower;
    let tile = tower.legacy_tile();
    battle.mark_researched(Research::GuardTowers);
    assert!(battle.place_wall_equipment(tower, tile));
    assert_eq!(battle.watchtower_crew(), 2);
    assert_eq!(battle.expedition_crew(), 1);
    assert!(!battle.launch_expedition(Route::Scout));
    battle.assign(Job::Research, 2);
    assert_eq!(battle.expedition_crew(), 2);
    assert!(battle.launch_expedition(Route::Scout));
    assert_eq!(battle.expedition_crew(), 0);
    battle.assign(Job::Armory, 8);
    assert_eq!(battle.assigned(Job::Armory), 4);

    battle.start_night();
    let (platform, outward) = battle.garrison_position(1).unwrap();
    assert_ne!(battle.guards[1].pos, platform);
    finish_guard_deployment(&mut battle);
    assert_eq!(battle.guards[1].pos, platform);
    let mut saved = ron::to_string(&battle).unwrap();
    saved.insert_str(1, "tower_crew:0,");
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    restored.sync_guard_roster();
    assert_eq!(restored.watchtower_crew(), 2);
    assert_eq!(restored.guards[1].pos, platform);
    restored.spawn_enemy(
        Kind::WoodAnt,
        false,
        platform + outward * 310.,
        EnemyState::Advance,
    );
    let enemy = restored.enemies.last_mut().unwrap();
    enemy.life = 1.;
    let ammo = restored.ammo;
    restored.tick_guards(0.05);
    assert_eq!(restored.ammo, ammo - 1);
    assert_eq!(restored.night_kills, 1);
    restored.hit_wall(tile, tile.center(), 1000.);
    assert_eq!(restored.field_soldiers(), 3);
    restored.tick_guards(0.15);
    assert_ne!(restored.guards[1].pos, platform);
}

#[test]
fn an_enemy_destroys_its_watchtower_without_harming_the_other_tower_on_that_wall() {
    let mut battle = Battle::new(true);
    battle.scrap = 200;
    battle.material = Material::Stone;
    let tower = WallEquipment::Watchtower;
    let tile = tower.legacy_tile();
    let other_tile = WallEquipment::Searchlight.legacy_tile();
    battle.assign(Job::Research, 2);
    battle.mark_researched(Research::GuardTowers);
    assert!(battle.place_wall_equipment(tower, tile));
    assert!(battle.place_wall_equipment(tower, other_tile));
    battle.start_night();
    finish_guard_deployment(&mut battle);
    assert!(battle.guard_on_watchtower(1));
    assert!(battle.guard_on_watchtower(2));
    let population = battle.population;

    // A hooktail needs two strikes against stone, so the save captures a damaged tower.
    battle.spawn_enemy(Kind::RedScorpion, false, tile.center(), EnemyState::Advance);
    let enemy = battle.enemies.last_mut().unwrap();
    enemy.pos = tile.center() + tile.outward() * enemy.stand_off();
    let advance = |battle: &mut Battle, steps| {
        for _ in 0..steps {
            battle.move_enemies(0.05);
        }
    };
    advance(&mut battle, 20);
    assert!(battle.watchtowers().next().unwrap().integrity() < 1.);
    assert!(battle.active_watchtowers().next().unwrap().tile == tile);
    assert_eq!(battle.population, population);
    assert_eq!(battle.wall_section(tile).integrity, 1.);

    let saved = ron::to_string(&battle).unwrap();
    let mut battle: Battle = ron::from_str(&saved).unwrap();
    advance(&mut battle, 20);
    let surviving_towers: Vec<_> = battle.watchtowers().collect();
    assert_eq!(surviving_towers.len(), 1);
    assert_eq!(surviving_towers[0].tile, other_tile);
    assert_eq!(surviving_towers[0].integrity(), 1.);
    assert_eq!(battle.population, population - 2);
    assert_eq!(battle.guards.len(), 3);
    assert_eq!(battle.wall_section(tile).integrity, 1.);

    advance(&mut battle, 32);
    assert!(battle.wall_section(tile).integrity < 1.);
    assert_eq!(battle.population, population - 2);

    battle.phase = Phase::Day;
    battle.assign(Job::Research, 0);
    battle.repair_wall_section(tile);
    assert!(battle.place_wall_equipment(tower, tile));
    assert_eq!(battle.watchtowers().next().unwrap().integrity(), 1.);
}

#[test]
fn simultaneous_strikes_spare_the_wall_below_the_tower_and_soldiers_off_the_platform() {
    let mut battle = Battle::new(true);
    let tower = WallEquipment::Watchtower;
    let tile = tower.legacy_tile();
    let adjacent = WallTile::at(
        tile.outward(),
        tile.center() + tile.tangent() * WALL_TILE_WIDTH,
    );
    battle.mark_researched(Research::GuardTowers);
    assert!(battle.place_wall_equipment(tower, tile));
    battle.start_night();
    finish_guard_deployment(&mut battle);
    let population = battle.population;
    battle.guards[3].pos = Vec2::ZERO;

    for target in [tile, tile, adjacent] {
        battle.spawn_enemy(
            Kind::RhinoBeetle,
            false,
            target.center(),
            EnemyState::Advance,
        );
        let enemy = battle.enemies.last_mut().unwrap();
        enemy.pos = target.center() + target.outward() * enemy.stand_off();
    }
    for _ in 0..20 {
        battle.move_enemies(0.05);
    }
    assert!(battle.watchtowers().next().is_none());
    assert_eq!(battle.wall_section(tile).integrity, 1.);
    assert!(battle.wall_section(adjacent).integrity < 1.);
    assert_eq!(battle.population, population - 1);
    assert_eq!(battle.guards.len(), 3);
    assert_eq!(battle.guards[2].pos, Vec2::ZERO);
}

#[test]
fn idle_soldiers_patrol_at_different_times() {
    let mut battle = Battle::new(true);
    battle.start_night();
    finish_guard_deployment(&mut battle);
    let start = battle.guards[0].pos;
    let other_post = battle.guards[1].pos;
    assert_eq!(battle.guards[0].walk_phase(), None);
    for _ in 0..80 {
        battle.tick_guards(0.05);
        if battle.guards[0].walk_phase().is_some() {
            break;
        }
    }
    assert!(battle.guards[0].walk_phase().is_some());
    for _ in 0..20 {
        battle.tick_guards(0.05);
    }
    assert!((18. ..=32.).contains(&battle.guards[0].pos.distance(start)));
    assert_eq!(battle.guards[0].walk_phase(), None);
    assert_eq!(battle.guards[1].pos, other_post);
    for _ in 0..100 {
        battle.tick_guards(0.05);
    }
    assert!(battle.guards[0].pos.distance(start) < 0.1);
}

#[test]
fn both_positions_on_each_wall_accept_searchlights() {
    use super::orders::FortOrder;

    let mut battle = Battle::new(true);
    battle.scrap = 700;
    battle.research_upgrades.push(Research::SearchlightDesign);
    battle.mark_researched(Research::GuardTowers);
    let [equipment, tower] = [WallEquipment::Searchlight, WallEquipment::Watchtower];
    let north = equipment.legacy_tile();
    let other_north = tower.legacy_tile();
    for side in 0..WALL_SIDES.len() {
        let slots: Vec<_> = WallEquipment::tiles()
            .filter(|tile| tile.side() == side)
            .collect();
        assert_eq!(slots.len(), 2);
        for tile in slots {
            assert!(battle.place_wall_equipment(equipment, tile));
            assert!(!battle.place_wall_equipment(equipment, tile));
        }
    }
    assert_eq!(battle.scrap, 700 - 8 * equipment.cost());
    for tile in WallEquipment::tiles() {
        assert!(matches!(
            battle.wall_equipment_blocker(tower, tile),
            Some(EngineeringBlocker::NoWallSlot)
        ));
        assert!(!battle.issue_fort(FortOrder::WallEquipment(tower, tile)));
    }
    assert_eq!(battle.scrap, 700 - 8 * equipment.cost());
    assert!(battle.watchtowers().next().is_none());

    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    let lights: Vec<_> = restored.searchlights().collect();
    assert_eq!(lights.len(), 8);
    assert_eq!(lights[0].tile, other_north);
    assert_eq!(lights[1].tile, north);
    for light in lights {
        assert_eq!(light.range(), 880.);
        assert_eq!(light.clarity().slow, 8);
    }
    restored.start_night();

    restored.fuel = 2;
    for tile in [north, other_north] {
        let pos = equipment.position(tile) + Vec2::Y * 300.;
        restored.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
    }
    restored.tick_searchlights(0.05);
    assert_eq!(restored.fuel, 0);
    assert!(restored.searchlights[north.index()].unwrap().active);
    assert!(restored.searchlights[other_north.index()].unwrap().active);
    restored.hit_wall(north, north.center(), 1000.);
    assert!(!restored.searchlights[north.index()].unwrap().active);
    assert!(restored.searchlights[other_north.index()].unwrap().active);
}

#[test]
fn searchlights_only_slow_and_reveal_enemies_in_the_powered_cone() {
    let mut battle = Battle::new(true);
    battle.research_upgrades.push(Research::SearchlightDesign);
    let equipment = WallEquipment::Searchlight;
    let north = equipment.legacy_tile();
    let position = equipment.position(north);
    assert!(battle.place_wall_equipment(equipment, north));
    battle.start_night();
    for pos in [
        position + Vec2::Y * 690.,
        position + Vec2::new(245., 678.),
        position - Vec2::Y * 700.,
    ] {
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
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

    battle.move_enemies(0.1);
    let expected = 0.1 * Kind::WoodAnt.spec().speed;
    assert!((inside.distance(battle.enemies[0].pos) - 0.92 * expected).abs() < 0.001);
    assert!((outside.distance(battle.enemies[1].pos) - expected).abs() < 0.001);
    battle.tick_searchlights(4.);
    battle.tick_searchlights(0.01);
    assert!(!battle.can_see(inside));
}

#[test]
fn searchlights_track_each_wall_using_their_own_fuel() {
    let mut battle = Battle::new(true);
    battle.research_upgrades.push(Research::SearchlightDesign);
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
        let pos = equipment.position(tile) + outward * 400.;
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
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
fn searchlight_power_scales_range_and_paid_fuel_time() {
    let mut battle = Battle::new(true);
    battle.research_upgrades.push(Research::SearchlightDesign);
    let equipment = WallEquipment::Searchlight;
    let tile = equipment.legacy_tile();
    assert!(battle.place_wall_equipment(equipment, tile));
    battle.start_night();
    let position = equipment.position(tile);
    let target = position + tile.outward() * 400.;
    battle.spawn_enemy(Kind::WoodAnt, false, target, EnemyState::Advance);

    battle.fuel = 1;
    battle.set_searchlight_power(Some(tile), SearchlightPower::Low);
    battle.tick_searchlights(0.8);
    assert_eq!(battle.fuel, 0);
    let light = battle.searchlight(tile).unwrap();
    assert!(light.active);
    assert_eq!(light.range(), 660.);

    battle.set_searchlight_power(None, SearchlightPower::High);
    let light = battle.searchlight(tile).unwrap();
    assert_eq!(light.range(), 1100.);
    let distant = position + tile.outward() * 1000.;
    assert!(light.covers(distant));
    battle.tick_searchlights(0.15);
    assert!(battle.searchlight(tile).unwrap().active);
    battle.tick_searchlights(0.05);
    battle.tick_searchlights(0.01);
    assert!(!battle.searchlight(tile).unwrap().active);

    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    assert_eq!(
        restored.searchlight(tile).unwrap().power,
        SearchlightPower::High
    );
    restored.fuel = 1;
    restored.tick_searchlights(0.01);
    assert!(restored.searchlight(tile).unwrap().active);
    restored.set_searchlight_power(None, SearchlightPower::Off);
    assert!(!restored.searchlight(tile).unwrap().active);
    restored.tick_searchlights(5.);
    assert!(!restored.searchlight(tile).unwrap().active);
}

#[test]
fn searchlights_reactivate_when_power_changes_without_a_battle_tick() {
    let mut battle = Battle::new(true);
    battle.research_upgrades.push(Research::SearchlightDesign);
    let equipment = WallEquipment::Searchlight;
    let tile = equipment.legacy_tile();
    assert!(battle.place_wall_equipment(equipment, tile));

    battle.fuel = 1;
    battle.set_searchlight_power(None, SearchlightPower::High);
    assert!(!battle.searchlight(tile).unwrap().active);

    battle.start_night();
    battle.set_searchlight_power(None, SearchlightPower::Standard);
    assert!(!battle.searchlight(tile).unwrap().active);
    let target = equipment.position(tile) + tile.outward() * 700. + tile.tangent() * 64.;
    battle.spawn_enemy(Kind::WoodAnt, false, target, EnemyState::Advance);
    battle.tick_searchlights(0.05);
    let aim = battle.searchlight(tile).unwrap().aim;
    assert!(battle.searchlight_clarity(target).is_some());
    assert_eq!(battle.fuel, 0);

    battle.set_searchlight_power(None, SearchlightPower::Off);
    assert!(battle.searchlight_clarity(target).is_none());
    battle.set_searchlight_power(Some(tile), SearchlightPower::Low);
    assert!(!battle.searchlight(tile).unwrap().active);
    battle.set_searchlight_power(None, SearchlightPower::Standard);
    assert!(battle.searchlight_clarity(target).is_some());
    assert_eq!(battle.searchlight(tile).unwrap().aim, aim);

    battle.tick_searchlights(4.);
    battle.set_searchlight_power(None, SearchlightPower::Off);
    battle.set_searchlight_power(None, SearchlightPower::High);
    assert!(!battle.searchlight(tile).unwrap().active);
    battle.fuel = 1;
    battle.set_searchlight_power(None, SearchlightPower::Standard);
    assert!(battle.searchlight_clarity(target).is_some());
    assert_eq!(battle.fuel, 1);
    battle.tick_searchlights(0.05);
    assert_eq!(battle.fuel, 0);
}

#[test]
fn overlapping_searchlights_apply_only_the_strongest_clarity() {
    let mut battle = Battle::new(true);
    battle.research_upgrades.push(Research::SearchlightDesign);
    let equipment = WallEquipment::Searchlight;
    let center = Vec2::splat(380.);
    let north = equipment.legacy_tile();
    let east = WallEquipment::tiles()
        .find(|tile| tile.outward() == Vec2::X)
        .unwrap();
    for tile in [north, east] {
        assert!(battle.place_wall_equipment(equipment, tile));
    }
    let saved = ron::to_string(&battle.searchlight(east).unwrap()).unwrap();
    let saved = saved.replace("clarity_rank:0", "clarity_rank:1");
    battle.searchlights[east.index()] = Some(ron::from_str(&saved).unwrap());
    for light in battle.searchlights.iter_mut().flatten() {
        light.aim = (center - light.position()).normalize();
        light.active = true;
        assert!(light.covers(center));
    }
    assert_eq!(battle.searchlight_clarity(center).unwrap().slow, 10);
    battle.hit_wall(east, east.center(), 1000.);
    assert_eq!(battle.searchlight_clarity(center).unwrap().slow, 8);
}

#[test]
fn searchlights_do_not_change_weapon_damage_for_illuminated_splash_targets() {
    let mut battle = Battle::new(true);
    battle.research_upgrades.push(Research::SearchlightDesign);
    let equipment = WallEquipment::Searchlight;
    let tile = equipment.legacy_tile();
    assert!(battle.place_wall_equipment(equipment, tile));
    let light = battle.searchlights[tile.index()].as_mut().unwrap();
    light.active = true;
    let center = light.position() + Vec2::Y * 300.;
    let radius = 130.;
    let offset = 105.;
    for pos in [center - Vec2::Y * offset, center + Vec2::X * offset] {
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
    }
    assert!(battle.searchlight_clarity(battle.enemies[0].pos).is_some());
    assert!(battle.searchlight_clarity(battle.enemies[1].pos).is_none());
    let shot = Shot {
        id: 0,
        gun: Gun::Mortar,
        guard_weapon: None,
        guard_marine: false,
        start: Vec2::ZERO,
        end: center,
        elapsed: 0.,
        launch_ammo: None,
        duration: 1.,
        damage: 20.,
        penetration: None,
        splash: radius,
        target: 0,
        arc: 0.,
    };
    let saved = ron::to_string(&shot).unwrap();
    let legacy = format!("(searchlight_bonus_at_impact:true,{}", &saved[1..]);
    battle.shots.push(ron::from_str(&legacy).unwrap());
    battle.projectiles(1.);
    let [lit, unlit] = battle.enemies.as_slice() else {
        panic!("expected two targets")
    };
    let damage = unlit.max_life - unlit.life;
    assert!(damage > 0.);
    assert!((lit.max_life - lit.life - damage).abs() < 0.001);
}

#[test]
fn practice_night_reaches_dawn_after_clearing_the_wave() {
    let mut battle = Battle::new(true);
    let resupply_cost = Resupply::Ammo.cost();
    battle.scrap = Gun::Turret.spec().build + resupply_cost;
    battle.grant_blueprint_for_test(Gun::Turret);
    assert!(battle.install(WALL_MOUNT_COUNT, Gun::Turret));
    battle.start_night();
    assert!(!battle.install(2, Gun::Cannon));
    advance(&mut battle, 40);
    assert_eq!(battle.phase, Phase::Night);
    assert_eq!(battle.scrap, resupply_cost);
    assert!(battle.resupply(Resupply::Ammo));
    let dawn_scrap = battle.production().supplies[2];
    advance(&mut battle, 60);
    assert_eq!(
        battle.phase,
        Phase::Day,
        "{} hostiles remaining with {} ammo",
        battle.hostiles(),
        battle.ammo
    );
    assert_eq!(battle.night, 2);
    assert!(battle.kills >= 18);
    assert_eq!(battle.hostiles(), 0);
    assert_eq!(battle.scrap, dawn_scrap);
}

#[test]
fn an_unarmed_outpost_loses_when_a_brood_enters_through_a_breach() {
    let mut battle = Battle::new(false);
    for mount in &mut battle.mounts {
        mount.gun = None;
    }
    battle.start_night();
    battle.guards.clear();
    advance(&mut battle, 90);
    assert!(WallTile::all().any(|tile| battle.wall_section(tile).open()));
    assert!(battle.wall > 0.);
    assert_eq!(battle.ammo, 330);
    assert!(battle.phase == Phase::Lost);
    assert!(battle.enemies.iter().any(Enemy::inside_breach));
}

#[test]
fn a_ground_brood_can_enter_a_breach_behind_a_camp_prop() {
    let mut battle = Battle::new(true);
    battle.start_night();
    let cistern = &CAMP_PROPS[3];
    let tile = WallTile::at(Vec2::NEG_X, cistern.pos);
    battle.hit_wall(tile, tile.center(), 99.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    let from = tile.approach();
    battle.spawn_enemy(
        Kind::WoodAnt,
        false,
        from,
        EnemyState::Breach {
            tile,
            crossing: true,
        },
    );
    battle.enemies[0].id = 1;

    let direction = Dir2::X;
    let footprint = cistern.footprint();
    assert!(
        RayCast2d::new(from, direction, from.distance(tile.exit()))
            .aabb_intersection_at(&footprint)
            .is_some()
    );
    for _ in 0..120 {
        let previous = battle.enemies[0].pos;
        battle.move_enemies(1. / 60.);
        let pos = battle.enemies[0].pos;
        assert!(
            RayCast2d::new(previous, direction, previous.distance(pos))
                .aabb_intersection_at(&footprint)
                .is_none()
        );
        if matches!(battle.enemies[0].state, EnemyState::Assault { .. }) {
            assert!(pos.x > -FORT);
            return;
        }
    }
    panic!("the brood did not enter the yard");
}

#[test]
fn a_strike_damages_one_section_and_nearby_brood_enter_only_when_it_opens() {
    let mut battle = Battle::new(false);
    battle.start_night();
    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    let adjacent = WallTile::at(Vec2::Y, Vec2::X * WALL_TILE_WIDTH);
    let opposite = WallTile::at(Vec2::NEG_Y, Vec2::ZERO);
    for (approach, pos) in [
        (Vec2::Y, tile.center() + Vec2::Y * 52.),
        (Vec2::Y, adjacent.center() + Vec2::Y * 42.),
        (Vec2::Y, tile.center() + Vec2::Y * 425.),
    ] {
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        battle.enemies.last_mut().unwrap().facing = -approach;
    }
    battle.enemies[0].state = EnemyState::Attack {
        time: Kind::WoodAnt.spec().interval * ATTACK_IMPACT - 0.01,
        landed: false,
        barrier: Barrier::Wall,
    };
    battle.move_enemies(0.02);
    assert!(battle.wall_section(tile).integrity < 1.);
    assert_eq!(battle.mounts[1].gun, Some(Gun::MachineGun));
    assert_eq!(battle.wall_section(adjacent).integrity, 1.);
    assert_eq!(battle.wall_section(opposite).integrity, 1.);

    battle.hit_wall(tile, tile.center(), 99.);
    battle.move_enemies(0.02);
    assert!(!battle.wall_section(tile).open());
    assert_eq!(battle.mounts[1].gun, None);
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
    }
    assert_eq!(battle.phase, Phase::Night);
    assert!(battle.enemies[0].pos.y < FORT);
    assert!(matches!(
        battle.enemies[0].state,
        EnemyState::Assault { .. }
    ));
}

#[test]
fn daylight_repair_rebuilds_an_open_wall_with_an_empty_mount() {
    let mut battle = Battle::new(false);
    battle.scrap = 250;
    battle.grant_blueprint_for_test(Gun::Turret);
    assert!(battle.install(1, Gun::Turret));
    assert!(battle.install(0, Gun::MachineGun));
    let tile = battle.mounts[1].wall_tile().unwrap();
    let adjacent = battle.mounts[0].wall_tile().unwrap();
    let scrap = battle.scrap;
    battle.hit_wall(tile, tile.center(), 99.);
    battle.hit_wall(adjacent, adjacent.center(), 14.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    assert!(battle.wall_section(tile).open());
    assert!(!battle.mount_supported(&battle.mounts[1]));
    assert_eq!(battle.mounts[1].gun, None);
    assert!(!battle.can_install(1, Gun::Turret));
    assert!(battle.mount_supported(&battle.mounts[0]));
    assert_eq!(battle.mounts[0].gun, Some(Gun::MachineGun));
    assert_eq!(battle.scrap, scrap);
    let section_price = battle.wall_section_repair_cost(tile);
    let adjacent_price = battle.wall_section_repair_cost(adjacent);
    assert_eq!((section_price, adjacent_price), (11, 5));
    assert_eq!(battle.wall_repair_cost(), section_price + adjacent_price);

    battle.phase = Phase::Night;
    battle.repair_wall_section(tile);
    battle.repair();
    assert_eq!(battle.scrap, scrap);
    assert!(battle.wall_section(tile).open());

    battle.phase = Phase::Day;
    battle.scrap = section_price;
    battle.repair();
    assert!(battle.wall_section(tile).open());
    assert_eq!(battle.scrap, section_price);

    battle.scrap = scrap;
    battle.repair_wall_section(tile);
    assert_eq!(battle.wall_section(tile).integrity, 1.);
    assert!(battle.wall_section(adjacent).integrity < 1.);
    assert!(battle.mount_supported(&battle.mounts[1]));
    assert_eq!(battle.mounts[1].gun, None);
    assert_eq!(battle.scrap, scrap - section_price);
    assert_eq!(battle.wall_repair_cost(), adjacent_price);

    battle.repair();
    assert_eq!(battle.wall_section(adjacent).integrity, 1.);
    assert_eq!(battle.wall, battle.wall_max);
    let after_repair = scrap - section_price - adjacent_price;
    assert_eq!(battle.scrap, after_repair);
    assert!(battle.install(1, Gun::Turret));
    assert_eq!(battle.mounts[1].gun, Some(Gun::Turret));
    assert_eq!(battle.scrap, after_repair - Gun::Turret.spec().build);
}

#[test]
fn daylight_hover_finds_an_empty_weapon_mount_after_upgrading_to_metal() {
    use crate::outposts::fort::{FortTarget, RepairTarget};

    let mut battle = Battle::new(false);
    battle.scrap = 250;
    let slot = 0;
    let mount = battle.mounts[slot];
    let tile = mount.wall_tile().unwrap();
    let repair = Some(FortTarget::Repair(RepairTarget::Wall(tile)));
    battle.hit_wall(tile, tile.center(), 99.);
    battle.tick_wall(WALL_COLLAPSE_TIME);
    assert_eq!(FortTarget::at(&battle, mount.pos, false), repair);

    assert!(battle.issue_fort(orders::FortOrder::UpgradeMaterial));
    assert!(battle.material == Material::Metal);
    assert!(battle.mount_supported(&mount));
    assert!(mount.gun.is_none());
    assert_eq!(
        FortTarget::at(&battle, mount.pos, false),
        Some(FortTarget::Mount(slot))
    );

    let wall_point = tile.center() + tile.tangent() * (WALL_TILE_WIDTH * 0.45);
    assert_eq!(FortTarget::at(&battle, wall_point, false), repair);
}

#[test]
fn repair_cards_show_wall_gate_and_fence_health_and_yield_to_weapons() {
    use bevy_egui::egui::{self, Pos2, epaint::ClippedShape, vec2};

    use crate::{
        outposts::fort::{FortTarget, RepairTarget},
        ui::{assets::EngineeringArt, interface::Interface},
    };

    let mut battle = Battle::new(true);
    battle.fence.tier = FenceTier::Reinforced;
    battle.build_fence();
    battle.upgrade_material();
    let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
    let adjacent = WallTile::at(Vec2::Y, Vec2::X * WALL_TILE_WIDTH);
    let gate = WallTile::at(Vec2::NEG_Y, GATE_POS);
    let panel = FencePanel::at_contact(Vec2::Y * FENCE);
    let wall_capacity = battle.wall_max / (12. * battle.material.protection());
    battle.hit_wall(tile, tile.center(), wall_capacity * 0.07);
    battle.hit_wall(adjacent, adjacent.center(), wall_capacity * 0.5);
    battle.hit_wall(gate, gate.center(), wall_capacity * 0.07);
    battle.fence.hit_panel(panel, battle.fence.max_health());
    let scrap = battle.scrap;
    let ctx = egui::Context::default();
    let viewport = egui::Rect::from_min_size(Pos2::ZERO, vec2(760., 570.));
    let mut ui = Interface::default();
    ui.map_scale = 2.;
    let wall_texture = egui::TextureId::User(42);
    let gate_texture = egui::TextureId::User(43);
    let fence_texture = egui::TextureId::User(44);
    for (art, texture, size) in [
        (EngineeringArt::MetalWall, wall_texture, vec2(256., 256.)),
        (EngineeringArt::Gate, gate_texture, vec2(480., 144.)),
        (
            EngineeringArt::ReinforcedFence,
            fence_texture,
            vec2(256., 256.),
        ),
    ] {
        ui.engineering_textures[art as usize] = Some(egui::load::SizedTexture::new(texture, size));
    }
    let mut world = World::new();
    let mut commands = world.commands();
    let mut next = NextState::default();
    let mut frame = |battle: &mut Battle, ui: &mut Interface, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |root| {
                crate::ui::hud::draw(root.ctx(), viewport, battle, ui, &mut next, &mut commands);
            },
        );
        output.textures_delta.clear();
        output.shapes
    };
    let label = |shapes: &[ClippedShape], expected: &str| {
        shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == expected => Some((
                text.visual_bounding_rect(),
                text.galley.job.sections[0].format.font_id.size,
                text.galley.rows.len(),
            )),
            _ => None,
        })
    };
    let scale = ui.map_scale;
    let screen = |point: Vec2| viewport.center() + vec2(point.x, -point.y) / scale;
    let mut spent = 0;
    for (target, point, name, health, cost, texture) in [
        (
            RepairTarget::Wall(tile),
            tile.center() - Vec2::X * (WALL_TILE_WIDTH * 0.49),
            "Metal wall",
            "93% health",
            3,
            wall_texture,
        ),
        (
            RepairTarget::Wall(gate),
            GATE_POS,
            "Metal gate",
            "93% health",
            3,
            gate_texture,
        ),
        (
            RepairTarget::Fence(panel),
            panel.center(),
            "Reinforced fence",
            "0% health",
            3,
            fence_texture,
        ),
    ] {
        ui.hovered = FortTarget::at(&battle, point, false);
        assert_eq!(ui.hovered, Some(FortTarget::Repair(target)));
        frame(
            &mut battle,
            &mut ui,
            vec![egui::Event::PointerMoved(screen(point))],
        );
        let shapes = frame(&mut battle, &mut ui, vec![]);
        let (heading, heading_size, heading_rows) = label(&shapes, name).unwrap();
        let (detail, detail_size, _) = label(&shapes, health).unwrap();
        assert_eq!(heading_rows, 1, "{name} should fit on one row");
        let (_, card) = ui.repair_popover.unwrap();
        let price = cost.to_string();
        let button = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == price => {
                    let center = text.visual_bounding_rect().center();
                    card.contains(center).then_some(center)
                }
                _ => None,
            })
            .unwrap();
        assert!(
            detail.top() > heading.top() && detail_size < heading_size,
            "{name}: expected {detail:?} ({detail_size} pt) below {heading:?} ({heading_size} pt)"
        );
        assert!(
            button.x > heading.right() && button.y < detail.center().y,
            "{name}: expected price at {button:?} in the upper right"
        );
        assert!(shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(rect)
                if rect.fill_texture_id() == texture
                    && rect.rect.width() >= 60. && rect.rect.right() < heading.left())
        }));

        if target == RepairTarget::Wall(tile) {
            let mount = battle.mounts[1].pos;
            ui.hovered = FortTarget::at(&battle, mount, false);
            assert_eq!(ui.hovered, Some(FortTarget::Mount(1)));
            frame(
                &mut battle,
                &mut ui,
                vec![egui::Event::PointerMoved(screen(mount))],
            );
            let shapes = frame(&mut battle, &mut ui, vec![]);
            assert!(label(&shapes, "Machine gun").is_some());
            assert!(label(&shapes, name).is_none());
            assert!(ui.repair_popover.is_none());

            ui.hovered = FortTarget::at(&battle, point, false);
            frame(
                &mut battle,
                &mut ui,
                vec![egui::Event::PointerMoved(screen(point))],
            );
        }
        ui.hovered = None;
        frame(
            &mut battle,
            &mut ui,
            vec![egui::Event::PointerMoved(button)],
        );
        for pressed in [true, false] {
            frame(
                &mut battle,
                &mut ui,
                vec![egui::Event::PointerButton {
                    pos: button,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        spent += cost;
        assert_eq!(battle.scrap, scrap - spent);
        assert_eq!(target.integrity(&battle), 1.);
        assert!(ui.repair_popover.is_none());
    }
    assert_eq!(battle.wall_section(adjacent).integrity, 0.5);
    battle.start_night();
    assert!(!FortTarget::Repair(RepairTarget::Wall(adjacent)).accessible(&battle));
}

#[test]
fn near_and_far_hatches_walk_toward_the_wall_after_emerging() {
    let mut battle = Battle::new(false);
    battle.moat = true;
    for (kind, side) in Kind::GROUND_SPAWNS.into_iter().zip(WALL_SIDES) {
        battle.spawn_near(kind, side);
        let enemy = battle.enemies.last().unwrap();
        assert_eq!(enemy.kind, kind);
        assert!(!enemy.available());
        assert!(enemy.pos.dot(side) > MOAT_OUTER);
        assert!(battle.can_see(enemy.pos));
    }
    battle.spawn_from(Kind::WoodAnt, false, Vec2::X);
    assert!(battle.enemies.last().unwrap().pos.length() > CLOSE_HATCH_RADIUS);
    assert!(battle.can_see(battle.enemies.last().unwrap().emergence_pos()));
    battle.spawn_from(Kind::CrownTarantula, true, Vec2::NEG_X);
    let positions: Vec<_> = battle.enemies.iter().map(|enemy| enemy.pos).collect();

    battle.tick(f64::from(EMERGE_TIME) - 0.01);
    assert!(
        battle
            .enemies
            .iter()
            .zip(&positions)
            .all(|(enemy, &pos)| !enemy.available() && !enemy.inspectable() && enemy.pos == pos)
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
    for (enemy, &opening) in battle.enemies.iter().zip(&positions) {
        assert!(enemy.stride > 0.);
        assert!(enemy.pos.length_squared() < opening.length_squared());
    }

    battle.enemies.clear();
    battle.tick(f64::from(EMERGENCE_GROUND_SETTLE) + 2.);
    let marks = battle
        .effects
        .iter()
        .filter(|fx| matches!(fx.kind, FxKind::DisturbedGround));
    assert_eq!(marks.clone().count(), positions.len());
    for (mark, pos) in marks.zip(positions) {
        assert!(
            mark.pos
                .abs_diff_eq(pos - mark.facing * mark.size * 0.23, 0.001)
        );
    }
}

#[test]
fn emergence_holes_disappear_at_dawn() {
    let mut battle = Battle::new(true);
    battle.start_night();
    battle.spawn_near(Kind::WoodAnt, Vec2::Y);
    battle.move_enemies(EMERGE_TIME);
    assert!(
        battle
            .effects
            .iter()
            .any(|fx| matches!(fx.kind, FxKind::DisturbedGround))
    );

    battle.enemies.clear();
    battle.time = battle.duration;
    battle.effect(FxKind::Dirt, Vec2::Y * FORT, Vec2::Y, 1., 50.);
    battle.tick(0.01);
    assert_eq!(battle.phase, Phase::Day);
    assert!(
        battle
            .effects
            .iter()
            .all(|fx| !matches!(fx.kind, FxKind::DisturbedGround))
    );
    assert!(
        battle
            .effects
            .iter()
            .any(|fx| matches!(fx.kind, FxKind::Dirt))
    );

    battle.start_night();
    assert_eq!(battle.phase, Phase::Night);
    assert!(
        battle
            .effects
            .iter()
            .all(|fx| !matches!(fx.kind, FxKind::DisturbedGround))
    );
}

#[test]
fn mortar_has_an_arc() {
    let mut shot = Shot {
        id: 1,
        gun: Gun::Mortar,
        guard_weapon: None,
        guard_marine: false,
        start: Vec2::ZERO,
        end: Vec2::X * 100.,
        elapsed: 0.,
        launch_ammo: None,
        duration: 1.,
        damage: 70.,
        penetration: None,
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

#[test]
fn mounted_weapons_sweep_their_sectors_until_nightfall() {
    let mut battle = Battle::new(true);
    battle.scrap = 2_000;
    battle.grant_blueprint_for_test(Gun::Mortar);
    battle.research_upgrades.push(Research::FieldEmplacements);
    assert!(battle.install(WALL_MOUNT_COUNT, Gun::Mortar));
    assert!(battle.install(CAMP_MOUNT_COUNT, Gun::MachineGun));
    battle.mounts[1].rate = Rate::Hold;

    let slots = [1, WALL_MOUNT_COUNT, CAMP_MOUNT_COUNT];
    let step = 0.05;
    let mut limits = [(0.0_f32, 0.0_f32); 3];
    let mut staggered = false;
    for _ in 0..320 {
        let previous = slots.map(|slot| battle.mounts[slot].aim);
        battle.tick(step);
        let angles = slots.map(|slot| {
            let mount = battle.mounts[slot];
            mount.outward.angle_to(mount.aim)
        });
        staggered |= (angles[0] - angles[1]).abs() > 0.2;
        for (index, ((min, max), angle)) in limits.iter_mut().zip(angles).enumerate() {
            let turn = previous[index].angle_to(battle.mounts[slots[index]].aim);
            assert!(turn.abs() <= DAY_SCAN_TURN_SPEED * step as f32 + 0.0001);
            assert!(angle.abs() <= DAY_SCAN_HALF_ANGLE + 0.0001);
            *min = min.min(angle);
            *max = max.max(angle);
        }
    }
    assert!(staggered);
    assert!(limits.iter().all(|&(min, max)| min < -0.5 && max > 0.5));
    assert!(battle.shots.is_empty());

    let dusk_aim = slots.map(|slot| battle.mounts[slot].aim);
    battle.start_night();
    battle.tick(step);
    assert_eq!(slots.map(|slot| battle.mounts[slot].aim), dusk_aim);
}

#[test]
fn rotating_weapons_line_up_the_barrel_before_firing() {
    for (gun, offset) in [
        (Gun::Turret, Vec2::new(380., 320.)),
        (Gun::Mortar, Vec2::X * 500.),
        (Gun::Mortar, Vec2::NEG_X * 500.),
        (Gun::Mortar, Vec2::new(-260., -155.)),
        (Gun::Missile, Vec2::NEG_X * 500.),
    ] {
        let mut battle = Battle::new(true);
        let slot = WALL_MOUNT_COUNT;
        battle.grant_blueprint_for_test(gun);
        assert!(battle.install(slot, gun));
        let position = battle.mounts[slot].pos;
        let target = position + offset;
        for mount in &mut battle.mounts[..slot] {
            mount.rate = Rate::Hold;
        }
        battle.spawn_from(Kind::WoodAnt, false, Vec2::X);
        battle.enemies[0].pos = target;
        battle.enemies[0].state = EnemyState::Breach {
            tile: WallTile::at(Vec2::X, Vec2::X * FORT),
            crossing: true,
        };

        let step = 1. / 60.;
        let ammo = battle.ammo;
        let initial_aim = battle.mounts[slot].aim;
        battle.fire(step);
        assert_ne!(battle.mounts[slot].aim, initial_aim);
        assert!(battle.shots.is_empty(), "{gun:?} fired before turning");
        assert!(battle.effects.is_empty());
        assert_eq!(battle.ammo, ammo);

        let mut previous_aim = initial_aim;
        for _ in 0..60 {
            let aim = battle.mounts[slot].aim;
            assert!(previous_aim.angle_to(aim).abs() <= MOUNT_TURN_SPEED * step + 0.0001);
            if !battle.shots.is_empty() {
                break;
            }
            previous_aim = aim;
            battle.fire(step);
        }

        let shot = battle.shots.first().expect("weapon should fire");
        let (start, angle) = shot.screen_flight(0.);
        let mount = battle.mounts[slot];
        let aim = mount.aim;
        let muzzle = battle.effects.last().expect("weapon should flash");
        if gun.fires_salvos() {
            assert_eq!(start, mount.salvo_tube(gun, 0));
        } else {
            assert!(aim.abs_diff_eq(Vec2::from_angle(angle), 0.0001));
            assert!((start - position).normalize().abs_diff_eq(aim, 0.0001));
        }
        assert!(matches!(muzzle.kind, FxKind::Muzzle(fired) if fired == gun));
        assert_eq!(muzzle.pos, start);
        assert!(muzzle.facing.abs_diff_eq(Vec2::from_angle(angle), 0.0001));
        let end = if gun == Gun::Turret {
            position
                + offset.normalize()
                    * battle.mounts[slot]
                        .weapon_range(&battle.gun_spec(gun), battle.weapon_range_bonus())
        } else {
            target
        };
        assert!(shot.end.abs_diff_eq(end, 0.001));

        battle.enemies[0].pos = position - offset;
        battle.fire(step);
        assert_eq!(battle.mounts[slot].aim, aim);
    }
}

fn enemy_id(battle: &Battle) -> u64 {
    battle.enemies[0].id
}

#[test]
fn defenses_have_costs_and_electric_fence_keeps_damage_off_the_wall() {
    let mut battle = Battle::new(true);
    battle.scrap = 500;
    battle.build_fence();
    battle.electrify();
    battle.upgrade_material();
    assert!(battle.material == Material::Metal);
    assert_eq!(battle.wall_max, 1040.);
    assert_eq!(battle.scrap, 500 - Battle::FENCE_BUILD_COST - 49 - 85);
    // Keep the panel standing through two seconds of powered contact.
    battle.upgrade_fence();
    let max = battle.wall;
    let fuel = battle.fuel;
    battle.start_night();
    battle.toggle_fence_power();
    for mount in &mut battle.mounts {
        mount.gun = None;
    }
    battle.spawn_enemy(
        Kind::VenomTick,
        false,
        Vec2::Y * (FENCE + 24.),
        EnemyState::Advance,
    );
    advance(&mut battle, 2);
    assert_eq!(battle.wall, max);
    assert_eq!(battle.fuel, fuel - 2 * FENCE_FUEL_PER_SECOND);
    assert!(battle.fence.health < battle.fence.max_health());
    assert_eq!(
        battle.enemies[0].life,
        battle.enemies[0].max_life - 2. * FENCE_SHOCK_DAMAGE
    );
}

#[test]
fn fence_shocks_each_enemy_after_its_own_second_of_powered_contact() {
    let mut battle = Battle::new(true);
    battle.build_fence();
    battle.electrify();
    battle.toggle_fence_power();
    battle.start_night();
    let attacking = EnemyState::Attack {
        time: 0.,
        landed: false,
        barrier: Barrier::Fence,
    };
    let north = Vec2::Y * (FENCE + 24.);
    battle.spawn_enemy(Kind::RhinoBeetle, false, north, attacking);
    battle.spawn_enemy(
        Kind::VenomTick,
        false,
        Vec2::NEG_Y * (FENCE + 122.),
        attacking,
    );
    let beetle_health = battle.enemies[0].life;
    let tick_health = battle.enemies[1].life;

    battle.tick_fence(0.75);
    assert_eq!(battle.enemies[0].life, beetle_health);
    battle.spawn_enemy(Kind::RhinoBeetle, false, Vec2::X * (FENCE + 24.), attacking);
    let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();

    battle.tick_fence(0.25);
    assert_eq!(battle.enemies[0].life, beetle_health - FENCE_SHOCK_DAMAGE);
    assert_eq!(battle.enemies[2].life, beetle_health);
    battle.tick_fence(0.75);
    assert_eq!(battle.enemies[0].life, beetle_health - FENCE_SHOCK_DAMAGE);
    assert_eq!(battle.enemies[2].life, beetle_health - FENCE_SHOCK_DAMAGE);

    battle
        .fence
        .hit_panel(FencePanel::toward_center(north), 1000.);
    battle.tick_fence(0.25);
    assert_eq!(battle.enemies[0].life, beetle_health - FENCE_SHOCK_DAMAGE);
    assert_eq!(battle.enemies[0].fence_contact_time, 0.);
    assert_eq!(battle.enemies[1].life, tick_health);

    battle.toggle_fence_power();
    battle.tick_fence(1.);
    assert_eq!(battle.enemies[2].life, beetle_health - FENCE_SHOCK_DAMAGE);
    battle.toggle_fence_power();
    battle.tick_fence(0.75);
    assert_eq!(battle.enemies[2].life, beetle_health - FENCE_SHOCK_DAMAGE);
    battle.tick_fence(0.25);
    assert_eq!(
        battle.enemies[2].life,
        beetle_health - 2. * FENCE_SHOCK_DAMAGE
    );
}

#[test]
fn scheduled_fence_power_only_spends_fuel_at_night_and_survives_saves_and_dawn() {
    let seconds_per_fuel = 1. / f64::from(FENCE_FUEL_PER_SECOND);
    let mut battle = Battle::new(true);
    battle.build_fence();
    battle.electrify();
    battle.fuel = 1;
    assert!(!battle.fence_power_enabled());
    battle.toggle_fence_power();
    assert!(!battle.fence_powered());
    battle.tick(2.);
    assert_eq!(battle.fuel, 1);
    let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    assert!(battle.fence_power_enabled());
    assert!(!battle.fence_powered());

    battle.start_night();
    battle.next_spawn = battle.duration as f32;
    assert!(battle.fence_powered());
    battle.tick(seconds_per_fuel * 0.75);
    assert_eq!(battle.fuel, 1);

    battle.toggle_fence_power();
    battle.tick(2.);
    assert_eq!(battle.fuel, 1);
    battle.toggle_fence_power();

    battle.time = battle.duration - seconds_per_fuel * 0.125;
    let dawn_fuel = battle.fuel + battle.production().supplies[1];
    battle.tick(seconds_per_fuel * 0.125);
    assert_eq!(battle.phase, Phase::Day);
    assert_eq!(battle.fuel, dawn_fuel);
    assert!(battle.fence_power_enabled());
    assert!(!battle.fence_powered());
    battle.tick(2.);
    assert_eq!(battle.fuel, dawn_fuel);

    let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    battle.fuel = 1;
    battle.start_night();
    assert!(battle.fence_powered());
    battle.tick(seconds_per_fuel * 0.125);
    assert_eq!(battle.fuel, 0);
    assert!(!battle.fence_powered());
    battle.tick(1.);
    assert!(battle.fence_power_enabled());

    battle.fuel = 1;
    assert!(battle.fence_powered());

    for panel in FencePanel::all() {
        battle.fence.hit_panel(panel, 1000.);
    }
    battle.tick(1.);
    assert_eq!(battle.fuel, 1);
    assert!(battle.fence_power_enabled());
    assert!(!battle.fence_powered());
    battle.toggle_fence_power();
    assert!(!battle.fence_power_enabled());
}

#[test]
fn fence_tiers_raise_capacity_and_keep_electrification() {
    let mut battle = Battle::new(true);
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
    assert_eq!(battle.scrap, 300 - Battle::FENCE_BUILD_COST - 49 - 48 - 75);
    let panel = FencePanel::at_contact(Vec2::Y * FENCE);
    battle.fence.hit_panel(panel, 1000.);
    battle.repair_fence();
    assert_eq!(battle.fence.health, 720.);
    assert_eq!(battle.fence.panel_integrity(panel), 1.);

    let old_fence: Perimeter =
        ron::from_str("(health:200.,built:true,electric:true,charge:0.)").unwrap();
    assert!(old_fence.electric);
    assert!(!old_fence.night_power);
    assert_eq!(old_fence.tier, FenceTier::Simple);
    assert_eq!(old_fence.health, 200.);
    assert_eq!(old_fence.panel_integrity(panel), 200. / 265.);
}

#[test]
fn rebuilding_fence_panels_costs_at_most_the_fence_price() {
    let mut battle = Battle::new(true);
    battle.scrap = 500;
    battle.build_fence();
    let mut build_cost = Battle::FENCE_BUILD_COST;
    for (tier, panel_cost) in [
        (FenceTier::Simple, 1),
        (FenceTier::Tall, 2),
        (FenceTier::Reinforced, 3),
    ] {
        assert_eq!(battle.fence.tier, tier);
        for panel in FencePanel::all() {
            battle.fence.hit_panel(panel, 1_000.);
            assert_eq!(battle.fence_panel_repair_cost(panel), panel_cost);
        }
        assert!(battle.fence_repair_cost() <= build_cost);
        if let Some((_, cost)) = tier.upgrade() {
            build_cost += cost;
            battle.upgrade_fence();
        }
    }
}

#[test]
fn a_fence_breach_lets_enemies_cross_only_at_the_broken_panel_until_daytime_repair() {
    let mut battle = Battle::new(true);
    battle.build_fence();
    battle.electrify();
    battle.toggle_fence_power();
    battle.start_night();
    let panel = FencePanel::at_contact(Vec2::Y * FENCE);
    let adjacent = FencePanel::at_contact(panel.center() + Vec2::X * FENCE_PANEL_WIDTH);
    let entry = panel.center() + Vec2::Y * 34.;
    battle.spawn_enemy(Kind::RedScorpion, false, entry, EnemyState::Advance);
    for _ in 0..300 {
        battle.move_enemies(1. / 60.);
        if battle.fence.panel_integrity(panel) == 0. {
            break;
        }
    }
    assert_eq!(battle.fence.panel_integrity(panel), 0.);
    assert_eq!(battle.fence.panel_integrity(adjacent), 1.);
    assert!(battle.fence_powered());
    let panel_edge = panel.center() + Vec2::new(FENCE_PANEL_WIDTH * 0.49, 2.);
    assert!(!battle.fence.blocks_entry(panel_edge, Vec2::new(0., -4.)));
    assert!(battle.fence.blocks_entry(panel_edge, Vec2::new(8., -4.)));

    let other_entry = adjacent.center() + Vec2::Y * 24.;
    battle.spawn_enemy(Kind::WoodAnt, false, other_entry, EnemyState::Advance);
    for _ in 0..120 {
        battle.move_enemies(1. / 60.);
        if battle.enemies[0].pos.y < FENCE {
            break;
        }
    }
    assert!(battle.enemies[0].pos.y < FENCE);
    assert!(battle.enemies[1].pos.y > FENCE);
    assert!(matches!(
        battle.enemies[1].state,
        EnemyState::Attack {
            barrier: Barrier::Fence,
            ..
        }
    ));

    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    assert_eq!(restored.fence.panel_integrity(panel), 0.);
    assert!(restored.fence.panel_integrity(adjacent) > 0.);
    let scrap = restored.scrap;
    restored.repair_fence();
    assert_eq!(restored.scrap, scrap);
    assert_eq!(restored.fence.panel_integrity(panel), 0.);

    restored.phase = Phase::Day;
    restored.fence.hit_panel(adjacent, 4.);
    let panel_cost = restored.fence_panel_repair_cost(panel);
    let adjacent_cost = restored.fence_panel_repair_cost(adjacent);
    assert_eq!((panel_cost, adjacent_cost), (1, 1));
    assert_eq!(restored.fence_repair_cost(), panel_cost + adjacent_cost);
    restored.scrap = panel_cost - 1;
    restored.repair_fence_panel(panel);
    assert_eq!(restored.scrap, panel_cost - 1);
    assert_eq!(restored.fence.panel_integrity(panel), 0.);

    restored.scrap = scrap;
    restored.repair_fence_panel(panel);
    assert_eq!(restored.fence.panel_integrity(panel), 1.);
    assert!(restored.fence.panel_integrity(adjacent) < 1.);
    assert_eq!(restored.scrap, scrap - panel_cost);

    restored.repair_fence();
    assert_eq!(restored.scrap, scrap - panel_cost - adjacent_cost);
    assert_eq!(restored.fence.health, restored.fence.max_health());
    assert!(FencePanel::all().all(|panel| restored.fence.panel_integrity(panel) == 1.));
}

#[test]
fn gravecoil_tunnels_under_the_moat_and_attacks_the_fence() {
    for boss in [false, true] {
        for fence in [false, true] {
            let mut battle = Battle::new(true);
            battle.dig_moat();
            if fence {
                battle.build_fence();
            }
            battle.start_night();
            let kind = Kind::SlateCentipede;
            assert_eq!(kind.size_class(boss), EnemySize::Medium);
            let start = Vec2::Y * (MOAT_OUTER + 28.);
            battle.spawn_enemy(kind, boss, start, EnemyState::Advance);
            battle.move_enemies(1. / 60.);
            let enemy = &battle.enemies[0];
            assert!(!enemy.oversteps_barriers());
            let EnemyState::Burrowing(burrow) = enemy.state else {
                panic!("Gravecoil should burrow at the moat");
            };
            let barrier_at = if fence { FENCE } else { FORT };
            assert!((barrier_at..barrier_at + 70.).contains(&burrow.landing.y));

            for _ in 0..240 {
                battle.move_enemies(1. / 60.);
                if matches!(battle.enemies[0].state, EnemyState::Attack { .. }) {
                    break;
                }
            }
            let expected = if fence { Barrier::Fence } else { Barrier::Wall };
            assert!(
                matches!(battle.enemies[0].state, EnemyState::Attack { barrier, .. } if barrier == expected)
            );
        }
    }
}

#[test]
fn a_moat_slows_crossing_enemies_and_keeps_new_traps_on_dry_ground() {
    let mut battle = Battle::new(true);
    let water = Vec2::Y * ((MOAT_INNER + MOAT_OUTER) * 0.5);
    assert!(battle.can_place_trap(TrapKind::Mine, water));
    battle.dig_moat();
    assert_eq!(battle.scrap, 155 - Battle::MOAT_COST);
    assert!(!battle.can_place_trap(TrapKind::Mine, water));
    assert!(battle.can_place_trap(TrapKind::Mine, water - Vec2::Y * 55.));
    battle.start_night();
    for kind in Kind::HIVE.into_iter().filter(|kind| !kind.flies()) {
        battle.enemies.clear();
        battle.moat = true;
        let entry = Vec2::Y * (MOAT_OUTER - 4.);
        battle.spawn_enemy(kind, false, entry, EnemyState::Advance);
        let enemy = &battle.enemies[0];
        let life = enemy.life;
        let dry_speed = enemy.movement_speed(false);
        assert!(enemy.movement_speed(true) < dry_speed, "{kind:?}");

        // The ranged bile drinker can stop to attack from the water when the fence is up.
        // Leave the fence down here to exercise a full crossing for every kind.
        for _ in 0..180 {
            battle.move_enemies(1. / 60.);
            if battle.enemies[0].pos.y < MOAT_INNER {
                break;
            }
        }
        let enemy = &battle.enemies[0];
        assert!(enemy.pos.y < MOAT_INNER, "{kind:?}");
        assert_eq!(enemy.life, life, "{kind:?}");
        assert_eq!(enemy.movement_speed(true), dry_speed, "{kind:?}");
    }
}

#[test]
fn a_spring_cricket_leaps_over_the_moat_and_stops_at_the_fence_after_reload() {
    let mut battle = Battle::new(true);
    battle.build_fence();
    battle.dig_moat();
    battle.start_night();
    let start = Vec2::Y * (MOAT_OUTER + 12.);
    battle.spawn_enemy(Kind::SpringCricket, false, start, EnemyState::Advance);

    battle.move_enemies(0.05);
    assert!(matches!(battle.enemies[0].state, EnemyState::Leap(_)));
    assert_eq!(battle.enemies[0].pos, start);
    battle.move_enemies(EnemyLeap::DURATION / 2.);
    let enemy = &battle.enemies[0];
    assert!(enemy.available());
    assert!(moat_clearance(true, enemy.pos).is_some());
    assert!(matches!(enemy.state, EnemyState::Leap(leap) if leap.height() > 0.9));
    let airborne = enemy.pos;

    let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    assert_eq!(battle.enemies[0].pos, airborne);
    battle.move_enemies(EnemyLeap::DURATION / 2.);
    assert!(battle.enemies[0].pos.y < MOAT_INNER);
    assert!(matches!(battle.enemies[0].state, EnemyState::Advance));
    assert!(
        battle
            .effects
            .iter()
            .any(|effect| matches!(effect.kind, FxKind::Dirt))
    );

    for _ in 0..30 {
        battle.move_enemies(0.05);
        if matches!(battle.enemies[0].state, EnemyState::Attack { .. }) {
            break;
        }
    }
    assert!(battle.enemies[0].pos.y > FENCE);
    assert!(matches!(
        battle.enemies[0].state,
        EnemyState::Attack {
            barrier: Barrier::Fence,
            ..
        }
    ));
}

#[test]
fn spring_cricket_killed_mid_leap_keeps_its_airborne_pose_after_reload() {
    let mut battle = Battle::new(true);
    battle.dig_moat();
    let start = Vec2::Y * (MOAT_OUTER + 12.);
    battle.spawn_enemy(Kind::SpringCricket, false, start, EnemyState::Advance);
    battle.move_enemies(0.05);
    battle.move_enemies(EnemyLeap::DURATION / 2.);
    let enemy = &mut battle.enemies[0];
    let EnemyState::Leap(leap) = enemy.state else {
        panic!("expected an airborne ditchvault");
    };
    assert!(leap.height() > 0.9);
    assert!(hit_enemy(enemy, enemy.life));

    let restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    assert!(matches!(restored.enemies[0].state, EnemyState::Dead(0.)));
    assert!(matches!(
        restored.enemies[0].death_origin,
        DeathOrigin::Leap(origin) if origin.progress == leap.progress
    ));
}

#[test]
fn land_corpses_linger_longer_as_enemy_size_increases() {
    let mut battle = Battle::new(false);
    for (kind, boss) in [
        (Kind::WoodAnt, false),
        (Kind::CrownTarantula, false),
        (Kind::CrownTarantula, true),
    ] {
        battle.spawn_enemy(kind, boss, Vec2::Y * (MOAT_OUTER + 1.), EnemyState::Advance);
        let enemy = battle.enemies.last_mut().unwrap();
        assert!(hit_enemy(enemy, enemy.life));
    }

    let small = battle.enemies[0].corpse_lifetime();
    let large = battle.enemies[1].corpse_lifetime();
    let boss = battle.enemies[2].corpse_lifetime();
    assert!(3.2 < small && small < large && large < boss);
    assert_eq!(battle.hostiles(), 0);

    battle.move_enemies(small - 0.01);
    assert_eq!(battle.enemies.len(), 3);
    battle.move_enemies(0.02);
    assert_eq!(battle.enemies.len(), 2);
    assert_eq!(battle.enemies[0].kind, Kind::CrownTarantula);
    battle.move_enemies(large - small);
    assert_eq!(battle.enemies.len(), 1);
    assert!(battle.enemies[0].boss);
    battle.move_enemies(boss - large);
    assert!(battle.enemies.is_empty());
}

#[test]
fn dawn_fades_existing_corpses_together_and_resumes_the_fade_after_reload() {
    let mut battle = Battle::new(true);
    battle.start_night();
    battle.time = battle.duration;
    for (kind, boss, age) in [
        (Kind::WoodAnt, false, 0.),
        (Kind::SandSpider, false, 4.9),
        (Kind::CrownTarantula, true, 0.1),
    ] {
        battle.spawn_enemy(
            kind,
            boss,
            Vec2::Y * (MOAT_OUTER + 24.),
            EnemyState::Dead(age),
        );
        battle.enemies.last_mut().unwrap().life = 0.;
    }

    battle.tick(0.01);
    assert_eq!(battle.phase, Phase::Day);
    assert_eq!(battle.dawn_corpse_age, Some(0.));

    let half = f64::from(DAWN_CORPSE_FADE_TIME) * 0.5;
    battle.tick(half);
    assert_eq!(battle.enemies.len(), 3);
    assert_eq!(battle.dawn_corpse_age, Some(half as f32));
    assert!(matches!(battle.enemies[0].state, EnemyState::Dead(age) if age < 1.));

    let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    battle.tick(half);
    assert!(battle.enemies.is_empty());
}

#[test]
fn moat_deaths_sink_in_open_water_and_linger_on_the_bridge() {
    let mut battle = Battle::new(true);
    battle.dig_moat();
    let beside_bridge = MOAT_BRIDGE_CENTER + Vec2::X * (MOAT_BRIDGE_SIZE.x * 0.5 + 1.);
    let dry_bank = Vec2::Y * (MOAT_OUTER + 1.);
    for pos in [beside_bridge, MOAT_BRIDGE_CENTER, dry_bank] {
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        let enemy = battle.enemies.last_mut().unwrap();
        assert!(hit_enemy(enemy, enemy.life));
        assert!(!enemy.available());
    }

    battle.move_enemies(DROWNING_LIFETIME - 0.05);
    assert_eq!(battle.enemies.len(), 3);
    battle.move_enemies(0.06);
    assert_eq!(battle.enemies.len(), 2);
    assert_eq!(battle.enemies[0].pos, MOAT_BRIDGE_CENTER);
    assert_eq!(battle.enemies[1].pos, dry_bank);

    let remaining = battle.enemies[0].corpse_lifetime() - (DROWNING_LIFETIME + 0.01);
    battle.move_enemies(remaining + 0.01);
    assert!(battle.enemies.is_empty());
}

#[test]
fn enemies_approach_from_all_bearings_and_respect_intact_barriers() {
    for with_fence in [false, true] {
        for kind in [
            Kind::WoodAnt,
            Kind::RhinoBeetle,
            Kind::StagBeetle,
            Kind::RedScorpion,
        ] {
            let mut battle = Battle::new(false);
            if with_fence {
                battle.build_fence();
            }
            for sector in 0..72 {
                battle.enemies.clear();
                let angle = sector as f32 * std::f32::consts::TAU / 72.;
                battle.spawn_from(kind, true, Vec2::from_angle(angle));
                let blocked_by_fence = with_fence && !battle.enemies[0].oversteps_barriers();
                let edge = if blocked_by_fence { FENCE } else { FORT };
                for _ in 0..2100 {
                    battle.move_enemies(1. / 60.);
                    let enemy = &battle.enemies[0];
                    assert!(enemy.pos.abs().max_element() > edge);
                    assert!(!scenery::overlaps(0, enemy.pos, enemy.size() * 0.21));
                    if matches!(enemy.state, EnemyState::Attack { .. }) {
                        break;
                    }
                }
                let enemy = &battle.enemies[0];
                assert!(
                    matches!(enemy.state, EnemyState::Attack { barrier, .. }
                        if barrier == if blocked_by_fence { Barrier::Fence } else { Barrier::Wall }),
                    "{kind:?} from {sector} stopped at {:?}",
                    enemy.pos
                );
                assert!(enemy.pos.abs().max_element() >= edge + enemy.stand_off() - 0.11);
            }
        }
    }
}

#[test]
fn night_waves_use_the_full_perimeter() {
    let mut battle = Battle::new(false);
    battle.night = 8;
    battle.start_night();
    while battle.time < battle.duration {
        battle.spawn_wave();
        battle.time += 1. / 60.;
    }
    let mut sectors = [false; 16];
    for enemy in battle
        .enemies
        .iter()
        .filter(|enemy| enemy.pos.length() > CLOSE_HATCH_RADIUS)
    {
        let turns = enemy.pos.to_angle() / std::f32::consts::TAU;
        sectors[(turns.rem_euclid(1.) * 16.) as usize] = true;
    }
    assert!(sectors.into_iter().all(|populated| populated));
}

#[test]
fn hatches_from_all_bearings_use_dry_open_ground_within_sight() {
    let mut battle = Battle::new(false);
    battle.build_fence();
    for moat in [false, true] {
        battle.moat = moat;
        for kind in Kind::HIVE {
            for sector in 0..72 {
                battle.enemies.clear();
                let angle = sector as f32 * std::f32::consts::TAU / 72.;
                battle.spawn_from(kind, true, Vec2::from_angle(angle));
                assert_eq!(
                    battle.enemies.len(),
                    1,
                    "{kind:?}, bearing {sector}, moat {moat}"
                );
                let enemy = &battle.enemies[0];
                let opening = enemy.emergence_pos();
                assert!(battle.can_see(opening));
                assert!(opening.length() <= OPEN_HATCH_RADIUS + 0.01);
                assert!(ground_exit_clear(
                    battle.hidden_scenery,
                    &battle.traps,
                    opening,
                    enemy.size()
                ));
                assert!(enemy.pos.abs().max_element() > if moat { MOAT_OUTER } else { FENCE });
            }
        }
    }
}

#[test]
fn first_night_has_a_close_hatch_and_later_waves_add_pressure_and_variety() {
    fn wave(night: u32) -> Battle {
        let mut battle = Battle::new(false);
        battle.night = night;
        battle.start_night();
        for frame in 1..=1200 {
            battle.time = f64::from(frame) / 60.;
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
            .filter(|enemy| {
                enemy.pos.length() <= CLOSE_HATCH_RADIUS + 0.01
                    && Kind::GROUND_SPAWNS.contains(&enemy.kind)
            })
            .map(|enemy| enemy.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(ground_spawns(&first), [Kind::RootGrub]);
    assert_eq!(ground_spawns(&fifth), [Kind::WoodAnt, Kind::SandSpider]);
    assert!(
        first
            .enemies
            .iter()
            .chain(&fifth.enemies)
            .all(|enemy| matches!(enemy.state, EnemyState::Emerging(0.)))
    );
    assert!(fifth.enemies.len() > first.enemies.len() * 3);
    for level in 1..=5 {
        assert!(
            fifth
                .enemies
                .iter()
                .any(|enemy| enemy.kind.difficulty_level() == level)
        );
    }
}

#[test]
fn each_night_spawns_more_enemies() {
    for practice in [false, true] {
        let mut previous = 0;
        for night in 1..=21 {
            let mut battle = Battle::new(practice);
            battle.night = night;
            battle.start_night();
            for frame in 1..(battle.duration * 60.) as u32 {
                battle.time = f64::from(frame) / 60.;
                battle.spawn_wave();
            }
            let regulars = battle.enemies.iter().filter(|enemy| !enemy.boss).count();
            assert!(
                regulars > previous,
                "night {night} had {regulars} enemies after {previous}"
            );
            previous = regulars;
        }
        assert!(previous > 1_000);
    }
}

#[test]
fn stronger_brood_and_bosses_are_weighted_toward_the_end_of_each_night() {
    let mut seeds = fastrand::Rng::with_seed(19);
    for night in [1, 2, 5, 12] {
        let mut waves = [(0, 0); 3];
        let mut finale_counts = [0; 3];
        let mut late_finales = 0;
        let mut highest_wave_level = 0;
        let mut highest_boss_level = 0;
        for _ in 0..96 {
            let mut battle = Battle::new(false);
            battle.night = night;
            battle.random = seeds.u64(1..);
            battle.start_night();
            for frame in 1..(battle.duration * 60.) as u32 {
                battle.time = f64::from(frame) / 60.;
                let progress = battle.time / battle.duration;
                let before = battle.enemies.len();
                battle.spawn_wave();
                for enemy in &battle.enemies[before..] {
                    let level = enemy.kind.difficulty_level();
                    if enemy.boss {
                        highest_boss_level = highest_boss_level.max(level);
                        assert!((FINALE_START..=FINALE_END + 0.001).contains(&progress));
                        assert!(level <= night + 2);
                        assert!(level >= night.saturating_add(2).min(Kind::MAX_LEVEL) - 1);
                    } else {
                        highest_wave_level = highest_wave_level.max(level);
                        if enemy.pos.length() <= CLOSE_HATCH_RADIUS + 0.01 {
                            continue;
                        }
                        assert!(level <= night + 1);
                        let (above, total) = &mut waves[(progress * 3.) as usize];
                        *above += u32::from(level > night);
                        *total += 1;
                    }
                }
            }

            let bosses: Vec<_> = battle.enemies.iter().filter(|enemy| enemy.boss).collect();
            assert!(bosses.len() <= if night == 1 { 1 } else { 2 });
            finale_counts[bosses.len()] += 1;
            if !bosses.is_empty()
                && battle.finale_time.unwrap() / battle.duration > (FINALE_START + FINALE_END) / 2.
            {
                late_finales += 1;
            }
            if let [first, second] = bosses.as_slice() {
                assert_ne!(first.kind, second.kind);
                assert!(first.pos.angle_to(second.pos).abs() > 3.);
            }
        }

        assert!(finale_counts[0] < 48 && finale_counts[1] > 0);
        assert!(late_finales * 4 > (finale_counts[1] + finale_counts[2]) * 3);
        if night > 1 {
            assert!(finale_counts[2] > 0);
        }
        if night == 12 {
            assert_eq!(highest_wave_level, Kind::MAX_LEVEL);
            assert_eq!(highest_boss_level, Kind::MAX_LEVEL);
        }
        if night < 7 {
            let [early, middle, late] =
                waves.map(|(above, total)| f64::from(above) / f64::from(total));
            assert!(
                early < middle && middle < late && late - middle > middle - early,
                "night {night} above-level spawn rates: {early:.3}, {middle:.3}, {late:.3}"
            );
            assert!(late < 0.5);
        }
    }
}

#[test]
fn pending_finale_keeps_its_time_and_only_spawns_once_after_reload() {
    let mut battle = Battle::new(false);
    battle.start_night();
    let finale_time = battle.duration * 0.85;
    battle.finale_time = Some(finale_time);
    battle.time = finale_time - 0.25;
    let snapshot = ron::to_string(&battle).unwrap();
    let mut battle: Battle = ron::from_str(&snapshot).unwrap();

    battle.spawn_wave();
    assert!(!battle.enemies.iter().any(|enemy| enemy.boss));
    battle.time = finale_time;
    battle.spawn_wave();
    assert_eq!(battle.enemies.iter().filter(|enemy| enemy.boss).count(), 1);
    battle.time += 0.25;
    battle.spawn_wave();
    assert_eq!(battle.enemies.iter().filter(|enemy| enemy.boss).count(), 1);
}

#[test]
fn construction_sounds_distinguish_weapon_installs_and_upgrades() {
    let mut battle = Battle::new(true);
    let mine = Vec2::new(0., FORT + 66.);
    battle.grant_blueprint_for_test(Gun::Cannon);
    battle.scrap = 0;
    assert!(!battle.install(0, Gun::Cannon));
    battle.upgrade_gun(Gun::Cannon);
    assert!(!battle.place_trap(TrapKind::Mine, mine));
    battle.build_fence();
    battle.dig_moat();
    assert!(battle.sounds.is_empty());

    battle.scrap = 1_000;
    assert!(battle.install(0, Gun::Cannon));
    assert!(!battle.install(0, Gun::Cannon));
    battle.upgrade_gun(Gun::Cannon);
    assert!(!battle.place_trap(TrapKind::Mine, Vec2::ZERO));
    assert!(battle.place_trap(TrapKind::Mine, mine));
    assert!(!battle.place_trap(TrapKind::Mine, mine));
    battle.build_fence();
    battle.build_fence();
    battle.dig_moat();
    battle.dig_moat();
    let tower = WallEquipment::Watchtower;
    let tile = tower.legacy_tile();
    battle.mark_researched(Research::GuardTowers);
    assert!(battle.place_wall_equipment(tower, tile));
    assert!(!battle.place_wall_equipment(tower, tile));

    assert!(matches!(
        battle.sounds.as_slice(),
        [
            Sound::Construction(Construction::Weapon),
            Sound::Construction(Construction::WeaponUpgrade),
            Sound::Construction(Construction::Trap(TrapKind::Mine)),
            Sound::Construction(Construction::Fence),
            Sound::Construction(Construction::Moat),
            Sound::Construction(Construction::WallEquipment(WallEquipment::Watchtower)),
        ]
    ));
}

#[test]
fn each_weapon_emits_its_own_firing_sound() {
    for gun in Gun::ALL {
        let mut battle = Battle::new(true);
        battle.grant_blueprint_for_test(gun);
        let slot = if gun.fires_salvos() {
            WALL_MOUNT_COUNT + 1
        } else {
            0
        };
        assert!(battle.install(slot, gun));
        battle.sounds.clear();
        for (index, mount) in battle.mounts.iter_mut().enumerate() {
            if index != slot {
                mount.gun = None;
            }
        }
        let mount = battle.mounts[slot];
        let target_distance = (gun.spec().range - 10.).min(150.);
        let target = if gun == Gun::HeavyMachineGun {
            Kind::FireWasp
        } else {
            Kind::WoodAnt
        };
        battle.spawn_enemy(
            target,
            false,
            mount.pos + mount.outward * target_distance,
            EnemyState::Advance,
        );

        for _ in 0..30 {
            battle.fire(1. / 60.);
            if !battle.sounds.is_empty() {
                break;
            }
        }

        assert!(
            matches!(battle.sounds.as_slice(), [Sound::Fire { gun: fired, pos }]
                if *fired == gun && *pos == battle.shots[0].start),
            "expected one firing sound at the muzzle for {gun:?}"
        );
        assert_eq!(
            battle
                .shots
                .iter()
                .filter(|shot| shot.elapsed >= 0.)
                .count(),
            1
        );
    }
}

#[test]
fn only_arcing_camp_weapons_can_fire_across_the_yard() {
    let mut battle = Battle::new(true);
    let slot = WALL_MOUNT_COUNT + 1;
    let camp_weapons = [Gun::Artillery, Gun::Turret, Gun::Mortar, Gun::Missile];
    for gun in Gun::ALL {
        battle.grant_blueprint_for_test(gun);
        let launcher = matches!(gun, Gun::Mortar | Gun::Missile);
        assert_eq!(battle.can_install(0, gun), !launcher, "wall: {gun:?}");
        assert_eq!(
            battle.can_install(slot, gun),
            camp_weapons.contains(&gun),
            "camp: {gun:?}"
        );
    }

    battle.start_night();
    for mount in &mut battle.mounts {
        mount.gun = None;
    }
    let position = battle.mounts[slot].pos;
    let wall_pos = Vec2::NEG_X * FORT + Vec2::Y * position.y;
    let tile = WallTile::at(Vec2::NEG_X, wall_pos);
    battle.hit_wall(tile, wall_pos, 1000.);
    assert_eq!(battle.wall_section(tile).integrity, 0.);
    assert!(battle.mount_supported(&battle.mounts[slot]));

    battle.spawn_enemy(
        Kind::WoodAnt,
        false,
        position + Vec2::X * 505.,
        EnemyState::Advance,
    );
    battle.enemies[0].facing = Vec2::ZERO;
    for gun in camp_weapons {
        battle.mounts[slot] = Mount::new(position, battle.mounts[slot].outward, Some(gun));
        battle.fire(1.);
        if gun.fires_salvos() {
            let shot = battle
                .shots
                .pop()
                .expect("launcher should fire across the yard");
            assert_eq!(shot.gun, gun);
            assert!(shot.arc > 0.);
        } else {
            assert!(battle.shots.is_empty(), "{gun:?} fired across the yard");
            battle.enemies[0].pos = position - Vec2::X * 505.;
            battle.fire(1.);
            let shot = battle
                .shots
                .pop()
                .expect("camp gun should fire over its nearby wall");
            assert_eq!(shot.gun, gun);
            assert!(shot.start.x < position.x);
            battle.enemies[0].pos = position + Vec2::X * 505.;
        }
    }
}

#[test]
fn field_emplacements_have_two_slots_per_side_and_require_survey_optics() {
    let mut battle = Battle::new(true);
    let slot = CAMP_MOUNT_COUNT;
    let project = Research::FieldEmplacements;
    let cost = project.spec();
    battle.scrap = 500;
    battle.research_points = 50;
    assert!(!battle.install(slot, Gun::MachineGun));
    assert!(!battle.can_research(project));
    battle.complete_research(Research::Rangefinders);
    assert!(!battle.can_research(project));
    battle.complete_research(Research::SurveyOptics);
    assert!(battle.can_research(project));

    let balances = (battle.research_points, battle.scrap);
    battle.complete_research(project);
    assert!(battle.researched(project));
    assert_eq!(battle.research_points, balances.0 - cost.points);
    assert_eq!(battle.scrap, balances.1 - cost.scrap);
    assert!(!battle.can_install(slot, Gun::HeavyMachineGun));

    for gun in Gun::ALL {
        battle.grant_blueprint_for_test(gun);
    }
    let field_mounts = &battle.mounts[CAMP_MOUNT_COUNT..];
    assert_eq!(field_mounts.len(), 8);
    for (side, outward) in WALL_SIDES.into_iter().enumerate() {
        let start = side * 2;
        let [first, second] = [field_mounts[start], field_mounts[start + 1]];
        assert!(outward.perp_dot(first.pos) > 0.);
        assert!(outward.perp_dot(second.pos) < 0.);
        for (index, mount) in [first, second].into_iter().enumerate() {
            assert_eq!(mount.outward, outward);
            assert!(mount.pos.dot(outward) > FENCE + FIELD_EMPLACEMENT_RADIUS);
            assert!(mount.pos.dot(outward) < MOAT_INNER - FIELD_EMPLACEMENT_RADIUS);
            assert!(mount.in_field() && mount.gun.is_none());
            assert!(battle.can_see(mount.pos));
            assert!(!scenery::overlaps(
                battle.hidden_scenery,
                mount.pos,
                FIELD_EMPLACEMENT_RADIUS
            ));
            assert!(!battle.can_place_trap(TrapKind::Mine, mount.pos));
            for gun in Gun::ALL {
                let allowed = matches!(
                    gun,
                    Gun::MachineGun | Gun::HeavyMachineGun | Gun::Flamethrower
                );
                assert_eq!(
                    battle.can_install(slot + start + index, gun),
                    allowed,
                    "{gun:?}"
                );
            }
        }
    }

    assert!(!battle.install(slot, Gun::Missile));
    assert!(battle.install(slot, Gun::MachineGun));
}

#[test]
fn missile_launchers_fire_up_to_ten_missiles_together_from_separate_tubes() {
    let mut battle = Battle::new(true);
    battle.grant_blueprint_for_test(Gun::Missile);
    let slot = WALL_MOUNT_COUNT;
    assert!(battle.install(slot, Gun::Missile));
    battle.scrap = 1_100;
    for _ in 1..MAX_GUN_LEVEL {
        battle.upgrade_gun(Gun::Missile);
    }
    battle.sounds.clear();
    let spec = battle.gun_spec(Gun::Missile);
    for (index, mount) in battle.mounts.iter_mut().enumerate() {
        if index != slot {
            mount.gun = None;
        }
    }
    let mount = &mut battle.mounts[slot];
    assert!(mount.in_camp());
    assert!(mount.wall_tile().is_none());
    mount.salvo_size = Some(u8::MAX);
    let pos = mount.pos;
    let price = mount.shot_supply(&spec);
    assert_eq!(price, 14);

    for i in (0..11).rev() {
        let direction = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 11.);
        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            pos + direction * (450. + i as f32 * 12.),
            EnemyState::Advance,
        );
    }
    battle.spawn_enemy(
        Kind::WoodAnt,
        false,
        pos + Vec2::X * (spec.range + battle.weapon_range_bonus() + 1.),
        EnemyState::Advance,
    );
    battle.spawn_enemy(
        Kind::RootGrub,
        false,
        pos + Vec2::X * 350.,
        EnemyState::Emerging(0.),
    );
    let expected: Vec<_> = battle.enemies[1..11]
        .iter()
        .rev()
        .map(|enemy| enemy.id)
        .collect();
    for enemy in &mut battle.enemies {
        enemy.facing = Vec2::ZERO;
    }
    let ammo = battle.ammo;
    for _ in 0..60 {
        battle.fire(1. / 60.);
        if !battle.shots.is_empty() {
            break;
        }
    }

    assert_eq!(
        battle
            .shots
            .iter()
            .map(|shot| shot.target)
            .collect::<Vec<_>>(),
        expected
    );
    for (index, shot) in battle.shots.iter().enumerate() {
        assert_eq!(shot.gun, Gun::Missile);
        assert_eq!(shot.elapsed, 0.);
        assert!(shot.launch_ammo.is_none());
        assert_eq!(shot.end, battle.enemies[10 - index].pos);
        assert_eq!(
            shot.start,
            battle.mounts[slot].salvo_tube(Gun::Missile, index)
        );
        assert!(
            battle.shots[..index]
                .iter()
                .all(|other| other.start != shot.start)
        );
        assert_eq!(battle.effects[index].pos, shot.start);
    }
    assert_eq!(battle.effects.len(), 10);
    assert_eq!(battle.ammo, ammo - price * 10);
    assert_eq!(battle.mounts[slot].cooldown, spec.interval);
    assert!(matches!(
        battle.sounds.as_slice(),
        [Sound::BroodEmerge { .. }, Sound::Fire { gun: Gun::Missile, pos }]
            if *pos == battle.shots[0].start
    ));

    battle.projectiles(1. / 60.);
    assert_eq!(battle.shots.len(), 10);
    assert!(battle.shots.iter().all(|shot| shot.elapsed == 1. / 60.));
    assert_eq!(battle.ammo, ammo - price * 10);
}

#[test]
fn launchers_share_one_blast_across_a_tight_group() {
    for gun in [Gun::Missile, Gun::Mortar] {
        let mut battle = Battle::new(true);
        let slot = WALL_MOUNT_COUNT;
        battle.grant_blueprint_for_test(gun);
        assert!(battle.install(slot, gun));
        for mount in &mut battle.mounts[..slot] {
            mount.gun = None;
        }
        battle.mounts[slot].salvo_size = Some(3);
        let pos = battle.mounts[slot].pos;
        let price = battle.mounts[slot].shot_supply(&battle.gun_spec(gun));
        let ammo = battle.ammo;
        for offset in [
            Vec2::new(450., 0.),
            Vec2::new(468., 22.),
            Vec2::new(480., -18.),
            Vec2::new(620., 55.),
        ] {
            battle.spawn_enemy(Kind::WoodAnt, false, pos + offset, EnemyState::Advance);
            battle.enemies.last_mut().unwrap().facing = Vec2::ZERO;
        }

        battle.fire(1.);
        let [group, isolated] = battle.shots.as_slice() else {
            panic!("{gun:?} should fire once for the group and once for the isolated enemy");
        };
        assert_eq!(group.target, battle.enemies[0].id);
        assert_eq!(isolated.target, battle.enemies[3].id);
        assert_eq!(battle.ammo, ammo - 2 * price);

        battle.projectiles(2.);
        assert!(
            battle
                .enemies
                .iter()
                .all(|enemy| enemy.life < enemy.max_life)
        );
    }
}

#[test]
fn launchers_focus_salvos_on_large_and_huge_enemies() {
    for gun in [Gun::Missile, Gun::Mortar] {
        for (size, hits_to_kill, setting, stock, expected_focused) in [
            (EnemySize::Large, 0.5, 5, 10, 1),
            (EnemySize::Large, 1.25, 5, 10, 2),
            (EnemySize::Large, 5.5, 5, 10, 3),
            (EnemySize::Huge, 4.5, 8, 10, 5),
            (EnemySize::Huge, 6.5, 8, 10, 5),
            (EnemySize::Huge, 6.5, 2, 10, 2),
            (EnemySize::Huge, 6.5, 5, 3, 3),
        ] {
            let mut battle = Battle::new(true);
            let slot = WALL_MOUNT_COUNT;
            battle.grant_blueprint_for_test(gun);
            assert!(battle.install(slot, gun));
            battle.gun_levels.insert(gun, MAX_GUN_LEVEL);
            for mount in &mut battle.mounts[..slot] {
                mount.gun = None;
            }
            battle.mounts[slot].salvo_size = Some(setting);
            let spec = battle.gun_spec(gun);
            let price = battle.mounts[slot].shot_supply(&spec);
            let limit = battle.mounts[slot].shots_per_salvo(&spec).min(stock);
            battle.ammo = price * u32::from(stock);
            let pos = battle.mounts[slot].pos;
            let kind = if size == EnemySize::Large {
                Kind::RhinoBeetle
            } else {
                Kind::CrownTarantula
            };
            assert_eq!(kind.size_class(true), size);
            for (kind, boss, distance) in [
                (kind, true, 440.),
                (Kind::WoodAnt, false, 470.),
                (Kind::WoodAnt, false, 620.),
            ] {
                battle.spawn_enemy(kind, boss, pos + Vec2::X * distance, EnemyState::Advance);
                battle.enemies.last_mut().unwrap().facing = Vec2::ZERO;
            }
            let focused_target = &mut battle.enemies[0];
            focused_target.shielded = true;
            focused_target.life =
                spec.damage * gun.damage_multiplier(kind, true) * 0.72 * hits_to_kill;
            focused_target.max_life = focused_target.max_life.max(focused_target.life);
            let focused_id = focused_target.id;
            let isolated_id = battle.enemies[2].id;

            battle.fire(1.);

            let mut expected = vec![focused_id; expected_focused];
            if expected_focused < usize::from(limit) {
                expected.push(isolated_id);
            }
            let targets: Vec<_> = battle.shots.iter().map(|shot| shot.target).collect();
            assert_eq!(
                targets, expected,
                "{gun:?} {size:?} with {hits_to_kill} hits to kill"
            );
            assert_eq!(
                battle.ammo,
                price * (u32::from(stock) - targets.len() as u32)
            );
            for (index, shot) in battle.shots.iter().enumerate() {
                assert_eq!(shot.elapsed, 0.);
                assert_eq!(shot.start, battle.mounts[slot].salvo_tube(gun, index));
            }
            battle.projectiles(2.);
            assert_eq!(
                battle.enemies[0].life == 0.,
                expected_focused as f32 >= hits_to_kill
            );
        }
    }
}

#[test]
fn mortar_credits_planned_splash_damage_toward_a_large_target() {
    let gun = Gun::Mortar;
    let slot = WALL_MOUNT_COUNT;
    let mut battle = Battle::new(true);
    battle.grant_blueprint_for_test(gun);
    assert!(battle.install(slot, gun));
    for mount in &mut battle.mounts[..slot] {
        mount.gun = None;
    }
    battle.mounts[slot].salvo_size = Some(3);
    let pos = battle.mounts[slot].pos;
    let kind = Kind::RhinoBeetle;
    for (kind, boss, distance) in [(Kind::WoodAnt, false, 440.), (kind, true, 500.)] {
        battle.spawn_enemy(kind, boss, pos + Vec2::X * distance, EnemyState::Advance);
        battle.enemies.last_mut().unwrap().facing = Vec2::ZERO;
    }
    battle.enemies[1].life = 1.5 * battle.gun_spec(gun).damage * gun.damage_multiplier(kind, true);

    battle.fire(1.);

    let targets: Vec<_> = battle.shots.iter().map(|shot| shot.target).collect();
    assert_eq!(targets, [battle.enemies[0].id, battle.enemies[1].id]);
    battle.projectiles(2.);
    assert_eq!(battle.enemies[1].life, 0.);
}

#[test]
fn launchers_spend_ammo_only_on_projectiles_they_can_fire() {
    for gun in [Gun::Missile, Gun::Mortar] {
        let targets = if gun == Gun::Missile {
            [0, 3, 1]
        } else {
            [0, 1, 2]
        };
        for (salvo, stock, expected) in [
            (0, 10, 0),
            (1, 10, 1),
            (10, 10, 3),
            (10, 2, 2),
            (10, 1, 1),
            (10, 0, 0),
        ] {
            let mut battle = Battle::new(true);
            let slot = WALL_MOUNT_COUNT;
            battle.grant_blueprint_for_test(gun);
            battle.research_upgrades.push(Research::SurveyOptics);
            assert!(battle.install(slot, gun));
            for mount in &mut battle.mounts[..slot] {
                mount.gun = None;
            }
            let mount = &mut battle.mounts[slot];
            mount.salvo_size = Some(salvo);
            let pos = mount.pos;
            let price = mount.shot_supply(&gun.spec());
            let base_cost = if gun == Gun::Missile { 5 } else { 4 };
            let expected_price = match salvo {
                0 => 0,
                1 => base_cost,
                _ => base_cost + 2,
            };
            assert_eq!(price, expected_price);
            for offset in [
                Vec2::new(500., 0.),
                Vec2::new(515., 145.),
                Vec2::new(555., -145.),
                Vec2::new(0., -510.),
            ] {
                battle.spawn_enemy(Kind::WoodAnt, false, pos + offset, EnemyState::Advance);
                battle.enemies.last_mut().unwrap().facing = Vec2::ZERO;
            }
            let leftover = if price == 0 { 20 } else { price - 1 };
            battle.ammo = price * stock + leftover;

            for _ in 0..60 {
                battle.fire(1. / 60.);
                if !battle.shots.is_empty() {
                    break;
                }
            }

            assert_eq!(battle.shots.len(), expected, "{gun:?}");
            assert_eq!(battle.ammo, (stock - expected as u32) * price + leftover);
            for (index, (shot, target)) in battle.shots.iter().zip(targets).enumerate() {
                assert_eq!(shot.target, battle.enemies[target].id, "{gun:?}");
                assert_eq!(shot.end, battle.enemies[target].pos);
                assert_eq!(shot.elapsed, 0.);
                assert!(shot.splash > 0. && shot.arc > 0.);
                assert_eq!(shot.start, battle.mounts[slot].salvo_tube(gun, index));
                assert!(
                    battle.shots[..index]
                        .iter()
                        .all(|other| other.start != shot.start)
                );
            }
            battle.projectiles(1. / 60.);
            assert_eq!(battle.ammo, (stock - expected as u32) * price + leftover);
        }
    }
}

#[test]
fn missile_salvo_size_survives_saves_and_legacy_hold_fire_is_preserved() {
    let round_trip =
        |mount: Mount| -> Mount { ron::from_str(&ron::to_string(&mount).unwrap()).unwrap() };
    let mut mount = Mount::new(Vec2::ZERO, Vec2::Y, Some(Gun::Missile));
    let base_spec = Gun::Missile.spec();
    assert_eq!(round_trip(mount).shots_per_salvo(&base_spec), 3);
    mount.salvo_size = None;
    assert_eq!(round_trip(mount).shots_per_salvo(&base_spec), 1);
    mount.rate = Rate::Hold;
    assert_eq!(round_trip(mount).shots_per_salvo(&base_spec), 0);
    mount.salvo_size = Some(8);
    let legacy = ron::to_string(&mount)
        .unwrap()
        .replace("salvo_size", "missile_salvo");
    let restored: Mount = ron::from_str(&legacy).unwrap();
    assert_eq!(restored.shots_per_salvo(&base_spec), 3);
    let max_spec = Gun::Missile.spec_at_level(MAX_GUN_LEVEL);
    assert_eq!(restored.shots_per_salvo(&max_spec), 8);
}

#[test]
fn cannon_turns_slowly_and_fires_once_aligned() {
    let mut battle = Battle::new(true);
    let gun = Gun::Cannon;
    let mut mount = Mount::new(Vec2::Y * FORT, Vec2::Y, Some(gun));
    let aim = mount.outward.rotate(Vec2::from_angle(1.2));
    battle.spawn_enemy(
        Kind::WoodAnt,
        false,
        mount.pos + aim * 150.,
        EnemyState::Advance,
    );
    battle.enemies[0].facing = Vec2::ZERO;
    let ammo = battle.ammo;
    let step = 1. / 60.;

    for _ in 0..60 {
        battle.fire_mount(&mut mount, gun, 0., step);
    }
    assert!((mount.outward.angle_to(mount.aim) - 0.9).abs() < 0.001);
    assert!(battle.shots.is_empty());
    assert_eq!(battle.ammo, ammo);

    for _ in 0..60 {
        battle.fire_mount(&mut mount, gun, 0., step);
        if !battle.shots.is_empty() {
            break;
        }
    }
    assert_eq!(battle.shots.len(), 1);
    assert!(mount.aim.abs_diff_eq(aim, 0.001));
    assert!(
        (battle.shots[0].start - mount.pos)
            .normalize()
            .abs_diff_eq(aim, 0.001)
    );
}

#[test]
fn cannon_range_trades_hit_chance_for_reach() {
    let impact = |setting, distance| {
        let mut battle = Battle::new(true);
        battle.grant_blueprint_for_test(Gun::Cannon);
        battle.mark_researched(Research::Rangefinders);
        assert!(battle.install(0, Gun::Cannon));
        let mut mount = battle.mounts[0];
        mount.cannon_range = setting;
        let pos = mount.pos + mount.outward * distance;
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        battle.enemies[0].facing = Vec2::ZERO;
        // The first roll from this seed is between the close and extended miss thresholds.
        battle.random = 0x7d1f_d713;
        battle.fire_mount(&mut mount, Gun::Cannon, 0., 1. / 60.);
        battle.shots.first().map(|shot| shot.end.distance(pos))
    };

    assert_eq!(impact(CannonRange::Close, 150.), Some(0.));
    assert!(impact(CannonRange::Extended, 150.).unwrap() > Gun::Cannon.spec().splash);
    for (settings, distance) in CannonRange::ALL.windows(2).zip([290., 360., 450., 540.]) {
        let (shorter, longer) = (settings[0], settings[1]);
        assert!(shorter.miss_chance() < longer.miss_chance());
        assert_eq!(impact(shorter, distance), None, "{shorter:?} at {distance}");
        assert!(
            impact(longer, distance).is_some(),
            "{longer:?} at {distance}"
        );
    }
}

#[test]
fn field_flamethrower_rejects_fire_through_the_fort_and_can_shoot_past_the_corner() {
    let gun = Gun::Flamethrower;
    let mut battle = Battle::new(true);
    for mount in &mut battle.mounts {
        mount.gun = None;
    }
    battle.grant_blueprint_for_test(gun);
    battle.research_upgrades.push(Research::FieldEmplacements);
    let slot = battle
        .mounts
        .iter()
        .position(|mount| mount.in_field() && mount.outward == Vec2::X && mount.pos.y > 0.)
        .unwrap();
    assert!(battle.install(slot, gun));
    battle.mounts[slot].set_flame_power(MAX_FLAME_POWER);
    let mount = battle.mounts[slot];
    let blocked = Vec2::new(FORT - 27., FORT + 11.);
    let clear = Vec2::new(FORT + 24., FORT + 11.);
    let range = mount.weapon_range(&gun.spec(), 0.);
    assert!(mount.pos.distance(blocked) < range);

    battle.spawn_enemy(Kind::WoodAnt, false, blocked, EnemyState::Advance);
    battle.enemies[0].facing = Vec2::ZERO;
    let fuel = battle.fuel;
    battle.fire(1.);
    assert!(battle.shots.is_empty());
    assert_eq!(battle.fuel, fuel);

    battle.spawn_enemy(Kind::WoodAnt, false, clear, EnemyState::Advance);
    battle.enemies[1].facing = Vec2::ZERO;
    battle.fire(1.);
    assert_eq!(battle.shots.len(), 1);
    assert_eq!(battle.shots[0].target, battle.enemies[1].id);
    assert_eq!(battle.shots[0].end, clear);
}

#[test]
fn one_solo_workers_supplies_favor_machine_guns_for_single_targets_and_flames_for_groups() {
    let damage = |gun| {
        let mut battle = Battle::siege(crate::hive::Side::Outpost);
        battle.assign(Job::Armory, 1);
        battle.assign(Job::Expeditions, 1);
        [battle.ammo, battle.fuel, _] = battle.production().supplies;
        let mut mount = Mount::new(Vec2::Y * FORT, Vec2::Y, Some(gun));
        for offset in [0., 32.] {
            let pos = mount.pos + Vec2::Y * 60. + Vec2::X * offset;
            battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
            let enemy = battle.enemies.last_mut().unwrap();
            enemy.facing = Vec2::ZERO;
            enemy.life = 1_000.;
        }
        // Let each projectile land before offering the same two targets again.
        for _ in 0..20 {
            mount.cooldown = 0.;
            battle.fire_mount(&mut mount, gun, 0., 1.);
            battle.projectiles(1.);
        }
        [0, 1].map(|i| 1_000. - battle.enemies[i].life)
    };
    let [single, other] = damage(Gun::MachineGun);
    let [primary, nearby] = damage(Gun::Flamethrower);
    assert_eq!(other, 0.);
    assert!(primary < single && primary + nearby > single);
}

#[test]
fn flame_power_increases_reach_damage_and_fuel_use_without_changing_radius() {
    let gun = Gun::Flamethrower;
    let spec = gun.spec();
    for (power, range, damage, price) in [
        (1, 90., 60., 2),
        (2, 135., 75., 3),
        (3, 180., 90., 4),
        (4, 225., 105., 6),
        (MAX_FLAME_POWER, 270., 120., 8),
    ] {
        let mut battle = Battle::new(true);
        battle.grant_blueprint_for_test(gun);
        battle.research_upgrades.push(Research::SurveyOptics);
        assert!(battle.install(0, gun));
        let mut mount = battle.mounts[0];
        let pos = mount.pos + mount.outward * (range - 1.);
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        battle.fuel = price;
        mount.set_flame_power(power - 1);
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        assert!(battle.shots.is_empty());
        assert_eq!(battle.fuel, price);

        mount.set_flame_power(power);
        let saved = ron::to_string(&mount).unwrap();
        let mut mount: Mount = ron::from_str(&saved).unwrap();
        assert_eq!(mount.weapon_range(&spec, 0.), range);
        assert_eq!(mount.shot_supply(&spec), price);

        battle.enemies[0].pos = mount.pos + mount.outward * (range + 1.);
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        assert!(battle.shots.is_empty());
        assert_eq!(battle.fuel, price);

        battle.enemies[0].pos = pos;
        battle.fuel = price - 1;
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        assert!(battle.shots.is_empty());
        assert_eq!(battle.fuel, price - 1);

        battle.fuel = price;
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        let [shot] = battle.shots.as_slice() else {
            panic!("expected one flame shot");
        };
        assert_eq!(shot.damage, damage);
        assert_eq!(shot.splash, spec.splash);
        assert_eq!(battle.fuel, 0);
    }
}

#[test]
fn legacy_flame_power_presets_keep_their_reach_and_hold_state() {
    let gun = Gun::Flamethrower;
    let mut mount = Mount::new(Vec2::ZERO, Vec2::Y, Some(gun));
    assert_eq!(mount.flame_power(), 1);
    mount.high_flame = true;
    let legacy = ron::to_string(&mount)
        .unwrap()
        .replace("high_flame", "heavy");
    let mut mount: Mount = ron::from_str(&legacy).unwrap();
    assert_eq!(mount.flame_range_multiplier(), 2.);
    mount.rate = Rate::Hold;
    assert_eq!(mount.shot_interval(gun, &gun.spec()), None);
    mount.set_flame_power(1);
    assert_eq!(
        mount.shot_interval(gun, &gun.spec()),
        Some(gun.spec().interval)
    );

    mount.flame_power = Some(3);
    let saved = ron::to_string(&mount).unwrap();
    let mount: Mount = ron::from_str(&saved).unwrap();
    assert_eq!(mount.flame_range_multiplier(), 1.5);
    assert_eq!(mount.shot_supply(&gun.spec()), 3);
}

#[test]
fn flame_impact_keeps_the_same_path_as_the_in_flight_jet() {
    for (power, distance) in [(1, 85.), (3, 175.), (MAX_FLAME_POWER, 265.)] {
        let mut battle = Battle::new(true);
        battle.grant_blueprint_for_test(Gun::Flamethrower);
        battle.research_upgrades.push(Research::SurveyOptics);
        assert!(battle.install(0, Gun::Flamethrower));
        let mut mount = battle.mounts[0];
        mount.set_flame_power(power);
        let target = mount.pos + mount.outward * distance;
        battle.spawn_enemy(Kind::WoodAnt, false, target, EnemyState::Advance);
        battle.enemies[0].facing = Vec2::ZERO;
        battle.fire_mount(&mut mount, Gun::Flamethrower, 0., 1. / 60.);

        let shot = &battle.shots[0];
        let (id, start, duration) = (shot.id, shot.start, shot.duration);
        assert_eq!(shot.end, target);
        assert!(battle.effects.is_empty());
        battle.projectiles(duration + 0.02);

        assert!(battle.shots.is_empty());
        let [impact] = battle.effects.as_slice() else {
            panic!("expected one flame impact");
        };
        assert!(matches!(
            impact.kind,
            FxKind::FlameImpact { start: from, travel } if from == start && travel == duration
        ));
        assert_eq!(impact.id, id);
        assert_eq!(impact.pos, target);
        assert!((impact.age - 0.02).abs() < 1e-6);
    }
}

#[test]
fn flamethrower_waits_for_the_previous_cone_to_clear_before_retargeting() {
    let gun = Gun::Flamethrower;
    let mut battle = Battle::new(true);
    for mount in &mut battle.mounts {
        mount.gun = None;
    }
    battle.grant_blueprint_for_test(gun);
    battle.mark_researched(Research::GuardTowers);
    let tower = WallEquipment::Watchtower;
    assert!(battle.place_wall_equipment(tower, tower.legacy_tile()));
    assert!(battle.install(0, gun));
    battle.mounts[0].set_flame_power(MAX_FLAME_POWER);
    let mount = battle.mounts[0];
    let range = mount.weapon_range(&gun.spec(), battle.weapon_range_bonus());
    assert!((range - 435.6).abs() < 0.001);
    let first_target = mount.pos + mount.outward * 430.;
    battle.spawn_enemy(Kind::WoodAnt, false, first_target, EnemyState::Advance);
    battle.enemies[0].facing = Vec2::ZERO;
    battle.fire(1. / 60.);
    let first = &battle.shots[0];
    let (id, duration) = (first.id, first.duration);
    let aim = battle.mounts[0].aim;
    let fuel = battle.fuel;

    battle.enemies.clear();
    let next_target = mount.pos + mount.outward * 120. + mount.outward.perp() * 90.;
    battle.spawn_enemy(Kind::WoodAnt, false, next_target, EnemyState::Advance);
    battle.enemies[0].facing = Vec2::ZERO;

    let cooldown = gun.spec().interval + 0.01;
    assert!(cooldown < duration);
    battle.projectiles(cooldown);
    battle.fire(cooldown);
    assert_eq!(battle.shots.len(), 1);
    assert_eq!(battle.mounts[0].aim, aim);
    assert_eq!(battle.fuel, fuel);

    battle.projectiles(duration - cooldown + 0.01);
    assert!(battle.shots.is_empty());
    let impact = &battle.effects[0];
    assert_eq!(impact.id, id);
    assert!(impact.age < impact.life);
    battle.fire(0.1);
    assert!(battle.shots.is_empty());
    assert_eq!(battle.mounts[0].aim, aim);
    assert_eq!(battle.fuel, fuel);

    let impact = &mut battle.effects[0];
    impact.age = impact.life;
    battle.fire(0.1);
    assert_eq!(battle.shots.len(), 1);
    assert_eq!(battle.shots[0].target, battle.enemies[0].id);
    assert!(battle.fuel < fuel);
}

#[test]
fn turret_rounds_hit_in_order_at_full_damage_until_stopped() {
    let gun = Gun::Turret;
    let spec = gun.spec();
    for stops in [false, true] {
        let mut battle = Battle::new(true);
        battle.grant_blueprint_for_test(gun);
        assert!(battle.install(0, gun));
        let mut mount = battle.mounts[0];
        mount.target = Target::Closest;
        let price = mount.shot_supply(&spec);
        assert_eq!(price, 10);
        for (along, across) in [
            (440., 0.),
            (360., 0.),
            (230., 0.),
            (150., 0.),
            (212., 80.),
            (spec.range + 60., 0.),
        ] {
            let pos = mount.pos + mount.outward * along + mount.outward.perp() * across;
            battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
            battle.enemies.last_mut().unwrap().facing = Vec2::ZERO;
        }
        let damage = spec.damage * gun.damage_multiplier(Kind::WoodAnt, false);
        if stops {
            battle.enemies[1].life = damage + 50.;
        }
        let ammo = battle.ammo;
        battle.fire_mount(&mut mount, gun, 0., 1. / 60.);
        assert_eq!(battle.shots.len(), 1);
        assert_eq!(battle.ammo, ammo - price);
        battle.projectiles(0.06);
        assert_eq!(battle.enemies[3].life, 0.);
        assert!(battle.enemies[2].life > 0.);

        let saved = ron::to_string(&battle.shots[0]).unwrap();
        battle.shots[0] = ron::from_str(&saved).unwrap();
        battle.projectiles(1.);
        assert!(battle.shots.is_empty());
        assert_eq!(battle.enemies[2].life, 0.);
        if stops {
            assert_eq!(battle.enemies[1].life, 50.);
            assert_eq!(battle.enemies[0].life, battle.enemies[0].max_life);
            assert_eq!((battle.kills, battle.night_kills), (2, 2));
        } else {
            assert_eq!(battle.enemies[1].life, 0.);
            assert_eq!(battle.enemies[0].life, 0.);
            assert_eq!((battle.kills, battle.night_kills), (4, 4));
        }
        for enemy in &battle.enemies[4..] {
            assert_eq!(enemy.life, enemy.max_life);
        }
        assert_eq!(battle.ammo, ammo - price);
    }
}

#[test]
fn projectiles_respect_each_targets_armor() {
    fn impact(gun: Gun, kinds: &[Kind], boss: bool) -> Vec<f32> {
        let mut battle = Battle::new(false);
        for &kind in kinds {
            battle.spawn_enemy(kind, boss, Vec2::ZERO, EnemyState::Advance);
        }
        battle.shots.push(Shot {
            id: 0,
            gun,
            guard_weapon: None,
            guard_marine: false,
            start: Vec2::ZERO,
            end: Vec2::ZERO,
            elapsed: 0.,
            launch_ammo: None,
            duration: 1.,
            damage: 20.,
            penetration: None,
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
        &[Kind::WoodAnt, Kind::SandSpider, Kind::Bombardier],
        false,
    );
    assert!(fire[0] > fire[1] && fire[1] > fire[2]);
    let bomber = 20. * (1. - Kind::Bombardier.armor(false)).powi(2);
    assert!((fire[2] - bomber).abs() < 0.001);

    let armored = [Kind::StagBeetle, Kind::StagBeetle];
    let cannon = impact(Gun::Cannon, &armored, false);
    let bullets = impact(Gun::MachineGun, &armored, false);
    assert!(cannon[0] > bullets[0]);
    assert_eq!(cannon[0], cannon[1]);
    assert_eq!(bullets[1], 0.);
    assert!(impact(Gun::Flamethrower, &armored, false)[0] < bullets[0]);
    let heavy = impact(Gun::HeavyMachineGun, &armored, false);
    let artillery = impact(Gun::Artillery, &armored, false);
    let turret = impact(Gun::Turret, &armored, false);
    assert!(heavy[0] > bullets[0] && artillery[0] > heavy[0] && turret[0] > artillery[0]);
    assert_eq!([heavy[1], artillery[1], turret[1]], [0.; 3]);

    let explosives = impact(
        Gun::Mortar,
        &[Kind::WoodAnt, Kind::SlateCentipede, Kind::Bombardier],
        false,
    );
    assert!(
        explosives[0] > explosives[1] && explosives[1] > explosives[2],
        "mortar damage by increasing armor: {explosives:?}",
    );
    let beetle = [Kind::RhinoBeetle];
    let ant = impact(Gun::MachineGun, &[Kind::WoodAnt], false)[0];
    let beetle_damage = impact(Gun::MachineGun, &beetle, false)[0];
    let boss_damage = impact(Gun::MachineGun, &beetle, true)[0];
    assert!(ant > beetle_damage && beetle_damage > boss_damage);
    assert!(impact(Gun::Turret, &beetle, true)[0] > boss_damage);

    let clustered = [Kind::WoodAnt, Kind::FireWasp];
    for gun in [Gun::Cannon, Gun::Flamethrower, Gun::Mortar, Gun::Missile] {
        let hits = impact(gun, &clustered, false);
        assert!(hits[0] > 15., "{gun:?} against light ground brood");
        assert_eq!(hits[1], 0., "{gun:?} splash against flyers");
    }

    let boss = [Kind::CrownTarantula];
    let artillery_hit = impact(Gun::Artillery, &boss, true)[0];
    let turret_hit = impact(Gun::Turret, &boss, true)[0];
    for gun in [Gun::Mortar, Gun::Missile] {
        let hit = impact(gun, &boss, true)[0];
        assert!(
            hit < artillery_hit * 0.5 && hit < turret_hit * 0.5,
            "{gun:?}"
        );
    }
    let turret_air = impact(Gun::Turret, &[Kind::FireWasp], false)[0];
    assert!((turret_air - 6.).abs() < 0.01);
}

#[test]
fn fuel_traps_charge_for_all_uses_at_placement_only() {
    for (kind, price) in [(TrapKind::Fire, 24), (TrapKind::Shock, 20)] {
        let mut battle = Battle::new(true);
        let pos = Vec2::Y * (FORT + 66.);
        battle.fuel = price - 1;
        assert!(!battle.place_trap(kind, pos));
        assert_eq!(battle.fuel, price - 1);
        battle.fuel = price;
        assert!(battle.place_trap(kind, pos));
        assert_eq!(battle.fuel, 0);
        battle.start_night();
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        battle.defenses(0.05);
        assert_eq!(battle.traps[0].charges, kind.charges() - 1);
        assert_eq!(battle.fuel, 0);
    }
}

#[test]
fn fire_trap_damage_accounts_for_armor() {
    let mut battle = Battle::new(true);
    let fire = Vec2::new(0., FORT + 66.);
    assert!(battle.place_trap(TrapKind::Fire, fire));
    battle.start_night();
    for kind in [Kind::WoodAnt, Kind::SandSpider, Kind::Bombardier] {
        battle.spawn_enemy(kind, false, fire, EnemyState::Advance);
    }
    battle.defenses(1. / 60.);
    battle.move_enemies(0.5);
    let damage = |idx: usize| battle.enemies[idx].max_life - battle.enemies[idx].life;
    assert!(damage(0) > damage(1) && damage(1) > damage(2));
}

#[test]
fn trap_build_blocker_distinguishes_supply_shortages_from_the_trap_limit() {
    let mut battle = Battle::new(true);
    let kind = TrapKind::Mine;
    battle.ammo = 0;
    assert!(matches!(
        battle.trap_build_blocker(kind),
        Some(EngineeringBlocker::Resources)
    ));

    let pos = Vec2::new(0., FORT + 66.);
    battle.scrap = 1_000;
    battle.ammo = 2 * kind.cost()[1];
    assert!(matches!(battle.trap_build_count(kind), Ok(2)));
    assert!(!battle.place_trap(kind, Vec2::ZERO));
    assert!(matches!(battle.trap_build_count(kind), Ok(2)));
    assert!(battle.place_trap(kind, pos));
    assert!(matches!(battle.trap_build_count(kind), Ok(1)));

    let fire = TrapKind::Fire;
    battle.fuel = 3 * fire.cost()[2];
    assert!(matches!(battle.trap_build_count(fire), Ok(3)));
    battle.scrap = 2 * fire.cost()[0];
    assert!(matches!(battle.trap_build_count(fire), Ok(2)));

    let filler = || Trap {
        id: 0,
        pos,
        kind: TrapKind::Pit,
        charges: TrapKind::Pit.charges(),
        cooldown: 0.,
        pit_victims: Vec::new(),
        barrier_health: None,
        barrier_angle: None,
        barrier_span: None,
        barrier_slot: None,
    };
    assert_eq!(battle.trap_limit(), 20);
    battle.traps.resize_with(20, filler);
    assert!(matches!(
        battle.trap_build_blocker(kind),
        Some(EngineeringBlocker::AtLimit)
    ));
    assert!(!battle.can_build_trap(kind));

    // Older outposts could have built 24 traps before researching capacity.
    battle.traps.resize_with(24, filler);
    assert!(matches!(
        battle.trap_build_count(kind),
        Err(EngineeringBlocker::AtLimit)
    ));

    battle.research_points = 100;
    battle.scrap = 1_000;
    battle.ammo = 4 * kind.cost()[1];
    assert!(!battle.can_research(Research::TrapCapacity));
    battle.complete_research(Research::WorkshopMethods);
    battle.complete_research(Research::SalvageSorting);
    assert!(matches!(
        battle.research_blocker(Research::ExpandedTrapCapacity),
        Some(ResearchBlocker::Prerequisite(Research::TrapCapacity))
    ));
    battle.complete_research(Research::TrapCapacity);
    assert!(!battle.researched(Research::MetalBarriers));
    assert_eq!(battle.trap_limit(), 50);
    assert!(battle.can_build_trap(kind));
    battle.traps.resize_with(49, filler);
    assert!(matches!(battle.trap_build_count(kind), Ok(1)));
    assert!(battle.place_trap(kind, -pos));
    assert!(matches!(
        battle.trap_build_blocker(TrapKind::Pit),
        Some(EngineeringBlocker::AtLimit)
    ));

    battle.complete_research(Research::ExpandedTrapCapacity);
    assert_eq!(battle.trap_limit(), 70);
    assert!(matches!(battle.trap_build_count(TrapKind::Pit), Ok(20)));
    battle.traps.resize_with(69, filler);
    assert!(battle.place_trap(kind, pos - Vec2::X * 86.));
    assert!(matches!(
        battle.trap_build_blocker(TrapKind::Pit),
        Some(EngineeringBlocker::AtLimit)
    ));

    let saved = ron::to_string(&battle).unwrap();
    let restored: Battle = ron::from_str(&saved).unwrap();
    assert_eq!(restored.trap_limit(), 70);
    assert_eq!(restored.traps.len(), 70);
}

#[test]
fn perimeter_construction_sells_only_the_traps_it_displaces() {
    let mut battle = Battle::new(true);
    battle.scrap = 1_000;
    let mine = Vec2::Y * FENCE;
    let pit = Vec2::X * (FENCE + 40.);
    let fire = Vec2::Y * (MOAT_INNER - 20.);
    let shock = -Vec2::X * MOAT_OUTER;
    let clear = -Vec2::X * (FENCE + TrapKind::Mine.footprint() + 10.);
    assert!(battle.place_trap(TrapKind::Mine, mine));
    assert!(battle.place_trap(TrapKind::Pit, pit));
    assert!(battle.place_trap(TrapKind::Fire, fire));
    assert!(battle.place_trap(TrapKind::Shock, shock));
    assert!(battle.place_trap(TrapKind::Mine, clear));
    let supplies = (battle.ammo, battle.fuel);
    let scrap = battle.scrap;

    battle.build_fence();
    let scrap =
        scrap - Battle::FENCE_BUILD_COST + TrapKind::Mine.sell_value() + TrapKind::Pit.sell_value();
    assert_eq!(battle.scrap, scrap);
    assert_eq!(battle.trap_capacity_used(), 3);
    assert_eq!(battle.traps[0].pos, fire);
    assert_eq!(battle.traps[1].pos, shock);
    assert!(!battle.can_place_trap(TrapKind::Mine, mine));
    assert!(!battle.can_place_trap(TrapKind::Pit, pit));

    battle.dig_moat();
    let scrap =
        scrap - Battle::MOAT_COST + TrapKind::Fire.sell_value() + TrapKind::Shock.sell_value();
    assert_eq!(battle.scrap, scrap);
    assert_eq!(battle.trap_capacity_used(), 1);
    assert_eq!(battle.traps[0].pos, clear);
    assert!(!battle.can_place_trap(TrapKind::Fire, fire));
    assert!(!battle.can_place_trap(TrapKind::Shock, shock));
    assert_eq!((battle.ammo, battle.fuel), supplies);

    battle.build_fence();
    battle.dig_moat();
    assert_eq!(battle.scrap, scrap);
}

#[test]
fn perimeter_construction_checks_barrier_ends_and_refunds_per_segment() {
    let mut battle = Battle::new(true);
    let start = Vec2::Y * (MOAT_INNER - 29.);
    let end = start - Vec2::Y * 72.;
    assert!(battle.place_barrier_line(TrapKind::Stakes, start, end));
    assert_eq!(battle.traps.len(), 2);
    let clear = battle.traps[1].id;
    let scrap = battle.scrap;
    battle.dig_moat();
    assert_eq!(battle.traps.len(), 1);
    assert_eq!(battle.traps[0].id, clear);
    assert_eq!(
        battle.scrap,
        scrap - Battle::MOAT_COST + TrapKind::Stakes.barrier_segment_cost() / 2
    );
}

#[test]
fn unaffordable_perimeter_construction_leaves_traps_in_place() {
    let mut battle = Battle::new(true);
    assert!(battle.place_trap(TrapKind::Mine, Vec2::Y * FENCE));
    assert!(battle.place_trap(TrapKind::Mine, Vec2::Y * MOAT_INNER));
    battle.scrap = Battle::FENCE_BUILD_COST - 1;
    battle.sounds.clear();
    battle.build_fence();
    battle.dig_moat();
    assert_eq!(battle.scrap, Battle::FENCE_BUILD_COST - 1);
    assert_eq!(battle.traps.len(), 2);
    assert!(battle.sounds.is_empty());
}

#[test]
fn traps_keep_gate_and_moat_bridge_approaches_clear() {
    let on_route = |edge: f32| Vec2::new(GATE_POS.x, -edge);
    for kind in [
        TrapKind::Mine,
        TrapKind::Pit,
        TrapKind::Fire,
        TrapKind::Stakes,
        TrapKind::Shock,
        TrapKind::MetalBarrier,
    ] {
        let mut battle = Battle::new(true);
        battle.scrap = 1_000;
        if kind == TrapKind::MetalBarrier {
            battle.mark_researched(Research::MetalBarriers);
        }
        let radius = kind.footprint();
        let gate = on_route(FORT + 60.);
        let overlap = gate - Vec2::X * (WALL_TILE_WIDTH * 0.5 + radius - 1.);
        assert!(!battle.can_place_trap(kind, gate), "{}", kind.name());
        assert!(!battle.can_place_trap(kind, overlap), "{}", kind.name());

        let fence = on_route(FENCE + 56.);
        assert!(battle.place_trap(kind, fence), "{}", kind.name());
        battle.build_fence();
        assert!(battle.traps.is_empty());
        assert!(!battle.can_place_trap(kind, fence), "{}", kind.name());

        let outer_bank = on_route(MOAT_OUTER + 48.);
        assert!(battle.place_trap(kind, outer_bank), "{}", kind.name());
        battle.dig_moat();
        let supplies = (battle.scrap, battle.ammo, battle.fuel);
        for pos in [
            on_route(MOAT_INNER - 48.),
            on_route((MOAT_INNER + MOAT_OUTER) * 0.5),
            outer_bank,
        ] {
            assert!(
                !battle.can_place_trap(kind, pos),
                "{} at {pos}",
                kind.name()
            );
            assert!(!battle.place_trap(kind, pos), "{} at {pos}", kind.name());
        }
        assert!(battle.traps.is_empty());
        assert_eq!((battle.scrap, battle.ammo, battle.fuel), supplies);

        let beside_bridge = outer_bank - Vec2::X * (WALL_TILE_WIDTH * 0.5 + radius + 1.);
        let past_approach = on_route(MOAT_OUTER + JEEP_SIZE.y + radius + 1.);
        assert!(
            battle.can_place_trap(kind, past_approach),
            "{}",
            kind.name()
        );
        assert!(battle.place_trap(kind, beside_bridge), "{}", kind.name());
    }
}

#[test]
fn land_mines_require_clear_daytime_ground_and_detonate_once() {
    let mut battle = Battle::new(true);
    let pos = Vec2::new(0., FORT + 66.);
    let ammo = battle.ammo;
    assert!(!battle.place_trap(TrapKind::Mine, Vec2::ZERO));
    assert!(battle.place_trap(TrapKind::Mine, pos));
    assert_eq!(battle.traps[0].charges, 1);
    assert_eq!(battle.ammo, ammo - TrapKind::Mine.cost()[1]);
    assert!(!battle.place_trap(TrapKind::Pit, pos));
    battle.start_night();
    assert!(!battle.place_trap(TrapKind::Fire, Vec2::new(0., -FORT - 70.)));
    battle.spawn_enemy(Kind::RedScorpion, false, pos, EnemyState::Advance);
    let blast_edge = pos + Vec2::X * MINE_BLAST_RADIUS;
    battle.spawn_enemy(Kind::RhinoBeetle, false, blast_edge, EnemyState::Advance);
    let scrap = battle.scrap;
    battle.defenses(1. / 60.);
    assert!(battle.traps.is_empty());
    assert_eq!(battle.kills, 1);
    let bystander = &battle.enemies[1];
    let damage = bystander.max_life - bystander.life;
    let armor = bystander
        .kind
        .damage_multiplier(DamageKind::Explosive, false);
    assert!((damage - 1200. * armor).abs() < 0.01);
    assert_eq!(battle.scrap, scrap);
}

#[test]
fn rearming_traps_hold_charges_through_a_night_of_constant_pressure() {
    let pos = Vec2::Y * (FORT + 66.);
    for (kind, uses_after_night) in [(TrapKind::Fire, 7), (TrapKind::Shock, 10)] {
        let mut battle = Battle::new(true);
        assert!(battle.place_trap(kind, pos));
        battle.start_night();
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        battle.enemies[0].life = 10_000.;
        for _ in 0..(NIGHT_DURATION * 4.) as u32 {
            battle.defenses(0.25);
        }
        assert_eq!(battle.traps[0].charges, uses_after_night, "{}", kind.name());

        // A trap still expires on its last activation.
        battle.traps[0].charges = 1;
        battle.defenses(kind.rearm_time());
        assert!(battle.traps.is_empty(), "{}", kind.name());
    }
}

#[test]
fn pits_catch_each_ground_enemy_once_without_rearming_or_trigger_settings() {
    use orders::FortOrder;

    let mut battle = Battle::new(true);
    let pos = Vec2::Y * (FORT + 66.);
    assert!(battle.place_trap(TrapKind::Pit, pos));
    assert_eq!(battle.trap_trigger(TrapKind::Pit), None);
    assert!(!battle.issue_fort(FortOrder::TrapTrigger(TrapKind::Pit, TrapTrigger::Never)));
    assert_eq!(TrapKind::Pit.rearm_time(), 0.);
    battle.start_night();
    battle.traps[0].cooldown = 5.; // A pit in an older save could still be rearming.
    for (kind, boss) in [
        (Kind::RhinoBeetle, true),
        (Kind::CrownTarantula, false),
        (Kind::FireWasp, false),
        (Kind::DustMite, false),
        (Kind::RootGrub, false),
        (Kind::StagBeetle, false),
    ] {
        battle.spawn_enemy(kind, boss, pos, EnemyState::Advance);
        battle.enemies.last_mut().unwrap().life = 100.;
    }
    battle.defenses(0.01);
    assert_eq!(battle.traps[0].charges, 24);
    for enemy in &battle.enemies[..3] {
        assert_eq!((enemy.life, enemy.slow), (100., 0.));
    }
    for enemy in &battle.enemies[3..] {
        assert_eq!(
            (enemy.life, enemy.slow),
            (100. - PIT_DAMAGE, PIT_SLOW_DURATION)
        );
    }

    battle.spawn_enemy(Kind::RootGrub, false, pos, EnemyState::Advance);
    battle.defenses(0.01);
    assert_eq!(battle.traps[0].charges, 22);
    let saved = ron::to_string(&battle).unwrap();
    let mut battle: Battle = ron::from_str(&saved).unwrap();
    battle.defenses(10.);
    assert_eq!(battle.traps[0].charges, 22);
}

#[test]
fn pit_capacity_is_shared_by_size_and_the_last_points_still_catch_smaller_enemies() {
    let pos = Vec2::Y * (FORT + 66.);
    for (kind, limit) in [
        (Kind::DustMite, 30),
        (Kind::RootGrub, 15),
        (Kind::StagBeetle, 10),
    ] {
        let mut battle = Battle::new(true);
        assert!(battle.place_trap(TrapKind::Pit, pos));
        battle.start_night();
        for _ in 0..=limit {
            battle.spawn_enemy(kind, false, pos, EnemyState::Advance);
        }
        battle.defenses(0.01);
        assert!(battle.traps.is_empty());
        assert!(battle.enemies[..limit].iter().all(|enemy| enemy.slow > 0.));
        assert_eq!(battle.enemies[limit].slow, 0.);
    }

    let mut battle = Battle::new(true);
    assert!(battle.place_trap(TrapKind::Pit, pos));
    battle.start_night();
    battle.traps[0].charges = 2;
    for kind in [
        Kind::StagBeetle,
        Kind::DustMite,
        Kind::RootGrub,
        Kind::DustMite,
    ] {
        battle.spawn_enemy(kind, false, pos, EnemyState::Advance);
    }
    battle.defenses(0.01);
    assert!(battle.traps.is_empty());
    assert_eq!(battle.enemies[0].slow, 0.);
    assert!(battle.enemies[1].slow > 0.);
    assert_eq!(battle.enemies[2].slow, 0.);
    assert!(battle.enemies[3].slow > 0.);
}

#[test]
fn adjustable_traps_wait_for_enemies_at_or_above_the_selected_size() {
    use orders::FortOrder;

    let pos = Vec2::Y * (FORT + 66.);
    for trap in TrapKind::WITH_TRIGGER_OPTIONS {
        for (kind, boss, size) in [
            (Kind::DustMite, false, EnemySize::Tiny),
            (Kind::RootGrub, false, EnemySize::Small),
            (Kind::StagBeetle, false, EnemySize::Medium),
            (Kind::RhinoBeetle, true, EnemySize::Large),
            (Kind::CrownTarantula, true, EnemySize::Huge),
        ] {
            assert_eq!(kind.size_class(boss), size);
            if size == EnemySize::Huge {
                assert_eq!(kind.size_class(false), EnemySize::Huge);
                assert!(kind.size(boss) >= kind.size(false) * 1.4);
            }
            for trigger in TrapTrigger::ALL {
                let mut battle = Battle::new(true);
                assert!(battle.place_trap(trap, pos));
                assert!(battle.issue_fort(FortOrder::TrapTrigger(trap, trigger)));
                battle.start_night();
                battle.spawn_enemy(
                    Kind::DustMite,
                    false,
                    pos + Vec2::X * 50.,
                    EnemyState::Advance,
                );
                battle.spawn_enemy(kind, boss, pos, EnemyState::Advance);
                let bystander_health = battle.enemies[0].life;
                battle.defenses(1. / 60.);

                let activated = matches!(trigger, TrapTrigger::AtLeast(minimum) if size >= minimum);
                let charges = battle.traps.first().map_or(0, |placed| placed.charges);
                assert_eq!(
                    charges,
                    trap.charges() - u8::from(activated),
                    "{}, {kind:?}, {trigger:?}",
                    trap.name()
                );
                let bystander = &battle.enemies[0];
                let affected = match trap {
                    TrapKind::Fire => bystander.burn > 0.,
                    TrapKind::Mine | TrapKind::Shock => bystander.life < bystander_health,
                    _ => unreachable!(),
                };
                assert_eq!(affected, activated);
            }
        }
    }
}

#[test]
fn pits_slow_and_fire_traps_burn_their_targets() {
    let mut battle = Battle::new(true);
    battle.mine_trigger = TrapTrigger::Never;
    let pit = Vec2::new(0., FORT + 66.);
    let fire = Vec2::new(0., -FORT - 66.);
    assert!(battle.place_trap(TrapKind::Pit, pit));
    assert!(battle.place_trap(TrapKind::Fire, fire));
    battle.start_night();
    for pos in [pit, fire] {
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
    }
    battle.defenses(1. / 60.);
    assert!(battle.enemies[0].slow > 0.);
    assert!(battle.enemies[1].burn > 0.);
    assert_eq!(battle.traps.len(), 2);
    assert_eq!(battle.traps[0].charges, 28);
    assert_eq!(battle.traps[1].charges, 11);
    let burn_area = battle
        .effects
        .iter()
        .find(|fx| matches!(fx.kind, FxKind::TrapFire))
        .expect("fire trap created a burn area");
    assert_eq!(burn_area.life, 6.);
}

#[test]
fn barrier_lines_snap_connect_and_charge_only_for_successful_builds() {
    use orders::FortOrder;

    let mut battle = Battle::new(true);
    battle.scrap = 100;
    let start = Vec2::new(-48., FORT + 66.);
    let end = start + Vec2::new(70., 64.);
    let kind = TrapKind::Stakes;
    let preview = battle.barrier_line(kind, start, end).unwrap();
    assert_eq!(preview.segments.len(), 2);
    assert_eq!(preview.scrap, 16);
    assert!(preview.status == BarrierLineStatus::Clear);
    assert_eq!(preview.segments[0].angle, std::f32::consts::FRAC_PI_4);
    assert!(battle.issue_fort(FortOrder::PlaceBarrierLine(kind, start, end)));
    assert_eq!(battle.trap_capacity_used(), 1);
    assert_eq!(battle.scrap, 84);
    let join = battle.traps[1].barrier_segment().unwrap().ends()[1];
    assert_eq!(battle.barrier_start(join + Vec2::Y * 5.), join);
    assert!(!battle.place_barrier_line(TrapKind::MetalBarrier, join, join + Vec2::X * 48.));
    let stone = TrapKind::StoneBarrier;
    let end = join + Vec2::X * 48.;
    assert!(matches!(
        battle.research_blocker(Research::StoneBarriers),
        Some(ResearchBlocker::Prerequisite(Research::MetalBarriers))
    ));
    battle.mark_researched(Research::MetalBarriers);
    assert!(matches!(
        battle.barrier_build_blocker(stone),
        Some(EngineeringBlocker::Research(Research::StoneBarriers))
    ));
    assert!(!battle.issue_fort(FortOrder::PlaceTrap(stone, -start)));
    assert!(!battle.issue_fort(FortOrder::PlaceBarrierLine(stone, join, end)));
    assert_eq!(battle.scrap, 84);
    battle.scrap += Research::StoneBarriers.spec().scrap;
    battle.research_points = 100;
    battle.complete_research(Research::StoneBarriers);
    assert!(battle.can_build_trap(stone));
    assert!(battle.issue_fort(FortOrder::PlaceBarrierLine(stone, join, end)));
    assert_eq!(battle.traps[2].barrier_health(), 325.);
    assert_eq!(
        battle
            .barrier_sale(battle.traps[0].id, battle.traps[2].id)
            .unwrap()
            .ids
            .len(),
        3
    );

    let funds = battle.scrap;
    let first_end = battle.traps[0].barrier_segment().unwrap().ends()[0];
    assert!(!battle.place_barrier_line(kind, join, first_end));
    assert!(!battle.place_barrier_line(kind, Vec2::Y * (FORT + 110.), Vec2::ZERO));
    assert!(!battle.place_barrier_line(kind, start, Vec2::splat(f32::NAN)));
    assert_eq!(battle.traps.len(), 3);
    assert_eq!(battle.scrap, funds);

    let restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    assert!(restored.traps[0].kind == kind);
    assert_eq!(
        restored.traps[0].barrier_angle,
        Some(preview.segments[0].angle)
    );
    assert_eq!(restored.trap_capacity_used(), 2);
    let id = battle.traps[0].id;
    assert!(battle.sell_trap(id));
    assert_eq!(battle.scrap, funds + 4);
    assert_eq!(battle.trap_capacity_used(), 2);
    let id = battle.traps[0].id;
    assert!(battle.sell_trap(id));
    assert_eq!(battle.trap_capacity_used(), 1);
}

#[test]
fn selling_a_barrier_range_at_capacity_refunds_only_the_selected_barriers() {
    let mut battle = Battle::new(true);
    battle.scrap = 500;
    battle.mark_researched(Research::MetalBarriers);
    battle.mark_researched(Research::StoneBarriers);
    let metal = TrapKind::MetalBarrier;
    let stone = TrapKind::StoneBarrier;
    assert!(metal.barrier_segment_cost() < stone.barrier_segment_cost());
    assert!(metal.cost()[0] < stone.cost()[0]);
    let y = FORT + 66.;
    assert!(battle.place_trap(TrapKind::Mine, Vec2::new(0., y)));
    let mine = battle.traps[0].id;
    assert!(battle.place_barrier_line(metal, Vec2::new(-144., y), Vec2::new(-10., y)));
    assert!(battle.place_barrier_line(stone, Vec2::new(48., y), Vec2::new(128., y)));
    let outside = Vec2::new(0., y + 90.);
    assert!(battle.place_barrier_line(stone, outside, outside));
    let outside_id = battle.traps.last().unwrap().id;
    while battle.trap_capacity_used() < battle.trap_limit() {
        battle.push_trap(TrapKind::Mine, Vec2::Y * FIELD, None);
    }
    let capacity = battle.trap_limit();
    battle.scrap = 0;
    assert!(matches!(
        battle.barrier_build_blocker(metal),
        Some(EngineeringBlocker::AtLimit)
    ));
    let start = battle.barrier_at(Vec2::new(-144., y + 10.)).unwrap();
    let end = battle.barrier_at(Vec2::new(96., y - 10.)).unwrap();
    assert!(battle.barrier_sale(start, outside_id).is_none());
    let sale = battle.barrier_sale(end, start).unwrap();
    assert_eq!(
        sale.ids,
        battle.traps[1..6]
            .iter()
            .rev()
            .map(|trap| trap.id)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        sale.scrap,
        3 * metal.barrier_segment_cost() / 2 + stone.barrier_segment_cost()
    );
    let order = orders::FortOrder::SellBarriers(end, start);
    battle.sounds.clear();
    assert!(battle.issue_fort(order));
    assert!(matches!(battle.sounds.as_slice(), [Sound::Sale]));
    assert_eq!(battle.scrap, sale.scrap);
    assert_eq!(battle.trap_capacity_used(), capacity - 3);
    assert!(sale.ids.iter().all(|&id| battle.trap(id).is_none()));
    assert!(battle.trap(mine).is_some());
    assert!(battle.trap(outside_id).is_some());
    assert!(!battle.issue_fort(order));
    assert!(matches!(battle.sounds.as_slice(), [Sound::Sale]));
    assert_eq!(battle.scrap, sale.scrap);

    battle.start_night();
    assert!(!battle.issue_fort(orders::FortOrder::SellBarriers(outside_id, outside_id)));
    assert!(battle.trap(outside_id).is_some());
}

#[test]
fn barrier_lines_share_trap_capacity_in_whole_slots() {
    let mut battle = Battle::new(true);
    battle.scrap = 100;
    for _ in 0..battle.trap_limit() - 1 {
        battle.push_trap(TrapKind::Mine, Vec2::Y * FIELD, None);
    }
    let start = Vec2::new(-48., FORT + 66.);
    assert!(battle.place_barrier_line(TrapKind::Stakes, start, start + Vec2::X * 48.));
    assert!(!battle.can_build_trap(TrapKind::Mine));
    let start = start + Vec2::Y * 72.;
    assert!(!battle.place_barrier_line(TrapKind::Stakes, start, start + Vec2::X * 96.));
    assert!(!battle.place_barrier_line(TrapKind::Stakes, start, start));
    assert_eq!(battle.trap_capacity_used(), battle.trap_limit());
}

#[test]
fn barrier_routes_turn_and_skip_only_the_segments_that_overlap_traps() {
    let kind = TrapKind::Stakes;
    let mut battle = Battle::new(true);
    battle.scrap = 500;
    let y = FORT + 66.;
    assert!(battle.place_trap(TrapKind::Mine, Vec2::new(0., y)));
    let start = Vec2::new(-144., y);
    let end = Vec2::new(10., y);
    let line = battle.barrier_line(kind, start, end).unwrap();
    assert!(line.status == BarrierLineStatus::Clear);
    assert_eq!(line.segments.len(), 3);
    assert_eq!(line.slots, 2);
    assert_eq!(line.scrap, 3 * kind.barrier_segment_cost());
    let funds = battle.scrap;
    assert!(battle.place_barrier_line(kind, start, end));
    assert_eq!(battle.scrap, funds - line.scrap);
    assert_eq!(battle.trap_capacity_used(), 3);
    assert!(battle.traps[0].kind == TrapKind::Mine);

    let battle = Battle::new(true);
    let start = Vec2::new(-170., y);
    let end = start + Vec2::new(168., 96.);
    let line = battle.barrier_line(kind, start, end).unwrap();
    assert!(line.status == BarrierLineStatus::Clear);
    assert!(
        line.segments
            .windows(2)
            .any(|pair| pair[0].angle != pair[1].angle)
    );
    for pair in line.segments.windows(2) {
        assert!(pair[0].ends()[1].abs_diff_eq(pair[1].ends()[0], 0.01));
    }

    // The north field mount is centered at (140, 414) along the direct route.
    let start = Vec2::new(56., 414.);
    let end = Vec2::new(224., 414.);
    let line = battle.barrier_line(kind, start, end).unwrap();
    assert!(line.status == BarrierLineStatus::Clear);
    assert!(
        line.segments
            .iter()
            .any(|segment| (segment.pos.y - start.y).abs() >= 24.)
    );
    assert!(line.segments.last().unwrap().ends()[1].abs_diff_eq(end, 0.01));
}

#[test]
fn barriers_fit_between_the_fence_and_moat_in_both_directions() {
    for kind in TrapKind::BARRIERS {
        for (from, to) in [(FENCE, MOAT_INNER), (MOAT_INNER, FENCE)] {
            let mut battle = Battle::new(true);
            battle.scrap = 500;
            battle.mark_researched(Research::MetalBarriers);
            battle.mark_researched(Research::StoneBarriers);
            battle.build_fence();
            battle.dig_moat();
            let start = Vec2::X * from;
            let end = Vec2::X * to;
            let line = battle.barrier_line(kind, start, end).unwrap();
            assert!(line.status == BarrierLineStatus::Clear);
            assert_eq!(line.segments.len(), 2);
            assert_eq!(line.slots, 1);
            let first = line.segments.first().unwrap().ends()[0].x;
            let last = line.segments.last().unwrap().ends()[1].x;
            assert!((FENCE + 10. ..FENCE + 18.).contains(&first.min(last)));
            assert!((MOAT_INNER - 12. ..MOAT_INNER - 4.).contains(&first.max(last)));
            for pair in line.segments.windows(2) {
                assert!(pair[0].ends()[1].abs_diff_eq(pair[1].ends()[0], 0.01));
            }
            let scrap = battle.scrap;
            assert!(battle.place_barrier_line(kind, start, end));
            assert_eq!(battle.scrap, scrap - line.scrap);
            assert_eq!(battle.trap_capacity_used(), line.slots);
            assert_eq!(battle.traps.len(), line.segments.len());
            for (trap, segment) in battle.traps.iter().zip(line.segments) {
                assert_eq!(trap.barrier_segment().unwrap().ends(), segment.ends());
            }
        }
    }
}

#[test]
fn a_barrier_can_extend_from_an_existing_joint_to_either_edge() {
    let mut battle = Battle::new(true);
    battle.build_fence();
    battle.dig_moat();
    let center = Vec2::X * ((FENCE + MOAT_INNER) * 0.5);
    let kind = TrapKind::Stakes;
    assert!(battle.place_barrier_line(kind, center, center + Vec2::X * 30.));
    let [left, right] = battle.traps[0].barrier_segment().unwrap().ends();
    for (joint, target) in [(left, FENCE), (right, MOAT_INNER)] {
        assert!(battle.place_barrier_line(kind, joint, Vec2::X * target));
        let segment = battle.traps.last().unwrap().barrier_segment().unwrap();
        assert!(segment.ends()[0].abs_diff_eq(joint, 0.01));
        assert!(segment.length < 48.);
    }
    let left = battle.traps[1].barrier_segment().unwrap().ends()[1].x;
    let right = battle.traps[2].barrier_segment().unwrap().ends()[1].x;
    assert!((FENCE + 10. ..FENCE + 18.).contains(&left));
    assert!((MOAT_INNER - 12. ..MOAT_INNER - 4.).contains(&right));
}

#[test]
fn barriers_near_the_perimeter_stay_on_dry_ground_and_off_the_bridge() {
    let kind = TrapKind::Stakes;
    let mut battle = Battle::new(true);
    battle.scrap = 500;
    let fence = Vec2::Y * (FENCE + 24.);
    let bank = Vec2::Y * (MOAT_OUTER + 18.);
    assert!(battle.place_barrier_line(kind, fence, fence));
    assert!(battle.place_barrier_line(kind, bank, bank));
    battle.build_fence();
    battle.dig_moat();
    assert_eq!(battle.traps.len(), 2);
    for pos in [Vec2::Y * FENCE, Vec2::Y * MOAT_INNER, Vec2::Y * MOAT_OUTER] {
        assert!(!battle.place_barrier_line(kind, pos, pos));
    }
    let bridge = Vec2::new(GATE_POS.x, -MOAT_OUTER - 40.);
    assert!(!battle.place_barrier_line(kind, bridge, bridge));
    assert!(!battle.place_barrier_line(kind, Vec2::X * (FENCE - 60.), Vec2::X * (FENCE + 60.)));
    assert!(!battle.place_barrier_line(
        kind,
        Vec2::X * (MOAT_INNER - 60.),
        Vec2::X * (MOAT_OUTER + 60.)
    ));
}

#[test]
fn cropped_barriers_leave_a_walkable_gap_over_a_shock_trap() {
    let mut battle = Battle::new(true);
    battle.scrap = 500;
    let kind = TrapKind::Stakes;
    let y = FORT + 66.;
    let shock = Vec2::new(14., y);
    assert!(battle.place_trap(TrapKind::Shock, shock));
    let start = Vec2::new(-144., y);
    let end = Vec2::new(144., y);
    let preview = battle.barrier_line(kind, start, end).unwrap();
    assert!(preview.status == BarrierLineStatus::Clear);

    let (left, right) = preview
        .segments
        .windows(2)
        .find(|pair| pair[0].pos.x < shock.x && pair[1].pos.x > shock.x)
        .map(|pair| (pair[0], pair[1]))
        .unwrap();
    assert!(left.length < 48. && right.length < 48.);
    let clearance = TrapKind::Shock.footprint();
    let left_gap = shock.x - left.ends()[1].x;
    let right_gap = right.ends()[0].x - shock.x;
    for gap in [left_gap, right_gap] {
        assert!((clearance..clearance + 1.).contains(&gap));
    }
    let funds = battle.scrap;
    assert!(battle.place_barrier_line(kind, start, end));
    assert_eq!(battle.scrap, funds - preview.scrap);
    let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    assert!(
        battle
            .traps
            .iter()
            .filter_map(Trap::barrier_segment)
            .any(|segment| segment.length == left.length)
    );

    let charges = battle.traps[0].charges;
    battle.start_night();
    battle.spawn_enemy(
        Kind::RedScorpion,
        false,
        shock + Vec2::new(27., 64.),
        EnemyState::Advance,
    );
    for _ in 0..160 {
        battle.move_enemies(0.05);
        battle.defenses(0.05);
        if battle.enemies[0].pos.y < y - 10. {
            break;
        }
    }
    let crossing = battle.enemies[0].pos;
    assert!(
        crossing.y < y - 10. && (crossing.x - shock.x).abs() < clearance,
        "{crossing:?}"
    );
    assert!(battle.traps[0].charges < charges);
    assert!(battle.traps[1..].iter().all(|trap| trap.condition() == 1.));
}

#[test]
fn brood_take_short_barrier_detours_and_attack_long_or_forced_blocks() {
    use crate::hive::{BarrierTactic, Order, Side};

    for (half_width, tactic, attacks) in [
        (72., BarrierTactic::Detour, false),
        (288., BarrierTactic::Detour, true),
        (72., BarrierTactic::Break, true),
    ] {
        let mut battle = Battle::new(true);
        battle.scrap = 1000;
        battle.mark_researched(Research::StoneBarriers);
        let y = FORT + 95.;
        assert!(battle.place_barrier_line(
            TrapKind::StoneBarrier,
            Vec2::new(-half_width, y),
            Vec2::new(half_width, y),
        ));
        battle.enable_siege(Side::Hive);
        battle.start_night();
        if tactic == BarrierTactic::Break {
            let charges = battle.hive.as_ref().unwrap().charges;
            assert!(battle.issue(orders::PlayerOrder::Hive(Order::BarrierTactic(tactic))));
            assert_eq!(battle.hive.as_ref().unwrap().charges, charges);
        }
        battle.spawn_enemy(
            Kind::RedScorpion,
            false,
            Vec2::Y * (y + 60.),
            EnemyState::Advance,
        );
        let mut attacked = false;
        for _ in 0..220 {
            battle.move_enemies(0.05);
            if matches!(
                battle.enemies[0].state,
                EnemyState::Attack {
                    barrier: Barrier::Stakes(_),
                    ..
                }
            ) {
                attacked = true;
                break;
            }
            if battle.enemies[0].pos.y < y - 25. {
                break;
            }
        }
        assert_eq!(attacked, attacks, "{half_width} {tactic:?}");
        if !attacks {
            assert!(
                battle.enemies[0].pos.y < y - 25.,
                "{:?}",
                battle.enemies[0].pos
            );
            let left = battle
                .traps
                .first()
                .unwrap()
                .barrier_segment()
                .unwrap()
                .ends()[0]
                .x;
            let right = battle
                .traps
                .last()
                .unwrap()
                .barrier_segment()
                .unwrap()
                .ends()[1]
                .x;
            let x = battle.enemies[0].pos.x;
            assert!(x < left || x > right);
            assert!(battle.traps.iter().all(|trap| trap.condition() == 1.));
        }
    }
}

#[test]
fn stakes_stop_enemies_until_they_break_and_shock_traps_still_trigger() {
    let mut battle = Battle::new(true);
    let stakes = Vec2::new(0., FORT + 66.);
    let shock = -stakes;
    assert!(battle.place_trap(TrapKind::Stakes, stakes));
    assert!(!battle.can_place_trap(TrapKind::Stakes, stakes + Vec2::X * 55.));
    assert!(!battle.can_place_trap(TrapKind::Mine, Vec2::Y * battle.sight_range()));
    assert!(battle.place_trap(TrapKind::Shock, shock));
    battle.start_night();
    for pos in [stakes + Vec2::Y * 58., shock, shock + Vec2::X * 50.] {
        battle.spawn_enemy(Kind::RedScorpion, false, pos, EnemyState::Advance);
    }
    battle.defenses(1. / 60.);
    assert_eq!(battle.enemies[0].life, battle.enemies[0].max_life);
    assert!(battle.enemies[1..].iter().all(|enemy| enemy.slow > 0.));
    assert_eq!(battle.traps[1].charges, 19);
    let trap = battle.traps[0].id;

    for _ in 0..120 {
        battle.move_enemies(0.05);
        if matches!(battle.enemies[0].state, EnemyState::Attack { barrier: Barrier::Stakes(id), .. } if id == trap)
        {
            break;
        }
    }
    assert!(
        matches!(battle.enemies[0].state, EnemyState::Attack { barrier: Barrier::Stakes(id), .. } if id == trap)
    );
    let blocked = battle.enemies[0].pos;
    battle.move_enemies(0.05);
    assert_eq!(battle.enemies[0].pos, blocked);
    for _ in 0..900 {
        battle.move_enemies(0.05);
        if !battle.traps.iter().any(|entry| entry.id == trap) {
            break;
        }
    }
    assert!(!battle.traps.iter().any(|entry| entry.id == trap));
    battle.move_enemies(0.05);
    assert!(battle.enemies[0].pos.y < blocked.y);
}

#[test]
fn spring_crickets_clear_wooden_stakes_and_metal_barriers_stop_them() {
    for (brood, kind, jumps) in [
        (Kind::SpringCricket, TrapKind::Stakes, true),
        (Kind::SpringCricket, TrapKind::MetalBarrier, false),
    ] {
        let mut battle = Battle::new(true);
        if kind == TrapKind::MetalBarrier {
            battle.research_upgrades.push(Research::MetalBarriers);
        }
        let stakes = Vec2::Y * (FORT + 66.);
        assert!(battle.place_trap(kind, stakes));
        battle.start_night();
        let start = stakes + Vec2::Y * 65.;
        battle.spawn_enemy(brood, false, start, EnemyState::Advance);
        for _ in 0..35 {
            battle.move_enemies(0.05);
            let state = battle.enemies[0].state;
            if matches!(state, EnemyState::Leap(_))
                || (!jumps && matches!(state, EnemyState::Attack { .. }))
            {
                break;
            }
        }
        if jumps {
            assert!(matches!(battle.enemies[0].state, EnemyState::Leap(_)));
            battle.move_enemies(EnemyLeap::DURATION);
            assert!(matches!(battle.enemies[0].state, EnemyState::Advance));
            assert!((FORT..stakes.y).contains(&battle.enemies[0].pos.y));
        } else {
            assert!(matches!(
                battle.enemies[0].state,
                EnemyState::Attack {
                    barrier: Barrier::Stakes(_),
                    ..
                }
            ));
        }
        assert_eq!(battle.traps[0].condition(), 1.);
    }
}

#[test]
fn metal_barrier_research_replaces_all_stakes_for_free_and_preserves_condition() {
    let mut battle = Battle::new(true);
    battle.scrap = 1_000;
    battle.research_points = 100;
    let stakes = Vec2::new(0., FORT + 66.);
    let new_barrier = -stakes;
    assert!(battle.place_trap(TrapKind::Stakes, stakes));
    assert!(battle.place_trap(TrapKind::Stakes, stakes + Vec2::X * 86.));
    assert!(battle.place_trap(TrapKind::Mine, stakes - Vec2::X * 86.));
    let id = battle.traps[0].id;
    // Older stakes used charges to track damage.
    battle.traps[0].barrier_health = None;
    battle.traps[0].charges = 2;
    assert_eq!(battle.traps[0].condition(), 0.5);
    let defenses = [
        Research::SonicSpeakerDesign,
        Research::TrapCapacity,
        Research::MetalBarriers,
    ];
    for project in defenses {
        assert!(matches!(
            battle.research_blocker(project),
            Some(ResearchBlocker::Prerequisite(Research::SalvageSorting))
        ));
    }
    assert!(!battle.place_trap(TrapKind::MetalBarrier, new_barrier));

    for project in [Research::WorkshopMethods, Research::SalvageSorting] {
        assert!(battle.can_research(project));
        battle.complete_research(project);
    }
    for project in defenses {
        assert!(battle.can_research(project));
    }
    battle.scrap = Research::MetalBarriers.spec().scrap;
    battle.complete_research(Research::MetalBarriers);
    assert!(battle.researched(Research::MetalBarriers));
    assert_eq!(battle.trap_limit(), 20);
    assert_eq!(battle.scrap, 0);
    let barrier = &battle.traps[0];
    assert_eq!(barrier.id, id);
    assert_eq!(barrier.pos, stakes);
    assert_eq!(barrier.condition(), 0.5);
    assert!(barrier.kind == TrapKind::MetalBarrier);
    assert!(battle.traps[1].kind == TrapKind::MetalBarrier);
    assert_eq!(battle.traps[1].condition(), 1.);
    assert!(battle.traps[2].kind == TrapKind::Mine);

    battle.scrap = TrapKind::Stakes.cost()[0];
    assert!(!battle.place_trap(TrapKind::Stakes, new_barrier));
    battle.scrap = TrapKind::MetalBarrier.cost()[0];
    assert!(battle.place_trap(TrapKind::Stakes, new_barrier));
    assert_eq!(battle.scrap, 0);
    assert!(battle.traps[3].kind == TrapKind::MetalBarrier);
    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    assert!(restored.researched(Research::MetalBarriers));
    assert!(restored.traps[0].kind == TrapKind::MetalBarrier);
    assert_eq!(
        restored.traps[0].barrier_health(),
        METAL_BARRIER_HEALTH * 0.5
    );
    assert_eq!(restored.traps[3].barrier_health(), METAL_BARRIER_HEALTH);

    assert!(battle.sell_trap(id));
    assert_eq!(battle.scrap, TrapKind::MetalBarrier.sell_value());
    assert!(battle.scrap <= TrapKind::Stakes.cost()[0]);

    restored.start_night();
    restored.spawn_enemy(
        Kind::RedScorpion,
        false,
        new_barrier - Vec2::Y * 58.,
        EnemyState::Advance,
    );
    for _ in 0..120 {
        restored.move_enemies(0.05);
        if restored.traps[3].condition() < 1. {
            break;
        }
    }
    assert!(restored.traps[3].condition() < 1.);
}

#[test]
fn every_route_rolls_its_duration_and_keeps_its_cost_with_or_without_a_jeep() {
    for (jeep, durations) in [
        (false, [1..=2, 2..=3, 3..=4]),
        (true, [1..=1, 1..=2, 2..=3]),
    ] {
        for ((route, days), cost) in
            Route::ALL
                .into_iter()
                .zip(durations)
                .zip([[18, 36], [45, 80], [95, 180]])
        {
            let spec = route.spec();
            assert_eq!([spec.ammo, spec.fuel], cost);
            let mut scheduled = std::collections::BTreeSet::new();
            for seed in 0..16 {
                let mut battle = Battle::new(true);
                battle.random = seed;
                battle.population += 1;
                battle.assign(Job::Expeditions, 0);
                if jeep {
                    battle.research_points = 3;
                    battle.complete_research(Research::Jeep);
                    assert!(battle.researched(Research::Jeep));
                }

                battle.fuel = spec.fuel - 1;
                assert_eq!(battle.quote_expedition(route), (false, spec.fuel));
                assert!(!battle.launch_expedition(route));

                battle.fuel += 1;
                assert_eq!(battle.quote_expedition(route), (true, spec.fuel));
                assert_eq!(battle.expedition_days(route), days);
                let (crew, ammo) = (battle.population, battle.ammo);
                assert!(battle.launch_expedition(route));
                let departure = battle.expeditions.routes[route as usize].as_ref().unwrap();
                assert_eq!(departure.jeep, jeep);
                assert_eq!(
                    departure.return_window(route, battle.night),
                    (battle.night + days.start(), battle.night + days.end())
                );
                scheduled.insert(departure.return_day - battle.night);
                assert_eq!(battle.population, crew - spec.crew);
                assert_eq!(battle.ammo, ammo - spec.ammo);
                assert_eq!(battle.fuel, 0);
            }
            assert_eq!(
                scheduled.into_iter().collect::<Vec<_>>(),
                days.collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn longer_expeditions_return_larger_hauls_and_survivor_groups() {
    for (route, multiplier, recruits) in [
        (Route::Scout, 1, 2),
        (Route::Convoy, 3, 5),
        (Route::Recon, 7, 15),
    ] {
        let mut battle = Battle::new(true);
        battle.population = 36;
        battle.fuel = 260;
        // All three crews return without casualties, find survivors, and roll the largest cache.
        battle.random = 0x0e1f_c49b_d63b_809e;
        let population = battle.population;
        assert!(battle.launch_expedition(route));
        let [ammo, fuel, scrap] = [battle.ammo, battle.fuel, battle.scrap];
        battle.night = battle.expeditions.routes[route as usize]
            .as_ref()
            .unwrap()
            .return_day;
        battle.resolve_expeditions();

        let [minimum, maximum] =
            [[36, 36, 24], [132, 84, 72]].map(|haul| haul.map(|amount| amount * multiplier));
        assert_eq!(route.supply_range(), [minimum, maximum]);
        let result = &battle.expeditions.returns[0];
        assert_eq!(result.resources, maximum);
        assert_eq!(result.ammo_spent, route.spec().ammo);
        assert_eq!(result.fuel_spent, Some(route.spec().fuel));
        assert_eq!(result.recruits, recruits);
        assert_eq!(battle.population, population + recruits);
        assert_eq!(
            [battle.ammo, battle.fuel, battle.scrap],
            [ammo + maximum[0], fuel + maximum[1], scrap + maximum[2]]
        );
    }
}

#[test]
fn an_expedition_from_an_older_save_reports_its_original_ammo_cost() {
    let mut battle = Battle::new(true);
    let route = Route::Convoy;
    let departure = ron::from_str("(return_day:2,crew:4,jeep:false,fuel_spent:Some(59))").unwrap();
    battle.expeditions.routes[route as usize] = Some(departure);
    battle.night = 2;
    battle.random = 0x0e1f_c49b_d63b_809e;
    battle.resolve_expeditions();

    let result = &battle.expeditions.returns[0];
    assert_eq!(result.ammo_spent, 34);
    assert_eq!(result.fuel_spent, Some(59));
}

#[test]
fn an_expedition_blocks_all_routes_until_it_returns() {
    for jeep in [false, true] {
        let mut battle = Battle::new(true);
        battle.population = 36;
        battle.fuel = 260;
        if jeep {
            battle.research_points = 3;
            battle.complete_research(Research::Jeep);
        }
        assert!(battle.launch_expedition(Route::Convoy));

        let return_day = battle.expeditions.routes[Route::Convoy as usize]
            .as_ref()
            .unwrap()
            .return_day;
        while battle.night < return_day {
            assert!(battle.expeditions.returns.is_empty());
            let resources = (battle.population, battle.ammo, battle.fuel);
            for route in Route::ALL {
                assert!(!battle.quote_expedition(route).0);
                assert!(!battle.launch_expedition(route));
            }
            assert_eq!(resources, (battle.population, battle.ammo, battle.fuel));
            battle.random = 0x9E3779B97F4A7C15;
            finish_quiet_night(&mut battle);
        }

        assert_eq!(battle.night, return_day);
        assert_eq!(battle.expeditions.returns.len(), 1);
        assert!(battle.expeditions.returns[0].route == Route::Convoy);
        assert!(battle.launch_expedition(Route::Recon));
    }
}

#[test]
fn scavengers_leave_the_queen_and_resolve_once_at_dawn_after_loading() {
    use crate::{
        combat::orders::PlayerOrder,
        hive::{Order, ScavengeRoute, Side, WorkerRole},
    };

    let mut battle = Battle::siege(Side::Hive);
    let send = PlayerOrder::Hive(Order::Scavenge(
        ScavengeRoute::RootHollows,
        Default::default(),
    ));
    assert!(!battle.issue(send));
    assert!(battle.issue(PlayerOrder::Hive(Order::Assign {
        chamber: WorkerRole::Essence as usize,
        workers: 0,
    })));
    assert!(battle.issue(send));
    let hive = battle.hive.as_ref().unwrap();
    let trip = hive.scavenging.unwrap();
    let (earliest, latest) = trip.return_window();
    assert!((earliest..=latest).contains(&trip.return_day));
    assert_eq!(hive.assigned(WorkerRole::Queen), 0);
    assert_eq!(hive.population(), 6);
    assert_eq!(hive.resources, [50, 22, 8]);
    assert!(!battle.issue(send));
    let bytes = crate::platform::save::encode_binary("Scavengers", &battle).unwrap();
    let mut battle = crate::platform::save::load_bytes(&bytes).unwrap();
    while battle.night < trip.return_day {
        assert_eq!(battle.hive.as_ref().unwrap().scavenging.unwrap().crew, 2);
        assert!(!battle.issue(send));
        finish_quiet_night(&mut battle);
    }
    let hive = battle.hive.as_ref().unwrap();
    let result = hive.last_scavenge.unwrap();
    assert_eq!(result.day, trip.return_day);
    assert_eq!(result.returned + result.lost, trip.crew);
    assert!(hive.scavenging.is_none());
    assert_eq!(hive.population(), 6 + result.returned);
    finish_quiet_night(&mut battle);
    assert_eq!(
        battle.hive.as_ref().unwrap().last_scavenge.unwrap().day,
        result.day
    );
}

#[test]
fn jeep_waits_for_dawn_then_parks_after_the_return_drive() {
    use crate::{
        outposts::expeditions::ExpeditionMovement,
        ui::{interface::Interface, scene::expedition::ExpeditionAnimation},
    };

    let mut battle = Battle::new(true);
    let mut ui = Interface::default();
    assert!(!ui.show_parked_jeep(&battle));

    battle.research_points = 3;
    battle.complete_research(Research::Jeep);
    assert!(ui.show_parked_jeep(&battle));
    assert!(battle.launch_expedition(Route::Scout));

    let departure = battle.expeditions.movements.pop().unwrap();
    assert!(matches!(
        departure,
        ExpeditionMovement::Departure {
            route: Route::Scout,
            jeep: true,
        }
    ));
    ui.expedition_animations
        .push_back(ExpeditionAnimation::new(departure));
    assert!(!ui.show_parked_jeep(&battle));
    ui.expedition_animations.pop_front();
    assert!(!ui.show_parked_jeep(&battle));

    // Older saves can have a scout marked due at dusk.
    battle.expeditions.routes[Route::Scout as usize]
        .as_mut()
        .unwrap()
        .return_day = battle.night;
    battle.random = 0x9E3779B97F4A7C15;
    battle.start_night();
    battle.tick(0.2);
    assert!(battle.hostiles() > 0);

    battle.time = battle.duration;
    battle.tick(1. / 60.);
    assert_eq!(battle.phase, Phase::Night);
    assert!(battle.expeditions.has_active());
    assert!(battle.expeditions.returns.is_empty());
    assert!(battle.expeditions.movements.is_empty());
    assert!(!ui.show_parked_jeep(&battle));

    battle.enemies.clear();
    battle.random = 0x9E3779B97F4A7C15;
    battle.tick(1. / 60.);
    assert_eq!(battle.phase, Phase::Day);
    assert_eq!(battle.expeditions.returns.len(), 1);
    assert!(!ui.show_parked_jeep(&battle));
    let arrival = battle.expeditions.returns.pop().unwrap();
    assert!(arrival.jeep);
    assert_eq!(arrival.fuel_spent, Some(Route::Scout.spec().fuel));
    ui.expedition_animations
        .push_back(ExpeditionAnimation::new(ExpeditionMovement::Return(
            arrival,
        )));
    assert!(!ui.show_parked_jeep(&battle));
    ui.expedition_animations.pop_front();
    assert!(ui.show_parked_jeep(&battle));
}

#[test]
fn a_missing_expedition_frees_the_jeep_and_allows_another_dispatch() {
    let mut battle = Battle::new(true);
    battle.population = 36;
    battle.fuel = 260;
    battle.research_points = 3;
    battle.complete_research(Research::Jeep);
    assert!(battle.launch_expedition(Route::Recon));
    battle.expeditions.movements.clear();

    let return_day = battle.expeditions.routes[Route::Recon as usize]
        .as_ref()
        .unwrap()
        .return_day;
    battle.random = 0;
    while battle.night < return_day {
        assert!(!battle.launch_expedition(Route::Scout));
        assert!(!battle.jeep_parked());
        finish_quiet_night(&mut battle);
    }

    assert!(battle.expeditions.returns.is_empty());
    assert!(!battle.expeditions.has_active());
    assert!(battle.jeep_parked());
    assert!(battle.expeditions.movements.is_empty());
    assert!(battle.launch_expedition(Route::Scout));
}
#[test]
fn each_side_can_edit_and_clear_its_ready_status_before_dusk() {
    use crate::{
        combat::orders::{FortOrder, PlayerOrder},
        hive::{Approach, Hatch, Order, Side},
    };
    let mut battle = Battle::siege(Side::Outpost);
    battle.lan = true;
    assert!(battle.apply_order(Side::Outpost, PlayerOrder::Ready(true)));
    battle.start_if_ready();
    assert_eq!(battle.phase, Phase::Day);
    battle.apply_order(Side::Outpost, PlayerOrder::Outpost(FortOrder::Repair));
    assert_eq!(battle.hive.as_ref().unwrap().ready, [true, false]);
    battle.apply_order(Side::Outpost, PlayerOrder::Outpost(FortOrder::BuildFence));
    assert_eq!(battle.hive.as_ref().unwrap().ready, [false, false]);

    assert!(battle.apply_order(Side::Hive, PlayerOrder::Ready(true)));
    let hatch = Hatch {
        kind: Kind::WoodAnt,
        approach: Approach::West,
    };
    assert!(!battle.apply_order(Side::Outpost, PlayerOrder::Hive(Order::AddBrood(hatch, 1))));
    assert!(battle.apply_order(Side::Hive, PlayerOrder::Hive(Order::AddBrood(hatch, 1))));
    assert_eq!(battle.hive.as_ref().unwrap().ready, [false, false]);
    battle.apply_order(Side::Outpost, PlayerOrder::Ready(true));
    battle.apply_order(Side::Hive, PlayerOrder::Ready(true));
    battle.start_if_ready();
    assert_eq!(battle.phase, Phase::Night);
    battle.tick(0.8);
    assert_eq!(battle.enemies.len(), 1);
    assert_eq!(battle.enemies[0].kind, Kind::WoodAnt);
    assert!(battle.enemies[0].pos.x < 0.);
}

#[test]
fn solo_outpost_waves_grow_gradually_and_attack_from_every_side() {
    use crate::hive::{Approach, Side};

    let mut first_night_encounters = [false; 3];
    let mut first_sides = [false; Approach::ALL.len()];
    let mut previous_nominal = [0; 32];
    let mut previous_low_tiers = [[0; 3]; 32];
    let mut highest_tier_seen = 0;
    for night in 1..=20 {
        for (seed, previous) in previous_nominal.iter_mut().enumerate() {
            let mut rng = fastrand::Rng::with_seed(seed as u64);
            let mut battle = Battle::siege(Side::Outpost);
            battle.night = night;
            battle.start_night_with_rng(&mut rng);
            let hive = battle.hive.as_ref().unwrap();
            let tier = hive.solo_wave_tier.unwrap();
            let wave = hive.wave.clone();
            first_sides[wave[0].approach as usize] = true;

            let mut side_counts = [0; Approach::ALL.len()];
            let mut low_tiers = [0; 3];
            let mut previews = 0;
            let mut bosses = 0;
            let nominal_count = wave
                .iter()
                .map(|hatch| hatch.kind.hatch_count())
                .sum::<usize>();
            if night > 1 {
                // Optional finales can vary by two bodies. The basic army should
                // grow without jumping by dozens of bodies between nights.
                assert!(
                    nominal_count + 2 >= *previous && nominal_count <= *previous + 20,
                    "night {night}, seed {seed}: {previous} to {nominal_count} enemies"
                );
            }
            *previous = nominal_count;

            for (index, hatch) in wave.iter().enumerate() {
                let level = hatch.kind.difficulty_level();
                assert!(level <= tier + 2);
                highest_tier_seen = highest_tier_seen.max(level);
                let boss = level == tier + 2;
                previews += usize::from(level == tier + 1);
                bosses += usize::from(boss);
                battle.time = battle.hive.as_ref().unwrap().next_hatch;
                if level > tier {
                    assert!(battle.time >= battle.duration * 0.75);
                }
                if boss {
                    assert_eq!(index + 1, wave.len());
                    assert!(battle.time >= battle.duration * 0.9);
                }

                let first = battle.enemies.len();
                battle.spawn_hive_wave();
                let spawned = &battle.enemies[first..];
                let nominal = hatch.kind.hatch_count();
                if level <= tier.min(3) && nominal == 1 {
                    low_tiers[level as usize - 1] += 1;
                }
                let spread = if night >= 4 { nominal / 4 } else { 0 };
                let escort_limit = if hatch.kind == Kind::RhinoBeetle {
                    if boss { 4 } else { 2 }
                } else {
                    0
                };
                assert!(
                    (nominal - spread..=nominal + spread + escort_limit).contains(&spawned.len())
                );
                for (member, enemy) in spawned.iter().enumerate() {
                    let escort = member > 0 && hatch.kind == Kind::RhinoBeetle;
                    assert_eq!(enemy.kind, if escort { Kind::WoodAnt } else { hatch.kind });
                    assert_eq!(enemy.boss, boss && !escort);
                    if escort {
                        assert!((enemy.pos - spawned[0].pos).dot(spawned[0].facing) < 0.);
                    }
                    assert!(matches!(enemy.state, EnemyState::Emerging(0.)));
                    assert_eq!(enemy.approach, hatch.approach.bearing());
                    if index == 0 {
                        assert!(battle.can_see(enemy.pos));
                    }
                }
                side_counts[hatch.approach as usize] += 1;
            }
            assert!(previews <= 1 && bosses <= 1);
            for (count, previous) in low_tiers.into_iter().zip(&mut previous_low_tiers[seed]) {
                assert!(count >= *previous);
                *previous = count;
            }
            if night == 18 {
                assert!(low_tiers[0] >= 48 && low_tiers[1] >= 12 && low_tiers[2] >= 10);
            }
            if night == 1 {
                assert!(previews + bosses <= 1);
                first_night_encounters[previews + 2 * bosses] = true;
            }
            let least = side_counts.into_iter().min().unwrap();
            let most = side_counts.into_iter().max().unwrap();
            assert!(least > 0 && most - least <= 2);
        }
    }
    assert_eq!(first_night_encounters, [true; 3]);
    assert_eq!(first_sides, [true; 4]);
    assert_eq!(highest_tier_seen, Kind::MAX_LEVEL);
}

#[test]
fn solo_outpost_hatches_reach_the_clearing_edge_early_and_survive_loading() {
    use crate::hive::{Approach, Hive, Side};

    for moat in [false, true] {
        let mut far_sides = [false; Approach::ALL.len()];
        let mut corner = false;
        let mut checked_reload = false;
        for seed in 0..128 {
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut battle = Battle::siege(Side::Outpost);
            battle.random = rng.u64(..);
            if moat {
                battle.apply_cheat(true);
                battle.build_fence();
                battle.dig_moat();
                assert!(battle.moat);
            }
            battle.start_night_with_rng(&mut rng);
            let hive = battle.hive.as_ref().unwrap();
            assert!(hive.next_hatch < Hive::FIRST_HATCH);
            assert!(hive.wave.len() > 13);
            for index in 0..2 {
                let hive = battle.hive.as_ref().unwrap();
                battle.time = hive.next_hatch;
                assert!(battle.time < 3.);
                let approach = hive.wave[index].approach;
                let first = battle.enemies.len();
                battle.spawn_hive_wave();
                for enemy in &battle.enemies[first..] {
                    let opening = enemy.emergence_pos();
                    assert!(battle.hatch_ground_is_clear(enemy.pos, opening, enemy.size()));
                    corner |= opening.abs().min_element() > 575.;
                    // The usable sand ends at the painted perimeter; the long
                    // roads beyond it no longer count as outer clearing.
                    if scenery::clearing_distance(opening) < BASE_SIGHT_RADIUS + 50. {
                        continue;
                    }
                    far_sides[approach as usize] = true;
                    if !checked_reload {
                        assert!(!battle.hatch_is_clear(enemy.pos, enemy.size()));
                        let snapshot = ron::to_string(&battle).unwrap();
                        let mut restored: Battle = ron::from_str(&snapshot).unwrap();
                        restored.restore_hatch_sites();
                        let restored_enemy = restored
                            .enemies
                            .iter()
                            .find(|restored| restored.id == enemy.id)
                            .unwrap();
                        assert_eq!(restored_enemy.pos, enemy.pos);
                        checked_reload = true;
                    }
                }
            }
            assert!(battle.can_see(battle.enemies[0].pos));
        }
        assert_eq!(far_sides, [true; 4]);
        assert!(corner && checked_reload);
    }
}

#[test]
fn solo_balance_adjustments_follow_normal_spawn_and_dawn_rules() {
    use crate::hive::Side;

    let mut solo = Battle::siege(Side::Outpost);
    let mut lan = Battle::siege(Side::Outpost);
    lan.lan = true;
    for battle in [&mut solo, &mut lan] {
        battle.assign(Job::Armory, 0);
        battle.assign(Job::Engineering, 0);
        assert_eq!(battle.production().supplies, [0, 16, 0]);
        let before = (battle.ammo, battle.scrap);
        battle.start_night();
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
        battle.tick(battle.duration);
        assert_eq!(battle.phase, Phase::Day);
        assert_eq!(battle.last_production, [0, 16, 0]);
        assert_eq!((battle.ammo, battle.scrap), before);
        battle.assign(Job::Armory, 2);
        battle.assign(Job::Engineering, 3);
    }
    assert_eq!(solo.production().supplies, [2 * 43, 16, 3 * 26]);
    assert_eq!(lan.production().supplies, [46, 16, 27]);

    for (kind, boss) in [(Kind::WoodAnt, false), (Kind::CrownTarantula, true)] {
        for (battle, nights) in [(&mut solo, &[1, 12][..]), (&mut lan, &[12][..])] {
            for &night in nights {
                let stats = if battle.lan {
                    kind.stats(boss)
                } else {
                    kind.solo_stats(boss, night)
                };
                battle.night = night;
                battle.spawn_enemy(kind, boss, Vec2::X * FIELD, EnemyState::Advance);
                let enemy = battle.enemies.pop().unwrap();
                assert_eq!(enemy.max_life, stats.health);
                assert_eq!(enemy.strike_damage(), stats.damage);
            }
        }
    }
}

#[test]
fn weak_brood_reach_defenses_in_later_waves_against_upgraded_weapons() {
    use crate::hive::Side;

    for seed in 0..4 {
        fastrand::seed(seed);
        let mut battle = Battle::siege(Side::Outpost);
        battle.apply_cheat(true);
        battle.night = 8;
        battle.build_fence();
        battle.dig_moat();
        for side in 0..WALL_SIDES.len() {
            let slot = side * WALL_MOUNTS_PER_SIDE;
            assert!(battle.install(slot, Gun::Artillery));
            assert!(battle.install(slot + 2, Gun::Cannon));
        }
        battle.start_night();

        let mut inner_bank = false;
        let mut reached_defense = false;
        for _ in 0..1800 {
            battle.tick(1. / 30.);
            for enemy in battle
                .enemies
                .iter()
                .filter(|enemy| enemy.kind.difficulty_level() <= 2)
            {
                let edge = enemy.pos.abs().max_element();
                inner_bank |= matches!(enemy.state, EnemyState::Emerging(_))
                    && (FENCE..MOAT_INNER).contains(&edge);
                reached_defense |= matches!(enemy.state, EnemyState::Attack { .. });
            }
            if inner_bank && reached_defense || battle.phase != Phase::Night {
                break;
            }
        }
        assert!(
            inner_bank,
            "seed {seed}: no weak brood hatched behind the moat"
        );
        assert!(
            reached_defense,
            "seed {seed}: no weak brood reached a defense"
        );
    }
}

#[test]
fn solo_outpost_waves_ignore_hive_resources_and_upgrades_from_saves() {
    use crate::{
        combat::orders::PlayerOrder,
        hive::{Evolution, Order, Side},
    };

    let mut battle = Battle::siege(Side::Outpost);
    let hive = battle.hive.as_mut().unwrap();
    hive.apply_cheat(false);
    hive.resources = [0, 100, 24];
    hive.mutation.fill(5);
    for project in [
        Evolution::ChitinBrood,
        Evolution::BurrowingBrood,
        Evolution::LayeredCarapace,
    ] {
        assert!(hive.apply(Order::Research(project), false, 0.));
    }
    let resources = hive.resources;
    let save = crate::platform::save::encode_binary("Solo Outpost", &battle).unwrap();
    let mut battle = crate::platform::save::load_bytes(&save).unwrap();
    assert!(!battle.apply_order(
        Side::Hive,
        PlayerOrder::Hive(Order::Research(Evolution::SpringTendons))
    ));
    battle.start_night();
    let hive = battle.hive.as_ref().unwrap();
    assert_eq!(hive.charges, 0);
    assert_eq!(hive.resources, resources);
    for _ in 0..hive.wave.len() {
        battle.time = battle.hive.as_ref().unwrap().next_hatch;
        battle.spawn_hive_wave();
        assert!(!battle.enemies.is_empty());
        for enemy in battle.enemies.drain(..) {
            assert_eq!(enemy.mutation, 1);
            assert!(enemy.adaptations.is_default());
        }
    }

    battle.tick(MAX_STEP);
    assert_eq!(battle.phase, Phase::Night);
    battle.tick(battle.duration - battle.time);
    assert_eq!(battle.phase, Phase::Day);
    assert_eq!(battle.hive.as_ref().unwrap().resources, resources);
}

#[test]
fn the_starting_outpost_can_defend_against_the_first_night() {
    use crate::hive::Side;

    for seed in 0..8 {
        fastrand::seed(seed);
        let mut battle = Battle::siege(Side::Outpost);
        battle.start_night();
        let wave_size: usize = battle
            .hive
            .as_ref()
            .unwrap()
            .wave
            .iter()
            .map(|hatch| hatch.kind.hatch_count())
            .sum();
        for _ in 0..1600 {
            if battle.phase != Phase::Night {
                break;
            }
            battle.tick(0.05);
        }
        assert!(
            battle.phase == Phase::Day,
            "seed {seed}: killed {} of {wave_size}, {:.0} wall, {} survivors, {} ammo, live brood {:?}",
            battle.night_kills,
            battle.wall,
            battle.population,
            battle.ammo,
            battle
                .enemies
                .iter()
                .filter(|enemy| !matches!(enemy.state, EnemyState::Dead(_)))
                .map(|enemy| (enemy.kind, enemy.pos, enemy.life))
                .collect::<Vec<_>>(),
        );
    }
}

#[test]
fn the_solo_defender_mobilizes_and_rearms_without_a_daytime_economy() {
    use crate::hive::Side;

    let mut battle = Battle::siege(Side::Hive);
    battle.scrap = 0;
    let tile = WallTile::at_position(Vec2::Y * FORT);
    let expected = [
        (4, 450),
        (5, 2_000),
        (6, 1_600),
        (8, 2_000),
        (11, 1_600),
        (13, 2_000),
        (14, 1_600),
        (14, 1_800),
        (14, 900),
        (14, 1_100),
        (14, 550),
    ];
    for (index, (mounts, ammo)) in expected.into_iter().enumerate() {
        let night = index + 1;
        battle.ammo = if night.is_multiple_of(2) { 900 } else { 350 };
        battle.fuel = 0;
        battle.hit_wall(tile, tile.center(), 200.);
        battle.start_night();

        assert_eq!(battle.wall_section(tile).integrity, 1.);
        let weapons = battle.mounts.iter().filter(|mount| mount.gun.is_some());
        assert_eq!(weapons.clone().count(), mounts);
        for gun in weapons.filter_map(|mount| mount.gun) {
            assert_eq!(battle.gun_level(gun), MAX_GUN_LEVEL);
        }
        assert_eq!(battle.fence.built, night >= 3);
        assert!(!battle.researched(Research::HeavyMachineGunBlueprints));
        assert_eq!(battle.ammo, ammo);
        if night >= 3 {
            assert_eq!(battle.assigned(Job::Soldiers), battle.population);
        }
        assert!(battle.fuel > 0);

        let supplies = [battle.ammo, battle.fuel];
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
        battle.tick(NIGHT_DURATION);
        assert_eq!([battle.ammo, battle.fuel], supplies);
        assert_eq!(battle.scrap, 0);
        assert_eq!(battle.research_points, 0);
        assert_eq!(battle.phase, Phase::Day);
        assert_eq!(battle.night as usize, night + 1);
        assert_eq!(battle.winner(), None);
    }
}

#[test]
fn solo_defender_commits_to_past_assaults_and_leaves_the_switch_open() {
    use crate::hive::{Approach, AssaultPhase, Hatch, Order, Side};

    let mut battle = Battle::siege(Side::Hive);
    battle.hive = Some(Default::default());
    let hive = battle.hive.as_mut().unwrap();
    let kind = Kind::WoodAnt;
    let hatch = Hatch {
        kind,
        approach: Approach::West,
    };
    assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
    let side_count = |battle: &Battle, side: Approach| {
        battle.mounts[..WALL_MOUNT_COUNT]
            .iter()
            .filter(|mount| mount.outward == side.bearing() && mount.gun.is_some())
            .count()
    };
    for night in 1..=4 {
        if night == 3 {
            let phase = AssaultPhase::Opening;
            let hive = battle.hive.as_mut().unwrap();
            let east = hive
                .wave_settings(phase)
                .toggle_approach(Approach::West)
                .toggle_approach(Approach::North)
                .toggle_approach(Approach::South);
            assert!(hive.apply(Order::ChangeWave(phase, east), false, 0.));
            assert_eq!(battle.defender_focus(), Some((Approach::West, 2)));
            battle.lan = true;
            assert_eq!(battle.defender_focus(), None);
            battle.lan = false;
        }
        battle.start_night();
        let expected = match night {
            1 => (1, 1),
            2 => (2, 1),
            3 => (3, 1),
            _ => (2, 2),
        };
        assert_eq!(
            (
                side_count(&battle, Approach::West),
                side_count(&battle, Approach::East)
            ),
            expected
        );
        assert_eq!(
            battle
                .mounts
                .iter()
                .filter(|mount| mount.gun.is_some())
                .count(),
            [4, 5, 6, 8][night - 1]
        );
        let mut snapshot = Vec::new();
        ciborium::into_writer(&battle, &mut snapshot).unwrap();
        battle = ciborium::from_reader(snapshot.as_slice()).unwrap();
        battle.time = battle.duration;
        battle.spawn_hive_wave();
        let multiplier = [1., 1.08, 1.08, 1.16][night - 1];
        assert!(
            (battle.enemies[0].strike_damage() - kind.stats(false).damage * multiplier).abs()
                < 1e-5
        );
        battle.enemies.clear();
        battle.tick(MAX_STEP);
        assert_eq!(battle.phase, Phase::Day);
    }
}

#[test]
fn a_new_hive_starts_with_five_bark_rippers_and_can_recruit_more() {
    use crate::hive::{Order, Side};

    for (side, lan) in [
        (Side::Hive, false),
        (Side::Hive, true),
        (Side::Outpost, true),
    ] {
        let mut battle = Battle::siege(side);
        battle.lan = lan;
        let hive = battle.hive.as_mut().unwrap();
        assert_eq!(hive.army_size(), 5);
        assert_eq!(hive.army_kind(Kind::WoodAnt), 5);
        assert_eq!(hive.resources, [60, 25, 8]);
        assert_eq!(hive.breeding_remaining(), 10);
        assert!(!hive.apply(Order::RemoveBrood(Kind::WoodAnt, 5), false, 0.));
        let hatch = hive.hatch_for_purchase(Kind::WoodAnt);
        assert!(hive.apply(Order::AddBrood(hatch, 2), false, 0.));
        assert_eq!(hive.army_size(), 7);
        assert!(hive.apply(Order::UndoBroodPurchases, false, 0.));
        assert_eq!(hive.army_size(), 5);

        battle.start_night();
        assert_eq!(battle.phase, Phase::Night);
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.wave.len(), 5);
        assert!(hive.wave.iter().all(|hatch| hatch.kind == Kind::WoodAnt));
    }
}

#[test]
fn an_empty_player_hive_cannot_ready_up_or_start_a_night() {
    use crate::{
        combat::orders::PlayerOrder,
        hive::{Order, Side},
    };

    let mut battle = Battle::siege(Side::Hive);
    battle.hive = Some(Default::default());
    battle.start_night();
    assert_eq!((battle.phase, battle.night), (Phase::Day, 1));

    battle.lan = true;
    assert!(battle.apply_order(Side::Outpost, PlayerOrder::Ready(true)));
    assert!(!battle.apply_order(Side::Hive, PlayerOrder::Ready(true)));
    battle.start_if_ready();
    assert_eq!(battle.phase, Phase::Day);
    assert_eq!(battle.hive.as_ref().unwrap().ready, [true, false]);

    let hatch = battle
        .hive
        .as_ref()
        .unwrap()
        .hatch_for_purchase(Kind::WoodAnt);
    assert!(battle.apply_order(Side::Hive, PlayerOrder::Hive(Order::AddBrood(hatch, 1))));
    assert!(battle.apply_order(Side::Hive, PlayerOrder::Ready(true)));
    battle.start_if_ready();
    assert_eq!(battle.phase, Phase::Night);
    assert_eq!(battle.hive.as_ref().unwrap().wave.len(), 1);

    let mut solo_outpost = Battle::siege(Side::Outpost);
    solo_outpost.hive = Some(Default::default());
    solo_outpost.start_night();
    assert_eq!(solo_outpost.phase, Phase::Night);
    assert!(!solo_outpost.hive.as_ref().unwrap().wave.is_empty());
}

#[test]
fn player_swarm_purchases_hatch_compact_independent_packs() {
    use crate::hive::{Approach, Hatch, Order, Side};

    for (kind, count) in [
        (Kind::DustMite, 5),
        (Kind::NeedleThrips, 6),
        (Kind::MossWeevil, 1),
    ] {
        let mut battle = Battle::siege(Side::Hive);
        battle.hive = Some(Default::default());
        let hive = battle.hive.as_mut().unwrap();
        if kind == Kind::MossWeevil {
            assert!(hive.apply(
                Order::Research(crate::hive::Evolution::DeepBrood),
                false,
                0.
            ));
            hive.dawn();
        }
        if let Some(project) = hive.unlock_requirement(kind) {
            assert!(hive.apply(Order::Research(project), false, 0.));
        }
        let hatch = Hatch {
            kind,
            approach: Approach::West,
        };
        let start = hive.resources;
        let price = hive.hatch_price(kind);
        assert!(hive.apply(Order::AddBrood(hatch, 5), false, 0.));
        assert!(hive.apply(Order::RemoveBrood(kind, 4), false, 0.));
        assert_eq!(hive.army_at(hatch), 1);
        assert_eq!(hive.army_size(), 1);
        assert_eq!(
            hive.resources,
            [start[0] - price[0], start[1] - price[1], start[2]]
        );
        assert_eq!(hive.breeding_used(), kind.brood().breeding);

        let encoded = crate::platform::save::encode_binary("Pack hatch", &battle).unwrap();
        let mut battle = crate::platform::save::load_bytes(&encoded).unwrap();
        battle.start_night();
        let mut snapshot = Vec::new();
        ciborium::into_writer(&battle, &mut snapshot).unwrap();
        battle = ciborium::from_reader(snapshot.as_slice()).unwrap();
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.wave, [hatch]);
        assert_eq!(hive.hatch_size(kind), count);
        let phase = hive.assault_schedule[0].phase;
        battle.time = hive.next_hatch;
        battle.spawn_hive_wave();
        assert_eq!(battle.enemies.len(), count);
        for (index, enemy) in battle.enemies.iter().enumerate() {
            assert_eq!(enemy.kind, kind);
            assert_eq!(enemy.approach, Vec2::NEG_X);
            assert_eq!(enemy.ability_state.group, Some((phase, hatch.approach)));
            assert!(matches!(enemy.state, EnemyState::Emerging(0.)));
            for other in &battle.enemies[..index] {
                let gap = enemy.pos.distance(other.pos);
                assert!(gap >= enemy.size() && gap <= enemy.size() * 4.);
                assert_ne!(enemy.id, other.id);
            }
        }
        if count > 1 {
            assert!(battle.enemies[1..].iter().any(
                |enemy| enemy.movement_speed(false) != battle.enemies[0].movement_speed(false)
            ));
        }
        battle.spawn_hive_wave();
        assert_eq!(battle.enemies.len(), count);
    }
}

#[test]
fn planned_hatches_release_in_their_windows_and_keep_bonuses_after_loading() {
    use crate::hive::{
        Approach, AssaultPhase, Hatch, Order, OrderCategory, Side, Tactic, WaveOrder,
    };

    let mut battle = Battle::siege(Side::Hive);
    battle.hive = Some(Default::default());
    let hive = battle.hive.as_mut().unwrap();
    for _ in 0..6 {
        hive.dawn();
    }
    hive.resources = [100, 25, 100];
    while !hive.order_unlocked(WaveOrder::Tactic(Tactic::Frenzy)) {
        assert!(hive.apply(Order::Discover(OrderCategory::Tactic), false, 0.));
    }
    hive.resources[2] = 30;
    let kind = Kind::WoodAnt;
    let hatch = Hatch {
        kind,
        approach: Approach::North,
    };
    for _ in 0..5 {
        assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
    }
    let phase = AssaultPhase::Main;
    let mut settings = hive.wave_settings(phase);
    settings.tactic = Tactic::Frenzy;
    assert!(hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    let encode = |battle| crate::platform::save::encode_binary("Assault plan", battle).unwrap();
    let mut battle = crate::platform::save::load_bytes(&encode(&battle)).unwrap();
    let hive = battle.hive.as_ref().unwrap();
    assert_eq!(hive.wave_settings(phase), settings);
    assert_eq!(hive.essence(), 30);
    assert_eq!(hive.deployment().map(|wave| wave.len()), [2, 2, 1]);

    battle.start_night();
    battle.time = 9.;
    battle.spawn_hive_wave();
    assert_eq!(battle.hive.as_ref().unwrap().spawned, 2);
    assert_eq!(battle.enemies.len(), 2);
    assert!(!battle.hive.as_mut().unwrap().apply(
        Order::ReleaseWave(AssaultPhase::Reserve),
        true,
        battle.time
    ));
    assert!(
        battle
            .enemies
            .iter()
            .all(|enemy| (enemy.assault_bonus.speed() - 1.10).abs() < 1e-5)
    );

    let mut encoded = Vec::new();
    ciborium::into_writer(&battle, &mut encoded).unwrap();
    let mut battle: Battle = ciborium::from_reader(encoded.as_slice()).unwrap();
    battle.time = 10.74;
    battle.spawn_hive_wave();
    assert_eq!(battle.hive.as_ref().unwrap().spawned, 2);
    battle.time = 10.75;
    battle.spawn_hive_wave();
    assert_eq!(battle.hive.as_ref().unwrap().spawned, 3);
    battle.time = 15.24;
    battle.spawn_hive_wave();
    assert_eq!(battle.hive.as_ref().unwrap().spawned, 3);
    battle.time = 15.25;
    battle.spawn_hive_wave();
    assert_eq!(battle.hive.as_ref().unwrap().spawned, 4);
    for enemy in &battle.enemies[2..] {
        assert_eq!(enemy.approach, Vec2::Y);
        assert!((enemy.strike_damage() - kind.stats(false).damage * 1.20).abs() < 1e-5);
    }
    battle.time = 20.25;
    assert!(battle.hive.as_mut().unwrap().apply(
        Order::ReleaseWave(AssaultPhase::Reserve),
        true,
        battle.time
    ));
    assert_eq!(
        battle.hive.as_ref().unwrap().assault_schedule[4].time,
        20.25
    );
    battle.spawn_hive_wave();
    assert_eq!(battle.hive.as_ref().unwrap().spawned, 5);
    assert!((battle.enemies[4].assault_bonus.speed() - 1.10).abs() < 1e-5);
}

#[test]
fn night_orders_redirect_and_release_only_the_current_wave() {
    use super::orders::PlayerOrder;
    use crate::hive::{Approach, AssaultPhase, Order, Side};

    let mut battle = Battle::siege(Side::Hive);
    let hive = battle.hive.as_mut().unwrap();
    hive.apply_cheat(true);
    let kind = Kind::WoodAnt;
    assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 7), false, 0.));
    let [opening, main, reserve] = AssaultPhase::ALL;
    for (phase, count) in [(opening, 4), (reserve, 3)] {
        assert!(hive.apply(Order::SetWaveBrood { kind, phase, count }, false, 0.));
    }
    let [opening_plan, main_plan, reserve_plan] = hive.deployment();
    assert!(main_plan.len() > 1);
    let issue = |battle: &mut Battle, order| battle.issue(PlayerOrder::Hive(order));
    let redirect = Order::RedirectWave(main, Approach::West);
    let release = Order::ReleaseWave(main);
    assert!(!issue(&mut battle, redirect));

    battle.start_night();
    battle.time = 9.99;
    battle.spawn_hive_wave();
    assert!(!issue(&mut battle, redirect));
    assert!(!issue(&mut battle, release));
    let hatched = battle.enemies.len();
    assert_eq!(hatched, opening_plan.len());
    let hive = battle.hive.as_ref().unwrap();
    assert_eq!(hive.charges, 2);
    assert_eq!(hive.pending_wave(main), main_plan);

    battle.time = 10.;
    assert!(!issue(&mut battle, Order::ReleaseWave(reserve)));
    assert!(issue(&mut battle, redirect));
    assert!(!issue(&mut battle, redirect));
    let hive = battle.hive.as_ref().unwrap();
    assert_eq!(hive.charges, 1);
    assert!(hive.pending_wave(opening).is_empty());
    assert_eq!(hive.pending_wave(reserve), reserve_plan);
    assert_eq!(hive.deployment()[main as usize], main_plan);

    assert!(issue(&mut battle, release));
    battle.lan = true;
    let encoded = crate::platform::save::encode_binary("Released wave", &battle).unwrap();
    let mut battle = crate::platform::save::load_bytes(&encoded).unwrap();
    battle.spawn_hive_wave();
    let hive = battle.hive.as_ref().unwrap();
    assert_eq!(hive.charges, 0);
    assert_eq!(hive.spawned, hatched + main_plan.len());
    assert_eq!(battle.enemies.len(), hive.spawned);
    assert!(hive.pending_wave(main).is_empty());
    assert!(hive.pending_wave(opening).is_empty());
    assert_eq!(hive.pending_wave(reserve), reserve_plan);
    assert!(battle.enemies[hatched..].iter().all(|enemy| {
        enemy.approach == Approach::West.bearing()
            && enemy.ability_state.group == Some((main, Approach::West))
    }));

    battle.time = 19.99;
    battle.spawn_hive_wave();
    assert_eq!(battle.enemies.len(), opening_plan.len() + main_plan.len());
}

#[test]
fn release_wave_batches_the_remaining_legacy_queue_after_loading() {
    use super::orders::PlayerOrder;
    use crate::hive::{AssaultPhase, Order, Side};

    let mut battle = Battle::siege(Side::Hive);
    battle.start_night();
    let hive = battle.hive.as_mut().unwrap();
    hive.assault_schedule.clear();
    let count = hive.wave.len();
    let release = PlayerOrder::Hive(Order::ReleaseWave(AssaultPhase::Main));
    assert!(count > 1);
    assert!(battle.issue(release));
    assert!(!battle.issue(release));

    battle.lan = true;
    let encoded = crate::platform::save::encode_binary("Legacy release", &battle).unwrap();
    let mut restored = crate::platform::save::load_bytes(&encoded).unwrap();
    restored.spawn_hive_wave();
    assert_eq!(restored.hive.as_ref().unwrap().spawned, count);
}

#[test]
fn player_hatches_cover_the_sandy_clearing_and_survive_loading() {
    use crate::hive::Side;

    for moat in [false, true] {
        let mut battle = Battle::siege(Side::Hive);
        battle.lan = true;
        battle.random = 8473291;
        battle.hive.as_mut().unwrap().grant_brood(5);
        battle.build_fence();
        battle.moat = moat;
        battle.start_night();
        battle.time = battle.duration;
        battle.spawn_hive_wave();
        let hive = battle.hive.as_ref().unwrap();
        let wave = &hive.wave;
        assert_eq!(
            battle.enemies.len(),
            wave.iter()
                .map(|hatch| hive.hatch_size(hatch.kind))
                .sum::<usize>()
        );

        let mut corners = [[false; 2]; 2];
        let mut near = 0;
        let mut far = 0;
        let mut centers = Vec::new();
        let mut remaining = battle.enemies.as_slice();
        for hatch in wave {
            let (members, rest) = remaining.split_at(hive.hatch_size(hatch.kind));
            remaining = rest;
            for enemy in members {
                assert_eq!(enemy.kind, hatch.kind);
                assert_eq!(enemy.approach, hatch.approach.bearing());
                assert!(battle.clearing_hatch_is_clear(enemy.pos, enemy.size()));
            }
            let opening = members[0].emergence_pos();
            centers.push(opening);
            if opening.abs().min_element() > 530. {
                corners[usize::from(opening.x > 0.)][usize::from(opening.y > 0.)] = true;
            }
            near += usize::from(opening.abs().max_element() < 660.);
            far += usize::from(scenery::clearing_distance(opening) > BASE_SIGHT_RADIUS + 50.);
        }
        let separated = centers
            .iter()
            .enumerate()
            .filter(|(index, opening)| {
                centers
                    .iter()
                    .enumerate()
                    .all(|(other, center)| *index == other || opening.distance(*center) >= 55.)
            })
            .count();
        assert_eq!(corners, [[true; 2]; 2]);
        assert!(near > 10 && far > 10, "moat={moat}, near={near}, far={far}");
        assert!(separated > wave.len() * 3 / 4);

        let saved = ron::to_string(&battle).unwrap();
        let mut restored: Battle = ron::from_str(&saved).unwrap();
        restored.restore_hatch_sites();
        assert!(
            restored
                .enemies
                .iter()
                .zip(&battle.enemies)
                .all(|(restored, enemy)| restored.pos == enemy.pos)
        );
    }
}

#[test]
fn hatches_on_the_short_road_entrances_can_reach_the_fort() {
    let mut battle = Battle::new(false);
    let size = Kind::WoodAnt.size(false);
    for road in [
        Vec2::new(0., 730.),
        Vec2::new(750., -24.),
        Vec2::new(0., -740.),
        Vec2::new(-750., -24.),
    ] {
        let pos = scenery::widen_clearing(road);
        assert!(battle.clearing_hatch_is_clear(pos, size), "{pos}");
        assert!(
            battle
                .navigation
                .can_approach_fort(pos, size * 0.21, battle.hidden_scenery,)
        );
    }
}

#[test]
fn saved_hatches_beyond_the_old_fence_are_moved_to_open_ground() {
    use crate::hive::Side;

    let mut battle = Battle::siege(Side::Hive);
    let kind = Kind::WoodAnt;
    // The old distance limit allowed this patch just south of the painted fence.
    let outside = scenery::widen_clearing(Vec2::new(-276., -781.));
    let size = kind.size(false);
    let opening = outside + outside.normalize() * size * 0.23;
    assert!(scenery::clearing_distance(opening) < FIELD);
    assert!(ground_exit_clear(
        battle.hidden_scenery,
        &battle.traps,
        outside,
        size
    ));
    assert!(!battle.clearing_hatch_is_clear(outside, size));
    battle.spawn_enemy(kind, false, outside, EnemyState::Emerging(0.));

    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    restored.restore_hatch_sites();
    let enemy = &restored.enemies[0];
    assert_ne!(enemy.pos, outside);
    assert!(restored.clearing_hatch_is_clear(enemy.pos, enemy.size()));
}

#[test]
fn bought_brood_accumulates_and_casualties_return_at_full_health() {
    use crate::{
        combat::orders::PlayerOrder,
        hive::{Approach, Hatch, Order, Side},
    };

    let mut battle = Battle::siege(Side::Hive);
    battle.lan = true;
    battle.hive = Some(Default::default());
    let ant = Hatch {
        kind: Kind::WoodAnt,
        approach: Approach::West,
    };
    let spider = Hatch {
        kind: Kind::SandSpider,
        approach: Approach::East,
    };
    for hatch in [ant, ant, spider, spider] {
        assert!(battle.issue(PlayerOrder::Hive(Order::AddBrood(hatch, 1))));
    }
    assert!(battle.issue(PlayerOrder::Hive(Order::RemoveBrood(spider.kind, 1))));
    let balances = battle.hive.as_ref().unwrap().resources;
    assert!(battle.issue(PlayerOrder::Hive(Order::Evolve(ant.kind))));
    assert_eq!(
        battle.hive.as_ref().unwrap().resources,
        [balances[0], balances[1], balances[2] - 5]
    );

    for night in 1..=2 {
        if night == 2 {
            assert!(!battle.issue(PlayerOrder::Hive(Order::RemoveBrood(ant.kind, 1))));
            assert!(battle.issue(PlayerOrder::Hive(Order::AddBrood(ant, 1))));
        }
        let hive = battle.hive.as_ref().unwrap();
        let biomass = hive.resources[0];
        assert_eq!(hive.army_size(), night as usize + 2);
        assert!(hive.wave.is_empty());
        battle.start_night();
        assert_eq!(battle.hive.as_ref().unwrap().resources[0], biomass);
        assert!(!battle.issue(PlayerOrder::Hive(Order::AddBrood(ant, 1))));
        assert!(!battle.issue(PlayerOrder::Hive(Order::RemoveBrood(ant.kind, 1))));
        assert!(!battle.issue(PlayerOrder::Hive(Order::UndoBroodPurchases)));
        assert!(!battle.issue(PlayerOrder::Hive(Order::Evolve(ant.kind))));
        battle.tick(0.5);
        assert!(battle.enemies.is_empty());
        battle.tick(0.3);
        assert_eq!(battle.enemies.len(), 1);
        let first = &battle.enemies[0];
        assert_eq!(first.kind, ant.kind);
        assert_eq!(first.mutation, 2);
        assert!(first.max_life > ant.kind.stats(false).health);
        assert_eq!(first.life, first.max_life);
        assert!(first.strike_damage() > ant.kind.stats(false).damage);
        assert!(first.pos.x < 0.);

        battle.tick(0.3);
        assert_eq!(battle.enemies.len(), 1);
        battle.time = battle.hive.as_ref().unwrap().next_hatch;
        battle.tick(0.02);
        assert_eq!(battle.enemies.len(), 2);
        assert_eq!(battle.enemies[1].kind, spider.kind);
        assert!(battle.enemies[1].pos.x > 0.);
        battle.time = battle.hive.as_ref().unwrap().next_hatch;
        battle.tick(0.02);
        assert_eq!(battle.enemies.len(), 3);
        assert_eq!(battle.enemies[2].kind, ant.kind);
        assert_eq!(battle.enemies[2].mutation, 2);
        if night == 2 {
            battle.time = battle.hive.as_ref().unwrap().next_hatch;
            battle.tick(0.02);
            assert_eq!(battle.enemies.len(), 4);
            assert_eq!(battle.enemies[3].kind, ant.kind);
        }

        battle.enemies.clear();
        battle.tick(NIGHT_DURATION - battle.time);
        assert_eq!(battle.phase, Phase::Day);
        assert_eq!(battle.night, night + 1);
    }
}

#[test]
fn evolution_research_survives_saves_and_upgrades_the_night_wave() {
    use crate::{
        combat::orders::PlayerOrder,
        hive::{Approach, Evolution, Hatch, Order, Side, WorkerRole},
    };

    let mut battle = Battle::siege(Side::Hive);
    battle.hive = Some(Default::default());
    let hive = battle.hive.as_mut().unwrap();
    hive.apply_cheat(false);
    hive.resources = [100, 200, 200];
    let hatch = Hatch {
        kind: Kind::StagBeetle,
        approach: Approach::West,
    };
    let research = |project| PlayerOrder::Hive(Order::Research(project));
    assert!(!battle.issue(PlayerOrder::Hive(Order::AddBrood(hatch, 1))));
    assert!(!battle.issue(research(Evolution::SiegeBrood)));
    assert!(battle.issue(research(Evolution::ChitinBrood)));
    assert!(!battle.issue(research(Evolution::ChitinBrood)));
    assert!(battle.issue(PlayerOrder::Hive(Order::AddBrood(hatch, 1))));
    for project in [
        Evolution::DeepBrood,
        Evolution::HuskBrood,
        Evolution::SpringTendons,
        Evolution::AdrenalGlands,
        Evolution::BurrowingBrood,
        Evolution::LayeredCarapace,
        Evolution::EggStudies,
        Evolution::ScavengerCastes,
        Evolution::ResinForaging,
        Evolution::EssenceForaging,
        Evolution::CultureChamber,
        Evolution::IncubationBeds,
        Evolution::NurseryExpansion,
    ] {
        assert!(battle.issue(research(project)));
    }

    let hive = battle.hive.as_ref().unwrap();
    assert_eq!(hive.income(), [48, 16, 4]);
    assert_eq!(hive.breeding_capacity(), 17);
    assert_eq!(hive.assigned(WorkerRole::Queen), 4);
    let unlock = PlayerOrder::Hive(Order::UnlockCulture(crate::hive::Culture::Acid));
    assert!(battle.issue(unlock));

    let saved = crate::platform::save::encode_binary("Evolved Hive", &battle).unwrap();
    let mut battle = crate::platform::save::load_bytes(&saved).unwrap();
    let hive = battle.hive.as_ref().unwrap();
    assert!(hive.researched(Evolution::ChitinBrood));
    assert_eq!(hive.assigned(WorkerRole::Queen), 4);
    assert!(hive.cultures.knows(crate::hive::Culture::Acid));
    assert!(!battle.issue(unlock));
    battle.start_night();
    assert!(!battle.issue(research(Evolution::SiegeBrood)));
    battle.tick(0.8);
    let enemy = &battle.enemies[0];
    let spec = hatch.kind.spec();
    let stats = hatch.kind.stats(false);
    assert_eq!(enemy.kind, hatch.kind);
    assert!((enemy.max_life - stats.health * 1.20).abs() < 0.001);
    assert!((enemy.movement_speed(false) - spec.speed).abs() < 0.001);
    assert!((enemy.strike_damage() - stats.damage).abs() < 0.001);
    let hive = battle.hive.as_mut().unwrap();
    let essence = hive.essence();
    let points = hive.evolution_points();
    hive.dawn();
    assert_eq!(hive.essence(), essence + 4);
    assert_eq!(hive.evolution_points(), points + 3);
    assert_eq!(hive.breeding_remaining(), 17);
}

#[test]
fn daily_breeding_capacity_and_both_resource_costs_apply_at_purchase() {
    use crate::hive::{Approach, Hatch, Hive, Order};

    let mut hive = Hive::default();
    hive.resources[0] = 7;
    let buy = |kind| {
        Order::AddBrood(
            Hatch {
                kind,
                approach: Approach::North,
            },
            1,
        )
    };
    assert!(hive.apply(buy(Kind::WoodAnt), false, 0.));
    assert!(hive.apply(buy(Kind::SandSpider), false, 0.));
    assert!(!hive.apply(buy(Kind::WoodAnt), false, 0.));
    assert!(hive.apply(
        Order::Research(crate::hive::Evolution::WingedBrood),
        false,
        0.
    ));
    hive.resources = [1000, 0, 0];
    assert!(!hive.apply(buy(Kind::FireWasp), false, 0.));
    hive.resources[1] = 1000;
    for _ in 0..2 {
        assert!(hive.apply(buy(Kind::FireWasp), false, 0.));
    }
    assert_eq!(hive.breeding_used(), 8);
    assert!(!hive.apply(buy(Kind::FireWasp), false, 0.));
    for _ in 0..2 {
        assert!(hive.apply(buy(Kind::DustMite), false, 0.));
    }
    assert_eq!(hive.breeding_used(), hive.breeding_capacity());
    assert!(!hive.apply(buy(Kind::WoodAnt), false, 0.));
    let before = hive.resources;
    hive.begin_night();
    assert_eq!(hive.resources, before);
    assert_eq!(hive.wave.len(), 6);
    hive.dawn();
    assert_eq!(hive.army_size(), 6);
    assert_eq!(hive.breeding_used(), 0);
    assert!(hive.apply(buy(Kind::FireWasp), false, 0.));
    hive.begin_night();
    assert_eq!(hive.wave.len(), 7);
}

#[test]
fn flying_brood_hatches_on_visible_ground_and_takes_off_toward_the_outpost() {
    let mut battle = Battle::new(false);
    battle.moat = true;
    for kind in Kind::HIVE.into_iter().filter(|kind| kind.flies()) {
        for near in [false, true] {
            battle.enemies.clear();
            let seed = battle.random;
            if near {
                assert!(battle.spawn_near(Kind::WoodAnt, Vec2::X));
            } else {
                battle.spawn_from(Kind::WoodAnt, false, Vec2::X);
            }
            let ground_pos = battle.enemies.pop().unwrap().pos;
            battle.random = seed;
            if near {
                assert!(battle.spawn_near(kind, Vec2::X));
            } else {
                battle.spawn_from(kind, false, Vec2::X);
            }
            let spawn_pos = battle.enemies[0].pos;
            if near {
                assert!(spawn_pos.x > ground_pos.x, "{kind:?}");
            }
            let opening = battle.enemies[0].emergence_pos();
            assert!(battle.can_see(opening));
            assert!(moat_clearance(battle.moat, opening).is_none());
            battle.sounds.clear();

            let before_takeoff = EMERGE_TIME * FLIGHT_LIFTOFF - 0.02;
            battle.move_enemies(before_takeoff);
            assert_eq!(battle.enemies[0].pos, spawn_pos);
            assert!(battle.sounds.is_empty());
            battle.move_enemies(0.04);
            assert!(matches!(
                battle.sounds.as_slice(),
                [Sound::BroodMove {
                    movement: EnemyMovement::Flying,
                    ..
                }]
            ));

            battle.move_enemies(EMERGE_TIME - before_takeoff);
            assert!(matches!(battle.enemies[0].state, EnemyState::Advance));
            battle.move_enemies(0.05);
            let enemy = &battle.enemies[0];
            assert!(enemy.pos.distance(HOME) < spawn_pos.distance(HOME));
            assert!(enemy.facing.abs_diff_eq(Vec2::NEG_X, 0.001));
        }
    }
}

#[test]
fn flying_brood_bypasses_the_perimeter_and_dives_on_soldiers() {
    use crate::hive::Side;
    let mut battle = Battle::siege(Side::Hive);
    battle.lan = true;
    battle.build_fence();
    battle.moat = true;
    battle.mounts.clear();
    battle.start_night();
    battle.ammo = 0;
    let pos = Vec2::new(0., FENCE + 80.);
    battle.spawn_enemy(Kind::DiveDragonfly, false, pos, EnemyState::Emerging(0.));
    battle.enemies[0].life = 5000.;
    battle.move_enemies(EMERGE_TIME - 0.05);
    assert_eq!(battle.enemies[0].pos, pos);
    assert!(!battle.enemies[0].available());
    let wall = battle.wall;
    let start_population = battle.population;
    for _ in 0..400 {
        battle.tick(0.05);
    }
    assert_eq!(battle.wall, wall);
    assert!(battle.enemies[0].pos.abs().max_element() < FORT);
    assert!(battle.population < start_population);
    assert!(battle.hive.as_ref().unwrap().soldier_kills > 0);
}

#[test]
fn targeting_modes_and_weapon_damage_distinguish_ground_and_air() {
    let mut battle = Battle::new(false);
    let gun = Gun::HeavyMachineGun;
    let pos = Vec2::new(0., FORT + 138.);
    battle.spawn_enemy(Kind::RedScorpion, false, pos, EnemyState::Advance);
    battle.spawn_enemy(
        Kind::FireWasp,
        false,
        pos + Vec2::X * 5.,
        EnemyState::Advance,
    );
    for gun in Gun::ALL {
        let mount = Mount::new(Vec2::Y * FORT, Vec2::Y, Some(gun));
        let allowed: Vec<_> = target_candidates(&battle, mount, Target::Closest, 320., 0., None)
            .map(|(index, _)| battle.enemies[index].kind)
            .collect();
        assert_eq!(
            allowed.contains(&Kind::FireWasp),
            matches!(gun, Gun::HeavyMachineGun | Gun::Turret),
            "{gun:?}",
        );
    }
    let mut mount = Mount::new(Vec2::Y * FORT, Vec2::Y, Some(gun));
    assert_eq!(mount.anti_air_mode, AntiAirMode::Airborne);
    let spec = battle.gun_spec(gun);
    for (mode, eligible, damage, speed) in [
        (AntiAirMode::Airborne, vec![1], 1.8, 4.5),
        (AntiAirMode::Ground, vec![0], 0.55, 3.),
        (AntiAirMode::All, vec![0, 1], 0.55, 2.5),
    ] {
        mount.cooldown = 0.;
        mount.set_anti_air_mode(mode, &spec);
        let candidates: Vec<_> =
            target_candidates(&battle, mount, Target::Closest, spec.range, 0., None)
                .map(|(index, _)| index)
                .collect();
        assert_eq!(candidates, eligible);
        battle.fire_mount(&mut mount, gun, 0., 0.05);
        assert_eq!(battle.shots.last().unwrap().damage, spec.damage * damage);
        assert!((mount.cooldown.recip() - speed).abs() < 0.001);
    }

    battle.enemies[0].state = EnemyState::Dead(0.);
    mount.cooldown = 0.;
    battle.fire_mount(&mut mount, gun, 0., 0.05);
    assert_eq!(battle.shots.last().unwrap().damage, spec.damage * 1.8);
    assert!((mount.cooldown.recip() - 2.5).abs() < 0.001);

    mount.rate = Rate::Hold;
    mount.cooldown = 0.;
    let shots = battle.shots.len();
    battle.fire_mount(&mut mount, gun, 0., 0.05);
    assert_eq!(battle.shots.len(), shots);
}

#[test]
fn liquid_impact_lingers_without_extending_projectile_flight() {
    let mut fx = Fx {
        id: 1,
        kind: FxKind::NeedleVolley,
        pos: Vec2::ZERO,
        facing: Vec2::Y,
        age: 0.2,
        life: 0.2,
        size: 100.,
    };
    assert!(!fx.active());
    for kind in [FxKind::Spit, FxKind::AcidLob, FxKind::EtchingSpit] {
        fx.kind = kind;
        fx.age = fx.life;
        assert!(fx.active());
        fx.age += Fx::SPLASH_TIME;
        assert!(!fx.active());
    }
}

#[test]
fn brood_splits_only_once_and_the_lan_siege_continues_after_seven_nights() {
    use crate::{combat::orders::PlayerOrder, hive::Side};
    let mut battle = Battle::siege(Side::Hive);
    battle.lan = true;
    for night in 1..=10 {
        assert!(battle.apply_order(Side::Outpost, PlayerOrder::Ready(true)));
        assert!(battle.apply_order(Side::Hive, PlayerOrder::Ready(true)));
        battle.start_if_ready();
        assert_eq!(battle.phase, Phase::Night);
        assert_eq!(battle.night, night);
        if night == 1 {
            battle.spawn_enemy(
                Kind::BroodSpider,
                false,
                Vec2::Y * (FORT * 0.5),
                EnemyState::Dead(0.),
            );
            battle.move_enemies(HATCHMOTHER_RELEASE);
            assert_eq!(
                battle
                    .enemies
                    .iter()
                    .filter(|enemy| {
                        enemy.kind == Kind::DustMite
                            && matches!(enemy.state, EnemyState::Assault { attack: None, .. })
                    })
                    .count(),
                HATCHMOTHER_YOUNG as usize
            );
            battle.move_enemies(0.05);
            assert!(
                battle
                    .enemies
                    .iter()
                    .skip(1)
                    .all(|enemy| { matches!(enemy.state, EnemyState::Assault { .. }) })
            );
            assert_eq!(battle.enemies.len(), HATCHMOTHER_YOUNG as usize + 1);
            battle.enemies.clear();
        }
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
        battle.tick(NIGHT_DURATION);
        assert_eq!(battle.phase, Phase::Day);
        assert_eq!(battle.night, night + 1);
        assert_eq!(battle.winner(), None);
    }
}

#[test]
fn tunnelers_cross_the_moat_and_fence_but_stop_at_the_fort_wall() {
    let mut battle = Battle::new(true);
    battle.build_fence();
    battle.dig_moat();
    battle.start_night();
    let start = Vec2::Y * (MOAT_OUTER + 16.);
    battle.spawn_enemy(Kind::RootGrub, false, start, EnemyState::Advance);
    battle.move_enemies(0.05);
    assert!(matches!(battle.enemies[0].state, EnemyState::Burrowing(_)));
    assert_eq!(battle.enemies[0].pos, start);

    let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
    battle.move_enemies(EnemyBurrow::DURATION);
    let enemy = &battle.enemies[0];
    assert!(matches!(enemy.state, EnemyState::Emerging(_)));
    assert!((FENCE..MOAT_INNER).contains(&enemy.pos.abs().max_element()));

    let mut tunneled_under_fence = false;
    for _ in 0..200 {
        battle.move_enemies(0.05);
        let enemy = &battle.enemies[0];
        tunneled_under_fence |=
            enemy.pos.abs().max_element() < FENCE && matches!(enemy.state, EnemyState::Emerging(_));
        assert!(enemy.pos.abs().max_element() > FORT);
        if matches!(
            enemy.state,
            EnemyState::Attack {
                barrier: Barrier::Wall,
                ..
            }
        ) {
            break;
        }
    }
    assert!(tunneled_under_fence);
    assert!(matches!(
        battle.enemies[0].state,
        EnemyState::Attack {
            barrier: Barrier::Wall,
            ..
        }
    ));
    assert_eq!(battle.fence.health, battle.fence.max_health());
}

#[test]
fn large_brood_step_over_field_barriers_and_fences_then_attack_the_wall() {
    for (brood, boss, kind) in [
        (Kind::RhinoBeetle, false, TrapKind::Stakes),
        (Kind::CrownTarantula, true, TrapKind::MetalBarrier),
    ] {
        let mut battle = Battle::new(true);
        if kind == TrapKind::MetalBarrier {
            battle.research_upgrades.push(Research::MetalBarriers);
        }
        battle.build_fence();
        let barrier = Vec2::Y * (FENCE + 50.);
        assert!(battle.place_trap(kind, barrier));
        battle.start_night();
        battle.spawn_enemy(brood, boss, barrier + Vec2::Y * 29., EnemyState::Advance);
        let wall_before = battle.wall;
        for _ in 0..100 {
            battle.move_enemies(0.05);
            assert!(battle.enemies[0].pos.y > FORT);
            if battle.wall < wall_before {
                break;
            }
        }
        assert!(battle.wall < wall_before);
        assert!(battle.enemies[0].pos.y < FENCE);
        assert!(matches!(
            battle.enemies[0].state,
            EnemyState::Attack {
                barrier: Barrier::Wall,
                ..
            }
        ));
        assert_eq!(battle.fence.health, battle.fence.max_health());
        assert_eq!(battle.traps[0].condition(), 1.);
    }
}

#[test]
fn crown_tarantulas_empower_nearby_brood_and_other_bosses_grant_haste() {
    let mut battle = Battle::new(true);
    battle.start_night();
    let origin = Vec2::Y * 860.;
    battle.spawn_enemy(Kind::WoodAnt, false, origin, EnemyState::Advance);
    let base = battle.enemies[0].strike_damage();
    battle.spawn_enemy(
        Kind::CrownTarantula,
        true,
        origin + Vec2::X * 190.,
        EnemyState::Advance,
    );
    battle.move_enemies(0.05);
    let ally = &battle.enemies[0];
    assert!(ally.haste && ally.shielded && ally.empowered);
    assert!((ally.strike_damage() - base * 1.25).abs() < 0.001);
    assert!(!battle.enemies[1].empowered);

    battle.enemies[1].state = EnemyState::Dead(0.);
    battle.spawn_enemy(
        Kind::RedScorpion,
        true,
        origin + Vec2::X * 80.,
        EnemyState::Advance,
    );
    battle.move_enemies(0.05);
    let ally = &battle.enemies[0];
    assert!(ally.haste && !ally.shielded && !ally.empowered);
    assert_eq!(ally.strike_damage(), base);
}

#[test]
fn mortarbacks_lob_corrosive_acid_at_barriers_from_beyond_venom_range() {
    let mut battle = Battle::new(true);
    battle.start_night();
    battle.spawn_enemy(
        Kind::Bombardier,
        false,
        Vec2::Y * (FORT + 150.),
        EnemyState::Advance,
    );
    battle.spawn_enemy(
        Kind::VenomTick,
        false,
        Vec2::NEG_Y * (FORT + 150.),
        EnemyState::Advance,
    );
    battle.move_enemies(0.05);
    assert!(matches!(
        battle.enemies[0].state,
        EnemyState::Attack {
            barrier: Barrier::Wall,
            ..
        }
    ));
    assert!(matches!(battle.enemies[1].state, EnemyState::Advance));
    battle.move_enemies(Kind::Bombardier.spec().interval * SPIT_RELEASE + 0.01);
    assert!(
        battle
            .effects
            .iter()
            .any(|fx| matches!(fx.kind, FxKind::EtchingSpit))
    );
    battle.move_enemies(Kind::Bombardier.spec().interval * (ATTACK_IMPACT - SPIT_RELEASE));
    assert!(
        battle
            .effects
            .iter()
            .any(|fx| matches!(fx.kind, FxKind::Corrosion))
    );
}

#[test]
fn solo_outpost_keeps_facing_waves_beyond_the_seventh_night() {
    use crate::hive::Side;

    let mut battle = Battle::siege(Side::Outpost);
    battle.night = 7;
    for night in 7..=10 {
        battle.start_night();
        assert_eq!(battle.phase, Phase::Night);
        let hive = battle.hive.as_mut().unwrap();
        assert!(!hive.wave.is_empty());
        hive.spawned = hive.wave.len();
        battle.tick(NIGHT_DURATION);

        assert_eq!(battle.phase, Phase::Day);
        assert_eq!(battle.night, night + 1);
        assert_eq!(battle.winner(), None);
    }
}

#[test]
fn a_siege_reserves_one_soldier_at_dusk() {
    use crate::hive::Side;

    let mut battle = Battle::siege(Side::Outpost);
    battle.assign(Job::Research, battle.population);
    assert_eq!(battle.assigned(Job::Soldiers), 1);
    assert_eq!(
        battle.workforce().job_limit(&battle, Job::Armory),
        battle.assigned(Job::Armory)
    );
    assert_eq!(battle.expedition_crew(), 0);
    battle.start_night();

    assert_eq!(battle.phase, Phase::Night);
    assert_eq!(battle.guards.len(), 1);
    assert_eq!(battle.winner(), None);
}

#[test]
fn sonic_speakers_share_wall_slots_and_scale_range_and_fuel_use() {
    use super::orders::FortOrder;

    let mut battle = Battle::new(true);
    battle.scrap = 300;
    battle.research_points = 50;
    let equipment = WallEquipment::SonicSpeaker;
    let tile = equipment.legacy_tile();
    let second = WallEquipment::Watchtower.legacy_tile();
    assert!(matches!(
        battle.wall_equipment_blocker(equipment, tile),
        Some(EngineeringBlocker::Research(Research::SonicSpeakerDesign))
    ));
    assert!(matches!(
        battle.research_blocker(Research::SonicSpeakerDesign),
        Some(ResearchBlocker::Prerequisite(Research::SalvageSorting))
    ));
    battle.mark_researched(Research::SalvageSorting);
    assert!(matches!(
        battle.research_blocker(Research::SearchlightDesign),
        Some(ResearchBlocker::Prerequisite(Research::SonicSpeakerDesign))
    ));
    assert!(matches!(
        battle.research_blocker(Research::GuardTowers),
        Some(ResearchBlocker::Prerequisite(Research::SonicSpeakerDesign))
    ));
    battle.complete_research(Research::SonicSpeakerDesign);
    assert!(battle.can_research(Research::SearchlightDesign));
    assert!(battle.can_research(Research::GuardTowers));
    battle.complete_research(Research::SearchlightDesign);
    let scrap = battle.scrap;
    assert!(battle.issue_fort(FortOrder::WallEquipment(equipment, tile)));
    assert!(battle.issue_fort(FortOrder::WallEquipment(equipment, second)));
    assert_eq!(battle.scrap, scrap - 2 * equipment.cost());
    assert!(!battle.wall_equipment_slot_open(tile));
    assert!(!battle.place_wall_equipment(WallEquipment::Searchlight, tile));
    assert_eq!(battle.speaker(tile).unwrap().power, DefensePower::Standard);
    assert!(battle.issue_fort(FortOrder::SellSpeaker(second)));
    assert!(battle.wall_equipment_slot_open(second));
    assert_eq!(
        battle.scrap,
        scrap - 2 * equipment.cost() + SonicSpeaker::SELL_VALUE
    );

    battle.issue_fort(FortOrder::Speaker(None, DefensePower::Off));
    battle.start_night();
    battle.fuel = 1;
    battle.tick_speakers(1.);
    assert_eq!(battle.fuel, 1);
    assert!(!battle.speaker(tile).unwrap().active);
    assert!(!battle.issue_fort(FortOrder::SellSpeaker(tile)));
    battle.issue_fort(FortOrder::Speaker(Some(tile), DefensePower::Low));
    battle.tick_speakers(1.25);
    let low = battle.speaker(tile).unwrap();
    assert!(low.active);
    assert_eq!(battle.fuel, 0);
    let origin = low.position();
    let forward = tile.outward();
    let chance = low.confusion_chance(origin + forward * low.range() * 0.5);
    assert!(low.confusion_chance(origin + forward * 20.) > chance);
    assert!(low.confusion_chance(origin + forward * low.range() * 0.95) < chance);
    assert_eq!(
        low.confusion_chance(origin + forward * (low.range() + 1.)),
        0.
    );
    assert_eq!(low.confusion_chance(origin - forward * 20.), 0.);
    assert_eq!(low.confusion_chance(origin + tile.tangent() * 100.), 0.);

    battle.issue_fort(FortOrder::Speaker(None, DefensePower::High));
    let high = battle.speaker(tile).unwrap();
    assert!(high.range() > low.range());
    assert!((high.confusion_chance(origin + forward * high.range() * 0.5) - chance).abs() < 0.0001);
    assert!(high.confusion_chance(origin + forward * (low.range() + 1.)) > 0.);
    battle.tick_speakers(0.3125);
    assert!(battle.speaker(tile).unwrap().active);
    battle.tick_speakers(0.01);
    assert!(!battle.speaker(tile).unwrap().active);

    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    assert_eq!(restored.speaker(tile).unwrap().power, DefensePower::High);
    restored.fuel = 1;
    restored.tick_speakers(0.05);
    assert!(restored.speaker(tile).unwrap().active);
    restored.hit_wall(tile, tile.center(), 1000.);
    assert!(!restored.speaker(tile).unwrap().active);
    restored.tick_speakers(0.05);
    assert!(!restored.speaker(tile).unwrap().active);
}

#[test]
fn sonic_confusion_wanders_and_expires_after_leaving_the_cone() {
    let mut battle = Battle::new(true);
    battle.mark_researched(Research::SonicSpeakerDesign);
    battle.scrap = 100;
    battle.hidden_scenery = u64::MAX;
    let equipment = WallEquipment::SonicSpeaker;
    let tile = equipment.legacy_tile();
    assert!(battle.place_wall_equipment(equipment, tile));
    battle.start_night();
    battle.fuel = 10;
    battle.set_speaker_power(Some(tile), DefensePower::Standard);
    let speaker = battle.speaker(tile).unwrap();
    let near = speaker.position() + tile.outward() * 55.;
    let outside = speaker.position() + tile.tangent() * 110.;
    battle.spawn_enemy(Kind::WoodAnt, false, near, EnemyState::Advance);
    battle.spawn_enemy(Kind::WoodAnt, false, outside, EnemyState::Advance);
    let mut confused = false;
    for tick in 1..=200 {
        let t = tick as f32 * 0.05;
        assert!(!battle.enemies[1].update_confusion(&[speaker], t, 0.05));
        if battle.enemies[0].update_confusion(&[speaker], t, 0.05) {
            confused = true;
            break;
        }
    }
    assert!(confused);
    let enemy = &mut battle.enemies[0];
    let duration = enemy.confusion.unwrap().remaining;
    assert!((1.8..=3.4).contains(&duration));
    // Force an outward heading so movement can be checked without relying on a random angle.
    enemy.confusion.as_mut().unwrap().heading = tile.outward();
    battle.set_speaker_power(None, DefensePower::Off);
    battle.move_enemies(0.05);
    assert!(battle.enemies[0].pos.dot(tile.outward()) > near.dot(tile.outward()));
    assert!(battle.enemies[0].confusion.is_some());
    let saved = ron::to_string(&battle).unwrap();
    let mut restored: Battle = ron::from_str(&saved).unwrap();
    assert!(restored.enemies[0].confusion.is_some());
    for _ in 0..80 {
        if restored.enemies[0].confusion.is_none() {
            break;
        }
        restored.move_enemies(0.05);
    }
    assert!(restored.enemies[0].confusion.is_none());
    let pos = restored.enemies[0].pos;
    restored.move_enemies(0.05);
    assert!(restored.enemies[0].pos.dot(tile.outward()) < pos.dot(tile.outward()));
}
