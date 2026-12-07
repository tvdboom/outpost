use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Battle, FORT, Phase, WallEquipment, WallTile};

const FUEL_INTERVAL: f32 = 4.;
const CONE_COSINE: f32 = 0.954;
const RANGE: [f32; 3] = [605., 765., 925.];
const CLARITY: [Clarity; 3] = [
    Clarity {
        slow: 15,
        damage: 18,
    },
    Clarity {
        slow: 25,
        damage: 26,
    },
    Clarity {
        slow: 35,
        damage: 34,
    },
];

#[derive(Clone, Copy)]
pub(crate) struct Clarity {
    pub slow: u32,
    pub damage: u32,
}

impl Clarity {
    pub fn speed_multiplier(self) -> f32 {
        1. - self.slow as f32 / 100.
    }

    pub fn damage_multiplier(self) -> f32 {
        1. + self.damage as f32 / 100.
    }
}

#[derive(Clone, Copy)]
pub(crate) enum SearchlightUpgrade {
    Range,
    Clarity,
}

impl SearchlightUpgrade {
    pub fn name(self) -> &'static str {
        match self {
            Self::Range => "Range",
            Self::Clarity => "Clarity",
        }
    }

    pub fn next(self, light: Searchlight) -> Option<(u32, Searchlight)> {
        let mut upgraded = light;
        let (rank, costs) = match self {
            Self::Range => (&mut upgraded.range_rank, [34, 56]),
            Self::Clarity => (&mut upgraded.clarity_rank, [40, 64]),
        };
        let &cost = costs.get(usize::from(*rank))?;
        *rank += 1;
        Some((cost, upgraded))
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Searchlight {
    pub tile: WallTile,
    pub aim: Vec2,
    pub active: bool,
    fuel_remaining: f32,
    range_rank: u8,
    clarity_rank: u8,
}

impl Searchlight {
    pub(super) fn new(tile: WallTile) -> Self {
        Self {
            tile,
            aim: tile.outward(),
            active: false,
            fuel_remaining: 0.,
            range_rank: 0,
            clarity_rank: 0,
        }
    }

    pub fn position(self) -> Vec2 {
        WallEquipment::Searchlight.position(self.tile)
    }

    pub fn range(self) -> f32 {
        RANGE[usize::from(self.range_rank).min(RANGE.len() - 1)]
    }

    pub fn clarity(self) -> Clarity {
        CLARITY[usize::from(self.clarity_rank).min(CLARITY.len() - 1)]
    }

    pub fn covers(self, point: Vec2) -> bool {
        if !self.active || point.dot(self.tile.outward()) < FORT {
            return false;
        }
        let offset = point - self.position();
        let distance_squared = offset.length_squared();
        let forward = offset.dot(self.aim);
        distance_squared <= self.range().powi(2)
            && forward > 0.
            && forward * forward >= distance_squared * CONE_COSINE.powi(2)
    }
}

pub(super) fn strongest_beam(
    lights: &[Option<Searchlight>; super::WALL_SIDES.len()],
    point: Vec2,
) -> Option<Clarity> {
    lights
        .iter()
        .flatten()
        .filter(|light| light.covers(point))
        .max_by_key(|light| light.clarity_rank)
        .map(|light| light.clarity())
}

impl Battle {
    pub(crate) fn searchlights(&self) -> impl Iterator<Item = Searchlight> + use<> {
        self.searchlights.into_iter().flatten()
    }

    pub(crate) fn searchlight_clarity(&self, pos: Vec2) -> Option<Clarity> {
        strongest_beam(&self.searchlights, pos)
    }

    pub(crate) fn can_upgrade_searchlight(
        &self,
        tile: WallTile,
        upgrade: SearchlightUpgrade,
    ) -> bool {
        self.searchlight_upgrade(tile, upgrade).is_some()
    }

    pub(crate) fn upgrade_searchlight(
        &mut self,
        tile: WallTile,
        upgrade: SearchlightUpgrade,
    ) -> bool {
        let Some((cost, upgraded)) = self.searchlight_upgrade(tile, upgrade) else {
            return false;
        };
        self.scrap -= cost;
        self.searchlights[tile.side()] = Some(upgraded);
        true
    }

    fn searchlight_upgrade(
        &self,
        tile: WallTile,
        upgrade: SearchlightUpgrade,
    ) -> Option<(u32, Searchlight)> {
        let light = self.searchlights.get(tile.side()).copied().flatten()?;
        if self.phase != Phase::Day || light.tile != tile || self.wall_section(tile).integrity == 0.
        {
            return None;
        }
        upgrade.next(light).filter(|&(cost, _)| self.scrap >= cost)
    }

    pub(crate) fn restore_legacy_searchlight(&mut self) {
        if !std::mem::take(&mut self.searchlight) || self.searchlights().next().is_some() {
            return;
        }
        let equipment = WallEquipment::Searchlight;
        let tile = self
            .light_tile
            .take()
            .filter(|tile| WallEquipment::tiles().any(|slot| slot == *tile))
            .unwrap_or_else(|| equipment.legacy_tile());
        let mut light = Searchlight::new(tile);
        // Older lights billed after operating, so keep any time already used on the meter.
        light.fuel_remaining = -self.beam_fuel;
        if self.phase == Phase::Night && self.beam_aim.dot(tile.outward()) > 0. {
            light.aim = self.beam_aim;
            light.active = self.beam && self.wall_section(tile).integrity > 0.;
        }
        self.searchlights[tile.side()] = Some(light);
    }

    pub(super) fn extinguish_searchlights(&mut self) {
        for light in self.searchlights.iter_mut().flatten() {
            light.active = false;
        }
    }

    pub(super) fn tick_searchlights(&mut self, dt: f32) {
        for side in 0..self.searchlights.len() {
            let Some(mut light) = self.searchlights[side] else {
                continue;
            };
            light.active = false;
            if (self.fuel > 0 || light.fuel_remaining > 0.)
                && self.wall_section(light.tile).integrity > 0.
            {
                let position = light.position();
                let outward = light.tile.outward();
                let tangent = light.tile.tangent();
                let max_distance = light.range().powi(2);
                let target = self
                    .enemies
                    .iter()
                    .filter(|enemy| enemy.available())
                    .filter(|enemy| enemy.pos.dot(outward) >= enemy.pos.dot(tangent).abs())
                    .map(|enemy| enemy.pos - position)
                    .filter(|offset| {
                        offset.dot(outward) > 0. && offset.length_squared() <= max_distance
                    })
                    .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
                if let Some(offset) = target {
                    let turn = light.aim.angle_to(offset).clamp(-dt * 2.8, dt * 2.8);
                    light.aim = light.aim.rotate(Vec2::from_angle(turn));
                    let needed = ((dt - light.fuel_remaining) / FUEL_INTERVAL).ceil() as u32;
                    let spent = needed.min(self.fuel);
                    self.fuel -= spent;
                    light.fuel_remaining += FUEL_INTERVAL * spent as f32;
                    light.active = light.fuel_remaining > 0.;
                    light.fuel_remaining = (light.fuel_remaining - dt).max(0.);
                }
            }
            self.searchlights[side] = Some(light);
        }
    }
}
