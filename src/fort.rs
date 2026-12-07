use bevy::prelude::*;

use crate::{
    battle::{Battle, FORT, Phase, WALL_TILE_WIDTH},
    expeditions::Route,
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
        (Vec2::new(x, y), Vec2::new(w, h))
    }

    pub fn accessible(self, phase: Phase) -> bool {
        phase == Phase::Day || (phase == Phase::Night && self == Self::Armory)
    }
}

pub const JEEP_POS: Vec2 = Vec2::new(117., -134.);
pub const JEEP_SIZE: Vec2 = Vec2::new(34., 64.);
pub const GATE_POS: Vec2 = Vec2::new(WALL_TILE_WIDTH, -FORT);
pub const FORT_GATE_CLOSE: f32 = 2.92;
pub const FENCE_GATE_CLOSE: f32 = 3.2;
pub const FENCE_GATE_HALF_GAP: f32 = 25.;

pub struct ExpeditionLaunch {
    pub route: Route,
    pub dawn: u32,
    pub jeep: bool,
    pub elapsed: f32,
}

impl ExpeditionLaunch {
    pub const DURATION: f32 = 4.55;

    pub fn gate_open(&self, close_at: f32) -> f32 {
        let progress = (self.elapsed / 0.63)
            .min(1. - (self.elapsed - close_at) / 0.63)
            .clamp(0., 1.);
        progress * progress * (3. - 2. * progress)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FortTarget {
    Mount(usize),
    Site(Site),
}

impl FortTarget {
    pub fn accessible(self, phase: Phase) -> bool {
        match self {
            Self::Mount(_) => phase != Phase::Lost,
            Self::Site(site) => site.accessible(phase),
        }
    }

    pub fn at(battle: &Battle, point: Vec2) -> Option<Self> {
        if battle.phase == Phase::Lost {
            return None;
        }
        Self::mount_at(battle, point, false).or_else(|| {
            let in_bounds =
                |center, size: Vec2| Rect::from_center_size(center, size).contains(point);
            Site::ALL.into_iter().find_map(|site| {
                let (pos, size) = site.layout();
                (site.accessible(battle.phase)
                    && (in_bounds(pos, size + Vec2::new(18., 8.))
                        || (site == Site::Garage
                            && (in_bounds(JEEP_POS, JEEP_SIZE)
                                || in_bounds(GATE_POS, Vec2::new(WALL_TILE_WIDTH, 32.))))))
                .then_some(Self::Site(site))
            })
        })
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
                battle.mount_supported(mount) && (!armed_only || mount.gun.is_some())
            })
            .filter_map(|(index, mount)| {
                let wall_offset = if mount.in_camp() { 0. } else { 8. };
                let hit_radius: f32 = if mount.in_camp() { 28. } else { 35. };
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

    #[test]
    fn building_and_mount_hit_targets_follow_the_battle_phase() {
        let mut battle = Battle::new("Test".into(), true);
        for site in Site::ALL {
            assert_eq!(
                FortTarget::at(&battle, site.layout().0),
                Some(FortTarget::Site(site))
            );
        }
        assert_eq!(
            FortTarget::at(&battle, JEEP_POS),
            Some(FortTarget::Site(Site::Garage))
        );
        assert_eq!(
            FortTarget::at(&battle, GATE_POS),
            Some(FortTarget::Site(Site::Garage))
        );
        for (index, mount) in battle.mounts.iter().enumerate() {
            assert_eq!(
                FortTarget::at(&battle, mount.pos),
                Some(FortTarget::Mount(index))
            );
        }

        battle.start_night();
        assert_eq!(FortTarget::at(&battle, Site::Workshop.layout().0), None);
        assert_eq!(
            FortTarget::at(&battle, Site::Armory.layout().0),
            Some(FortTarget::Site(Site::Armory))
        );
        assert_eq!(
            FortTarget::at(&battle, battle.mounts[0].pos),
            Some(FortTarget::Mount(0))
        );
    }
}
