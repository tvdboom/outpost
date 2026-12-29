use crate::combat::Kind;

use super::{Approach, BroodPath, BroodStats, Culture, Evolution, Hatch, Hive, Order};

#[derive(Clone, Copy)]
struct SoloWave {
    tier: u32,
    level_ones: usize,
    swarms: usize,
}

const OVERTIME_NIGHTS: u32 = 24;

// Larger waves trade individual durability and damage for more simultaneous pressure.
const SOLO_STRENGTH: [(f32, f32); 14] = [
    (0.90, 0.86),
    (0.78, 0.70),
    (0.70, 0.63),
    (0.61, 0.55),
    (0.57, 0.53),
    (0.54, 0.49),
    (0.51, 0.47),
    (0.48, 0.45),
    (0.46, 0.43),
    (0.44, 0.42),
    (0.42, 0.41),
    (0.40, 0.39),
    (0.43, 0.41),
    (0.46, 0.43),
];

impl Kind {
    pub(crate) fn solo_stats(self, boss: bool, night: u32) -> BroodStats {
        let mut stats = self.stats(boss);
        let index = night.saturating_sub(1) as usize;
        let (health, damage) = SOLO_STRENGTH[index.min(SOLO_STRENGTH.len() - 1)];
        let overtime = night
            .saturating_sub(SOLO_STRENGTH.len() as u32)
            .min(OVERTIME_NIGHTS);
        let tier = self.difficulty_level();
        let health_cap = 450. + 120. * tier.saturating_sub(3).pow(2) as f32;
        let damage_cap = 28. + 3. * (night.min(24) + tier) as f32;
        // Their first appearances give defenders time to adapt to the late-game brood.
        let debut = match (tier, night) {
            (8.., 1..=12) => 0.85,
            (8.., 13) => 0.93,
            _ => 1.,
        };
        stats.health = stats.health.min(health_cap) * (health + 0.019 * overtime as f32) * debut;
        stats.damage = stats.damage.min(damage_cap) * (damage + 0.013 * overtime as f32) * debut;
        stats
    }
}

// Set the level-one count independently of heavier brood and swarm packs.
const SOLO_WAVES: [SoloWave; 14] = [
    SoloWave::new(1, 14, 1),
    SoloWave::new(2, 20, 1),
    SoloWave::new(2, 23, 1),
    SoloWave::new(3, 25, 2),
    SoloWave::new(3, 28, 2),
    SoloWave::new(4, 30, 3),
    SoloWave::new(4, 32, 3),
    SoloWave::new(5, 34, 4),
    SoloWave::new(5, 36, 4),
    SoloWave::new(6, 37, 5),
    SoloWave::new(7, 39, 5),
    SoloWave::new(8, 39, 6),
    SoloWave::new(8, 41, 6),
    SoloWave::new(8, 43, 6),
];

impl SoloWave {
    const fn new(tier: u32, level_ones: usize, swarms: usize) -> Self {
        Self {
            tier,
            level_ones,
            swarms,
        }
    }

    fn for_night(night: u32) -> Self {
        let index = night.saturating_sub(1) as usize;
        let mut wave = SOLO_WAVES[index.min(SOLO_WAVES.len() - 1)];
        let overtime = night
            .saturating_sub(SOLO_WAVES.len() as u32)
            .min(OVERTIME_NIGHTS);
        wave.level_ones += 2 * overtime as usize;
        wave.swarms += (overtime / 4) as usize;
        wave
    }
}

impl Hive {
    pub(crate) fn prepare_automated_cultures(
        &mut self,
        night: u32,
        fence: bool,
        powered_fence: bool,
        moat: bool,
    ) {
        // The solo Hive's progression is driven by the night rather than a worker economy.
        if night < 4 {
            return;
        }
        for project in [
            Evolution::EggStudies,
            Evolution::EssenceForaging,
            Evolution::CultureChamber,
        ] {
            if !self.researched(project) {
                let spec = project.spec();
                self.resources[2] = self.resources[2].max(spec.essence);
                self.evolution_points = self.evolution_points.max(spec.points);
                self.apply(Order::Research(project), false, 0.);
            }
        }
        for (culture, unlock_night) in [
            (Culture::Acid, 6),
            (Culture::Pact, 6),
            (Culture::Rebirth, 8),
            (Culture::Echo, 8),
            (Culture::Rush, 8),
        ] {
            if night >= unlock_night && !self.cultures.knows(culture) {
                self.resources[2] = self.resources[2].max(Culture::UNLOCK_COST);
                self.unlock_culture(culture);
            }
        }

        let tier = self.solo_wave_tier.unwrap_or(1);
        let elite = self
            .wave
            .iter()
            .any(|hatch| hatch.kind.difficulty_level() > tier);
        let boss = self
            .wave
            .iter()
            .any(|hatch| hatch.kind.difficulty_level() > tier + 1);
        let armor = self
            .wave
            .iter()
            .filter(|hatch| hatch.kind.brood_path() == BroodPath::Armor)
            .count();
        let corpse = if self.cultures.knows(Culture::Rebirth) && boss {
            Culture::Rebirth
        } else if self.cultures.knows(Culture::Acid) && fence {
            Culture::Acid
        } else {
            Culture::Bloom
        };
        let support = if powered_fence || moat || armor * 3 >= self.wave.len() {
            Culture::Molt
        } else if self.cultures.knows(Culture::Echo) && elite && corpse != Culture::Rebirth {
            Culture::Echo
        } else if self.cultures.knows(Culture::Rush) && !fence {
            Culture::Rush
        } else if self.cultures.knows(Culture::Pact) {
            Culture::Pact
        } else {
            Culture::Molt
        };
        self.cultures.prepared = [corpse, support];

        // Budget the two casts, including their regular activation costs.
        let [resin, essence] = corpse.cost();
        let [support_resin, support_essence] = support.cost();
        self.resources[1] = self.resources[1].max(resin + support_resin);
        self.resources[2] = self.resources[2].max(essence + support_essence);
    }

    pub(crate) fn begin_automated_night(&mut self, night: u32, rng: &mut fastrand::Rng) {
        let size = SoloWave::for_night(night);
        let tier = size.tier;
        let mut roster = Kind::HIVE;
        // Appended brood enter the shuffle once they can appear in the wave or finale.
        let last = roster
            .iter()
            .rposition(|kind| kind.difficulty_level() <= tier + 2)
            .expect("each solo wave has eligible brood");
        let roster = &mut roster[..=last];
        rng.shuffle(roster);
        let kind_at_level = |level| {
            roster
                .iter()
                .copied()
                .find(|&kind| {
                    kind.difficulty_level() == level
                        && kind.hatch_count() == 1
                        && (level != Kind::MAX_LEVEL || kind == Kind::CrownTarantula)
                })
                .expect("each survival tier has an individual brood")
        };
        let mut kinds = vec![kind_at_level(1); size.level_ones];
        let low_tier_growth = night
            .min(SOLO_WAVES.len() as u32 + OVERTIME_NIGHTS)
            .div_ceil(2);
        for level in 2..=tier {
            let mut count = match level {
                2 => 4 + low_tier_growth,
                3 => 3 + low_tier_growth,
                _ => 2 + (tier - level) / 2 + night.min(16) / 6,
            };
            if level >= 6 {
                count += night.saturating_sub(SOLO_WAVES.len() as u32).min(12);
            }
            kinds.extend(std::iter::repeat_n(kind_at_level(level), count as usize));
        }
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
        self.start_wave(wave, 0, false);
        self.next_hatch = 0.35;
        self.solo_wave_tier = Some(tier);
    }
}
