use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Battle, Guard, TOWER_CAPACITY, WallTile, Yard};

const STAIR_FOOT: f32 = -36.;
const STAIR_LANDING: f32 = -11.;
const STAIR_SPEED: f32 = 44.;
const PLATFORM_SPEED: f32 = 70.;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TowerPost {
    pub(super) tile: WallTile,
    pub(super) seat: usize,
}

#[derive(Clone, Copy)]
pub(super) struct TowerAccess {
    pub(super) tile: WallTile,
    pub(super) center: Vec2,
}

impl TowerAccess {
    fn at_depth(self, depth: f32) -> Vec2 {
        self.center + self.tile.outward() * depth
    }

    fn depth(self, pos: Vec2) -> f32 {
        (pos - self.center).dot(self.tile.outward())
    }

    fn entrance(self, yard: &Yard) -> Option<Vec2> {
        // A tower sharing a searchlight slot may have building clearance at the
        // foot. Use the first reachable tread along the center of the stairs.
        (0..=(STAIR_LANDING - STAIR_FOOT) as u32)
            .map(|step| self.at_depth(STAIR_FOOT + step as f32))
            .find(|&pos| yard.open(pos))
    }

    pub(super) fn seat(self, index: usize) -> Vec2 {
        self.at_depth(4.) + self.tile.tangent() * (index as f32 * 19. - 9.5)
    }

    pub(super) fn height(self, pos: Vec2) -> f32 {
        ((self.depth(pos) - STAIR_FOOT) / (STAIR_LANDING - STAIR_FOOT)).clamp(0., 1.)
    }

    pub(super) fn on_stairs(self, pos: Vec2) -> bool {
        self.depth(pos) < STAIR_LANDING
    }
}

impl Guard {
    pub(super) fn climb_tower(
        &mut self,
        yard: &Yard,
        tower: TowerAccess,
        seat: Vec2,
        approach_speed: f32,
        stairs_busy: bool,
        dt: f32,
    ) {
        if self.tower == Some(tower.tile) {
            let (target, speed) = if tower.on_stairs(self.pos) {
                (tower.at_depth(STAIR_LANDING), STAIR_SPEED)
            } else {
                (seat, PLATFORM_SPEED)
            };
            self.walk_tower_to(target, speed * dt);
        } else if let Some(entrance) = tower.entrance(yard) {
            let target = if stairs_busy {
                entrance - tower.tile.outward() * 14.
            } else {
                entrance
            };
            if self.walk_to(yard, target, approach_speed * dt) && !stairs_busy {
                self.tower = Some(tower.tile);
            }
        } else {
            self.moving = false;
        }
    }

    pub(super) fn descend_tower(&mut self, yard: &Yard, tower: TowerAccess, dt: f32) {
        let landing = tower.at_depth(STAIR_LANDING);
        if tower.depth(self.pos) > STAIR_LANDING {
            self.walk_tower_to(landing, PLATFORM_SPEED * dt);
        } else if let Some(entrance) = tower.entrance(yard) {
            if self.walk_tower_to(entrance, STAIR_SPEED * dt) {
                self.tower = None;
            }
        } else {
            self.moving = false;
        }
    }

    fn walk_tower_to(&mut self, target: Vec2, budget: f32) -> bool {
        let offset = target - self.pos;
        self.walk(offset.clamp_length_max(budget));
        if offset.length_squared() <= budget * budget {
            self.pos = target;
            true
        } else {
            false
        }
    }
}

impl Battle {
    pub(super) fn staff_guard_posts(&mut self, field_count: usize) {
        let capacity = TOWER_CAPACITY as usize;
        let seats = self.watchtower_crew() as usize;
        let posts: Vec<_> = self
            .active_watchtowers()
            .take(seats / capacity)
            .flat_map(|tower| {
                (0..capacity).map(move |seat| TowerPost {
                    tile: tower.tile,
                    seat,
                })
            })
            .collect();
        for guard in &mut self.guards {
            if guard.tower_post.is_some_and(|post| !posts.contains(&post)) {
                guard.tower_post = None;
            }
        }
        self.recruit_guards(field_count + posts.len());
        for post in posts.into_iter().rev() {
            if self
                .guards
                .iter()
                .any(|guard| guard.tower_post == Some(post))
            {
                continue;
            }
            let seat = self.tower_access(post.tile).seat(post.seat);
            let index = self
                .guards
                .iter()
                .position(|guard| guard.on_patrol() && guard.pos == seat)
                .or_else(|| self.guards.iter().rposition(Guard::on_patrol))
                .unwrap();
            let guard = &mut self.guards[index];
            guard.tower_post = Some(post);
            guard.breach = None;
            guard.rally = None;
        }
    }

    pub(in crate::combat) fn release_tower_crew(&mut self, tile: WallTile) {
        for guard in &mut self.guards {
            if guard.tower_post.is_some_and(|post| post.tile == tile) {
                guard.tower_post = None;
            }
        }
        self.guard_defense.until_review = 0.;
    }

    pub(super) fn move_guard_to_tower(
        &self,
        guard: &mut Guard,
        yard: &Yard,
        access: TowerAccess,
        seat: Vec2,
        speed: f32,
        dt: f32,
    ) {
        let stairs_busy = guard.tower.is_none()
            && self
                .guards
                .iter()
                .any(|other| other.tower == Some(access.tile) && access.on_stairs(other.pos));
        guard.climb_tower(yard, access, seat, speed, stairs_busy, dt);
    }

    pub(super) fn tower_access(&self, tile: WallTile) -> TowerAccess {
        TowerAccess {
            tile,
            center: self.watchtower_position(tile),
        }
    }

    pub(super) fn step_off_tower(
        &self,
        guard: &mut Guard,
        assigned: Option<WallTile>,
        yard: &Yard,
        dt: f32,
    ) -> bool {
        let Some(tile) = guard.tower else {
            return false;
        };
        if self.watchtower(tile).is_none() || self.wall_section(tile).integrity == 0. {
            guard.tower = None;
            return false;
        }
        if assigned == Some(tile) {
            return false;
        }
        guard.descend_tower(yard, self.tower_access(tile), dt);
        true
    }

    pub(crate) fn guard_tower_height(&self, guard: Guard) -> Option<f32> {
        let tile = guard.tower?;
        (self.watchtower(tile).is_some() && self.wall_section(tile).integrity > 0.)
            .then(|| self.tower_access(tile).height(guard.pos))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{Research, WallEquipment};

    #[test]
    fn tower_crews_walk_to_the_stairs_and_climb_from_the_yard() {
        let tower = WallEquipment::Watchtower;
        let light = WallEquipment::Searchlight;
        for tile in WallEquipment::tiles() {
            for shared in [false, true] {
                let mut battle = Battle::new(true);
                battle.scrap = 1_000;
                if shared {
                    battle.research_upgrades.push(Research::SearchlightDesign);
                    for slot in WallEquipment::tiles().filter(|slot| slot.side() == tile.side()) {
                        assert!(battle.place_wall_equipment(light, slot));
                    }
                }
                assert!(battle.place_wall_equipment(tower, tile));
                battle.start_night();
                let access = battle.tower_access(tile);
                let entrance = access.entrance(&battle.guard_yard()).unwrap();
                let mut climbing = [false; 2];
                for _ in 0..240 {
                    let before = battle.guards.clone();
                    battle.tick_guards(0.05);
                    for (seat, climbed) in climbing.iter_mut().enumerate() {
                        let guard = battle.guards[seat + 2];
                        if let Some(height) = battle.guard_tower_height(guard) {
                            if before[seat + 2].tower.is_none() {
                                assert_eq!(guard.pos, entrance);
                            } else if height < 1. {
                                assert_eq!(
                                    guard.pos.dot(tile.tangent()),
                                    entrance.dot(tile.tangent())
                                );
                                assert_eq!(guard.facing, tile.outward());
                                assert!(guard.walk_phase().is_some());
                                *climbed = true;
                            }
                        }
                    }
                }
                assert_eq!(climbing, [true; 2], "{tile:?}, shared {shared}");
                assert!(battle.guard_on_watchtower(2), "{tile:?}, shared {shared}");
                assert!(battle.guard_on_watchtower(3), "{tile:?}, shared {shared}");
            }
        }
    }

    #[test]
    fn saving_during_a_climb_preserves_the_tower_and_animation_progress() {
        let mut battle = Battle::new(true);
        let tower = WallEquipment::Watchtower;
        assert!(battle.place_wall_equipment(tower, tower.legacy_tile()));
        battle.start_night();
        for _ in 0..240 {
            battle.tick_guards(0.05);
            let guard = battle.guards[2];
            let Some(height) = battle.guard_tower_height(guard) else {
                continue;
            };
            if !(0.1..0.9).contains(&height) {
                continue;
            }
            let mut restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
            restored.sync_guard_roster();
            assert_eq!(
                restored.guard_tower_height(restored.guards[2]),
                Some(height)
            );
            restored.tick_guards(0.05);
            let guard = restored.guards[2];
            assert!(restored.guard_tower_height(guard).unwrap() > height);
            assert!(guard.walk_phase().is_some());
            return;
        }
        panic!("guard did not climb the stairs");
    }
}
