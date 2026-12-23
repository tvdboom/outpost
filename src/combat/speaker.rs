use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{
    Battle, DefensePower, Enemy, EnemyState, FIELD, FORT, Perimeter, Phase, Trap, WallEquipment,
    WallTile, enemy_navigation, scenery,
};

const BASE_RANGE: f32 = 520.;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct SonicSpeaker {
    pub tile: WallTile,
    pub power: DefensePower,
    pub active: bool,
    fuel_remaining: f32,
    #[serde(default)]
    pub wave_age: f32,
}

impl SonicSpeaker {
    pub(crate) const FUEL_INTERVAL: f32 = 1.25;
    pub(crate) const SELL_VALUE: u32 = WallEquipment::SonicSpeaker.cost() / 2;
    // The horn extends outward from a rear swivel, centered over the wall mount.
    pub(crate) const SIZE: Vec2 = Vec2::new(27., 37.5);
    pub(crate) const HALF_ANGLE: f32 = 50. * std::f32::consts::PI / 180.;

    pub(super) fn new(tile: WallTile) -> Self {
        Self {
            tile,
            power: DefensePower::Standard,
            active: false,
            fuel_remaining: 0.,
            wave_age: 0.,
        }
    }

    pub fn position(self) -> Vec2 {
        WallEquipment::SonicSpeaker.position(self.tile)
    }

    pub fn range(self) -> f32 {
        BASE_RANGE * self.power.range_multiplier()
    }

    pub(super) fn confusion_chance(self, point: Vec2) -> f32 {
        let offset = point - self.position();
        let distance = offset.length();
        let range = self.range();
        if !self.active
            || range <= 0.
            || distance > range
            || offset.dot(self.tile.outward()) < distance * Self::HALF_ANGLE.cos()
        {
            return 0.;
        }
        // Per-second probability. Intensity stretches this same curve over a larger area.
        0.02 + 0.58 * (1. - distance / range).powi(2)
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Confusion {
    pub(super) remaining: f32,
    pub(super) heading: Vec2,
}

impl Enemy {
    pub(super) fn update_confusion(
        &mut self,
        speakers: &[SonicSpeaker],
        time: f32,
        dt: f32,
    ) -> bool {
        if self.life <= 0.
            || self.pos.abs().max_element() <= FORT
            || !matches!(
                self.state,
                EnemyState::Advance
                    | EnemyState::Attack { .. }
                    | EnemyState::Breach {
                        crossing: false,
                        ..
                    }
            )
        {
            self.confusion = None;
            return false;
        }
        if let Some(confusion) = &mut self.confusion {
            confusion.remaining -= dt;
            if confusion.remaining > 0. {
                return true;
            }
            self.confusion = None;
            return false;
        }
        if speakers.is_empty() {
            return false;
        }

        let unaffected = speakers.iter().fold(1., |chance, speaker| {
            chance * (1. - speaker.confusion_chance(self.pos))
        });
        if unaffected == 1. {
            return false;
        }
        // The chance over a simulation step corresponds to the per-second probability,
        // irrespective of the game's speed or the length of the step.
        let mut rng = fastrand::Rng::with_seed(self.id.rotate_left(32) ^ u64::from(time.to_bits()));
        if rng.f32() >= 1. - unaffected.powf(dt) {
            return false;
        }
        self.confusion = Some(Confusion {
            remaining: 1.8 + rng.f32() * 1.6,
            heading: Vec2::from_angle(rng.f32() * std::f32::consts::TAU),
        });
        self.detour = None;
        self.barrier_detour = None;
        self.state = EnemyState::Advance;
        true
    }

    pub(super) fn wander(
        &mut self,
        speed: f32,
        dt: f32,
        hidden_scenery: u64,
        fence: &Perimeter,
        traps: &[Trap],
    ) {
        let Some(mut confusion) = self.confusion else {
            return;
        };
        let budget = speed * dt;
        // Pick a different direction if a wall, fence or field barrier blocks this one.
        // Ground insects still follow the scenery's normal collision rules.
        for turn in [
            0.,
            std::f32::consts::FRAC_PI_2,
            -std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ] {
            let heading = confusion.heading.rotate(Vec2::from_angle(turn));
            let step = if self.kind.flies() {
                heading * budget
            } else {
                scenery::walk_step(
                    hidden_scenery,
                    self.pos,
                    self.pos + heading * 100.,
                    budget,
                    self.size() * 0.21,
                )
            };
            let next = self.pos + step;
            if step.length_squared() < 0.0001
                || next.abs().max_element() <= FORT
                || next.abs().max_element() > FIELD.max(self.pos.abs().max_element())
                || (!self.kind.flies()
                    && !self.oversteps_barriers()
                    && (fence.blocks_entry(self.pos, step)
                        || fence.blocks_entry(next, -step)
                        || traps.iter().flat_map(Trap::barrier_footprints).any(
                            |(center, radius)| {
                                let clearance = radius + self.size() * 0.15;
                                // If already touching a barrier, allow a step that retreats from it.
                                let retreating = self.pos.distance_squared(center)
                                    <= clearance.powi(2)
                                    && (self.pos - center).dot(step) >= 0.;
                                !retreating
                                    && enemy_navigation::circle_contact(
                                        self.pos, step, center, clearance,
                                    )
                                    .is_some()
                            },
                        )))
            {
                continue;
            }
            confusion.heading = heading;
            self.confusion = Some(confusion);
            if self.kind.flies() {
                let turn = self.facing.angle_to(heading).clamp(-12. * dt, 12. * dt);
                self.facing = self.facing.rotate(Vec2::from_angle(turn));
                self.pos = next;
                self.stride = (self.stride + dt * 3.4).fract();
            } else {
                self.move_step(step, dt);
            }
            break;
        }
    }
}

impl Battle {
    pub(crate) fn speakers(&self) -> impl Iterator<Item = SonicSpeaker> + use<> {
        self.speakers.into_iter().flatten()
    }

    pub(crate) fn speaker(&self, tile: WallTile) -> Option<SonicSpeaker> {
        self.speakers.get(tile.index()).copied().flatten()
    }

    pub(super) fn sell_speaker(&mut self, tile: WallTile) -> bool {
        if self.phase != Phase::Day
            || self.wall_section(tile).integrity <= 0.
            || self.speakers[tile.index()].take().is_none()
        {
            return false;
        }
        self.refund_sale(SonicSpeaker::SELL_VALUE);
        true
    }

    pub(super) fn set_speaker_power(&mut self, tile: Option<WallTile>, power: DefensePower) {
        for index in 0..self.speakers.len() {
            let Some(mut speaker) =
                self.speakers[index].filter(|speaker| tile.is_none_or(|tile| speaker.tile == tile))
            else {
                continue;
            };
            speaker.power = power;
            speaker.active = self.phase == Phase::Night && self.speaker_can_run(speaker);
            if !speaker.active {
                speaker.wave_age = 0.;
            }
            self.speakers[index] = Some(speaker);
        }
    }

    fn speaker_can_run(&self, speaker: SonicSpeaker) -> bool {
        speaker.power != DefensePower::Off
            && (self.fuel > 0 || speaker.fuel_remaining > 0.)
            && self.wall_section(speaker.tile).integrity > 0.
    }

    pub(super) fn stop_speakers(&mut self) {
        for speaker in self.speakers.iter_mut().flatten() {
            speaker.active = false;
            speaker.wave_age = 0.;
        }
    }

    pub(super) fn tick_speakers(&mut self, dt: f32) {
        for index in 0..self.speakers.len() {
            let Some(mut speaker) = self.speakers[index] else {
                continue;
            };
            speaker.active = false;
            if self.speaker_can_run(speaker) {
                let fuel_time = dt * speaker.power.fuel_multiplier();
                let needed = ((fuel_time - speaker.fuel_remaining) / SonicSpeaker::FUEL_INTERVAL)
                    .ceil() as u32;
                let spent = needed.min(self.fuel);
                self.fuel -= spent;
                speaker.fuel_remaining += SonicSpeaker::FUEL_INTERVAL * spent as f32;
                speaker.active = speaker.fuel_remaining > 0.;
                speaker.fuel_remaining = (speaker.fuel_remaining - fuel_time).max(0.);
            }
            speaker.wave_age = if speaker.active {
                speaker.wave_age + dt
            } else {
                0.
            };
            self.speakers[index] = Some(speaker);
        }
    }
}
