use bevy::prelude::*;

use super::{
    Battle, DEPLOY_SPEED, DOOR_WALK_SPEED, Deployment, FORT, Guard, Research, Yard, armory_exit_y,
    armory_interior,
};

const MAX_DAY_PATROLLERS: u32 = 15;
const PATROL_EDGE: f32 = FORT - 54.;
const PATROL_STOPS: [Vec2; 8] = [
    Vec2::new(0., PATROL_EDGE),
    Vec2::new(PATROL_EDGE, PATROL_EDGE),
    Vec2::new(PATROL_EDGE, 0.),
    Vec2::new(PATROL_EDGE, -PATROL_EDGE),
    Vec2::new(0., -PATROL_EDGE),
    Vec2::new(-PATROL_EDGE, -PATROL_EDGE),
    Vec2::new(-PATROL_EDGE, 0.),
    Vec2::new(-PATROL_EDGE, PATROL_EDGE),
];

impl Battle {
    pub(crate) fn day_patrol_size(&self) -> u32 {
        Self::day_patrol_size_for(self.field_soldiers())
    }

    pub(crate) fn day_patrol_size_for(field_soldiers: u32) -> u32 {
        field_soldiers.min(MAX_DAY_PATROLLERS)
    }

    pub(in crate::combat) fn begin_day_patrol(&mut self) {
        self.reset_guard_defense();
        for guard in &mut self.guards {
            guard.health = guard.max_health();
            if matches!(guard.deployment, Some(Deployment::TakingPost)) {
                guard.deployment = None;
            }
            guard.rally = None;
            guard.breach = None;
            guard.cooldown = 0.;
            guard.recoil = 0.;
            guard.melee = None;
            guard.post_time = 0.;
            guard.patrol_stop = 0;
        }
    }

    pub(in crate::combat) fn tick_day_patrol(&mut self, dt: f32) {
        let patrol_size = self.day_patrol_size() as usize;
        self.staff_guard_posts(patrol_size);
        if !self.guards.is_empty() {
            let yard = self.guard_yard();
            let doors_open = self.guard_defense.armory_open == 1.;
            let marines = self.researched(Research::Marines);
            let mut field = 0;
            for index in 0..self.guards.len() {
                let mut guard = self.guards[index];
                guard.set_marine(marines);
                if let Some((access, seat)) = self.garrison_post(guard) {
                    if matches!(guard.deployment, Some(Deployment::EnteringArmory)) {
                        guard.deployment = Some(Deployment::LeavingArmory { delay: 0. });
                    }
                    if let Some(Deployment::LeavingArmory { delay }) = guard.deployment {
                        if guard.leave_armory(delay, doors_open, dt) {
                            guard.deployment = None;
                        }
                    } else if !self.step_off_tower(&mut guard, Some(access.tile), &yard, dt) {
                        if guard.pos != seat || guard.tower != Some(access.tile) {
                            self.move_guard_to_tower(
                                &mut guard,
                                &yard,
                                access,
                                seat,
                                DEPLOY_SPEED,
                                dt,
                            );
                        } else {
                            guard.moving = false;
                            guard.facing = access.tile.outward();
                        }
                    }
                } else {
                    if !self.step_off_tower(&mut guard, None, &yard, dt) {
                        if field < patrol_size {
                            guard.patrol(&yard, field, doors_open, dt);
                        } else {
                            guard.return_to_armory(&yard, index, doors_open, dt);
                        }
                    }
                    field += 1;
                }
                self.guards[index] = guard;
            }
            self.guards.retain(|guard| {
                !matches!(guard.deployment, Some(Deployment::EnteringArmory))
                    || !guard.inside_armory()
            });
        }
        let opening = self.guards.iter().any(|guard| guard.in_armory_doorway());
        self.move_armory_doors(opening, dt);
    }
}

impl Guard {
    fn patrol(&mut self, yard: &Yard, index: usize, doors_open: bool, dt: f32) {
        if matches!(self.deployment, Some(Deployment::EnteringArmory)) {
            self.deployment = Some(Deployment::LeavingArmory { delay: 0. });
        }
        if let Some(Deployment::LeavingArmory { delay }) = self.deployment {
            if self.leave_armory(delay, doors_open, dt) {
                self.deployment = None;
            }
            return;
        }
        if self.post_time > 0. {
            self.post_time = (self.post_time - dt).max(0.);
            self.moving = false;
            return;
        }

        let stop = (index * 3 + usize::from(self.patrol_stop)) % PATROL_STOPS.len();
        let pace = index * 7 % 11;
        let speed = 64. + pace as f32 * 2.;
        // Put soldiers with nearly matching speeds in different lanes so
        // they don't spend an entire circuit arriving at the same spot.
        let lane = [0., 18., -18.][pace % 3];
        let post = PATROL_STOPS[stop] * (1. + lane / PATROL_EDGE);
        if self.walk_to(yard, post, speed * dt) {
            self.patrol_stop = ((usize::from(self.patrol_stop) + 1) % PATROL_STOPS.len()) as u8;
            self.post_time = 0.7 + ((index + stop * 7) % 5) as f32 * 0.3;
        }
    }

    fn return_to_armory(&mut self, yard: &Yard, index: usize, doors_open: bool, dt: f32) {
        self.post_time = 0.;
        let interior = armory_interior(index);
        if self.in_armory_doorway() {
            self.deployment = Some(Deployment::EnteringArmory);
            if doors_open {
                let distance = interior.y - self.pos.y;
                self.walk(Vec2::Y * distance.clamp(0., DOOR_WALK_SPEED * dt));
            } else {
                self.moving = false;
            }
        } else {
            let exit = Vec2::new(interior.x, armory_exit_y());
            let speed = 102. + (index * 7 % 11) as f32 * 2.;
            if self.walk_to(yard, exit, speed * dt) {
                self.deployment = Some(Deployment::EnteringArmory);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{Job, Phase, WallEquipment, orders::FortOrder};

    fn advance_day(battle: &mut Battle, steps: usize) {
        for _ in 0..steps {
            battle.tick(0.05);
        }
    }

    #[test]
    fn full_patrol_passes_the_wall_posts_without_jumping_or_stacking() {
        let mut battle = Battle::new(false);
        battle.population = 12 + MAX_DAY_PATROLLERS;
        let mut traffic = Default::default();
        let mut last: Vec<Guard> = Vec::new();
        // Include the second circuit, when faster patrols catch up with
        // the guards waiting around the corners and the north wall.
        for _ in 0..(65 * 30) {
            battle.tick(1. / 30.);
            let poses = battle.guard_poses(&mut traffic);
            for (i, guard) in poses.iter().enumerate() {
                if guard.in_armory_doorway() {
                    continue;
                }
                if let Some(previous) = last.get(i).filter(|p| !p.in_armory_doorway()) {
                    // The fastest patrol walks at 84 units/second.
                    assert!(guard.pos.distance(previous.pos) <= 84. * 1.09 / 30.);
                }
                for other in &poses[i + 1..] {
                    if !other.in_armory_doorway() {
                        assert!(guard.pos.distance(other.pos) > 8.);
                    }
                }
            }
            last = poses;
        }
        assert_eq!(last.len(), MAX_DAY_PATROLLERS as usize);
    }

    #[test]
    fn a_tower_keeps_its_day_crew_at_dusk_and_leaves_one_soldier_on_patrol() {
        let mut battle = Battle::new(false);
        let tower = WallEquipment::Watchtower;
        battle.mark_researched(Research::GuardTowers);
        assert!(battle.place_wall_equipment(tower, tower.legacy_tile()));
        battle.assign(Job::Research, u32::MAX);
        assert_eq!(battle.assigned(Job::Soldiers), 3);
        assert_eq!(battle.day_patrol_size(), 1);
        advance_day(&mut battle, 220);
        assert_eq!(battle.guards.len(), 3);
        assert!(battle.guards[0].patrol_stop > 0);
        assert!(battle.guard_on_watchtower(1));
        assert!(battle.guard_on_watchtower(2));

        let saved = crate::platform::save::encode_binary("Tower duty", &battle).unwrap();
        let mut restored = crate::platform::save::load_bytes(&saved).unwrap();
        restored.start_night();
        assert!(restored.guard_on_watchtower(1));
        assert!(restored.guard_on_watchtower(2));
    }

    #[test]
    fn daytime_patrol_walks_and_rebalances_through_the_armory() {
        let mut battle = Battle::new(false);
        assert_eq!(battle.day_patrol_size(), 4);
        battle.population = 52;
        assert_eq!(battle.assigned(Job::Soldiers), 40);
        assert_eq!(battle.day_patrol_size(), 15);

        advance_day(&mut battle, 220);
        assert_eq!(battle.guards.len(), 15);
        assert!(battle.guards.iter().all(|guard| !guard.in_armory_doorway()));
        assert!(battle.guards.iter().any(|guard| guard.patrol_stop > 0));
        let positions: Vec<_> = battle.guards.iter().map(|guard| guard.pos).collect();
        advance_day(&mut battle, 40);
        assert!(
            battle.guards.iter().zip(positions).any(|(guard, pos)| {
                guard.pos.distance(pos) > 40. && guard.walk_phase().is_some()
            })
        );

        assert!(battle.issue_fort(FortOrder::Assign(Job::Research, 37)));
        assert_eq!(battle.assigned(Job::Soldiers), 6);
        assert_eq!(battle.day_patrol_size(), 6);
        assert_eq!(battle.guards.len(), 15);
        let entering = (0..220)
            .find_map(|_| {
                advance_day(&mut battle, 1);
                battle.guards.iter().position(|guard| {
                    matches!(guard.deployment, Some(Deployment::EnteringArmory))
                        && guard.walk_phase().is_some()
                        && guard.pos.y > armory_exit_y()
                })
            })
            .unwrap();
        assert_eq!(battle.armory_door_opening(), 1.);
        assert!(battle.guards[entering].facing.y > 0.);

        let saved = crate::platform::save::encode_binary("Day patrol", &battle).unwrap();
        let mut restored = crate::platform::save::load_bytes(&saved).unwrap();
        assert_eq!(restored.guards[entering].pos, battle.guards[entering].pos);
        advance_day(&mut restored, 220);
        assert_eq!(restored.guards.len(), 6);
        assert_eq!(restored.armory_door_opening(), 0.);

        assert!(restored.issue_fort(FortOrder::Assign(Job::Research, 29)));
        assert_eq!(restored.day_patrol_size(), 14);
        advance_day(&mut restored, 1);
        assert_eq!(restored.guards.len(), 14);
        assert!(
            restored.guards[6..]
                .iter()
                .all(|guard| guard.inside_armory())
        );

        assert!(restored.issue_fort(FortOrder::Assign(Job::Research, 28)));
        assert_eq!(restored.assigned(Job::Soldiers), 15);
        assert_eq!(restored.day_patrol_size(), 15);
        advance_day(&mut restored, 1);
        assert_eq!(restored.guards.len(), 15);
        assert!(restored.guards[14].inside_armory());
        advance_day(&mut restored, 100);
        assert!(
            restored
                .guards
                .iter()
                .all(|guard| !guard.in_armory_doorway())
        );

        assert!(restored.issue_fort(FortOrder::Assign(Job::Research, 3)));
        assert_eq!(restored.assigned(Job::Soldiers), 40);
        assert_eq!(restored.day_patrol_size(), 15);
        advance_day(&mut restored, 1);
        assert_eq!(restored.guards.len(), 15);
        assert_eq!(restored.armory_door_opening(), 0.);
    }

    #[test]
    fn dawn_reuses_the_garrison_and_dusk_deploys_from_current_positions() {
        let mut battle = Battle::new(false);
        battle.population = 32;
        battle.mark_researched(Research::Marines);
        battle.start_night();
        for _ in 0..220 {
            battle.tick_guards(0.05);
        }
        for guard in &mut battle.guards {
            guard.health *= 0.5;
        }
        let positions: Vec<_> = battle.guards.iter().map(|guard| guard.pos).collect();
        battle.time = battle.duration;
        battle.next_spawn = battle.time as f32 + 1.;
        battle.boss_sent = true;
        battle.tick(0.);
        assert_eq!(battle.phase, Phase::Day);
        assert_eq!(battle.guards.len(), positions.len());
        assert!(
            battle
                .guards
                .iter()
                .zip(positions)
                .all(|(guard, pos)| guard.pos == pos)
        );
        assert!(
            battle
                .guards
                .iter()
                .all(|guard| guard.health_fraction() == 1.)
        );
        let patrol_size = battle.day_patrol_size() as usize;
        assert!(patrol_size < battle.guards.len());
        advance_day(&mut battle, 220);
        assert_eq!(battle.guards.len(), patrol_size);
        assert_eq!(battle.armory_door_opening(), 0.);

        let patrol_position = battle.guards[0].pos;
        battle.start_night();
        assert_eq!(battle.guards.len(), battle.assigned(Job::Soldiers) as usize);
        assert_eq!(battle.guards[0].pos, patrol_position);
        assert!(matches!(
            battle.guards[0].deployment,
            Some(Deployment::TakingPost)
        ));
        assert!(
            battle.guards[patrol_size..]
                .iter()
                .all(|guard| guard.inside_armory())
        );
    }
}
