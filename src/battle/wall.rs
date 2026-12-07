use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Battle, FORT, FxKind, Mount};

pub const WALL_SIDES: [Vec2; 4] = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X];
const TILES_PER_SIDE: usize = 7;
const TILE_COUNT: usize = WALL_SIDES.len() * TILES_PER_SIDE;
pub const WALL_TILE_WIDTH: f32 = FORT * 2. / TILES_PER_SIDE as f32;
pub const WALL_COLLAPSE_TIME: f32 = 0.64;
pub const WALL_RECOIL_TIME: f32 = 0.22;
pub const BREACH_INTERIOR: f32 = 28.;
const BREACH_RANGE: f32 = 248.;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallTile(usize);

impl WallTile {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..TILE_COUNT).map(Self)
    }

    pub fn at(outward: Vec2, pos: Vec2) -> Self {
        let side = WALL_SIDES.iter().position(|&dir| dir == outward).unwrap();
        let offset = pos.dot(Vec2::new(outward.y, -outward.x));
        let tile = (((offset + FORT) / WALL_TILE_WIDTH) as usize).min(TILES_PER_SIDE - 1);
        Self(side * TILES_PER_SIDE + tile)
    }

    pub fn index(self) -> usize {
        self.0
    }

    pub fn side(self) -> usize {
        self.0 / TILES_PER_SIDE
    }

    pub fn outward(self) -> Vec2 {
        WALL_SIDES[self.side()]
    }

    pub fn tangent(self) -> Vec2 {
        let dir = self.outward();
        Vec2::new(dir.y, -dir.x)
    }

    pub fn center(self) -> Vec2 {
        let offset = ((self.0 % TILES_PER_SIDE) as f32 + 0.5) * WALL_TILE_WIDTH - FORT;
        self.outward() * FORT + self.tangent() * offset
    }

    pub fn contact(self, pos: Vec2) -> Vec2 {
        let center = self.center();
        let offset = (pos - center)
            .dot(self.tangent())
            .clamp(-WALL_TILE_WIDTH * 0.45, WALL_TILE_WIDTH * 0.45);
        center + self.tangent() * offset
    }

    pub fn approach(self) -> Vec2 {
        self.center() + self.outward() * 33.
    }

    pub fn exit(self) -> Vec2 {
        self.center() - self.outward() * BREACH_INTERIOR
    }

    pub(super) fn nearest_breach(breaches: &[Self], pos: Vec2) -> Option<Self> {
        breaches
            .iter()
            .copied()
            .filter(|&tile| pos.dot(tile.outward()) >= FORT)
            .map(|tile| (tile, pos.distance_squared(tile.approach())))
            .filter(|&(_, distance)| distance <= BREACH_RANGE * BREACH_RANGE)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(tile, _)| tile)
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct WallSection {
    pub integrity: f32,
    pub recoil: f32,
    pub collapse: f32,
    #[serde(default)]
    pub scar: f32,
}

impl WallSection {
    fn new(integrity: f32) -> Self {
        Self {
            integrity,
            recoil: 0.,
            collapse: 0.,
            scar: 0.,
        }
    }

    pub fn open(self) -> bool {
        self.integrity == 0. && self.collapse == 0.
    }
}

pub(super) fn initial_sections() -> Vec<WallSection> {
    vec![WallSection::new(1.); TILE_COUNT]
}

impl Battle {
    pub fn wall_section(&self, tile: WallTile) -> WallSection {
        self.wall_sections
            .get(tile.index())
            .copied()
            .unwrap_or_else(|| WallSection::new((self.wall / self.wall_max).clamp(0., 1.)))
    }

    pub fn weakest_wall(&self) -> f32 {
        WallTile::all()
            .map(|tile| self.wall_section(tile).integrity)
            .fold(1., f32::min)
    }

    pub fn mount_supported(&self, mount: &Mount) -> bool {
        mount
            .wall_tile()
            .is_none_or(|tile| self.wall_section(tile).integrity > 0.)
    }

    pub(super) fn tick_wall(&mut self, dt: f32) {
        self.prepare_wall();
        for section in &mut self.wall_sections {
            section.recoil = (section.recoil - dt).max(0.);
            section.collapse = (section.collapse - dt).max(0.);
        }
    }

    pub(super) fn hit_wall(&mut self, tile: WallTile, pos: Vec2, damage: f32) {
        self.prepare_wall();
        let damage = damage * self.material.protection() / self.section_capacity();
        let section = &mut self.wall_sections[tile.index()];
        if section.integrity <= 0. {
            return;
        }
        if section.integrity == 1. {
            section.scar = (pos - tile.center()).dot(tile.tangent()).clamp(-18., 18.);
        }
        section.integrity = (section.integrity - damage).max(0.);
        section.recoil = WALL_RECOIL_TIME;
        let collapse = section.integrity == 0.;
        if collapse {
            section.collapse = WALL_COLLAPSE_TIME;
            if let Some(light) = &mut self.searchlights[tile.side()]
                && light.tile == tile
            {
                light.active = false;
            }
        }
        self.update_wall_total();
        let (pos, life, size) = if collapse {
            (tile.center(), 1.22, 52.)
        } else {
            (tile.contact(pos), 0.48, (19. + damage * 55.).min(43.))
        };
        self.effect(
            FxKind::WallImpact { collapse },
            pos,
            tile.outward(),
            life,
            size,
        );
    }

    pub(super) fn repair_sections(&mut self, mut amount: f32) {
        self.prepare_wall();
        let capacity = self.section_capacity();
        let mut order: Vec<_> = (0..TILE_COUNT).collect();
        order.sort_by(|&a, &b| {
            self.wall_sections[a]
                .integrity
                .total_cmp(&self.wall_sections[b].integrity)
        });
        for index in order {
            let section = &mut self.wall_sections[index];
            let gain = (1. - section.integrity).min(amount / capacity);
            if gain <= 0. {
                break;
            }
            section.integrity = (section.integrity + gain).min(1.);
            section.collapse = 0.;
            amount -= gain * capacity;
        }
        self.update_wall_total();
    }

    pub(super) fn strengthen_sections(&mut self, amount: f32) {
        self.prepare_wall();
        let old_max = self.wall_max;
        self.wall_max += amount;
        for section in &mut self.wall_sections {
            section.integrity = (section.integrity * old_max + amount) / self.wall_max;
            section.collapse = 0.;
        }
        self.update_wall_total();
    }

    fn prepare_wall(&mut self) {
        if self.wall_sections.len() != TILE_COUNT {
            let integrity = (self.wall / self.wall_max).clamp(0., 1.);
            self.wall_sections = vec![WallSection::new(integrity); TILE_COUNT];
        }
    }

    fn section_capacity(&self) -> f32 {
        // Most pressure falls on three tiles on each side along the spawn lanes.
        self.wall_max / 12.
    }

    fn update_wall_total(&mut self) {
        let integrity: f32 = self
            .wall_sections
            .iter()
            .map(|section| section.integrity)
            .sum();
        self.wall = self.wall_max * (integrity / TILE_COUNT as f32);
    }
}
