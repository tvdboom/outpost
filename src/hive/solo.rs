use crate::combat::Kind;

use super::{Approach, Hatch, Hive};

#[derive(Clone, Copy)]
struct SoloWave {
    tier: u32,
    regulars: usize,
    swarms: usize,
    health: f32,
    damage: f32,
}

// Bring heavier brood into the same short night as lighter packs. Reduce
// per-enemy durability and damage as the wave gains bodies and stronger tiers.
const SOLO_WAVES: [SoloWave; 14] = [
    SoloWave::new(1, 12, 1, 1.00, 1.00),
    SoloWave::new(2, 18, 1, 1.15, 1.42),
    SoloWave::new(2, 23, 1, 1.0848, 1.1616),
    SoloWave::new(3, 24, 2, 0.8281, 0.8554),
    SoloWave::new(3, 28, 2, 0.7735, 0.7990),
    SoloWave::new(4, 29, 3, 0.6528, 0.6720),
    SoloWave::new(4, 33, 3, 0.7992, 0.7884),
    SoloWave::new(5, 34, 4, 0.5474, 0.5950),
    SoloWave::new(5, 38, 4, 0.6321, 0.6837),
    SoloWave::new(6, 38, 5, 0.6210, 0.6348),
    SoloWave::new(7, 40, 5, 0.5738, 0.6342),
    SoloWave::new(8, 42, 6, 0.4278, 0.4968),
    SoloWave::new(8, 46, 6, 0.5160, 0.5805),
    SoloWave::new(8, 48, 6, 0.6150, 0.6642),
];

impl SoloWave {
    const fn new(tier: u32, regulars: usize, swarms: usize, health: f32, damage: f32) -> Self {
        Self {
            tier,
            regulars,
            swarms,
            health,
            damage,
        }
    }

    fn for_night(night: u32) -> Self {
        let index = night.saturating_sub(1) as usize;
        let mut wave = SOLO_WAVES[index.min(SOLO_WAVES.len() - 1)];
        let overtime = night.saturating_sub(SOLO_WAVES.len() as u32).min(24);
        wave.regulars += 2 * overtime as usize;
        wave.swarms += (overtime / 4) as usize;
        wave.health += 0.07 * overtime as f32;
        wave.damage += 0.075 * overtime as f32;
        wave
    }
}

impl Hive {
    pub(crate) fn begin_automated_night(&mut self, night: u32, rng: &mut fastrand::Rng) {
        let size = SoloWave::for_night(night);
        let tier = size.tier;
        let mut roster = Kind::HIVE;
        rng.shuffle(&mut roster);
        let kind_at_level = |level| {
            roster
                .iter()
                .copied()
                .find(|kind| kind.difficulty_level() == level && kind.hatch_count() == 1)
                .expect("each survival tier has an individual brood")
        };
        let mut kinds = Vec::new();
        for level in 2..=tier {
            let mut count = 2 + ((tier - level) / 2 + night.min(16) / 6) as usize;
            if level >= 6 {
                count += night.saturating_sub(SOLO_WAVES.len() as u32).min(12) as usize;
            }
            kinds.extend(std::iter::repeat_n(kind_at_level(level), count));
        }
        let lights = size.regulars.saturating_sub(kinds.len()).max(4);
        kinds.extend(std::iter::repeat_n(kind_at_level(1), lights));
        rng.shuffle(&mut kinds);

        let regulars = kinds.len();
        let boss_chance = match night {
            12 => 4, // The queen first appears here. Build up to the usual boss odds.
            13 => 5,
            _ => 2 + night.saturating_sub(1).min(8) / 2,
        };
        let boss = rng.u8(..8) < boss_chance as u8;
        if (night > 1 || !boss) && rng.bool() {
            kinds.push(kind_at_level(tier + 1));
        }
        if boss {
            kinds.push(kind_at_level(tier + 2));
        }

        let swarms = [Kind::DustMite, Kind::NeedleThrips]
            .into_iter()
            .cycle()
            .take(size.swarms);
        for (index, kind) in swarms.enumerate() {
            let position = (regulars * (index + 1) / (size.swarms + 1)).max(1);
            kinds.insert(position + index, kind);
        }

        let mut side_counts = [0; Approach::ALL.len()];
        let wave = kinds
            .into_iter()
            .map(|kind| {
                let limit = side_counts.into_iter().min().unwrap() + 1;
                let mut approaches = Approach::ALL;
                rng.shuffle(&mut approaches);
                let approach = approaches
                    .into_iter()
                    .find(|&side| side_counts[side as usize] <= limit)
                    .unwrap();
                side_counts[approach as usize] += 1;
                Hatch { kind, approach }
            })
            .collect();
        self.start_wave(wave, 0);
        self.solo_wave_tier = Some(tier);
    }
}

pub(crate) fn brood_health_and_damage(kind: Kind, boss: bool, night: u32) -> (f32, f32) {
    let wave = SoloWave::for_night(night);
    let stats = kind.stats(boss);
    let tier = kind.difficulty_level();
    let health_cap = 510. + 350. * tier.saturating_sub(3) as f32;
    let damage_cap = 32. + 5. * night.min(20) as f32;
    (
        stats.health.min(health_cap) * wave.health,
        stats.damage.min(damage_cap) * wave.damage,
    )
}
