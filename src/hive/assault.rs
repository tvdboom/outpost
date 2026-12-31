use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::{Approach, BroodPath, Hatch, Hive, Kind};

pub(crate) const MEMORY_NIGHTS: usize = 4;
pub(crate) const DIRECTION_STEP: u32 = 4;
pub(crate) const TACTIC_STEP: u32 = 2;
pub(crate) const TACTIC_DISCOVERY_COST: u32 = 6;

#[derive(Clone, Copy)]
pub(crate) struct OrderSpec {
    pub name: &'static str,
    pub description: &'static str,
}

impl OrderSpec {
    const fn new(name: &'static str, description: &'static str) -> Self {
        Self { name, description }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum AssaultPhase {
    Opening,
    Main,
    Reserve,
}

impl AssaultPhase {
    pub(crate) const ALL: [Self; 3] = [Self::Opening, Self::Main, Self::Reserve];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Opening => "Opening",
            Self::Main => "Main attack",
            Self::Reserve => "Reserve",
        }
    }

    pub(crate) const fn window(self) -> (u8, u8) {
        match self {
            Self::Opening => (0, 10),
            Self::Main => (10, 20),
            Self::Reserve => (20, crate::combat::NIGHT_DURATION as u8),
        }
    }

    fn transfer_priority(self) -> [usize; 2] {
        match self {
            Self::Opening => [Self::Main as usize, Self::Reserve as usize],
            Self::Main => [Self::Reserve as usize, Self::Opening as usize],
            Self::Reserve => [Self::Main as usize, Self::Opening as usize],
        }
    }

    pub(crate) fn brood_range(
        self,
        counts: [usize; Self::ALL.len()],
        free: [usize; Self::ALL.len()],
    ) -> std::ops::RangeInclusive<usize> {
        let [first, second] = self.transfer_priority();
        let current = counts[self as usize];
        let room_out = if self == Self::Main {
            free[first] + free[second]
        } else {
            free[first]
        };
        let room_in = free[self as usize].min(counts[first] + counts[second]);
        current.saturating_sub(room_out)..=current + room_in
    }
}

/// The breeding cost of the standing army, independent of today's Hatchery allowance.
#[derive(Clone, Copy)]
pub(crate) struct ArmyCapacity {
    pub(crate) total: usize,
    pub(crate) brood: usize,
    lightest: usize,
}

impl ArmyCapacity {
    pub(crate) fn limit(self, phase: AssaultPhase) -> usize {
        if self.brood < 2 {
            return self.total;
        }
        match phase {
            AssaultPhase::Opening => self.total.div_ceil(2),
            // Another wave must be able to hold at least one whole creature.
            AssaultPhase::Main | AssaultPhase::Reserve => self.total - self.lightest,
        }
    }

    pub(crate) fn used(waves: &[Vec<Hatch>; 3]) -> [usize; 3] {
        waves
            .each_ref()
            .map(|wave| wave.iter().map(|hatch| hatch.kind.breeding_cost()).sum())
    }

    pub(crate) fn free(self, used: [usize; 3]) -> [usize; 3] {
        AssaultPhase::ALL.map(|phase| self.limit(phase) - used[phase as usize])
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Formation {
    #[default]
    Skirmish,
    Concentrated,
    Encirclement,
    Pincer,
    Diversion,
    Phalanx,
    Vanguard,
    Spearhead,
}

impl Formation {
    pub(crate) const ALL: [Self; 8] = [
        Self::Skirmish,
        Self::Concentrated,
        Self::Encirclement,
        Self::Pincer,
        Self::Diversion,
        Self::Phalanx,
        Self::Vanguard,
        Self::Spearhead,
    ];

    pub(crate) const fn spec(self) -> OrderSpec {
        match self {
            Self::Skirmish => OrderSpec::new(
                "Skirmish line",
                "Spread out in a loose line. Swarm brood take 5% less damage.",
            ),
            Self::Concentrated => OrderSpec::new(
                "Concentrated assault",
                "Cluster at each tunnel. Armor brood deal 10% more damage per hit.",
            ),
            Self::Encirclement => OrderSpec::new(
                "Encirclement",
                "Fan out in a wide arc. Flying brood take 10% less damage.",
            ),
            Self::Pincer => OrderSpec::new(
                "Pincer attack",
                "Attack in pairs from two flanks. Swarm brood deal 10% more damage per hit.",
            ),
            Self::Diversion => OrderSpec::new(
                "Diversionary assault",
                "The first quarter move 25% faster as decoys. The rest follow after a pause.",
            ),
            Self::Phalanx => OrderSpec::new(
                "Phalanx",
                "Advance in ranks. Ground brood move 10% slower and take 12% less damage.",
            ),
            Self::Vanguard => OrderSpec::new(
                "Armored vanguard",
                "Armor brood emerge first and take 12% less damage.",
            ),
            Self::Spearhead => OrderSpec::new(
                "Aerial spearhead",
                "Flying brood emerge first and move 18% faster.",
            ),
        }
    }

    pub(crate) fn name(self) -> &'static str {
        self.spec().name
    }

    pub(crate) fn leads(self, kind: Kind) -> bool {
        match self {
            Self::Vanguard => kind.brood_path() == BroodPath::Armor,
            Self::Spearhead => kind.flies(),
            _ => false,
        }
    }

    fn diversion_size(self, count: usize) -> usize {
        if self == Self::Diversion && count > 1 {
            count.div_ceil(4)
        } else {
            0
        }
    }

    fn delay(self, slot: usize, decoys: usize, leaders: usize, count: usize) -> f64 {
        let index = slot as f64;
        match self {
            Self::Concentrated => 0.11 * index,
            Self::Pincer => 0.32 * (slot / 2) as f64,
            Self::Phalanx => 0.60 * (slot / 4) as f64,
            Self::Diversion if decoys > 0 && slot >= decoys => {
                2.6 + 0.35 * (decoys - 1) as f64 + 0.27 * (slot - decoys) as f64
            }
            Self::Diversion => 0.35 * index,
            Self::Vanguard | Self::Spearhead
                if leaders > 0 && leaders < count && slot >= leaders =>
            {
                0.55 * index + 0.85
            }
            _ => 0.55 * index,
        }
    }

    // Positions are relative to each brood's approach. Neither wing of a pincer
    // requires moving brood to a different tunnel.
    pub(crate) fn position(self, slot: usize, count: usize, decoy: bool) -> (f32, f32) {
        let (columns, spread, rank_spacing) = match self {
            Self::Skirmish => (5, 0.54, 18.),
            Self::Concentrated => (4, 0.20, 25.),
            Self::Encirclement => (8, 1.24, 16.),
            Self::Pincer if count > 1 => {
                let wing = if slot.is_multiple_of(2) { -0.46 } else { 0.46 };
                let lane = (slot / 2 % 3) as f32 - 1.;
                return (wing + lane * 0.07, (slot / 6 % 4) as f32 * 24.);
            }
            Self::Diversion if decoy => (5, 0.96, 16.),
            Self::Diversion => (4, 0.26, 22.),
            Self::Phalanx => (4, 0.31, 26.),
            Self::Vanguard | Self::Spearhead => (4, 0.42, 24.),
            Self::Pincer => return (0., 0.),
        };
        let rank = slot / columns;
        let used_columns = (count - rank * columns).min(columns);
        let lane = (slot % columns) as f32 - (used_columns - 1) as f32 * 0.5;
        (
            lane * spread / (columns - 1) as f32,
            (rank % 4) as f32 * rank_spacing,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Tactic {
    #[default]
    #[serde(alias = "None")]
    Rush,
    Frenzy,
    #[serde(alias = "Rally")]
    Stampede,
    Harden,
    Slipstream,
    Veil,
    Ambush,
    Camouflage,
}

impl Tactic {
    pub(crate) const ALL: [Self; 8] = [
        Self::Rush,
        Self::Frenzy,
        Self::Stampede,
        Self::Harden,
        Self::Slipstream,
        Self::Veil,
        Self::Ambush,
        Self::Camouflage,
    ];

    pub(crate) const fn spec(self) -> OrderSpec {
        match self {
            Self::Rush => OrderSpec::new("Rush", "Swarm brood move 10% faster."),
            Self::Frenzy => OrderSpec::new("Frenzy", "Swarm brood deal 20% more damage per hit."),
            Self::Stampede => OrderSpec::new("Stampede", "Armor brood move 20% faster."),
            Self::Harden => OrderSpec::new("Harden", "Armor brood take 15% less damage."),
            Self::Slipstream => OrderSpec::new("Slipstream", "Flying brood move 20% faster."),
            Self::Veil => OrderSpec::new("Veil", "Flying brood take 15% less damage."),
            Self::Ambush => {
                OrderSpec::new("Ambush", "Burrowing brood deal 30% more damage per hit.")
            }
            Self::Camouflage => OrderSpec::new(
                "Camouflage",
                "Brood that fire venom, acid or needles take 20% less damage.",
            ),
        }
    }

    pub(crate) fn applies_to(self, kind: Kind) -> bool {
        match self {
            Self::Rush | Self::Frenzy => kind.brood_path() == BroodPath::Swarm,
            Self::Stampede | Self::Harden => kind.brood_path() == BroodPath::Armor,
            Self::Slipstream | Self::Veil => kind.flies(),
            Self::Ambush => kind.burrows(),
            Self::Camouflage => kind.spits(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum OrderCategory {
    Formation,
    Tactic,
}

impl OrderCategory {
    pub(crate) fn choices(self) -> [WaveOrder; 8] {
        match self {
            Self::Formation => Formation::ALL.map(WaveOrder::Formation),
            Self::Tactic => Tactic::ALL.map(WaveOrder::Tactic),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WaveOrder {
    Formation(Formation),
    Tactic(Tactic),
}

impl WaveOrder {
    pub(crate) fn spec(self) -> OrderSpec {
        match self {
            Self::Formation(formation) => formation.spec(),
            Self::Tactic(tactic) => tactic.spec(),
        }
    }

    fn bit(self) -> u16 {
        // Preserve the saved bit positions of the original formations and abilities.
        1 << match self {
            Self::Formation(formation) => formation as usize,
            Self::Tactic(tactic) => 8 + tactic as usize,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct TacticProgress {
    unlocked: u16,
    // Keep the draw sequence with the hive, including before the first purchase.
    #[serde(default = "discovery_seed")]
    seed: u64,
}

fn discovery_seed() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        fastrand::u64(..)
    }
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Math::random() * u64::MAX as f64) as u64
    }
}

impl Default for TacticProgress {
    fn default() -> Self {
        Self {
            unlocked: 0,
            seed: discovery_seed(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WaveSettings {
    pub formation: Formation,
    #[serde(alias = "ability")]
    pub tactic: Tactic,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approach: Option<Approach>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approach_mask: Option<u8>,
}

impl WaveSettings {
    const ALL_APPROACHES: u8 = (1 << Approach::ALL.len()) - 1;

    fn valid_mask(mask: u8) -> bool {
        mask != 0 && mask & !Self::ALL_APPROACHES == 0
    }

    fn directions(self) -> u8 {
        self.approach_mask
            .filter(|&mask| Self::valid_mask(mask))
            .unwrap_or_else(|| {
                self.approach
                    .map_or(Self::ALL_APPROACHES, |approach| 1 << approach as usize)
            })
    }

    pub(crate) fn uses_approach(self, approach: Approach) -> bool {
        self.directions() & (1 << approach as usize) != 0
    }

    pub(crate) fn toggle_approach(mut self, approach: Approach) -> Self {
        let mask = self.directions() ^ (1 << approach as usize);
        if mask == 0 {
            return self;
        }
        self.approach =
            (mask.count_ones() == 1).then(|| Approach::ALL[mask.trailing_zeros() as usize]);
        self.approach_mask =
            (mask.count_ones() > 1 && mask != Self::ALL_APPROACHES).then_some(mask);
        self
    }

    pub(crate) fn with_formation(mut self, formation: Formation) -> Self {
        self.formation = formation;
        self
    }

    pub(crate) fn with_tactic(mut self, tactic: Tactic) -> Self {
        self.tactic = tactic;
        self
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct AssaultPlan {
    waves: [WaveSettings; AssaultPhase::ALL.len()],
    // An override fixes the opening and reserve allotments. New brood of
    // that species join the main attack until moved by the player.
    #[serde(
        serialize_with = "super::serialize_brood_array",
        deserialize_with = "deserialize_assignments"
    )]
    assignments: [Option<[usize; 2]>; Kind::HIVE.len()],
}

fn deserialize_assignments<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<[Option<[usize; 2]>; Kind::HIVE.len()], D::Error> {
    super::deserialize_brood_array(
        deserializer,
        |assignment: &mut Option<[usize; 2]>, legacy| {
            if let Some([opening, reserve]) = legacy {
                let counts = assignment.get_or_insert([0, 0]);
                counts[0] = counts[0].saturating_add(opening);
                counts[1] = counts[1].saturating_add(reserve);
            }
        },
    )
}

impl Default for AssaultPlan {
    fn default() -> Self {
        Self {
            waves: [WaveSettings::default(); AssaultPhase::ALL.len()],
            assignments: [None; Kind::HIVE.len()],
        }
    }
}

impl AssaultPlan {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub(super) fn clear_tactics(&mut self) {
        for wave in &mut self.waves {
            wave.formation = Formation::Skirmish;
            wave.tactic = Tactic::default();
        }
    }
}

// Most recent night first. Only the approaches and tactics that actually
// hatched count, so a redirect counts at its destination and empty waves lapse.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct AssaultRecord {
    directions: [usize; Approach::ALL.len()],
    tactics: [Option<(Formation, Tactic)>; AssaultPhase::ALL.len()],
}

impl AssaultRecord {
    fn direction_credit(&self, approach: Approach) -> u32 {
        let count = self.directions[approach as usize] as u128;
        if count == 0 {
            return 0;
        }
        let total: u128 = self.directions.iter().map(|&n| n as u128).sum();
        // Even a small detachment earns one point, but only a concentrated
        // attack can earn the full night's practice on a single side.
        (count * u128::from(DIRECTION_STEP)).div_ceil(total) as u32
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AssaultMemory {
    nights: [AssaultRecord; MEMORY_NIGHTS],
}

impl AssaultMemory {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn direction_bonus(&self, approach: Approach) -> u32 {
        self.nights
            .iter()
            .map(|record| record.direction_credit(approach))
            .take_while(|&credit| credit > 0)
            .sum()
    }

    pub(crate) fn last_tactics(&self, phase: AssaultPhase) -> Option<(Formation, Tactic)> {
        self.nights[0].tactics[phase as usize]
    }

    pub(crate) fn tactic_bonus(&self, phase: AssaultPhase, order: WaveOrder) -> u32 {
        let streak = self.nights.iter().take_while(|record| {
            record.tactics[phase as usize].is_some_and(|(formation, tactic)| match order {
                WaveOrder::Formation(choice) => formation == choice,
                WaveOrder::Tactic(choice) => tactic == choice,
            })
        });
        streak.count() as u32 * TACTIC_STEP
    }

    pub(crate) fn bonus(
        &self,
        phase: AssaultPhase,
        settings: WaveSettings,
        approach: Approach,
    ) -> u32 {
        self.direction_bonus(approach)
            + self.tactic_bonus(phase, WaveOrder::Formation(settings.formation))
            + self.tactic_bonus(phase, WaveOrder::Tactic(settings.tactic))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct AssaultBonus {
    speed: f32,
    damage: f32,
    protection: f32,
}

impl AssaultBonus {
    fn new(settings: WaveSettings, kind: Kind, decoy: bool) -> Self {
        let mut bonus = Self::default();
        match settings.formation {
            Formation::Skirmish if kind.brood_path() == BroodPath::Swarm => bonus.protection = 0.05,
            Formation::Concentrated if kind.brood_path() == BroodPath::Armor => bonus.damage = 0.10,
            Formation::Encirclement if kind.flies() => bonus.protection = 0.10,
            Formation::Pincer if kind.brood_path() == BroodPath::Swarm => bonus.damage = 0.10,
            Formation::Phalanx if !kind.flies() => {
                bonus.speed = -0.10;
                bonus.protection = 0.12;
            }
            Formation::Vanguard if settings.formation.leads(kind) => bonus.protection = 0.12,
            Formation::Spearhead if settings.formation.leads(kind) => bonus.speed = 0.18,
            Formation::Diversion if decoy => bonus.speed = 0.25,
            _ => {}
        }
        if settings.tactic.applies_to(kind) {
            match settings.tactic {
                Tactic::Rush => bonus.speed += 0.10,
                Tactic::Frenzy => bonus.damage += 0.20,
                Tactic::Stampede | Tactic::Slipstream => bonus.speed += 0.20,
                Tactic::Harden | Tactic::Veil => bonus.protection += 0.15,
                Tactic::Ambush => bonus.damage += 0.30,
                Tactic::Camouflage => bonus.protection += 0.20,
            }
        }
        bonus
    }

    pub(crate) fn speed(self) -> f32 {
        1. + self.speed
    }

    pub(crate) fn damage(self) -> f32 {
        1. + self.damage
    }

    pub(crate) fn damage_taken(self) -> f32 {
        1. - self.protection
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct AssaultHatch {
    pub phase: AssaultPhase,
    pub time: f64,
    pub angle: f32,
    pub depth: f32,
    pub bonus: AssaultBonus,
}

impl Hive {
    pub(crate) fn army_capacity(&self) -> ArmyCapacity {
        let mut total = 0;
        let mut brood = 0;
        let mut lightest = usize::MAX;
        for kind in Kind::HIVE {
            let count = self.army_kind(kind);
            if count > 0 {
                let cost = kind.breeding_cost();
                brood += count;
                total += count * cost;
                lightest = lightest.min(cost);
            }
        }
        ArmyCapacity {
            total,
            brood,
            lightest,
        }
    }

    pub(crate) fn wave_settings(&self, phase: AssaultPhase) -> WaveSettings {
        self.assault.waves[phase as usize]
    }

    pub(crate) fn assault_edited(&self) -> bool {
        !self.assault.is_default()
    }

    pub(crate) fn can_restore_previous_assault(&self) -> bool {
        self.previous_assault
            .as_ref()
            .is_some_and(|plan| plan != &self.assault)
    }

    pub(crate) fn order_unlocked(&self, order: WaveOrder) -> bool {
        matches!(
            order,
            WaveOrder::Formation(Formation::Skirmish) | WaveOrder::Tactic(Tactic::Rush)
        ) || self.tactic_progress.unlocked & order.bit() != 0
    }

    #[cfg(all(feature = "playtest", not(target_arch = "wasm32")))]
    pub(crate) fn seed_assault_discoveries(&mut self, seed: u64) {
        self.tactic_progress.seed = seed;
    }

    pub(super) fn discover(&mut self, category: OrderCategory) -> bool {
        if self.essence() < TACTIC_DISCOVERY_COST {
            return false;
        }
        let mut choices = category
            .choices()
            .into_iter()
            .filter(|&order| !self.order_unlocked(order));
        let remaining = choices.clone().count();
        if remaining == 0 {
            return false;
        }
        let mut rng = fastrand::Rng::with_seed(self.tactic_progress.seed);
        let order = choices.nth(rng.usize(..remaining)).unwrap();
        self.resources[2] -= TACTIC_DISCOVERY_COST;
        self.tactic_progress.unlocked |= order.bit();
        self.tactic_progress.seed = rng.get_seed();
        true
    }

    pub(super) fn unlock_all_orders(&mut self) {
        self.tactic_progress.unlocked = u16::MAX;
    }

    pub(super) fn reset_assault(&mut self) -> bool {
        if !self.assault_edited() {
            return false;
        }
        self.assault = AssaultPlan::default();
        true
    }

    pub(super) fn change_wave(&mut self, phase: AssaultPhase, settings: WaveSettings) -> bool {
        if settings
            .approach_mask
            .is_some_and(|mask| !WaveSettings::valid_mask(mask))
            || !self.order_unlocked(WaveOrder::Formation(settings.formation))
            || !self.order_unlocked(WaveOrder::Tactic(settings.tactic))
            || settings == self.wave_settings(phase)
        {
            return false;
        }
        self.assault.waves[phase as usize] = settings;
        true
    }

    pub(crate) fn restore_legacy_orders(&mut self, version: u32, day: bool) {
        // Before v32, total harvest determined which orders could be prepared.
        if version < 32 {
            for (formation, threshold) in Formation::ALL
                .into_iter()
                .zip([0, 0, 12, 28, 12, 28, 28, 28])
            {
                if self.essence_gathered >= threshold {
                    self.tactic_progress.unlocked |= WaveOrder::Formation(formation).bit();
                }
            }
            for (tactic, threshold) in [
                (Tactic::Stampede, 0),
                (Tactic::Frenzy, 12),
                (Tactic::Harden, 12),
            ] {
                if self.essence_gathered >= threshold {
                    self.tactic_progress.unlocked |= WaveOrder::Tactic(tactic).bit();
                }
            }
        }
        for settings in self.assault.waves {
            self.tactic_progress.unlocked |= WaveOrder::Formation(settings.formation).bit()
                | WaveOrder::Tactic(settings.tactic).bit();
            // v30–33 reserved Essence until nightfall. Return outstanding reservations once.
            if version >= 30 && day {
                let formation = [0, 8, 10, 16, 12, 14, 14, 14][settings.formation as usize];
                let tactic = match settings.tactic {
                    Tactic::Frenzy | Tactic::Harden => 12,
                    Tactic::Stampede => 8,
                    _ => 0,
                };
                self.resources[2] = self.essence().saturating_add(formation + tactic);
            }
        }
    }

    pub(crate) fn restore_legacy_assault_tactics(&mut self, night: u32, assault_started: bool) {
        // The retired evolution slots record which one-time purchases were made.
        let former_costs = [4, 6, 8, 7, 8, 7, 7, 6, 6, 6];
        for (researched, cost) in self.evolution[41..51].iter_mut().zip(former_costs) {
            if std::mem::take(researched) {
                self.resources[2] = self.resources[2].saturating_add(cost);
            }
        }
        // Older saves recorded the balance but did not track total harvest.
        self.essence_gathered = self
            .essence()
            .saturating_sub(8)
            .max(night.saturating_sub(1).saturating_mul(2));
        if !assault_started {
            self.assault.clear_tactics();
        }
    }

    pub(crate) fn deployment(&self) -> [Vec<Hatch>; AssaultPhase::ALL.len()] {
        self.deployment_with_overflow().0
    }

    pub(crate) fn restore_assault_history(&mut self) {
        self.memory.nights[0].directions = std::mem::take(&mut self.legacy_directions);
    }

    pub(super) fn memory_after(
        &self,
        hatches: impl Iterator<Item = (AssaultPhase, Hatch)>,
    ) -> AssaultMemory {
        let mut record = AssaultRecord::default();
        for (phase, hatch) in hatches {
            record.directions[hatch.approach as usize] += hatch.kind.breeding_cost();
            let settings = self.wave_settings(phase);
            record.tactics[phase as usize] = Some((settings.formation, settings.tactic));
        }
        let mut memory = self.memory;
        memory.nights.rotate_right(1);
        memory.nights[0] = record;
        memory
    }

    #[cfg(test)]
    fn forecast_memory(&self, waves: &[Vec<Hatch>; AssaultPhase::ALL.len()]) -> AssaultMemory {
        self.memory_after(
            AssaultPhase::ALL
                .into_iter()
                .zip(waves)
                .flat_map(|(phase, wave)| wave.iter().map(move |&hatch| (phase, hatch))),
        )
    }

    pub(crate) fn memory_bonus(&self, phase: AssaultPhase, approach: Approach) -> u32 {
        self.memory
            .bonus(phase, self.wave_settings(phase), approach)
    }

    pub(crate) fn planned_hatch_bonus(&self, hatch: Hatch, planned: AssaultHatch) -> AssaultBonus {
        let mut bonus = planned.bonus;
        bonus.damage += self.memory_bonus(planned.phase, hatch.approach) as f32 / 100.;
        bonus
    }

    fn deployment_with_overflow(
        &self,
    ) -> (
        [Vec<Hatch>; AssaultPhase::ALL.len()],
        [bool; Kind::HIVE.len()],
    ) {
        let roster = self.army_wave();
        let army = self.army_capacity();
        let opening_limit = army.limit(AssaultPhase::Opening);
        let mut opening_used = 0;
        let mut default_opening = 0;
        let mut remaining = army.total;
        let mut assignments = self.assault.assignments;
        for kind in Kind::HIVE {
            if let Some([opening, reserve]) = &mut assignments[kind.brood_index()] {
                let owned = self.army_kind(kind);
                *opening = (*opening).min(owned);
                *reserve = (*reserve).min(owned - *opening);
            }
        }
        let mut waves = std::array::from_fn(|_| Vec::new());
        let mut overflow = [false; Kind::HIVE.len()];
        // Target a quarter of the capacity in Opening and a fifth in Reserve.
        // Compute defaults independently of edits so moving one species leaves the others alone.
        for (index, hatch) in roster.into_iter().enumerate() {
            let cost = hatch.kind.breeding_cost();
            let default =
                if army.brood > 2 && (remaining <= army.total / 5 || index + 1 == army.brood) {
                    AssaultPhase::Reserve
                } else if default_opening < army.total.div_ceil(4)
                    && default_opening + cost <= opening_limit
                {
                    default_opening += cost;
                    AssaultPhase::Opening
                } else {
                    AssaultPhase::Main
                };
            remaining -= cost;
            let phase = if let Some([opening, reserve]) = &mut assignments[hatch.kind.brood_index()]
            {
                if *opening > 0 {
                    *opening -= 1;
                    AssaultPhase::Opening
                } else if *reserve > 0 {
                    *reserve -= 1;
                    AssaultPhase::Reserve
                } else {
                    AssaultPhase::Main
                }
            } else {
                default
            };
            let phase = if phase == AssaultPhase::Opening {
                if opening_used + cost <= opening_limit {
                    opening_used += cost;
                    phase
                } else {
                    overflow[hatch.kind.brood_index()] = true;
                    AssaultPhase::Main
                }
            } else {
                phase
            };
            waves[phase as usize].push(hatch);
        }
        // Old plans and refunds can leave the entire army in Main or Reserve.
        for (from, to) in [
            (AssaultPhase::Main, AssaultPhase::Opening),
            (AssaultPhase::Reserve, AssaultPhase::Main),
        ] {
            let wave = &mut waves[from as usize];
            if army.brood > 1 && wave.len() == army.brood {
                // A heavy brood may exceed the Opening limit on its own.
                let lightest = wave
                    .iter()
                    .rposition(|hatch| hatch.kind.breeding_cost() == army.lightest)
                    .unwrap();
                let hatch = wave.remove(lightest);
                overflow[hatch.kind.brood_index()] = true;
                waves[to as usize].push(hatch);
            }
        }
        for phase in AssaultPhase::ALL {
            let settings = self.wave_settings(phase);
            if settings.directions() != WaveSettings::ALL_APPROACHES {
                let selected = Approach::ALL
                    .into_iter()
                    .filter(|&approach| settings.uses_approach(approach));
                let mut loads = [0; Approach::ALL.len()];
                for hatch in &mut waves[phase as usize] {
                    let side = selected
                        .clone()
                        .min_by_key(|&side| loads[side as usize])
                        .unwrap();
                    hatch.approach = side;
                    loads[side as usize] += hatch.kind.breeding_cost();
                }
            }
        }
        (waves, overflow)
    }

    pub(super) fn move_brood(
        &mut self,
        kind: Kind,
        from: AssaultPhase,
        to: AssaultPhase,
        count: usize,
    ) -> bool {
        if from == to || count == 0 {
            return false;
        }
        let (from, to) = (from as usize, to as usize);
        self.edit_brood_deployment(kind, |mut counts, free| {
            if count > counts[from].min(free[to]) {
                return None;
            }
            counts[from] -= count;
            counts[to] += count;
            Some(counts)
        })
    }

    pub(super) fn set_wave_brood(&mut self, kind: Kind, phase: AssaultPhase, count: usize) -> bool {
        self.edit_brood_deployment(kind, |mut counts, free| {
            let index = phase as usize;
            let current = counts[index];
            if current == count || !phase.brood_range(counts, free).contains(&count) {
                return None;
            }

            let [first, second] = phase.transfer_priority();
            if count > current {
                let moved = count - current;
                let preferred = moved.min(counts[first]);
                counts[first] -= preferred;
                counts[second] -= moved - preferred;
            } else {
                let moved = current - count;
                let preferred = moved.min(free[first]);
                counts[first] += preferred;
                counts[second] += moved - preferred;
            }
            counts[index] = count;
            Some(counts)
        })
    }

    fn edit_brood_deployment(
        &mut self,
        kind: Kind,
        edit: impl FnOnce([usize; 3], [usize; 3]) -> Option<[usize; 3]>,
    ) -> bool {
        let (waves, overflow) = self.deployment_with_overflow();
        let free = self.army_capacity().free(ArmyCapacity::used(&waves));
        let slots = free.map(|capacity| capacity / kind.breeding_cost());
        let counts_for = |kind| -> [usize; AssaultPhase::ALL.len()] {
            std::array::from_fn(|index| {
                waves[index]
                    .iter()
                    .filter(|hatch| hatch.kind == kind)
                    .count()
            })
        };
        let Some(counts) = edit(counts_for(kind), slots) else {
            return false;
        };
        let opening = AssaultPhase::Opening as usize;
        let reserve = AssaultPhase::Reserve as usize;
        // Keep the displayed assignments for brood displaced by a capacity limit.
        for overflow_kind in Kind::HIVE
            .into_iter()
            .filter(|kind| overflow[kind.brood_index()])
        {
            let counts = counts_for(overflow_kind);
            self.assault.assignments[overflow_kind.brood_index()] =
                Some([counts[opening], counts[reserve]]);
        }
        self.assault.assignments[kind.brood_index()] = Some([counts[opening], counts[reserve]]);
        true
    }

    pub(super) fn refund_deployment_brood(&mut self, kind: Kind) {
        let owned = self.army_kind(kind);
        let assignment = &mut self.assault.assignments[kind.brood_index()];
        if owned == 0 {
            *assignment = None;
        } else if let Some([opening, reserve]) = assignment {
            // Refunds remove main-wave brood first, then reserves, then the opening.
            *opening = (*opening).min(owned);
            *reserve = (*reserve).min(owned - *opening);
        }
    }

    pub(super) fn schedule_assault(&self) -> (Vec<Hatch>, Vec<AssaultHatch>) {
        let mut hatch_queue = Vec::new();
        let mut schedule = Vec::new();
        for (phase, mut wave) in AssaultPhase::ALL.into_iter().zip(self.deployment()) {
            let settings = self.wave_settings(phase);
            let formation = settings.formation;
            let count = wave.len();
            if count == 0 {
                continue;
            }
            match formation {
                Formation::Vanguard | Formation::Phalanx => {
                    wave.sort_by_key(|hatch| {
                        (
                            hatch.kind != Kind::RhinoBeetle,
                            !formation.leads(hatch.kind),
                        )
                    });
                }
                Formation::Spearhead => wave.sort_by_key(|hatch| !formation.leads(hatch.kind)),
                _ => {}
            }
            let leaders = wave
                .iter()
                .take_while(|hatch| formation.leads(hatch.kind))
                .count();
            let decoys = formation.diversion_size(count);
            let (start, end) = phase.window();
            let first = f64::from(start) + Self::FIRST_HATCH;
            let span = f64::from(end) - 0.25 - first;
            let last = formation.delay(count - 1, decoys, leaders, count);
            // Leave a final interval for the last brood to act before the phase ends.
            let scale = if last > 0. {
                span * (count - 1) as f64 / count as f64 / last
            } else {
                0.
            };
            let mut used = [[0; Approach::ALL.len()]; 2];
            let mut totals = used;
            for (slot, hatch) in wave.iter().enumerate() {
                totals[usize::from(slot < decoys)][hatch.approach as usize] += 1;
            }
            for (slot, hatch) in wave.into_iter().enumerate() {
                let decoy = slot < decoys;
                let lane = hatch.approach as usize;
                let group = usize::from(decoy);
                let (angle, depth) =
                    formation.position(used[group][lane], totals[group][lane], decoy);
                used[group][lane] += 1;
                let time = first + formation.delay(slot, decoys, leaders, count) * scale;
                schedule.push(AssaultHatch {
                    phase,
                    time,
                    angle,
                    depth,
                    bonus: AssaultBonus::new(settings, hatch.kind, decoy),
                });
                hatch_queue.push(hatch);
            }
        }
        (hatch_queue, schedule)
    }

    fn pending_wave_range(&self, phase: AssaultPhase) -> Range<usize> {
        if self.assault_schedule.is_empty() {
            // Older nights can have a hatch queue without wave assignments.
            return if phase == AssaultPhase::Main {
                self.spawned..self.wave.len()
            } else {
                0..0
            };
        }
        let Some(first) = (self.spawned..self.assault_schedule.len())
            .find(|&index| self.assault_schedule[index].phase == phase)
        else {
            return 0..0;
        };
        let count = self.assault_schedule[first..]
            .iter()
            .take_while(|hatch| hatch.phase == phase)
            .count();
        first..first + count
    }

    pub(crate) fn pending_wave(&self, phase: AssaultPhase) -> &[Hatch] {
        &self.wave[self.pending_wave_range(phase)]
    }

    pub(crate) fn current_wave(&self, time: f64) -> AssaultPhase {
        if self.assault_schedule.is_empty() {
            return AssaultPhase::Main;
        }
        AssaultPhase::ALL
            .into_iter()
            .rev()
            .find(|phase| time >= f64::from(phase.window().0))
            .unwrap_or(AssaultPhase::Opening)
    }

    pub(super) fn redirect_wave(&mut self, phase: AssaultPhase, approach: Approach) -> bool {
        let range = self.pending_wave_range(phase);
        if self.charges == 0
            || self.wave[range.clone()]
                .iter()
                .all(|hatch| hatch.approach == approach)
        {
            return false;
        }
        if !self.assault_schedule.is_empty() {
            let formation = self.wave_settings(phase).formation;
            let hatched = self.assault_schedule[..self.spawned]
                .iter()
                .filter(|hatch| hatch.phase == phase)
                .count();
            let decoys = formation
                .diversion_size(hatched + range.len())
                .saturating_sub(hatched);
            let (front, body) = self.assault_schedule[range.clone()].split_at_mut(decoys);
            for (group, decoy) in [(front, true), (body, false)] {
                let count = group.len();
                for (index, hatch) in group.iter_mut().enumerate() {
                    (hatch.angle, hatch.depth) = formation.position(index, count, decoy);
                }
            }
        }
        for hatch in &mut self.wave[range] {
            hatch.approach = approach;
        }
        self.charges -= 1;
        true
    }

    pub(crate) fn can_release_wave(&self, phase: AssaultPhase, time: f64) -> bool {
        if self.charges == 0 || phase != self.current_wave(time) {
            return false;
        }
        let range = self.pending_wave_range(phase);
        !range.is_empty()
            && if self.assault_schedule.is_empty() {
                !self.legacy_wave_released && (self.next_hatch > time || range.len() > 1)
            } else {
                self.assault_schedule[range.end - 1].time > time
            }
    }

    pub(super) fn release_wave(&mut self, phase: AssaultPhase, time: f64) -> bool {
        if !self.can_release_wave(phase, time) {
            return false;
        }
        if self.assault_schedule.is_empty() {
            self.legacy_wave_released = true;
            self.next_hatch = time;
        } else {
            let range = self.pending_wave_range(phase);
            for hatch in &mut self.assault_schedule[range] {
                hatch.time = time;
            }
            self.next_hatch = self.assault_schedule[self.spawned].time;
        }
        self.charges -= 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_limits_and_edits_spend_whole_creatures_at_their_breeding_cost() {
        let mut hive = Hive::default();
        let [opening, main, reserve] = AssaultPhase::ALL;
        let light = Kind::WoodAnt;
        let heavy = Kind::StagBeetle;
        hive.army[light.brood_index()][0] = 6;
        hive.army[heavy.brood_index()][1] = 3;
        hive.assault.assignments[light.brood_index()] = Some([1, 1]);
        hive.assault.assignments[heavy.brood_index()] = Some([0, 0]);
        let army = hive.army_capacity();
        assert_eq!((army.brood, army.total), (9, 18));
        assert_eq!(
            AssaultPhase::ALL.map(|phase| army.limit(phase)),
            [9, 17, 17]
        );
        assert_eq!(ArmyCapacity::used(&hive.deployment()), [1, 16, 1]);
        assert!(!hive.set_wave_brood(heavy, opening, 3));
        assert!(hive.set_wave_brood(heavy, opening, 2));
        assert_eq!(ArmyCapacity::used(&hive.deployment()), [9, 8, 1]);
        assert!(!hive.move_brood(light, reserve, opening, 1));
        assert!(hive.move_brood(heavy, opening, main, 1));
        assert!(hive.move_brood(light, main, opening, 4));
        assert_eq!(ArmyCapacity::used(&hive.deployment()), [9, 8, 1]);
        assert_eq!(hive.deployment()[0].len(), 6);
    }

    #[test]
    fn small_armies_and_legacy_assignments_keep_the_heavy_brood_intact() {
        let mut hive = Hive::default();
        let [opening, main, reserve] = AssaultPhase::ALL;
        let heavy = Kind::CrownTarantula;
        hive.army[heavy.brood_index()][0] = 1;
        assert_eq!(hive.army_capacity().limit(opening), 15);
        assert!(hive.move_brood(heavy, opening, main, 1));
        hive.army[heavy.brood_index()][0] = 2;
        assert_eq!(hive.army_capacity().limit(main), 15);
        assert_eq!(ArmyCapacity::used(&hive.deployment()), [15, 15, 0]);
        assert!(!hive.move_brood(heavy, opening, main, 1));
        assert!(hive.move_brood(heavy, main, reserve, 1));

        hive.army[heavy.brood_index()][0] = 1;
        hive.army[Kind::WoodAnt.brood_index()][1] = 1;
        assert_eq!(hive.army_capacity().limit(opening), 8);
        assert_eq!(ArmyCapacity::used(&hive.deployment()), [1, 15, 0]);
        assert!(!hive.set_wave_brood(heavy, opening, 1));
        assert_eq!(hive.schedule_assault().0.len(), 2);
    }

    #[test]
    fn tunnels_balance_breeding_cost_when_purchasing_and_redirecting() {
        let mut hive = Hive::default();
        let light = Kind::WoodAnt;
        let heavy = Kind::CrownTarantula;
        hive.army[heavy.brood_index()][Approach::North as usize] = 1;
        for side in [Approach::East, Approach::South, Approach::West] {
            hive.army[light.brood_index()][side as usize] = 2;
        }
        assert_eq!(hive.hatch_for_purchase(light).approach, Approach::East);
        hive.assault.assignments[light.brood_index()] = Some([1, 0]);
        hive.assault.assignments[heavy.brood_index()] = Some([0, 0]);
        let settings = WaveSettings::default()
            .toggle_approach(Approach::South)
            .toggle_approach(Approach::West);
        assert!(hive.change_wave(AssaultPhase::Main, settings));
        let [_, main, _] = hive.deployment();
        let mut loads = [0; 4];
        for hatch in main {
            loads[hatch.approach as usize] += hatch.kind.breeding_cost();
        }
        assert_eq!(loads, [15, 5, 0, 0]);
    }

    #[test]
    fn direction_memory_uses_the_breeding_capacity_that_actually_hatched() {
        let mut hive = Hive::default();
        hive.army[Kind::CrownTarantula.brood_index()][Approach::North as usize] = 1;
        hive.army[Kind::WoodAnt.brood_index()][Approach::East as usize] = 5;
        finish_assault(&mut hive);
        assert_eq!(hive.memory.direction_bonus(Approach::North), 3);
        assert_eq!(hive.memory.direction_bonus(Approach::East), 1);
    }

    #[test]
    fn opening_capacity_limits_moves_and_legacy_deployments() {
        let mut hive = Hive::default();
        let kind = Kind::WoodAnt;
        let index = kind.brood_index();
        hive.army[index][Approach::West as usize] = 5;
        let [opening, main, reserve] = AssaultPhase::ALL;
        assert!(!hive.move_brood(kind, main, opening, 2));
        assert!(hive.move_brood(kind, main, opening, 1));
        assert!(!hive.move_brood(kind, reserve, opening, 1));
        assert_eq!(hive.deployment().map(|wave| wave.len()), [3, 1, 1]);

        hive.assault.assignments[index] = Some([5, 0]);
        let (wave, schedule) = hive.schedule_assault();
        assert_eq!(wave.len(), 5);
        assert_eq!(
            schedule
                .iter()
                .filter(|hatch| hatch.phase == opening)
                .count(),
            3
        );
        assert!(
            schedule[3..]
                .iter()
                .all(|hatch| hatch.time >= f64::from(main.window().0))
        );
        assert!(hive.move_brood(kind, opening, reserve, 1));
        assert_eq!(hive.deployment().map(|wave| wave.len()), [2, 2, 1]);
    }

    #[test]
    fn wave_counts_use_main_first_and_fall_back_to_the_other_wave() {
        let mut hive = Hive::default();
        let kind = Kind::WoodAnt;
        hive.army[kind.brood_index()][Approach::West as usize] = 8;
        let [opening, main, reserve] = AssaultPhase::ALL;
        let counts = |hive: &Hive| hive.deployment().map(|wave| wave.len());

        assert_eq!(counts(&hive), [2, 5, 1]);
        assert!(hive.set_wave_brood(kind, reserve, 4));
        assert_eq!(counts(&hive), [2, 2, 4]);
        assert!(hive.set_wave_brood(kind, reserve, 7));
        assert_eq!(counts(&hive), [1, 0, 7]);
        assert!(hive.set_wave_brood(kind, opening, 3));
        assert_eq!(counts(&hive), [3, 0, 5]);
        assert!(hive.set_wave_brood(kind, opening, 1));
        assert_eq!(counts(&hive), [1, 2, 5]);
        assert!(hive.set_wave_brood(kind, reserve, 1));
        assert_eq!(counts(&hive), [1, 6, 1]);
        assert!(hive.set_wave_brood(kind, main, 7));
        assert_eq!(counts(&hive), [1, 7, 0]);
        assert!(!hive.set_wave_brood(kind, opening, 0));
        assert!(!hive.set_wave_brood(kind, main, 8));
        assert_eq!(counts(&hive), [1, 7, 0]);
    }

    #[test]
    fn default_arrivals_spread_through_all_three_wave_windows() {
        let mut hive = Hive::default();
        hive.army[Kind::WoodAnt.brood_index()][Approach::West as usize] = 20;
        let (_, schedule) = hive.schedule_assault();
        for phase in AssaultPhase::ALL {
            let (start, end) = phase.window();
            let window = f64::from(start)..f64::from(end);
            let times: Vec<_> = schedule
                .iter()
                .filter(|slot| slot.phase == phase)
                .map(|slot| slot.time)
                .collect();
            assert!(times.iter().all(|time| window.contains(time)));
            assert!(times.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(times.last().unwrap() - times[0] > f64::from(end - start) / 2.);
        }
    }

    #[test]
    fn a_wave_can_deploy_a_bastion_and_its_escorts_from_one_tunnel() {
        let mut hive = Hive::default();
        hive.army[Kind::WoodAnt.brood_index()][Approach::West as usize] = 2;
        hive.army[Kind::RhinoBeetle.brood_index()][Approach::North as usize] = 1;
        let phase = AssaultPhase::Main;
        assert!(hive.move_brood(Kind::WoodAnt, AssaultPhase::Opening, phase, 1));
        let mut settings = hive.wave_settings(phase);
        settings.approach = Some(Approach::East);
        assert!(hive.change_wave(phase, settings));
        let (wave, schedule) = hive.schedule_assault();
        let main: Vec<_> = wave
            .iter()
            .zip(schedule)
            .filter_map(|(hatch, slot)| (slot.phase == phase).then_some(*hatch))
            .collect();
        assert_eq!(main.len(), 2);
        assert!(main.iter().all(|hatch| hatch.approach == Approach::East));
        assert!(main.iter().any(|hatch| hatch.kind == Kind::RhinoBeetle));
    }

    #[test]
    fn collapsed_main_and_reserve_plans_split_before_scheduling_or_moving_brood() {
        let kind = Kind::WoodAnt;
        let index = kind.brood_index();
        let [opening, main, reserve] = AssaultPhase::ALL;
        for (assignment, counts, from, to) in [
            ([0, 0], [1, 3, 0], opening, main),
            ([0, 4], [0, 1, 3], main, reserve),
        ] {
            let mut hive = Hive::default();
            hive.army[index][Approach::West as usize] = 4;
            hive.assault.assignments[index] = Some(assignment);
            assert_eq!(hive.deployment().map(|wave| wave.len()), counts);
            assert!(!hive.move_brood(kind, from, to, 1));
            let (wave, schedule) = hive.schedule_assault();
            assert_eq!(wave.len(), 4);
            assert_eq!(
                schedule.iter().filter(|hatch| hatch.phase == from).count(),
                1
            );
            assert!(hive.move_brood(kind, to, from, 1));
            assert_eq!(hive.deployment()[from as usize].len(), 2);
        }
    }

    #[test]
    fn selected_tunnels_split_a_wave_and_the_last_tunnel_stays_selected() {
        let mut hive = Hive::default();
        let phase = AssaultPhase::Main;
        let kind = Kind::WoodAnt;
        hive.army[kind.brood_index()][Approach::West as usize] = 8;
        let settings = hive
            .wave_settings(phase)
            .toggle_approach(Approach::South)
            .toggle_approach(Approach::West);
        assert!(hive.change_wave(phase, settings));
        let saved = ron::to_string(&hive).unwrap();
        let hive: Hive = ron::from_str(&saved).unwrap();
        let settings = hive.wave_settings(phase);
        let (wave, schedule) = hive.schedule_assault();
        let mut arrivals = [0; Approach::ALL.len()];
        for (hatch, slot) in wave.iter().zip(schedule) {
            if slot.phase == phase {
                arrivals[hatch.approach as usize] += 1;
            }
        }
        assert_eq!(arrivals, [3, 2, 0, 0]);
        let east_only = settings.toggle_approach(Approach::North);
        assert!(east_only.uses_approach(Approach::East));
        assert_eq!(east_only.toggle_approach(Approach::East), east_only);
    }

    fn finish_assault(hive: &mut Hive) {
        let forecast = hive.forecast_memory(&hive.deployment());
        hive.begin_night();
        hive.spawned = hive.wave.len();
        hive.dawn();
        assert!(hive.memory == forecast);
    }

    #[test]
    fn previous_assault_restores_only_the_last_completed_plan() {
        use super::super::{Order, Side};

        let mut hive = Hive::default();
        let restore = Order::RestorePreviousAssault;
        let kind = Kind::WoodAnt;
        let hatch = hive.hatch_for_purchase(kind);
        assert!(hive.apply(Order::AddBrood(hatch, 6), false, 0.));
        let [opening, main, reserve] = AssaultPhase::ALL;
        assert!(hive.move_brood(kind, main, reserve, 1));
        let settings = WaveSettings::default().toggle_approach(Approach::West);
        assert!(hive.change_wave(opening, settings));
        assert!(!hive.can_restore_previous_assault());
        assert!(!hive.apply(restore, false, 0.));
        finish_assault(&mut hive);
        assert!(!hive.can_restore_previous_assault());

        assert!(hive.apply(Order::ResetAssault, false, 0.));
        assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
        assert!(hive.apply(Order::Discover(OrderCategory::Tactic), false, 0.));
        let resources = hive.resources;
        let unlocked = hive.tactic_progress.unlocked;
        let memory = hive.memory;
        let mut hive: Hive = ron::from_str(&ron::to_string(&hive).unwrap()).unwrap();
        hive.ready[Side::Hive.index()] = true;
        assert!(hive.can_restore_previous_assault());
        assert!(!hive.apply(restore, true, 0.));
        assert!(hive.apply(restore, false, 0.));
        assert!(!hive.ready[Side::Hive.index()]);
        assert_eq!(hive.deployment().map(|wave| wave.len()), [2, 3, 2]);
        assert_eq!(hive.wave_settings(opening), settings);
        assert_eq!(hive.refundable_brood(kind), 1);
        assert_eq!(hive.resources, resources);
        assert_eq!(hive.tactic_progress.unlocked, unlocked);
        assert!(hive.memory == memory);
        assert!(!hive.apply(restore, false, 0.));

        assert!(hive.apply(Order::ResetAssault, false, 0.));
        finish_assault(&mut hive);
        assert!(hive.change_wave(main, settings));
        assert!(hive.apply(restore, false, 0.));
        assert!(!hive.assault_edited());
    }

    #[test]
    fn consecutive_assaults_build_independent_direction_formation_and_tactic_bonuses() {
        let mut hive = Hive::default();
        hive.unlock_all_orders();
        hive.army[Kind::WoodAnt.brood_index()][Approach::North as usize] = 1;
        let phase = AssaultPhase::Opening;
        let north = WaveSettings {
            approach: Some(Approach::North),
            formation: Formation::Concentrated,
            tactic: Tactic::Frenzy,
            ..Default::default()
        };
        assert!(hive.change_wave(phase, north));
        for night in 0..=MEMORY_NIGHTS + 1 {
            assert_eq!(hive.wave_settings(phase), north);
            let streak = night.min(MEMORY_NIGHTS) as u32;
            assert_eq!(hive.memory.direction_bonus(Approach::North), 4 * streak);
            assert_eq!(hive.memory_bonus(phase, Approach::North), 8 * streak);
            assert_eq!(hive.memory_bonus(phase, Approach::South), 4 * streak);
            hive.begin_night();
            let damage = hive
                .planned_hatch_bonus(hive.wave[0], hive.assault_schedule[0])
                .damage();
            assert!((damage - (1.20 + 0.08 * streak as f32)).abs() < 1e-5);
            hive.spawned = 1;
            hive.dawn();
        }
        let saved = ron::to_string(&hive).unwrap();
        let mut hive: Hive = ron::from_str(&saved).unwrap();
        let south = WaveSettings {
            approach: Some(Approach::South),
            ..north
        };
        assert!(hive.change_wave(phase, south));
        // Editing or resetting a plan never commits a change of approach.
        assert!(hive.reset_assault());
        assert!(hive.change_wave(phase, north));
        assert_eq!(hive.memory_bonus(phase, Approach::North), 32);
        assert!(hive.change_wave(phase, south));
        assert_eq!(hive.memory_bonus(phase, Approach::South), 16);
        finish_assault(&mut hive);
        assert_eq!(hive.memory.direction_bonus(Approach::North), 0);
        assert_eq!(hive.memory.direction_bonus(Approach::South), 4);
        let changed = south.with_formation(Formation::Pincer);
        assert!(hive.change_wave(phase, changed));
        assert_eq!(hive.memory_bonus(phase, Approach::South), 12);
        finish_assault(&mut hive);
        assert!(hive.change_wave(phase, changed.with_tactic(Tactic::Rush)));
        assert_eq!(hive.memory_bonus(phase, Approach::South), 10);
        finish_assault(&mut hive);
        assert!(hive.change_wave(phase, north));
        assert_eq!(hive.memory_bonus(phase, Approach::North), 0);
    }

    #[test]
    fn memory_follows_actual_hatches_and_lapses_for_unused_waves_and_sides() {
        use super::super::Order;
        let mut hive = Hive::default();
        hive.army[Kind::WoodAnt.brood_index()][Approach::North as usize] = 4;
        let [opening, main, reserve] = AssaultPhase::ALL;
        let line = WaveOrder::Formation(Formation::Skirmish);
        finish_assault(&mut hive);
        assert_eq!(hive.memory.tactic_bonus(main, line), 2);
        assert_eq!(
            hive.memory
                .tactic_bonus(main, WaveOrder::Tactic(Tactic::Rush)),
            2
        );
        hive.begin_night();
        assert!(hive.apply(Order::RedirectWave(opening, Approach::East), true, 0.));
        let damage = |i: usize| {
            hive.planned_hatch_bonus(hive.wave[i], hive.assault_schedule[i])
                .damage()
        };
        assert!((damage(0) - 1.04).abs() < 1e-5);
        assert!((damage(1) - 1.08).abs() < 1e-5);
        hive.spawned = 2;
        hive.dawn();
        assert_eq!(hive.memory.direction_bonus(Approach::North), 6);
        assert_eq!(hive.memory.direction_bonus(Approach::East), 2);
        assert_eq!(hive.memory.tactic_bonus(opening, line), 4);
        assert_eq!(hive.memory.tactic_bonus(main, line), 4);
        assert_eq!(hive.memory.tactic_bonus(reserve, line), 0);
        finish_assault(&mut hive);
        assert_eq!(hive.memory.direction_bonus(Approach::East), 0);
        assert_eq!(hive.memory.tactic_bonus(reserve, line), 2);
        hive.army = Default::default();
        finish_assault(&mut hive);
        assert_eq!(hive.memory_bonus(opening, Approach::North), 0);
    }

    #[test]
    fn older_assault_assignments_extend_to_the_current_roster() {
        #[derive(Serialize)]
        enum LegacyAbility {
            None,
        }

        #[derive(Serialize)]
        struct LegacyWave {
            release: u8,
            formation: Formation,
            ability: LegacyAbility,
        }

        #[derive(Serialize)]
        struct LegacyPlan {
            waves: [LegacyWave; 3],
            assignments: [Option<[usize; 2]>; 20],
        }

        let mut legacy = LegacyPlan {
            waves: [0, 11, 22].map(|release| LegacyWave {
                release,
                formation: Formation::Skirmish,
                ability: LegacyAbility::None,
            }),
            assignments: [None; 20],
        };
        legacy.assignments[Kind::WoodAnt.brood_index()] = Some([2, 1]);
        let encoded = ron::to_string(&legacy).unwrap();
        let plan: AssaultPlan = ron::from_str(&encoded).unwrap();
        assert_eq!(plan.assignments[Kind::WoodAnt.brood_index()], Some([2, 1]));
        assert_eq!(plan.assignments[Kind::LanternMoth.brood_index()], None);
        assert!(
            plan.waves
                .iter()
                .all(|settings| settings.approach.is_none())
        );
    }

    #[test]
    fn retired_assault_purchases_are_refunded_and_keep_live_wave_settings() {
        let mut hive = Hive::default();
        let phase = AssaultPhase::Opening;
        let wave = &mut hive.assault.waves[phase as usize];
        wave.formation = Formation::Concentrated;
        hive.evolution[41] = true;
        hive.evolution[48] = true;

        hive.restore_legacy_assault_tactics(7, true);
        hive.restore_legacy_orders(29, false);
        assert_eq!(hive.essence(), 18);
        assert!(hive.order_unlocked(WaveOrder::Tactic(Tactic::Frenzy)));
        assert_eq!(hive.wave_settings(phase).formation, Formation::Concentrated);

        hive.restore_legacy_assault_tactics(7, false);
        assert_eq!(hive.essence(), 18);
        assert_eq!(hive.wave_settings(phase).formation, Formation::Skirmish);
    }
}

#[test]
fn deployment_orders_validate_tactics_and_keep_exact_brood_counts_after_refunds() {
    use super::Order;

    let mut hive = Hive::default();
    hive.resources[2] = 18;
    hive.ready[super::Side::Hive.index()] = true;
    let phase = AssaultPhase::Opening;
    let mut settings = hive.wave_settings(phase);
    settings.formation = Formation::Concentrated;
    settings.tactic = Tactic::Stampede;
    assert!(!hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    settings = settings.with_formation(Formation::Pincer);
    assert!(!hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    assert_eq!(hive.essence(), 18);
    assert!(hive.ready[super::Side::Hive.index()]);

    for _ in 0..14 {
        hive.dawn();
    }
    assert!(!hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    hive.unlock_all_orders();
    hive.evolution_points = 0;
    let essence = hive.essence();
    assert!(!hive.apply(Order::ChangeWave(phase, settings), true, 0.));
    assert!(hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    assert_eq!(hive.essence(), essence);
    assert_eq!(hive.evolution_points(), 0);
    assert!(!hive.ready[super::Side::Hive.index()]);
    assert!(!hive.apply(Order::ChangeWave(phase, settings), false, 0.));

    let kind = Kind::WoodAnt;
    let hatch = hive.hatch_for_purchase(kind);
    assert!(hive.apply(Order::AddBrood(hatch, 5), false, 0.));
    assert_eq!(hive.deployment().map(|wave| wave.len()), [2, 2, 1]);
    let move_brood = |count| Order::MoveBrood {
        kind,
        from: phase,
        to: AssaultPhase::Reserve,
        count,
    };
    assert!(!hive.apply(move_brood(3), false, 0.));
    assert!(hive.apply(move_brood(2), false, 0.));
    let saved = ron::to_string(&hive).unwrap();
    let mut hive: Hive = ron::from_str(&saved).unwrap();
    assert_eq!(hive.deployment().map(|wave| wave.len()), [0, 2, 3]);
    assert!(hive.apply(Order::RemoveBrood(kind, 3), false, 0.));
    assert_eq!(hive.deployment().map(|wave| wave.len()), [0, 1, 1]);
    assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
    assert_eq!(hive.deployment().map(|wave| wave.len()), [0, 1, 2]);
    assert!(hive.apply(Order::ResetAssault, false, 0.));
    assert_eq!(hive.deployment().map(|wave| wave.len()), [1, 1, 1]);
    assert_eq!(hive.essence(), essence);
}

#[test]
fn discoveries_are_permanent_unique_and_limited_to_the_chosen_category() {
    use super::Order;
    let mut hive = Hive::default();
    let categories = [OrderCategory::Formation, OrderCategory::Tactic];
    let counts = |hive: &Hive| {
        categories.map(|category| {
            category
                .choices()
                .into_iter()
                .filter(|&order| hive.order_unlocked(order))
                .count()
        })
    };
    assert_eq!(counts(&hive), [1, 1]);
    let phase = AssaultPhase::Opening;
    let starter = hive.wave_settings(phase);
    assert_eq!(starter.formation, Formation::Skirmish);
    assert_eq!(starter.tactic, Tactic::Rush);
    for settings in [
        starter.with_formation(Formation::Pincer),
        starter.with_tactic(Tactic::Frenzy),
    ] {
        assert!(!hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    }
    for (index, category) in categories.into_iter().enumerate() {
        let order = Order::Discover(category);
        hive.resources[2] = TACTIC_DISCOVERY_COST - 1;
        assert!(!hive.apply(order, false, 0.));
        assert_eq!(hive.essence(), TACTIC_DISCOVERY_COST - 1);
        hive.resources[2] = TACTIC_DISCOVERY_COST * 8;
        assert!(!hive.apply(order, true, 0.));
        for _ in 1..8 {
            let mut expected = counts(&hive);
            expected[index] += 1;
            let before = hive.essence();
            assert!(hive.apply(order, false, 0.));
            assert_eq!(counts(&hive), expected);
            assert_eq!(hive.essence(), before - TACTIC_DISCOVERY_COST);
        }
        assert!(!hive.apply(order, false, 0.));
        assert_eq!(hive.essence(), TACTIC_DISCOVERY_COST);
    }
    hive.resources[2] = 0;
    let paired = starter
        .with_formation(Formation::Pincer)
        .with_tactic(Tactic::Frenzy);
    for phase in AssaultPhase::ALL {
        assert!(hive.apply(Order::ChangeWave(phase, paired), false, 0.));
    }
    hive.army[Kind::WoodAnt.brood_index()][Approach::West as usize] = 1;
    hive.begin_night();
    assert_eq!(hive.essence(), 0);
    assert!((hive.assault_schedule[0].bonus.damage() - 1.30).abs() < 1e-5);
    hive.dawn();
    assert_eq!(hive.essence(), hive.income()[2]);
    for phase in AssaultPhase::ALL {
        assert_eq!(hive.wave_settings(phase), paired);
    }
    assert!(hive.apply(Order::ResetAssault, false, 0.));
    let hive: Hive = ron::from_str(&ron::to_string(&hive).unwrap()).unwrap();
    assert_eq!(hive.wave_settings(phase), starter);
    assert_eq!(counts(&hive), [8, 8]);
}

#[test]
fn discovery_sequence_varies_by_seed_and_resumes_after_loading() {
    let mut outcomes = std::collections::BTreeSet::new();
    for seed in 0..32 {
        let mut hive = Hive::default();
        hive.tactic_progress.seed = seed;
        hive.resources[2] = 18;
        assert!(hive.discover(OrderCategory::Tactic));
        outcomes.insert(hive.tactic_progress.unlocked);
        let mut restored: Hive = ron::from_str(&ron::to_string(&hive).unwrap()).unwrap();
        for category in [OrderCategory::Formation, OrderCategory::Tactic] {
            assert!(hive.discover(category));
            assert!(restored.discover(category));
            assert_eq!(
                hive.tactic_progress.unlocked,
                restored.tactic_progress.unlocked
            );
        }
    }
    assert!(outcomes.len() > 1);
}

#[test]
fn tactics_only_buff_matching_brood_and_stack_with_formations() {
    for tactic in Tactic::ALL {
        let settings = WaveSettings::default().with_tactic(tactic);
        let mut matched = 0;
        for kind in Kind::HIVE {
            let bonus = AssaultBonus::new(settings, kind, false);
            let mut baseline = AssaultBonus::default();
            if kind.brood_path() == BroodPath::Swarm {
                baseline.protection = 0.05;
            }
            assert_eq!(bonus != baseline, tactic.applies_to(kind));
            matched += usize::from(bonus != baseline);
        }
        assert!((1..Kind::HIVE.len()).contains(&matched));
    }
    let air = WaveSettings::default()
        .with_formation(Formation::Spearhead)
        .with_tactic(Tactic::Slipstream);
    assert!((AssaultBonus::new(air, Kind::FireWasp, false).speed() - 1.38).abs() < 1e-5);
    assert!(AssaultBonus::new(air, Kind::StagBeetle, false).is_default());
    let armor = WaveSettings::default()
        .with_formation(Formation::Vanguard)
        .with_tactic(Tactic::Harden);
    assert!((AssaultBonus::new(armor, Kind::StagBeetle, false).damage_taken() - 0.73).abs() < 1e-5);
}
