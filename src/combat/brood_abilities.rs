use super::*;
use crate::hive::{Approach, AssaultPhase};

const ESCORT_SLOTS: [Vec2; 4] = [
    Vec2::new(-39., 26.),
    Vec2::new(-39., -26.),
    Vec2::new(-68., 22.),
    Vec2::new(-68., -22.),
];
const SHELL_WIDTH: f32 = 125.;
const SHELL_DEPTH: f32 = 86.;
const SHELL_DEPLOY_TIME: f32 = 0.62;
const ETCH_DURATION: f32 = 4.;

#[derive(Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct BroodAbilityState {
    pub(super) group: Option<(AssaultPhase, Approach)>,
    pub(super) used: bool,
    pub(super) flight_time: f32,
    pub(super) cooldown: f32,
    #[serde(default)]
    pub(super) shell_time: f32,
    #[serde(default)]
    pub(crate) consumed: bool,
    #[serde(default)]
    pub(crate) pact_left: f32,
    #[serde(default)]
    pub(crate) rush_left: f32,
    #[serde(skip)]
    shell_guarding: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    launch: Option<PassengerLaunch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) web: Option<WebAttack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) hatch: Option<(Vec2, f32)>,
}

#[derive(PartialEq, Serialize, Deserialize)]
struct PassengerLaunch {
    velocity: Vec2,
    side: f32,
    height: f32,
    time: f32,
}

impl PassengerLaunch {
    const DURATION: f32 = 0.42;
    const LATERAL_SPEED: f32 = 108.;
}

impl BroodAbilityState {
    pub(super) const HATCH_TIME: f32 = 0.21;

    pub(crate) fn hatch_progress(&self) -> Option<(Vec2, f32)> {
        self.hatch
            .map(|(origin, age)| (origin, age / Self::HATCH_TIME))
    }

    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) enum EtchedBarrier {
    Wall(WallTile),
    Fence(FencePanel),
    Field(u64),
}

#[derive(Serialize, Deserialize)]
pub(super) struct Etch {
    barrier: EtchedBarrier,
    until: f32,
}

impl EtchedBarrier {
    pub(super) fn coating(self, etches: &mut Vec<Etch>, enemy: &Enemy, now: f32) -> (f32, bool) {
        let current = etches.iter_mut().find(|etch| etch.barrier == self);
        if enemy.kind.has_special_ability(Trait::Etch) {
            let until = now + ETCH_DURATION;
            if let Some(etch) = current {
                etch.until = until;
            } else {
                etches.push(Etch {
                    barrier: self,
                    until,
                });
            }
            return (1., true);
        }
        let melee = !enemy.kind.spits();
        (if melee && current.is_some() { 1.4 } else { 1. }, false)
    }
}

pub(super) fn expire_etches(etches: &mut Vec<Etch>, now: f32) {
    etches.retain(|etch| etch.until > now);
}

#[derive(Clone, Copy)]
pub(super) struct Escort {
    pub(super) leader: usize,
    pub(super) target: Vec2,
    pub(super) pace: f32,
}

impl Enemy {
    fn can_guard_with_shell(&self) -> bool {
        self.kind == Kind::RhinoBeetle
            && self.life > 0.
            && matches!(self.state, EnemyState::Advance | EnemyState::Attack { .. })
    }

    pub(crate) fn shell_extension(&self) -> f32 {
        (self.ability_state.shell_time / SHELL_DEPLOY_TIME).clamp(0., 1.)
    }

    pub(super) fn update_shell(&mut self, guarding: bool, dt: f32) {
        self.ability_state.shell_guarding = guarding;
        let step = if guarding { dt } else { -dt * 1.5 };
        self.ability_state.shell_time =
            (self.ability_state.shell_time + step).clamp(0., SHELL_DEPLOY_TIME);
    }

    fn covers_position(&self, position: Vec2) -> bool {
        let delta = position - self.pos;
        (-SHELL_DEPTH..=-5.).contains(&delta.dot(self.facing))
            && delta.dot(self.facing.perp()).abs() <= SHELL_WIDTH * 0.5
    }

    fn shares_group(&self, other: &Self) -> bool {
        match (self.ability_state.group, other.ability_state.group) {
            (None, None) => self.approach == other.approach,
            (group, other_group) => group == other_group,
        }
    }

    pub(crate) fn passenger_count(&self) -> u8 {
        if self.kind.has_special_ability(Trait::Transport) && !self.ability_state.used {
            3
        } else {
            0
        }
    }

    pub(crate) fn flight_bank(&self) -> f32 {
        if !self.kind.has_special_ability(Trait::Bank)
            || matches!(
                self.state,
                EnemyState::Assault {
                    attack: Some(_),
                    ..
                }
            )
        {
            return 0.;
        }
        let time = self.ability_state.flight_time + (self.id % 5) as f32 * 0.19;
        (time * 6.4).sin().powi(3)
    }

    pub(crate) fn passenger_launch_pose(&self) -> Option<(f32, f32, f32)> {
        let launch = self.ability_state.launch.as_ref()?;
        let t = (launch.time / PassengerLaunch::DURATION).clamp(0., 1.);
        // Recover the turn from the carrier heading to the launch vector.
        // A crash throws the riders sideways at a steeper angle.
        let turn = if launch.side == 0. {
            0.
        } else {
            launch.side.signum()
                * (PassengerLaunch::LATERAL_SPEED / launch.velocity.length())
                    .min(1.)
                    .asin()
        };
        Some((t, turn, launch.height))
    }

    pub(super) fn deploy_passenger(&mut self, dt: f32) -> bool {
        let Some(launch) = &mut self.ability_state.launch else {
            return false;
        };
        let step = (PassengerLaunch::DURATION - launch.time).clamp(0., dt);
        self.pos += launch.velocity * step;
        self.stride = (self.stride + step * 6.).fract();
        launch.time += dt;
        if launch.time >= PassengerLaunch::DURATION {
            self.ability_state.launch = None;
        }
        true
    }

    pub(super) fn intercepts(&self, passenger: &Self, shot: &Shot) -> bool {
        if !self.can_guard_with_shell() || !self.covers_position(passenger.pos) {
            return false;
        }
        let delta = passenger.pos - self.pos;
        let start = shot.start - self.pos;
        let end = shot.end - self.pos;
        let from = start.dot(self.facing);
        let impact = end.dot(self.facing);
        if shot.splash > 0. {
            // A blast reaching the shell from the front is blocked. An arcing shell
            // landing within the footprint hits the canopy if it came from ahead.
            let over_canopy = (-SHELL_DEPTH..=18.).contains(&impact)
                && end.dot(self.facing.perp()).abs() <= SHELL_WIDTH * 0.5;
            (from >= 0. && over_canopy) || self.shell_crossing(end, delta)
        } else {
            self.shell_crossing(start, delta)
        }
    }

    fn shell_crossing(&self, source: Vec2, target: Vec2) -> bool {
        let from = source.dot(self.facing) - 18.;
        let to = target.dot(self.facing) - 18.;
        if from < 0. || to > 0. {
            return false;
        }
        let t = if from == to { 0. } else { from / (from - to) };
        source.lerp(target, t).dot(self.facing.perp()).abs() <= SHELL_WIDTH * 0.5
    }

    pub(super) fn direct_hit_width(&self, source: Vec2) -> f32 {
        let body = self.size() * 0.28;
        if self.shell_faces(source) {
            body + (SHELL_WIDTH * 0.5 - body)
                * crate::utils::math::smoothstep(self.shell_extension())
        } else {
            body
        }
    }

    pub(super) fn shell_faces(&self, source: Vec2) -> bool {
        self.ability_state.shell_guarding
            && self.can_guard_with_shell()
            && (source - self.pos).dot(self.facing) > 0.
    }
}

impl Battle {
    pub(super) fn spawn_escorted_bastion(&mut self, boss: bool, bearing: Vec2) {
        let size = Kind::RhinoBeetle.size(boss);
        let radius = self.hatch_radius(Kind::RhinoBeetle);
        let pos = self.outer_hatch_sites(bearing, radius, size).next();
        let Some(pos) = pos else { return };
        let escort = Kind::WoodAnt;
        let facing = -pos.normalize();
        let approach = WallTile::at_position(pos).outward();
        let bank = if self.moat { MOAT_OUTER } else { FENCE } + 22.;
        let slots = &ESCORT_SLOTS[..if boss { 4 } else { 2 }];
        // Nearby clearings may have room for a rear rank even when the first opening does not.
        let mut formation = (pos, Vec::new());
        let clear = |point: Vec2, size| {
            point.abs().max_element() >= bank
                && WallTile::at_position(point).outward() == approach
                && self.hatch_is_clear(point, size)
        };
        let candidates = [0., 24., 48., 72.].into_iter().flat_map(|inset| {
            [0., -22., 22., -42., 42.]
                .into_iter()
                .map(move |side| pos + facing * inset + facing.perp() * side)
        });
        for lead in candidates {
            if !clear(lead, size) {
                continue;
            }
            let heading = -lead.normalize();
            let followers: Vec<_> = slots
                .iter()
                .map(|slot| lead + heading * slot.x + heading.perp() * slot.y)
                .filter(|&point| clear(point, escort.size(false)))
                .collect();
            if followers.len() > formation.1.len() {
                formation = (lead, followers);
                if formation.1.len() == slots.len() {
                    break;
                }
            }
        }
        let (lead, followers) = formation;
        self.spawn_enemy(Kind::RhinoBeetle, boss, lead, EnemyState::Emerging(0.));
        for pos in followers {
            self.spawn_enemy(escort, false, pos, EnemyState::Emerging(0.));
        }
    }

    pub(super) fn escorts(&self) -> Vec<Option<Escort>> {
        let mut assignments = vec![None; self.enemies.len()];
        for (leader, bastion) in self
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| enemy.can_guard_with_shell())
        {
            let mut candidates: Vec<_> = self
                .enemies
                .iter()
                .enumerate()
                .filter(|(index, enemy)| {
                    assignments[*index].is_none()
                        && enemy.kind != Kind::RhinoBeetle
                        && !enemy.kind.flies()
                        && enemy.life > 0.
                        && matches!(enemy.state, EnemyState::Advance | EnemyState::Attack { .. })
                        && enemy.shares_group(bastion)
                        && bastion.covers_position(enemy.pos)
                })
                .map(|(index, enemy)| (index, enemy.pos.distance_squared(bastion.pos)))
                .collect();
            candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
            let pace = if matches!(bastion.state, EnemyState::Advance) {
                bastion.movement_speed(self.moat)
                    * self
                        .searchlight_clarity(bastion.pos)
                        .map_or(1., |light| light.speed_multiplier())
            } else {
                0.
            };
            let mut slots = ESCORT_SLOTS
                .map(|slot| bastion.pos + bastion.facing * slot.x + bastion.facing.perp() * slot.y);
            let mut free = slots.as_mut_slice();
            for (index, _) in candidates.into_iter().take(ESCORT_SLOTS.len()) {
                let pos = self.enemies[index].pos;
                let (closest, &target) = free
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        pos.distance_squared(**a)
                            .total_cmp(&pos.distance_squared(**b))
                    })
                    .unwrap();
                free.swap(0, closest);
                free = &mut free[1..];
                assignments[index] = Some(Escort {
                    leader,
                    target,
                    pace,
                });
            }
        }
        assignments
    }

    pub(super) fn admit_tunnel_followers(&mut self, index: usize, burrow: EnemyBurrow) {
        let leader = &self.enemies[index];
        let origin = leader.burrow_entry();
        let mut followers: Vec<_> = self
            .enemies
            .iter()
            .enumerate()
            .filter(|(candidate, enemy)| {
                *candidate != index
                    && enemy.kind.size_class(enemy.boss) <= EnemySize::Small
                    && !enemy.kind.flies()
                    && matches!(enemy.state, EnemyState::Advance)
                    && enemy.shares_group(leader)
                    && (enemy.pos - leader.pos).dot(leader.facing) <= 18.
                    && enemy.pos.distance_squared(leader.pos) <= 130_f32.powi(2)
                    && WallTile::at_position(enemy.pos).outward()
                        == WallTile::at_position(origin).outward()
            })
            .map(|(index, enemy)| (index, enemy.pos.distance_squared(origin)))
            .collect();
        followers.sort_by(|a, b| a.1.total_cmp(&b.1));
        if followers.is_empty() {
            return;
        }
        self.enemies[index].ability_state.used = true;
        let tangent = WallTile::at_position(burrow.landing).tangent();
        for ((follower, _), offset) in followers.into_iter().take(3).zip([-16., 16., 0.]) {
            let enemy = &mut self.enemies[follower];
            let shifted = burrow.landing + tangent * offset;
            let landing =
                if ground_exit_clear(self.hidden_scenery, &self.traps, shifted, enemy.size()) {
                    shifted
                } else {
                    burrow.landing
                };
            enemy.facing = (landing - enemy.pos).normalize_or(enemy.facing);
            enemy.detour = None;
            enemy.barrier_detour = None;
            enemy.state = EnemyState::Burrowing(EnemyBurrow {
                landing,
                progress: burrow.progress,
            });
        }
        self.effect(
            FxKind::TunnelPassage { entry: origin },
            burrow.landing,
            Vec2::Y,
            EnemyBurrow::DURATION + 0.30,
            54.,
        );
    }

    pub(super) fn release_passengers(&mut self) {
        let mut releases = Vec::new();
        for enemy in &mut self.enemies {
            if enemy.passenger_count() == 0 {
                continue;
            }
            let crashed = matches!(enemy.state, EnemyState::Dead(_));
            if !crashed && (!enemy.available() || enemy.pos.abs().max_element() > FORT - 38.) {
                continue;
            }
            enemy.ability_state.used = true;
            releases.push((
                enemy.pos,
                enemy.facing,
                enemy.size() * 0.30,
                enemy.ability_state.group,
                crashed,
            ));
        }
        for (pos, facing, height, group, crashed) in releases {
            let across = facing.perp();
            for side in [-1., 0., 1.] {
                let start = pos + across * (side * 12.) - facing * 10.;
                self.spawn_enemy(Kind::FireWasp, false, start, EnemyState::Advance);
                let passenger = self.enemies.last_mut().unwrap();
                passenger.ability_state.group = group;
                let velocity = facing * if crashed { 56. } else { 82. }
                    + across * side * PassengerLaunch::LATERAL_SPEED;
                passenger.facing = velocity.normalize_or(facing);
                passenger.ability_state.launch = Some(PassengerLaunch {
                    velocity,
                    side,
                    height: height - passenger.size() * 0.30,
                    time: 0.,
                });
                if crashed {
                    passenger.life *= 0.55;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hive::{Hatch, Side};

    fn add(battle: &mut Battle, kind: Kind, x: f32, y: f32) {
        battle.spawn_enemy(kind, false, Vec2::new(x, y), EnemyState::Advance);
        battle.enemies.last_mut().unwrap().facing = Vec2::NEG_Y;
    }

    #[test]
    fn bastion_opens_for_ground_brood_in_cover_and_folds_after_they_leave() {
        let mut battle = Battle::new(false);
        add(&mut battle, Kind::RhinoBeetle, 0., 500.);
        add(&mut battle, Kind::WoodAnt, 0., 470.);
        add(&mut battle, Kind::FireWasp, 0., 535.);
        add(&mut battle, Kind::WoodAnt, 75., 530.);
        battle.move_enemies(0.1);
        assert_eq!(battle.enemies[0].shell_extension(), 0.);

        let leader = &battle.enemies[0];
        let behind = leader.pos - leader.facing * 38.;
        add(&mut battle, Kind::WoodAnt, behind.x, behind.y);
        battle.move_enemies(0.1);
        let bastion = &battle.enemies[0];
        let opening = bastion.shell_extension();
        assert!(opening > 0. && opening < 1.);
        assert!(bastion.shell_faces(Vec2::ZERO));

        battle.enemies.truncate(1);
        battle.move_enemies(0.03);
        let bastion = &battle.enemies[0];
        assert!((0. ..opening).contains(&bastion.shell_extension()));
        assert!(!bastion.shell_faces(Vec2::ZERO));
        battle.move_enemies(0.1);
        assert_eq!(battle.enemies[0].shell_extension(), 0.);
    }

    #[test]
    fn automatic_bastions_hatch_with_escorts_around_the_perimeter() {
        let mut battle = Battle::new(false);
        for boss in [false, true] {
            let mut formations = 0;
            for sector in 0..24 {
                let angle = sector as f32 * std::f32::consts::TAU / 24.;
                battle.enemies.clear();
                battle.spawn_escorted_bastion(boss, Vec2::from_angle(angle));
                assert_eq!(battle.enemies[0].kind, Kind::RhinoBeetle);
                formations += usize::from(battle.enemies.len() > 1);
                for enemy in &battle.enemies {
                    assert!(battle.hatch_is_clear(enemy.pos, enemy.size()));
                }
                for enemy in &mut battle.enemies {
                    enemy.state = EnemyState::Advance;
                }
                assert_eq!(
                    battle.escorts().iter().flatten().count(),
                    battle.enemies.len() - 1
                );
            }
            assert!(
                formations >= 22,
                "only {formations} out of 24 had an escort"
            );
        }

        let mut solo = Battle::siege(Side::Outpost);
        solo.start_night();
        let hive = solo.hive.as_mut().unwrap();
        hive.wave = vec![Hatch {
            kind: Kind::RhinoBeetle,
            approach: Approach::North,
        }];
        solo.time = hive.next_hatch;
        solo.spawn_hive_wave();
        assert_eq!(solo.enemies[0].kind, Kind::RhinoBeetle);
        assert!(
            solo.enemies[1..]
                .iter()
                .any(|enemy| enemy.kind == Kind::WoodAnt)
        );
    }

    #[test]
    fn bastion_takes_frontal_damage_for_four_brood_and_exposes_them_to_rear_blasts() {
        let mut battle = Battle::new(false);
        add(&mut battle, Kind::RhinoBeetle, 0., 500.);
        for x in [-24., 24., -15., 15., 0.] {
            add(&mut battle, Kind::WoodAnt, x, 540.);
        }
        let escorts = battle.escorts();
        assert_eq!(escorts.iter().flatten().count(), 4);
        assert!(
            escorts
                .iter()
                .flatten()
                .all(|escort| (escort.pace - Kind::RhinoBeetle.spec().speed).abs() < 0.1)
        );
        let shot = Shot {
            id: 1,
            gun: Gun::Mortar,
            guard_weapon: None,
            guard_marine: false,
            start: Vec2::new(0., 300.),
            end: Vec2::new(0., 550.),
            elapsed: 0.,
            duration: 0.1,
            launch_ammo: None,
            damage: 30.,
            penetration: None,
            splash: 90.,
            target: 0,
            arc: 45.,
        };
        battle.shots.push(shot);
        battle.projectiles(0.1);
        assert!(battle.enemies[0].life < battle.enemies[0].max_life);
        for (index, escort) in escorts.iter().enumerate().skip(1) {
            let enemy = &battle.enemies[index];
            assert_eq!(enemy.life == enemy.max_life, escort.is_some());
        }
        let mut shot = Shot {
            id: 2,
            gun: Gun::Mortar,
            guard_weapon: None,
            guard_marine: false,
            start: Vec2::new(0., 720.),
            end: Vec2::new(0., 557.),
            elapsed: 0.,
            duration: 0.1,
            launch_ammo: None,
            damage: 15.,
            penetration: None,
            splash: 80.,
            target: 0,
            arc: 35.,
        };
        let ally = escorts.iter().position(Option::is_some).unwrap();
        assert!(!battle.enemies[0].intercepts(&battle.enemies[ally], &shot));
        shot.start = Vec2::new(0., 300.);
        shot.end = Vec2::new(108., 590.);
        assert!(!battle.enemies[0].intercepts(&battle.enemies[ally], &shot));
    }

    #[test]
    fn carrier_releases_once_on_crossing_or_crash() {
        for crash in [true, false] {
            let mut battle = Battle::new(false);
            add(&mut battle, Kind::LanternMoth, 0., FORT + 70.);
            battle.release_passengers();
            assert_eq!(battle.enemies.len(), 1);
            if crash {
                battle.enemies[0].state = EnemyState::Dead(0.);
                assert_eq!(battle.hostiles(), 1);
            } else {
                battle.enemies[0].pos.y = FORT - 45.;
            }
            battle.release_passengers();
            battle.release_passengers();
            assert_eq!(battle.enemies.len(), 4);
            for passenger in &battle.enemies[1..] {
                assert_eq!(passenger.kind, Kind::FireWasp);
                assert_eq!(passenger.life < passenger.max_life, crash);
                let (progress, turn, lift) = passenger.passenger_launch_pose().unwrap();
                let carrier_heading = passenger.facing.rotate(Vec2::from_angle(-turn));
                assert!(carrier_heading.distance(Vec2::NEG_Y) < 0.001);
                assert_eq!(progress, 0.);
                assert!(lift > 0.);
            }
            assert!(
                battle.enemies[1]
                    .ability_state
                    .launch
                    .as_ref()
                    .unwrap()
                    .velocity
                    .dot(
                        battle.enemies[3]
                            .ability_state
                            .launch
                            .as_ref()
                            .unwrap()
                            .velocity
                    )
                    < 0.
            );
        }
    }

    #[test]
    fn pike_darter_banks_to_both_sides_of_its_approach() {
        let mut battle = Battle::new(false);
        add(&mut battle, Kind::DiveDragonfly, 0., FORT + 800.);
        let enemy = &mut battle.enemies[0];
        let mut left = 0_f32;
        let mut right = 0_f32;
        for _ in 0..180 {
            enemy.fly_to_garrison(
                &mut [],
                1. / 60.,
                &mut battle.night_history,
                &mut Vec::new(),
            );
            left = left.min(enemy.pos.x);
            right = right.max(enemy.pos.x);
        }
        assert!(
            right - left > 72.,
            "aircraft should move across a full direct-hit diameter"
        );
    }

    #[test]
    fn ash_shroud_shortens_one_searchlight_and_respects_its_cooldown() {
        let mut battle = Battle::new(false);
        let tile = WallEquipment::Searchlight.legacy_tile();
        let mut light = Searchlight::new(tile);
        light.active = true;
        let pos = light.position() + light.aim * (light.range() * 0.9);
        battle.spawn_enemy(Kind::LanternMoth, false, pos, EnemyState::Advance);
        let moth = &mut battle.enemies[0];
        let mut lights = [Some(light); 2];
        let mut effects = Vec::new();
        moth.dim_searchlight(&mut lights, 0.01, &mut effects);
        moth.dim_searchlight(&mut lights, 0.01, &mut effects);
        assert_eq!(effects.len(), 1);
        assert_eq!(
            lights
                .iter()
                .flatten()
                .filter(|beam| beam.covers(pos))
                .count(),
            1
        );
    }

    #[test]
    fn tunnel_admits_only_three_light_ground_brood_from_its_approach() {
        let mut battle = Battle::new(false);
        add(&mut battle, Kind::RootGrub, 0., FENCE + 25.);
        for x in [-30., 0., 15., 30.] {
            add(&mut battle, Kind::WoodAnt, x, FENCE + 50.);
        }
        add(&mut battle, Kind::FireWasp, 0., FENCE + 42.);
        add(&mut battle, Kind::WoodAnt, -FENCE - 20., 0.);
        let passage = EnemyBurrow {
            landing: Vec2::new(0., FENCE - 34.),
            progress: 0.,
        };
        battle.admit_tunnel_followers(0, passage);
        assert!(battle.enemies[0].ability_state.used);
        assert!(matches!(
            battle.effects.last().unwrap().kind,
            FxKind::TunnelPassage { .. }
        ));
        let followers: Vec<_> = battle
            .enemies
            .iter()
            .filter(|enemy| matches!(enemy.state, EnemyState::Burrowing(_)))
            .collect();
        assert_eq!(followers.len(), 3);
        assert!(
            followers
                .iter()
                .all(|enemy| enemy.kind == Kind::WoodAnt && enemy.pos.y > FENCE)
        );
    }

    #[test]
    fn etching_refreshes_one_barrier_and_only_boosts_melee() {
        let mut battle = Battle::new(false);
        add(&mut battle, Kind::Bombardier, 0., FORT + 120.);
        add(&mut battle, Kind::WoodAnt, 0., FORT + 25.);
        add(&mut battle, Kind::VenomTick, 0., FORT + 125.);
        let wall = EtchedBarrier::Wall(WallTile::at_position(battle.enemies[0].pos));
        let other = EtchedBarrier::Wall(WallTile::at_position(Vec2::new(0., -FORT)));
        let mut etches = Vec::new();
        assert_eq!(
            wall.coating(&mut etches, &battle.enemies[0], 0.),
            (1., true)
        );
        assert_eq!(
            wall.coating(&mut etches, &battle.enemies[0], 3.),
            (1., true)
        );
        assert_eq!(etches.len(), 1);
        assert_eq!(
            wall.coating(&mut etches, &battle.enemies[1], 3.),
            (1.4, false)
        );
        assert_eq!(
            wall.coating(&mut etches, &battle.enemies[2], 3.),
            (1., false)
        );
        assert_eq!(
            other.coating(&mut etches, &battle.enemies[1], 3.),
            (1., false)
        );
        expire_etches(&mut etches, 7.);
        assert!(etches.is_empty());
    }
}
