use bevy::{math::bounding::Aabb2d, prelude::*};

use crate::combat::{
    Battle, FENCE, FORT, FORT_SCALE, FencePanel, Phase, Searchlight, WALL_DEPTH, WALL_TILE_WIDTH,
    WallEquipment, WallTile, Watchtower,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Site {
    Workshop,
    Garage,
    Armory,
    Shelter,
    Engineers,
}

impl Site {
    pub const ALL: [Self; 5] = [
        Self::Workshop,
        Self::Garage,
        Self::Armory,
        Self::Shelter,
        Self::Engineers,
    ];

    pub fn map_name(self) -> &'static str {
        match self {
            Self::Workshop => "Research",
            Self::Garage => "Expeditions",
            Self::Armory => "Armory",
            Self::Shelter => "Shelter",
            Self::Engineers => "Engineering",
        }
    }

    pub fn site_name(self) -> &'static str {
        match self {
            Self::Workshop => "Research workshop",
            Self::Garage => "Expedition garage",
            Self::Armory => "Armory",
            Self::Shelter => "Survivor shelter",
            Self::Engineers => "Engineering depot",
        }
    }

    pub fn asset(self) -> &'static str {
        match self {
            Self::Workshop => "research",
            Self::Garage => "garage",
            Self::Armory => "armory",
            Self::Shelter => "shelter",
            Self::Engineers => "engineering",
        }
    }

    pub fn layout(self) -> (Vec2, Vec2) {
        let (x, y, w, h) = match self {
            Self::Workshop => (-103., 111., 101., 104.),
            Self::Garage => (10., -101., 119., 103.),
            Self::Armory => (84., 118., 127., 104.),
            Self::Shelter => (-113., -62., 112., 102.),
            Self::Engineers => (119., -29., 105., 90.),
        };
        (Vec2::new(x, y) * FORT_SCALE, Vec2::new(w, h))
    }

    pub fn accessible(self, phase: Phase) -> bool {
        phase == Phase::Day
    }
}

pub const JEEP_POS: Vec2 = Vec2::new(117. * FORT_SCALE, -134. * FORT_SCALE);
pub const JEEP_SIZE: Vec2 = Vec2::new(34., 64.);

pub(crate) struct CampProp {
    pub pos: Vec2,
    pub size: Vec2,
    pub angle: f32,
}

impl CampProp {
    const fn new(x: f32, y: f32, width: f32, height: f32, angle: f32) -> Self {
        Self {
            pos: Vec2::new(x * FORT_SCALE, y * FORT_SCALE),
            size: Vec2::new(width, height),
            angle,
        }
    }

    pub(crate) fn footprint(&self) -> Aabb2d {
        let axis = Vec2::from_angle(self.angle);
        let size = Vec2::new(self.size.dot(axis.abs()), self.size.dot(axis.perp().abs()));
        Aabb2d::new(self.pos, size * 0.5 + Vec2::splat(2.))
    }
}

// Matches the order of the prop textures in Art.
pub(crate) const CAMP_PROPS: [CampProp; 7] = [
    CampProp::new(-97., -168., 65., 23., 0.04),
    CampProp::new(176., -98., 39., 27., 0.10),
    CampProp::new(-169., 49., 35., 28., -0.03),
    CampProp::new(-179., -133., 42., 37., 0.13),
    CampProp::new(-165., 153., 31., 27., -0.12),
    CampProp::new(171., 154., 43., 30., 0.09),
    CampProp::new(41., 19., 42., 33., 0.04),
];

pub(crate) const ANTENNA_FOOTING: Vec2 = Vec2::new(-36. * FORT_SCALE, 27. * FORT_SCALE);
pub(crate) const ANTENNA_FOOTING_SIZE: Vec2 = Vec2::new(34., 18.);
pub(crate) const ANTENNA_POS: Vec2 = Vec2::new(ANTENNA_FOOTING.x + 6., ANTENNA_FOOTING.y + 32.);
pub(crate) const ANTENNA_SIZE: Vec2 = Vec2::new(48., 81.);
pub(crate) const ARMORY_TEXTURE_SIZE: Vec2 = Vec2::new(384., 334.);
pub(crate) const DOOR_TRAVEL_TIME: f32 = 0.46;
pub(crate) const ARMORY_DOORS: Rect = Rect {
    min: Vec2::new(138., 238.),
    max: Vec2::new(252., 322.),
};

pub(crate) fn armory_door_point(pixel: Vec2) -> Vec2 {
    building_point(Site::Armory, ARMORY_TEXTURE_SIZE, pixel)
}

pub(crate) fn garage_doorway() -> Rect {
    let texture_size = Vec2::new(384., 334.);
    Rect::from_corners(
        building_point(Site::Garage, texture_size, Vec2::new(122., 225.)),
        building_point(Site::Garage, texture_size, Vec2::new(265., 303.)),
    )
}

fn building_point(site: Site, texture_size: Vec2, pixel: Vec2) -> Vec2 {
    let (center, size) = site.layout();
    center + (pixel / texture_size - Vec2::splat(0.5)) * size * Vec2::new(1., -1.)
}

pub const GATE_POS: Vec2 = Vec2::new(WALL_TILE_WIDTH, -FORT);
pub const FORT_GATE_CLOSE: f32 = 2.92;
pub const FENCE_GATE_CLOSE: f32 = 3.2;
pub const FENCE_GATE_HALF_GAP: f32 = 25.;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FortTarget {
    Mount(usize),
    Trap(u64),
    WallBuild(WallTile),
    Watchtower(WallTile),
    Searchlight(WallTile),
    Site(Site),
    Antenna,
    Repair(RepairTarget),
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RepairTarget {
    Wall(WallTile),
    Fence(FencePanel),
}

impl RepairTarget {
    pub(crate) fn center(self) -> Vec2 {
        match self {
            Self::Wall(tile) => tile.center(),
            Self::Fence(panel) => panel.center(),
        }
    }

    pub(crate) fn integrity(self, battle: &Battle) -> f32 {
        match self {
            Self::Wall(tile) => battle.wall_section(tile).integrity,
            Self::Fence(panel) => battle.fence.panel_integrity(panel),
        }
    }
}

impl FortTarget {
    pub fn accessible(self, battle: &Battle) -> bool {
        match self {
            Self::Mount(slot) => {
                battle.phase != Phase::Lost
                    && battle
                        .mounts
                        .get(slot)
                        .is_some_and(|mount| mount.visible_in(battle))
            }
            Self::Trap(id) => {
                battle.phase == Phase::Day
                    && battle.trap(id).is_some_and(|trap| battle.can_see(trap.pos))
            }
            Self::Searchlight(tile) => {
                battle.phase != Phase::Lost
                    && battle.searchlight(tile).is_some()
                    && battle.wall_section(tile).integrity > 0.
            }
            Self::Watchtower(tile) => {
                battle.phase != Phase::Lost
                    && battle.watchtower(tile).is_some()
                    && battle.wall_section(tile).integrity > 0.
            }
            Self::WallBuild(tile) => {
                battle.phase == Phase::Day
                    && WallEquipment::ALL
                        .into_iter()
                        .any(|equipment| battle.wall_equipment_slot_open(equipment, tile))
            }
            Self::Site(site) => site.accessible(battle.phase),
            Self::Antenna => battle.phase == Phase::Day && battle.has_broadcast_antenna(),
            Self::Repair(target) => {
                battle.phase == Phase::Day
                    && (!matches!(target, RepairTarget::Fence(_)) || battle.fence.built)
                    && target.integrity(battle) < 1.
            }
        }
    }

    pub fn at(battle: &Battle, point: Vec2, parked_jeep: bool) -> Option<Self> {
        if battle.phase == Phase::Lost {
            return None;
        }
        if Self::Antenna.accessible(battle)
            && Rect::from_center_size(ANTENNA_POS, ANTENNA_SIZE).contains(point)
        {
            return Some(Self::Antenna);
        }
        if let Some(target) =
            Self::searchlight_at(battle, point).or_else(|| Self::watchtower_at(battle, point))
        {
            return Some(target);
        }
        if battle.phase == Phase::Day
            && let Some(target) = battle
                .traps
                .iter()
                .filter_map(|trap| {
                    let distance = trap.pos.distance_squared(point);
                    (distance <= trap.kind.footprint().powi(2) && battle.can_see(trap.pos))
                        .then_some((Self::Trap(trap.id), distance))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(target, _)| target)
        {
            return Some(target);
        }
        if battle.phase == Phase::Day
            && let Some(target) = WallEquipment::tiles()
                .filter_map(|tile| {
                    let distance = point.distance_squared(battle.wall_build_position(tile));
                    (distance <= 25. * 25. && Self::WallBuild(tile).accessible(battle))
                        .then_some((Self::WallBuild(tile), distance))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(target, _)| target)
        {
            return Some(target);
        }
        let edge = point.abs().max_element();
        let repair = if (edge - FORT).abs() <= WALL_DEPTH * 0.5 {
            Some(RepairTarget::Wall(WallTile::at_position(point)))
        } else if (edge - FENCE).abs() <= battle.fence.panel_height() * 0.5 {
            Some(RepairTarget::Fence(FencePanel::at_contact(point)))
        } else {
            None
        };
        if let Some(target) = repair
            .map(Self::Repair)
            .filter(|target| target.accessible(battle))
        {
            return Self::weapon_at(battle, point).or(Some(target));
        }
        Self::mount_at(battle, point, false).or_else(|| {
            let in_bounds =
                |center, size: Vec2| Rect::from_center_size(center, size).contains(point);
            Site::ALL.into_iter().find_map(|site| {
                let (pos, size) = site.layout();
                (site.accessible(battle.phase)
                    && (in_bounds(pos, size + Vec2::new(18., 8.))
                        || (site == Site::Garage && parked_jeep && in_bounds(JEEP_POS, JEEP_SIZE))))
                .then_some(Self::Site(site))
            })
        })
    }

    fn watchtower_at(battle: &Battle, point: Vec2) -> Option<Self> {
        let half_size = Watchtower::SIZE * 0.5;
        battle
            .active_watchtowers()
            .filter_map(|tower| {
                let offset = point - battle.watchtower_position(tower.tile);
                (offset.dot(tower.tile.tangent()).abs() <= half_size.x
                    && offset.dot(tower.tile.outward()).abs() <= half_size.y)
                    .then_some((tower.tile, offset.length_squared()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(tile, _)| Self::Watchtower(tile))
    }

    fn searchlight_at(battle: &Battle, point: Vec2) -> Option<Self> {
        let half_size = Searchlight::SIZE * 0.5;
        battle
            .searchlights()
            .filter(|light| battle.wall_section(light.tile).integrity > 0.)
            .filter_map(|light| {
                let offset = point - light.position();
                (offset.dot(light.aim.perp()).abs() <= half_size.x
                    && offset.dot(light.aim).abs() <= half_size.y)
                    .then_some((light.tile, offset.length_squared()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(tile, _)| Self::Searchlight(tile))
    }

    pub(crate) fn weapon_at(battle: &Battle, point: Vec2) -> Option<Self> {
        Self::mount_at(battle, point, true)
    }

    fn mount_at(battle: &Battle, point: Vec2, armed_only: bool) -> Option<Self> {
        battle
            .mounts
            .iter()
            .enumerate()
            .filter(|(_, mount)| {
                mount.visible_in(battle)
                    && (!armed_only || mount.gun.is_some())
                    && battle.mount_supported(mount)
            })
            .filter_map(|(index, mount)| {
                let on_wall = mount.wall_tile().is_some();
                let wall_offset = if on_wall { 8. } else { 0. };
                let hit_radius: f32 = if on_wall { 35. } else { 28. };
                let center = mount.pos + mount.outward * wall_offset;
                let distance = center.distance_squared(point);
                (distance < hit_radius.powi(2)).then_some((index, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| Self::Mount(index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{combat::Gun, outposts::research::Research};

    #[test]
    fn wall_build_targets_follow_slot_occupancy_and_daylight() {
        let mut battle = Battle::new(true);
        let slots: Vec<_> = WallEquipment::tiles().collect();
        battle.scrap = 0;
        for &tile in &slots {
            assert_eq!(
                FortTarget::at(&battle, tile.center(), false),
                Some(FortTarget::WallBuild(tile))
            );
        }

        battle.scrap = 1_000;
        battle.research_points = 100;
        battle.complete_research(Research::SearchlightDesign);
        let [first, second] = [slots[0], slots[1]];
        assert!(battle.place_wall_equipment(WallEquipment::Searchlight, first));
        assert!(!FortTarget::WallBuild(first).accessible(&battle));
        let light_pos = battle.searchlight(first).unwrap().position();
        assert_eq!(
            FortTarget::at(&battle, light_pos, false),
            Some(FortTarget::Searchlight(first))
        );
        assert!(battle.place_wall_equipment(WallEquipment::Searchlight, second));
        let shared_slot = battle.wall_build_position(first);
        assert_eq!(shared_slot, battle.watchtower_position(first));
        assert_eq!(
            FortTarget::at(&battle, shared_slot, false),
            Some(FortTarget::WallBuild(first))
        );
        assert!(battle.place_wall_equipment(WallEquipment::Watchtower, first));
        assert!(!FortTarget::WallBuild(first).accessible(&battle));
        assert!(!FortTarget::WallBuild(second).accessible(&battle));
        assert_eq!(
            FortTarget::at(&battle, shared_slot, false),
            Some(FortTarget::Watchtower(first))
        );

        battle.start_night();
        for tile in slots {
            assert!(!FortTarget::WallBuild(tile).accessible(&battle));
        }
        assert_eq!(
            FortTarget::at(&battle, shared_slot, false),
            Some(FortTarget::Watchtower(first))
        );
        assert!(!battle.sell_watchtower(first));
        assert!(battle.watchtower(first).is_some());
        assert_eq!(
            FortTarget::at(&battle, light_pos, false),
            Some(FortTarget::Searchlight(first))
        );
    }

    #[test]
    fn antenna_is_a_daytime_target_only_after_construction() {
        let mut battle = Battle::new(false);
        assert_eq!(FortTarget::at(&battle, ANTENNA_POS, false), None);
        battle.research_points = 1_000;
        battle.scrap = 1_000;
        for project in [
            Research::CommunityOutreach,
            Research::RadioNetwork,
            Research::BroadcastAntenna,
        ] {
            battle.complete_research(project);
        }
        assert_eq!(
            FortTarget::at(&battle, ANTENNA_POS, false),
            Some(FortTarget::Antenna)
        );
        battle.start_night();
        assert_eq!(FortTarget::at(&battle, ANTENNA_POS, false), None);
    }

    #[test]
    fn building_and_mount_hit_targets_follow_the_battle_phase() {
        let mut battle = Battle::new(true);
        for site in Site::ALL {
            assert_eq!(
                FortTarget::at(&battle, site.layout().0, false),
                Some(FortTarget::Site(site))
            );
        }
        assert_eq!(
            FortTarget::at(&battle, JEEP_POS, true),
            Some(FortTarget::Site(Site::Garage))
        );
        assert_eq!(FortTarget::at(&battle, JEEP_POS, false), None);
        assert_eq!(FortTarget::at(&battle, GATE_POS, false), None);
        for (index, mount) in battle.mounts.iter().enumerate() {
            let target = FortTarget::Mount(index);
            assert_eq!(
                FortTarget::at(&battle, mount.pos, false),
                (!mount.in_field()).then_some(target)
            );
            assert_eq!(target.accessible(&battle), !mount.in_field());
        }

        let project = Research::FieldEmplacements;
        battle.grant_blueprint_for_test(Gun::Flamethrower);
        battle.research_points = project.spec().points;
        battle.complete_research(project);
        for (index, mount) in battle.mounts.iter().enumerate() {
            let target = FortTarget::Mount(index);
            assert_eq!(FortTarget::at(&battle, mount.pos, false), Some(target));
            assert!(target.accessible(&battle));
        }

        battle.start_night();
        assert_eq!(
            FortTarget::at(&battle, Site::Workshop.layout().0, false),
            None
        );
        assert_eq!(
            FortTarget::at(&battle, Site::Armory.layout().0, false),
            None
        );
        for (index, mount) in battle.mounts.iter().enumerate() {
            let target = FortTarget::Mount(index);
            assert_eq!(
                FortTarget::at(&battle, mount.pos, false),
                mount.gun.map(|_| target)
            );
            assert_eq!(target.accessible(&battle), mount.gun.is_some());
        }
    }
}
