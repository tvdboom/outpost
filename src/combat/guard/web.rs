use super::*;
use crate::utils::math::smoothstep;

const WEB_COOLDOWN: f32 = 3.4;
const WEB_CAPACITY: usize = 5;
const MAX_SPREAD: f32 = 0.56;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct WebAttack {
    pub(crate) time: f32,
    spread: f32,
}

impl WebAttack {
    pub(crate) const RELEASE: f32 = 0.18;
    pub(crate) const CATCH: f32 = 0.43;
    pub(crate) const REEL: f32 = 0.57;
    pub(crate) const BITE: f32 = 1.27;
    pub(crate) const END: f32 = 1.59;

    pub(crate) fn reach(size: f32) -> f32 {
        156. + size * 0.26
    }

    pub(crate) fn half_width(self, distance: f32) -> f32 {
        15. + distance * self.spread
    }

    pub(crate) fn pull(self) -> f32 {
        smoothstep((self.time - Self::REEL) / (Self::BITE - Self::REEL))
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct WebbedGuard {
    source: u64,
    anchor: Vec2,
}

impl Guard {
    pub(crate) fn webbed_by(self) -> Option<u64> {
        self.web.map(|web| web.source)
    }

    pub(crate) fn web_anchor(self) -> Option<Vec2> {
        self.web.map(|web| web.anchor)
    }
}

impl Enemy {
    pub(crate) fn web_attack(&self) -> Option<WebAttack> {
        self.ability_state
            .web
            .filter(|_| self.life > 0. && matches!(self.state, EnemyState::Assault { .. }))
    }

    pub(crate) fn web_mouth(&self) -> Vec2 {
        self.pos + self.facing * (self.size() * 0.28)
    }

    fn web_targets(&self, guards: &[Guard], yard: &Yard, web: WebAttack) -> Vec<usize> {
        let reach = WebAttack::reach(self.size());
        let mut targets: Vec<_> = guards
            .iter()
            .enumerate()
            .filter(|(_, guard)| {
                guard.alive()
                    && guard.web.is_none()
                    && guard.on_patrol()
                    && guard.tower.is_none()
                    && !guard.in_armory_doorway()
            })
            .filter_map(|(index, guard)| {
                let delta = guard.pos - self.pos;
                let ahead = delta.dot(self.facing);
                (ahead > 0.
                    && ahead <= reach
                    && delta.dot(self.facing.perp()).abs() <= web.half_width(ahead)
                    && yard.clear(self.web_mouth(), guard.pos))
                .then_some((index, delta.length_squared()))
            })
            .collect();
        targets.sort_by(|a, b| a.1.total_cmp(&b.1));
        targets
            .into_iter()
            .take(WEB_CAPACITY)
            .map(|(index, _)| index)
            .collect()
    }

    pub(super) fn cast_web(
        &mut self,
        guards: &mut [Guard],
        yard: &Yard,
        dt: f32,
        night_history: &mut NightHistory,
    ) -> bool {
        self.ability_state.cooldown = (self.ability_state.cooldown - dt).max(0.);
        let mut web = if let Some(web) = self.web_attack() {
            web
        } else {
            if self.ability_state.cooldown > 0. {
                return false;
            }
            let mut web = WebAttack {
                time: 0.,
                spread: MAX_SPREAD,
            };
            let targets = self.web_targets(guards, yard, web);
            if targets.len() < 2 {
                return false;
            }
            web.spread = targets
                .iter()
                .map(|&index| {
                    let delta = guards[index].pos - self.pos;
                    let side = delta.dot(self.facing.perp()).abs();
                    (side + 9.) / delta.dot(self.facing).max(16.)
                })
                .fold(0.24, f32::max)
                .min(MAX_SPREAD);
            self.detour = None;
            self.ability_state.cooldown = WEB_COOLDOWN;
            web
        };

        let previous = web.time;
        web.time += dt;
        if previous < WebAttack::CATCH && web.time >= WebAttack::CATCH {
            for index in self.web_targets(guards, yard, web) {
                let guard = &mut guards[index];
                guard.web = Some(WebbedGuard {
                    source: self.id,
                    anchor: guard.pos,
                });
                guard.facing = (guard.pos - self.web_mouth()).normalize_or(self.facing);
                guard.moving = false;
                guard.recoil = 0.;
                guard.melee = None;
                guard.detour = None;
            }
        }

        let mouth = self.web_mouth();
        for guard in guards.iter_mut().filter(|guard| guard.alive()) {
            let Some(victim) = guard.web.filter(|victim| victim.source == self.id) else {
                continue;
            };
            guard.pos = victim.anchor.lerp(mouth, web.pull());
            if web.time >= WebAttack::BITE {
                night_history.soldier_hit(self.spawn_night, self.kind, guard.health, 0.);
                guard.health = 0.;
                guard.web = None;
            }
        }

        self.ability_state.web = (web.time < WebAttack::END).then_some(web);
        true
    }
}

impl Battle {
    pub(in crate::combat) fn release_webbed_guards(&mut self) {
        for guard in &mut self.guards {
            if let Some(web) = guard.web
                && !self
                    .enemies
                    .iter()
                    .any(|enemy| enemy.id == web.source && enemy.web_attack().is_some())
            {
                guard.web = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Kind;

    fn web_battle(positions: &[(f32, f32)]) -> Battle {
        let mut battle = Battle::new(false);
        battle.population =
            battle.population - battle.assigned(Job::Soldiers) + positions.len() as u32;
        battle.start_night();
        battle.ammo = 0;
        battle.guards = positions
            .iter()
            .map(|&(x, y)| Guard::new(Vec2::new(x, y), Vec2::Y, GuardWeapon::Rifle))
            .collect();
        let origin = Vec2::new(220., 214.);
        battle.spawn_enemy(
            Kind::CrownTarantula,
            true,
            origin,
            EnemyState::Assault {
                tile: WallTile::at_position(origin),
                attack: None,
            },
        );
        battle.enemies[0].facing = Vec2::NEG_Y;
        battle
    }

    #[test]
    fn crown_web_catches_reels_and_devours_five_soldiers_after_loading() {
        let mut battle = web_battle(&[
            (215., 140.),
            (231., 124.),
            (225., 105.),
            (214., 94.),
            (236., 78.),
            (235., 62.),  // Beyond capacity
            (235., -5.),  // Beyond range
            (225., 233.), // Behind the tarantula
            (164., 113.), // Behind the armory wall
            (230., 132.), // On a tower
        ]);
        let tower_tile = WallTile::at_position(battle.guards[9].pos);
        battle.guards[9].tower = Some(tower_tile);
        let population = battle.population;
        let start = battle.guards[0].pos;
        let spider = battle.enemies[0].id;

        battle.move_enemies(0.25);
        assert!(battle.enemies[0].web_attack().is_some());
        assert!(battle.guards.iter().all(|guard| guard.web.is_none()));
        battle.move_enemies(0.20);
        assert!(
            battle.guards[..5]
                .iter()
                .all(|guard| guard.webbed_by() == Some(spider))
        );
        assert!(battle.guards[5..].iter().all(|guard| guard.web.is_none()));
        battle.tick_guards(0.10);
        assert_eq!(battle.guards[0].pos, start);

        let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
        battle.move_enemies(0.48);
        let mouth = battle.enemies[0].web_mouth();
        assert!(battle.guards[0].pos.distance(mouth) < start.distance(mouth));
        assert_eq!(battle.population, population);
        battle.move_enemies(0.36);
        assert_eq!(battle.guards.len(), 5);
        assert_eq!(battle.population, population - 5);
        battle.night_history.finish();
        let tally = &battle.night_reports()[0]
            .enemies
            .iter()
            .find(|(kind, _)| *kind == Kind::CrownTarantula)
            .unwrap()
            .1;
        assert_eq!(tally.soldiers_killed, 5);
        assert_eq!(tally.soldier_damage, 5. * GUARD_HEALTH);
    }

    #[test]
    fn a_dead_tarantula_releases_its_webbed_soldiers() {
        let mut battle = web_battle(&[(215., 140.), (231., 124.), (225., 105.)]);
        battle.move_enemies(0.82);
        assert!(battle.guards.iter().all(|guard| guard.web.is_some()));
        assert!(crate::combat::hit_enemy(&mut battle.enemies[0], f32::MAX));
        battle.move_enemies(0.05);

        assert_eq!(battle.guards.len(), 3);
        assert!(
            battle
                .guards
                .iter()
                .all(|guard| guard.web.is_none() && guard.alive())
        );
    }
}
