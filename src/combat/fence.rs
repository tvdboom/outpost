use bevy::prelude::*;

use super::{Battle, FENCE, Perimeter, Phase, WALL_SIDES, WallTile};

const PANELS_PER_SIDE: usize = 10;
const PANEL_COUNT: usize = WALL_SIDES.len() * PANELS_PER_SIDE;
pub(crate) const FENCE_PANEL_WIDTH: f32 = FENCE * 2. / PANELS_PER_SIDE as f32;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FencePanel(usize);

impl FencePanel {
    pub(crate) fn valid(self) -> bool {
        self.0 < PANEL_COUNT
    }

    pub(crate) fn all() -> impl Iterator<Item = Self> + Clone {
        (0..PANEL_COUNT).map(Self)
    }

    pub(crate) fn at_contact(pos: Vec2) -> Self {
        let side = WallTile::at_position(pos).side();
        let dir = WALL_SIDES[side];
        let tangent = Vec2::new(dir.y, -dir.x);
        let slot =
            (((pos.dot(tangent) + FENCE) / FENCE_PANEL_WIDTH) as usize).min(PANELS_PER_SIDE - 1);
        Self(side * PANELS_PER_SIDE + slot)
    }

    pub(super) fn contact(pos: Vec2) -> Vec2 {
        pos * (FENCE / pos.abs().max_element())
    }

    pub(super) fn toward_center(pos: Vec2) -> Self {
        Self::at_contact(Self::contact(pos))
    }

    pub(crate) fn index(self) -> usize {
        self.0
    }

    pub(crate) fn side(self) -> usize {
        self.0 / PANELS_PER_SIDE
    }

    pub(crate) fn slot(self) -> usize {
        self.0 % PANELS_PER_SIDE
    }

    pub(crate) fn outward(self) -> Vec2 {
        WALL_SIDES[self.side()]
    }

    pub(crate) fn tangent(self) -> Vec2 {
        let dir = self.outward();
        Vec2::new(dir.y, -dir.x)
    }

    pub(crate) fn center(self) -> Vec2 {
        let offset = (self.slot() as f32 + 0.5) * FENCE_PANEL_WIDTH - FENCE;
        self.outward() * FENCE + self.tangent() * offset
    }

    pub(crate) fn neighbors(self) -> [Self; 2] {
        [
            Self((self.0 + PANEL_COUNT - 1) % PANEL_COUNT),
            Self((self.0 + 1) % PANEL_COUNT),
        ]
    }
}

impl Perimeter {
    pub(crate) fn panel_integrity(&self, panel: FencePanel) -> f32 {
        if self.panels.len() == PANEL_COUNT {
            self.panels[panel.index()]
        } else {
            // Legacy saves recorded a single health value for the entire fence.
            (self.health / self.max_health()).clamp(0., 1.)
        }
    }

    pub(super) fn restore_panels(&mut self) {
        self.panels.resize(PANEL_COUNT, 1.);
        self.panels.fill(1.);
        self.health = self.max_health();
    }

    pub(super) fn hit_panel(&mut self, panel: FencePanel, damage: f32) -> (bool, f32) {
        self.prepare_panels();
        let capacity = self.panel_capacity();
        let integrity = &mut self.panels[panel.index()];
        if *integrity == 0. {
            return (false, 0.);
        }
        let before = *integrity;
        *integrity = (before - damage / capacity).max(0.);
        let damage_taken = (before - *integrity) * capacity;
        let collapsed = *integrity == 0.;
        self.update_health();
        (collapsed, damage_taken)
    }

    pub(super) fn panel_capacity(&self) -> f32 {
        self.max_health() / PANELS_PER_SIDE as f32
    }

    fn prepare_panels(&mut self) {
        if self.panels.len() != PANEL_COUNT {
            let integrity = (self.health / self.max_health()).clamp(0., 1.);
            self.panels = vec![integrity; PANEL_COUNT];
        }
    }

    fn update_health(&mut self) {
        self.health = self.max_health() * (self.panels.iter().sum::<f32>() / PANEL_COUNT as f32);
    }

    pub(super) fn blocks_entry(&self, from: Vec2, step: Vec2) -> bool {
        let to = from + step;
        if !self.built || from.abs().max_element() < FENCE || to.abs().max_element() > FENCE {
            return false;
        }
        // A diagonal step enters the square at the last exterior edge it crosses.
        let limit = Vec2::splat(FENCE);
        let excess = from.clamp(-limit, limit) - from;
        let x = if excess.x != 0. {
            excess.x / step.x
        } else {
            0.
        };
        let y = if excess.y != 0. {
            excess.y / step.y
        } else {
            0.
        };
        self.panel_integrity(FencePanel::at_contact(from + step * x.max(y))) > 0.
    }
}

impl Battle {
    pub(crate) fn fence_panel_repair_cost(&self, panel: FencePanel) -> u32 {
        let missing = (1. - self.fence.panel_integrity(panel)) * self.fence.panel_capacity();
        // A fully broken panel costs 1, 2, or 3 scrap to repair, depending on the tier.
        (missing / 27.).ceil() as u32
    }

    pub(crate) fn fence_repair_cost(&self) -> u32 {
        FencePanel::all()
            .map(|panel| self.fence_panel_repair_cost(panel))
            .sum()
    }

    pub(crate) fn repair_fence_panel(&mut self, panel: FencePanel) {
        self.repair_fence_panels(std::iter::once(panel));
    }

    pub fn repair_fence(&mut self) {
        self.repair_fence_panels(FencePanel::all());
    }

    fn repair_fence_panels(&mut self, panels: impl Iterator<Item = FencePanel> + Clone) {
        if self.phase != Phase::Day || !self.fence.built {
            return;
        }
        let cost: u32 = panels
            .clone()
            .map(|panel| self.fence_panel_repair_cost(panel))
            .sum();
        if cost == 0 || self.scrap < cost {
            return;
        }
        self.fence.prepare_panels();
        self.scrap -= cost;
        for panel in panels {
            self.fence.panels[panel.index()] = 1.;
        }
        self.fence.update_health();
    }
}
