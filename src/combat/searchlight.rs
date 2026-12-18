use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Battle, FORT, Phase, WallEquipment, WallTile};

const CONE_COSINE: f32 = 0.954;
const RANGE: [f32; 3] = [880., 965., 1045.];
const CLARITY: [u32; 3] = [8, 10, 12];

#[derive(Clone, Copy)]
pub(crate) struct Clarity {
    pub slow: u32,
}

impl Clarity {
    pub fn speed_multiplier(self) -> f32 {
        1. - self.slow as f32 / 100.
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SearchlightPower {
    Off,
    Low,
    #[default]
    Standard,
    High,
}

impl SearchlightPower {
    pub(crate) const ALL: [Self; 4] = [Self::Off, Self::Low, Self::Standard, Self::High];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Low => "Low",
            Self::Standard => "Standard",
            Self::High => "High",
        }
    }

    pub(crate) fn range_multiplier(self) -> f32 {
        match self {
            Self::Off => 0.,
            Self::Low => 0.75,
            Self::Standard => 1.,
            Self::High => 1.25,
        }
    }

    pub(crate) fn fuel_multiplier(self) -> f32 {
        match self {
            Self::Off => 0.,
            Self::Low => 0.5,
            Self::Standard => 1.,
            Self::High => 2.,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Searchlight {
    pub tile: WallTile,
    pub aim: Vec2,
    pub active: bool,
    #[serde(default)]
    pub(crate) power: SearchlightPower,
    // Paid fuel is stored as seconds at standard power.
    fuel_remaining: f32,
    // Keep upgrades already earned in older saves.
    range_rank: u8,
    clarity_rank: u8,
    #[serde(default)]
    dust_time: f32,
}

impl Searchlight {
    pub(crate) const FUEL_INTERVAL: f32 = 4.;
    pub(crate) const SELL_VALUE: u32 = WallEquipment::Searchlight.cost() / 2;
    // The texture is centered on the swivel and the lens faces local +Y.
    pub(crate) const SIZE: Vec2 = Vec2::new(37.2, 54.);

    pub(super) fn new(tile: WallTile) -> Self {
        Self {
            tile,
            aim: tile.outward(),
            active: false,
            power: SearchlightPower::default(),
            fuel_remaining: 0.,
            range_rank: 0,
            clarity_rank: 0,
            dust_time: 0.,
        }
    }

    pub fn position(self) -> Vec2 {
        WallEquipment::Searchlight.position(self.tile)
    }

    pub fn range(self) -> f32 {
        let base_range = RANGE[usize::from(self.range_rank).min(RANGE.len() - 1)];
        base_range * self.power.range_multiplier() * if self.dust_time > 0. { 0.55 } else { 1. }
    }

    pub fn clarity(self) -> Clarity {
        Clarity {
            slow: CLARITY[usize::from(self.clarity_rank).min(CLARITY.len() - 1)],
        }
    }

    pub fn covers(self, point: Vec2) -> bool {
        self.covers_within(point, self.range())
    }

    pub(crate) fn covers_within(self, point: Vec2, range: f32) -> bool {
        if !self.active || point.dot(self.tile.outward()) < FORT {
            return false;
        }
        let offset = point - self.position();
        let distance_squared = offset.length_squared();
        let forward = offset.dot(self.aim);
        distance_squared <= range.powi(2)
            && forward > 0.
            && forward * forward >= distance_squared * CONE_COSINE.powi(2)
    }
}

pub(super) fn strongest_beam(lights: &[Option<Searchlight>], point: Vec2) -> Option<Clarity> {
    lights
        .iter()
        .flatten()
        .filter(|light| light.covers(point))
        .max_by_key(|light| light.clarity_rank)
        .map(|light| light.clarity())
}

impl super::Enemy {
    pub(super) fn dim_searchlight(
        &mut self,
        lights: &mut [Option<Searchlight>],
        dt: f32,
        effects: &mut Vec<(super::FxKind, Vec2, Vec2, f32, f32)>,
    ) {
        self.ability_state.cooldown = (self.ability_state.cooldown - dt).max(0.);
        if self.ability_state.cooldown > 0. {
            return;
        }
        let target = lights
            .iter_mut()
            .flatten()
            .filter(|light| light.dust_time == 0. && light.covers(self.pos))
            .min_by(|a, b| {
                a.position()
                    .distance_squared(self.pos)
                    .total_cmp(&b.position().distance_squared(self.pos))
            });
        if let Some(light) = target {
            light.dust_time = 3.2;
            self.ability_state.cooldown = 7.;
            let origin = light.position();
            let cloud = origin + (self.pos - origin).clamp_length_max(light.range() * 0.9);
            effects.push((super::FxKind::ScaleCloud, cloud, light.aim, 3.2, 148.));
        }
    }
}

impl Battle {
    pub(crate) fn searchlights(&self) -> impl Iterator<Item = Searchlight> + use<> {
        self.searchlights.into_iter().flatten()
    }

    pub(crate) fn searchlight(&self, tile: WallTile) -> Option<Searchlight> {
        self.searchlights.get(tile.index()).copied().flatten()
    }

    pub(crate) fn sell_searchlight(&mut self, tile: WallTile) -> bool {
        if self.phase != Phase::Day
            || self.wall_section(tile).integrity <= 0.
            || self.searchlights[tile.index()].take().is_none()
        {
            return false;
        }
        self.refund_sale(Searchlight::SELL_VALUE);
        true
    }

    pub(crate) fn set_searchlight_power(
        &mut self,
        tile: Option<WallTile>,
        power: SearchlightPower,
    ) {
        for index in 0..self.searchlights.len() {
            let Some(mut light) =
                self.searchlights[index].filter(|light| tile.is_none_or(|tile| light.tile == tile))
            else {
                continue;
            };
            light.power = power;
            // Refresh the beam while paused. A simulation tick updates aim and spends fuel.
            light.active = self.phase == Phase::Night && self.searchlight_target(light).is_some();
            self.searchlights[index] = Some(light);
        }
    }

    pub(crate) fn searchlight_clarity(&self, pos: Vec2) -> Option<Clarity> {
        strongest_beam(&self.searchlights, pos)
    }

    pub(crate) fn restore_legacy_searchlight(&mut self) {
        for light in std::mem::take(&mut self.legacy_searchlights)
            .into_iter()
            .flatten()
        {
            if let Some(slot) = self.searchlights.get_mut(light.tile.index()) {
                slot.get_or_insert(light);
            }
        }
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
        self.searchlights[tile.index()] = Some(light);
    }

    pub(super) fn extinguish_searchlights(&mut self) {
        for light in self.searchlights.iter_mut().flatten() {
            light.active = false;
            light.dust_time = 0.;
        }
    }

    fn searchlight_target(&self, light: Searchlight) -> Option<Vec2> {
        let can_run = light.power != SearchlightPower::Off
            && (self.fuel > 0 || light.fuel_remaining > 0.)
            && self.wall_section(light.tile).integrity > 0.;
        if !can_run {
            return None;
        }

        let position = light.position();
        let outward = light.tile.outward();
        let tangent = light.tile.tangent();
        let max_distance = light.range().powi(2);
        self.enemies
            .iter()
            .filter(|enemy| enemy.available())
            .filter(|enemy| enemy.pos.dot(outward) >= enemy.pos.dot(tangent).abs())
            .map(|enemy| enemy.pos - position)
            .filter(|offset| offset.dot(outward) > 0. && offset.length_squared() <= max_distance)
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
    }

    pub(super) fn tick_searchlights(&mut self, dt: f32) {
        let fuel_interval = Searchlight::FUEL_INTERVAL;
        for index in 0..self.searchlights.len() {
            let Some(mut light) = self.searchlights[index] else {
                continue;
            };
            light.active = false;
            light.dust_time = (light.dust_time - dt).max(0.);
            if let Some(offset) = self.searchlight_target(light) {
                let turn = light.aim.angle_to(offset).clamp(-dt * 2.8, dt * 2.8);
                light.aim = light.aim.rotate(Vec2::from_angle(turn));
                let fuel_time = dt * light.power.fuel_multiplier();
                let needed = ((fuel_time - light.fuel_remaining) / fuel_interval).ceil() as u32;
                let spent = needed.min(self.fuel);
                self.fuel -= spent;
                light.fuel_remaining += fuel_interval * spent as f32;
                light.active = light.fuel_remaining > 0.;
                light.fuel_remaining = (light.fuel_remaining - fuel_time).max(0.);
            }
            self.searchlights[index] = Some(light);
        }
    }
}
