use bevy::{math::FloatOrd, prelude::*};
use serde::{Deserialize, Serialize};

use super::{Battle, Enemy, EnemyState, FORT, FxKind, Guard, WeaponSource, Yard};

const PURSUIT_RANGE: f32 = 175.;
const PURSUIT_SPEED: f32 = 108.;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct KnifeStrike {
    target: u64,
    pub(crate) time: f32,
}

impl KnifeStrike {
    pub(crate) const DAMAGE: f32 = 1.;
    pub(crate) const IMPACT: f32 = 0.28;
    pub(crate) const INTERVAL: f32 = 1.15;
}

impl Guard {
    pub(crate) fn knife_drawn(&self, ammo: u32) -> bool {
        self.on_patrol() && self.recoil == 0. && ammo < self.weapon.ammo()
    }
}

impl Enemy {
    fn within_melee_reach(&self, from: Vec2) -> bool {
        from.distance_squared(self.pos) <= (self.contact_reach() + 2.).powi(2)
    }

    fn melee_target(&self, from: Vec2, yard: &Yard) -> bool {
        // A diving flyer only comes within reach while striking a soldier.
        let reachable = if self.kind.flies() {
            matches!(
                self.state,
                EnemyState::Assault {
                    attack: Some(_),
                    ..
                }
            ) && !self.kind.spits()
                && self.within_melee_reach(from)
        } else {
            matches!(
                self.state,
                EnemyState::Assault { .. } | EnemyState::Advance | EnemyState::Breach { .. }
            )
        };
        reachable && self.pos.abs().max_element() < FORT && yard.clear(from, self.pos)
    }
}

impl Battle {
    pub(super) fn fight_with_knife(&mut self, guard: &mut Guard, yard: &Yard, dt: f32) -> bool {
        let mut strike = if let Some(strike) = guard.melee {
            strike
        } else {
            let Some(enemy) = self
                .enemies
                .iter()
                .filter(|enemy| guard.pos.distance_squared(enemy.pos) <= PURSUIT_RANGE.powi(2))
                .filter(|enemy| enemy.melee_target(guard.pos, yard))
                .min_by_key(|enemy| FloatOrd(guard.pos.distance_squared(enemy.pos)))
            else {
                return false;
            };
            guard.detour = None;
            let offset = enemy.pos - guard.pos;
            guard.facing = offset.normalize_or(guard.facing);
            if !enemy.within_melee_reach(guard.pos) {
                let step = (offset.length() - enemy.contact_reach()).min(PURSUIT_SPEED * dt);
                guard.walk(guard.facing * step);
                return true;
            }
            guard.moving = false;
            KnifeStrike {
                target: enemy.id,
                time: 0.,
            }
        };

        let previous = strike.time;
        strike.time += dt;
        // Recheck the original target at contact. A miss cannot hit its neighbor.
        if previous < KnifeStrike::IMPACT
            && let Some(enemy) = self
                .enemies
                .iter_mut()
                .find(|enemy| enemy.id == strike.target)
            && enemy.within_melee_reach(guard.pos)
            && enemy.melee_target(guard.pos, yard)
        {
            guard.facing = (enemy.pos - guard.pos).normalize_or(guard.facing);
            if strike.time >= KnifeStrike::IMPACT {
                let damage = KnifeStrike::DAMAGE
                    * enemy
                        .kind
                        .damage_multiplier_with_penetration(enemy.boss, 0.);
                let contact = guard.pos + guard.facing * guard.pos.distance(enemy.pos).min(19.);
                if self
                    .night_history
                    .hit_enemy(enemy, damage, WeaponSource::Knife)
                {
                    self.kills += 1;
                    self.night_kills += 1;
                }
                self.effect(FxKind::Hit, contact, guard.facing, 0.13, 9.);
            }
        }
        guard.melee = (strike.time < KnifeStrike::INTERVAL).then_some(strike);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{GuardWeapon, Kind, Sound, WallTile};

    fn encounter(distance: f32) -> Battle {
        let mut battle = Battle::new(true);
        battle.start_night();
        battle.ammo = 0;
        battle.guards = vec![Guard::new(Vec2::NEG_Y * 30., Vec2::X, GuardWeapon::Rifle)];
        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            battle.guards[0].pos + Vec2::Y * distance,
            EnemyState::Assault {
                tile: WallTile::at(Vec2::Y, Vec2::ZERO),
                attack: None,
            },
        );
        battle
    }

    #[test]
    fn patroller_closes_in_and_lands_one_weak_knife_strike_even_after_loading() {
        let mut battle = encounter(60.);
        let before = battle.enemies[0].life;
        battle.tick_guards(0.05);
        assert!(battle.guards[0].walk_phase().is_some());
        assert!(battle.guards[0].knife_drawn(battle.ammo));
        assert!(battle.guards[0].pos.y > -30.);
        assert!(battle.guards[0].melee.is_none());
        for _ in 0..15 {
            battle.tick_guards(0.05);
            if battle.guards[0].melee.is_some() {
                break;
            }
        }
        let guard = battle.guards[0];
        assert_eq!(guard.facing, Vec2::Y);
        assert!(guard.walk_phase().is_none());
        battle.tick_guards(KnifeStrike::IMPACT - guard.melee.unwrap().time - 0.01);
        assert_eq!(battle.enemies[0].life, before);
        let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
        battle.tick_guards(0.02);
        let after = battle.enemies[0].life;
        assert!(after < before && before - after <= 1.);
        battle.tick_guards(0.6);
        assert!(battle.guards[0].knife_drawn(battle.ammo));
        assert_eq!(battle.enemies[0].life, after);
        assert_eq!(battle.ammo, 0);
        assert!(battle.shots.is_empty());
        assert!(
            !battle
                .sounds
                .iter()
                .any(|sound| matches!(sound, Sound::Fire { .. }))
        );
        assert!(matches!(battle.effects.as_slice(), [fx] if matches!(fx.kind, FxKind::Hit)));
        let report = battle.night_history.current.as_ref().unwrap();
        let row = report
            .weapons
            .iter()
            .find(|row| row.source == WeaponSource::Knife)
            .unwrap();
        assert_eq!(row.damage, before - after);
    }

    #[test]
    fn a_knife_strike_misses_if_the_target_moves_away_and_can_finish_a_wounded_enemy_later() {
        let mut battle = encounter(21.);
        battle.enemies[0].life = 0.5;
        let start = battle.enemies[0].pos;
        battle.tick_guards(0.1);
        battle.enemies[0].pos += Vec2::Y * 40.;
        battle.tick_guards(0.2);
        assert_eq!(battle.enemies[0].life, 0.5);
        assert!(battle.effects.is_empty());
        battle.enemies[0].pos = start;
        for _ in 0..28 {
            battle.tick_guards(0.05);
        }
        assert!(matches!(battle.enemies[0].state, EnemyState::Dead(_)));
        assert_eq!((battle.kills, battle.night_kills), (1, 1));
        let report = battle.night_history.current.as_ref().unwrap();
        assert_eq!(report.enemies[0].1.killed, 1);
    }

    #[test]
    fn resupply_cancels_the_windup_and_the_last_shot_leads_back_to_melee() {
        for weapon in [GuardWeapon::Rifle, GuardWeapon::Bazooka] {
            let mut battle = encounter(22.);
            battle.guards[0].weapon = weapon;
            battle.guards[0].set_marine(true);
            battle.ammo = weapon.ammo() - 1;
            battle.tick_guards(0.1);
            assert!(battle.guards[0].melee.is_some());
            assert!(battle.guards[0].knife_drawn(battle.ammo));
            assert_eq!(battle.ammo, weapon.ammo() - 1);
            battle.ammo = weapon.ammo();
            assert!(!battle.guards[0].knife_drawn(battle.ammo));
            battle.tick_guards(0.05);
            assert!(battle.guards[0].melee.is_none());
            assert_eq!(battle.ammo, 0);
            assert_eq!(battle.guards[0].frame(), 3);
            assert!(!battle.guards[0].knife_drawn(battle.ammo));
            assert!(
                battle
                    .sounds
                    .iter()
                    .any(|sound| matches!(sound, Sound::Fire { .. }))
            );
            battle.tick_guards(0.05);
            assert!(battle.guards[0].melee.is_none());
            battle.tick_guards(0.2);
            assert!(battle.guards[0].melee.is_some());
        }
    }

    #[test]
    fn previous_melee_saves_and_reports_still_load() {
        let mut battle = encounter(21.);
        battle.tick_guards(KnifeStrike::IMPACT);
        let old = ron::to_string(&battle)
            .unwrap()
            .replace("melee:Some", "kick:Some")
            .replace("source:Knife", "source:Kick");
        let restored: Battle = ron::from_str(&old).unwrap();
        assert_eq!(restored.guards[0].melee.unwrap().time, KnifeStrike::IMPACT);
        assert!(
            restored
                .night_history
                .current
                .unwrap()
                .weapons
                .iter()
                .any(|row| row.source == WeaponSource::Knife && row.damage > 0.)
        );
    }

    #[test]
    fn a_knife_strike_cannot_reach_through_the_wall_or_hit_an_airborne_target() {
        let mut battle = encounter(21.);
        let yard = battle.guard_yard();
        let enemy = &mut battle.enemies[0];
        enemy.pos = Vec2::Y * (FORT + 1.);
        assert!(!enemy.melee_target(Vec2::Y * (FORT - 18.), &yard));
        enemy.pos = Vec2::Y * 20.;
        enemy.kind = Kind::DiveDragonfly;
        assert!(!enemy.melee_target(Vec2::ZERO, &yard));
        enemy.state = EnemyState::Assault {
            tile: WallTile::at_position(enemy.pos),
            attack: Some(0.1),
        };
        assert!(enemy.melee_target(Vec2::ZERO, &yard));
    }
}
