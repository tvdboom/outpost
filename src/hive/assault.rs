use serde::{Deserialize, Serialize};

use super::{Approach, Hatch, Hive, Kind};

const TACTIC_THRESHOLDS: [u32; 2] = [12, 28];
pub(crate) const REROUTE_DAMAGE_PENALTY: u32 = 20;
pub(crate) const TACTIC_DISCOVERY_COST: u32 = 6;

#[derive(Clone, Copy)]
pub(crate) struct TacticSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub essence: u32,
    pub gathered: u32,
}

impl TacticSpec {
    const fn new(
        name: &'static str,
        description: &'static str,
        essence: u32,
        gathered: u32,
    ) -> Self {
        Self {
            name,
            description,
            essence,
            gathered,
        }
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

    pub(crate) fn capacity(self, army_size: usize) -> usize {
        match self {
            Self::Opening => army_size.div_ceil(2),
            Self::Main | Self::Reserve => army_size - usize::from(army_size > 1),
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

    pub(crate) const fn spec(self) -> TacticSpec {
        let [first, second] = TACTIC_THRESHOLDS;
        match self {
            Self::Skirmish => TacticSpec::new(
                "Skirmish line",
                "Brood emerge at a steady pace across a loose line.",
                0,
                0,
            ),
            Self::Concentrated => TacticSpec::new(
                "Concentrated assault",
                "Hatch in a tight cluster at each occupied approach.",
                8,
                0,
            ),
            Self::Encirclement => TacticSpec::new(
                "Encirclement",
                "Spread brood across a wide arc at each occupied approach.",
                10,
                first,
            ),
            Self::Pincer => TacticSpec::new(
                "Pincer attack",
                "Emerge in pairs and split each approach into two flanking groups.",
                16,
                second,
            ),
            Self::Diversion => TacticSpec::new(
                "Diversionary assault",
                "Send the first quarter out as decoys with +25% speed. The rest follow after a pause.",
                12,
                first,
            ),
            Self::Phalanx => TacticSpec::new(
                "Phalanx",
                "Emerge in ranks. Ground brood move 10% slower and take 12% less damage.",
                14,
                second,
            ),
            Self::Vanguard => TacticSpec::new(
                "Armored vanguard",
                "Armor brood emerge first and take 12% less damage.",
                14,
                second,
            ),
            Self::Spearhead => TacticSpec::new(
                "Aerial spearhead",
                "Winged brood emerge first and move 18% faster.",
                14,
                second,
            ),
        }
    }

    pub(crate) fn name(self) -> &'static str {
        self.spec().name
    }

    pub(crate) fn leads(self, kind: Kind) -> bool {
        match self {
            Self::Vanguard => kind.brood_path() == super::BroodPath::Armor,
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
pub(crate) enum WaveAbility {
    #[default]
    None,
    Frenzy,
    Rally,
    Harden,
}

impl WaveAbility {
    pub(crate) const ALL: [Self; 4] = [Self::None, Self::Frenzy, Self::Rally, Self::Harden];

    pub(crate) const fn spec(self) -> TacticSpec {
        let [first, _] = TACTIC_THRESHOLDS;
        match self {
            Self::None => TacticSpec::new("None", "No ability assigned.", 0, 0),
            Self::Frenzy => TacticSpec::new(
                "Frenzy",
                "Brood in this wave deal 20% more strike damage.",
                12,
                first,
            ),
            Self::Rally => TacticSpec::new("Rally", "Brood in this wave move 15% faster.", 8, 0),
            Self::Harden => TacticSpec::new(
                "Harden",
                "Brood in this wave take 15% less damage.",
                12,
                first,
            ),
        }
    }

    pub(crate) fn name(self) -> &'static str {
        self.spec().name
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Tactic {
    Formation(Formation),
    Ability(WaveAbility),
}

impl Tactic {
    pub(crate) fn all() -> impl Iterator<Item = Self> + Clone {
        Formation::ALL
            .into_iter()
            .skip(1)
            .map(Self::Formation)
            .chain(WaveAbility::ALL.into_iter().skip(1).map(Self::Ability))
    }

    pub(crate) fn spec(self) -> TacticSpec {
        match self {
            Self::Formation(formation) => formation.spec(),
            Self::Ability(ability) => ability.spec(),
        }
    }

    fn bit(self) -> u16 {
        1 << match self {
            Self::Formation(formation) => formation as usize,
            Self::Ability(ability) => Formation::ALL.len() + ability as usize,
        }
    }
}

#[derive(Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TacticProgress {
    unlocked: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    latest: Option<Tactic>,
}

impl TacticProgress {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WaveSettings {
    pub formation: Formation,
    pub ability: WaveAbility,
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

    pub(crate) fn with_ability(mut self, ability: WaveAbility) -> Self {
        self.ability = ability;
        self
    }

    fn tactic_cost(self) -> u32 {
        self.formation.spec().essence + self.ability.spec().essence
    }
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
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
            wave.ability = WaveAbility::None;
        }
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
        let formation = settings.formation;
        let (mut speed, mut protection) = match formation {
            Formation::Phalanx if !kind.flies() => (-0.10, 0.12),
            Formation::Vanguard if formation.leads(kind) => (0., 0.12),
            Formation::Spearhead if formation.leads(kind) => (0.18, 0.),
            Formation::Diversion if decoy => (0.25, 0.),
            _ => (0., 0.),
        };
        if settings.ability == WaveAbility::Rally {
            speed += 0.15;
        }
        if settings.ability == WaveAbility::Harden {
            protection += 0.15;
        }
        Self {
            speed,
            damage: if settings.ability == WaveAbility::Frenzy {
                0.20
            } else {
                0.
            },
            protection,
        }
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
    pub(crate) fn wave_settings(&self, phase: AssaultPhase) -> WaveSettings {
        self.assault.waves[phase as usize]
    }

    pub(crate) fn assault_edited(&self) -> bool {
        !self.assault.is_default()
    }

    pub(crate) fn reserved_tactic_essence(&self) -> u32 {
        self.assault
            .waves
            .iter()
            .map(|wave| wave.tactic_cost())
            .sum()
    }

    pub(crate) fn tactic_unlocked(&self, tactic: Tactic) -> bool {
        tactic.spec().essence == 0 || self.tactic_progress.unlocked & tactic.bit() != 0
    }

    pub(crate) fn latest_tactic(&self) -> Option<Tactic> {
        self.tactic_progress.latest
    }

    pub(super) fn discover_tactic(&mut self) -> bool {
        if self.essence() < TACTIC_DISCOVERY_COST {
            return false;
        }
        let mut undiscovered = Tactic::all().filter(|&tactic| !self.tactic_unlocked(tactic));
        let remaining = undiscovered.clone().count();
        if remaining == 0 {
            return false;
        }
        // Both LAN peers must reveal the same tactic when applying the order.
        let seed = (self.army_size() as u64) << 16 | u64::from(self.tactic_progress.unlocked);
        let index = fastrand::Rng::with_seed(seed).usize(..remaining);
        let tactic = undiscovered.nth(index).unwrap();
        self.resources[2] -= TACTIC_DISCOVERY_COST;
        self.tactic_progress.unlocked |= tactic.bit();
        self.tactic_progress.latest = Some(tactic);
        true
    }

    pub(crate) fn restore_tactic_unlocks(&mut self) {
        for tactic in Tactic::all() {
            if self.essence_gathered >= tactic.spec().gathered {
                self.tactic_progress.unlocked |= tactic.bit();
            }
        }
        for settings in self.assault.waves {
            self.tactic_progress.unlocked |= Tactic::Formation(settings.formation).bit()
                | Tactic::Ability(settings.ability).bit();
        }
    }

    pub(super) fn reset_assault(&mut self) -> bool {
        if !self.assault_edited() {
            return false;
        }
        self.resources[2] = self
            .essence()
            .saturating_add(self.reserved_tactic_essence());
        self.assault = AssaultPlan::default();
        true
    }

    pub(crate) fn can_afford_wave_settings(
        &self,
        phase: AssaultPhase,
        settings: WaveSettings,
    ) -> bool {
        let reserved = self.wave_settings(phase).tactic_cost();
        self.essence() >= settings.tactic_cost().saturating_sub(reserved)
    }

    pub(super) fn change_wave(&mut self, phase: AssaultPhase, settings: WaveSettings) -> bool {
        let current = self.wave_settings(phase);
        let cost = settings.tactic_cost();
        let reserved = current.tactic_cost();
        if settings
            .approach_mask
            .is_some_and(|mask| !WaveSettings::valid_mask(mask))
            || !self.tactic_unlocked(Tactic::Formation(settings.formation))
            || !self.tactic_unlocked(Tactic::Ability(settings.ability))
            || !self.can_afford_wave_settings(phase, settings)
            || settings == current
        {
            return false;
        }
        self.resources[2] = (self.essence() - cost.saturating_sub(reserved))
            .saturating_add(reserved.saturating_sub(cost));
        self.assault.waves[phase as usize] = settings;
        true
    }

    pub(super) fn finish_tactic_preparations(&mut self, schedule: &[AssaultHatch]) {
        for phase in AssaultPhase::ALL {
            if !schedule.iter().any(|hatch| hatch.phase == phase) {
                self.resources[2] = self
                    .essence()
                    .saturating_add(self.wave_settings(phase).tactic_cost());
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

    fn count_directions<'a>(
        hatches: impl IntoIterator<Item = &'a Hatch>,
    ) -> [usize; Approach::ALL.len()] {
        let mut counts = [0; Approach::ALL.len()];
        for hatch in hatches {
            counts[hatch.approach as usize] += 1;
        }
        counts
    }

    pub(super) fn record_assault_directions(&mut self) {
        let spawned = self.spawned.min(self.assault_schedule.len());
        if spawned > 0 {
            self.previous_assault_directions =
                Self::count_directions(self.wave.iter().take(spawned));
        }
    }

    fn practiced_directions(&self, army_size: usize) -> [usize; Approach::ALL.len()] {
        let previous_size: usize = self.previous_assault_directions.iter().sum();
        if previous_size == 0 {
            return [army_size; Approach::ALL.len()];
        }
        self.previous_assault_directions.map(|count| {
            ((count as u128 * army_size as u128).div_ceil(previous_size as u128)) as usize
        })
    }

    pub(crate) fn rerouted_brood(&self, waves: &[Vec<Hatch>; AssaultPhase::ALL.len()]) -> usize {
        let allowed = self.practiced_directions(waves.iter().map(Vec::len).sum());
        Self::count_directions(waves.iter().flatten())
            .into_iter()
            .zip(allowed)
            .map(|(count, allowance)| count.saturating_sub(allowance))
            .sum()
    }

    pub(crate) fn planned_hatch_bonus(
        &self,
        slot: usize,
        hatch: Hatch,
        mut bonus: AssaultBonus,
    ) -> AssaultBonus {
        let allowance = self.practiced_directions(self.wave.len())[hatch.approach as usize];
        let previous = self.wave[..slot]
            .iter()
            .filter(|prior| prior.approach == hatch.approach);
        if slot >= allowance && previous.take(allowance).count() == allowance {
            bonus.damage = bonus.damage() * (1. - REROUTE_DAMAGE_PENALTY as f32 / 100.) - 1.;
        }
        bonus
    }

    fn deployment_with_overflow(
        &self,
    ) -> (
        [Vec<Hatch>; AssaultPhase::ALL.len()],
        [bool; Kind::HIVE.len()],
    ) {
        let roster = self.army_wave();
        let total = roster.len();
        let opening = total.div_ceil(4);
        let opening_capacity = AssaultPhase::Opening.capacity(total);
        let reserve = if total > 2 { (total / 5).max(1) } else { 0 };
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
        // Walk the existing species rotation once, retaining the approach of every hatch.
        for (index, hatch) in roster.into_iter().enumerate() {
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
            } else if index < opening {
                AssaultPhase::Opening
            } else if index >= total - reserve {
                AssaultPhase::Reserve
            } else {
                AssaultPhase::Main
            };
            let phase = if phase == AssaultPhase::Opening
                && waves[AssaultPhase::Opening as usize].len() >= opening_capacity
            {
                overflow[hatch.kind.brood_index()] = true;
                AssaultPhase::Main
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
            if wave.len() > from.capacity(total)
                && let Some(hatch) = wave.pop()
            {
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
                for (hatch, approach) in waves[phase as usize].iter_mut().zip(selected.cycle()) {
                    hatch.approach = approach;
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
        let army_size = self.army_size();
        let free =
            AssaultPhase::ALL.map(|phase| phase.capacity(army_size) - waves[phase as usize].len());
        let counts_for = |kind| -> [usize; AssaultPhase::ALL.len()] {
            std::array::from_fn(|index| {
                waves[index]
                    .iter()
                    .filter(|hatch| hatch.kind == kind)
                    .count()
            })
        };
        let Some(counts) = edit(counts_for(kind), free) else {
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

    pub(crate) fn can_surge(&self, time: f64) -> bool {
        self.charges > 0
            && self.spawned < self.wave.len()
            && self.next_hatch > time
            && self
                .assault_schedule
                .get(self.spawned)
                .is_none_or(|hatch| time >= f64::from(hatch.phase.window().0))
    }

    pub(crate) fn next_hatch_opens_wave(&self) -> bool {
        let Some(next) = self.assault_schedule.get(self.spawned) else {
            return false;
        };
        self.spawned == 0 || self.assault_schedule[self.spawned - 1].phase != next.phase
    }

    pub(super) fn surge(&mut self, time: f64) {
        let advance = self.next_hatch - time;
        let whole_wave = self.next_hatch_opens_wave();
        if let Some(next) = self.assault_schedule.get(self.spawned).copied() {
            // Pull an unstarted wave forward together, or a single release batch
            // when the wave is already hatching.
            for hatch in &mut self.assault_schedule[self.spawned..] {
                if hatch.phase != next.phase || (!whole_wave && hatch.time > next.time) {
                    break;
                }
                hatch.time -= advance;
            }
        }
        self.next_hatch = time;
        self.charges -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn shifting_the_army_weakens_only_brood_beyond_the_previous_route_share() {
        let mut hive = Hive::default();
        let kind = Kind::WoodAnt;
        hive.army[kind.brood_index()][Approach::North as usize] = 7;
        hive.army[kind.brood_index()][Approach::South as usize] = 1;
        assert_eq!(hive.rerouted_brood(&hive.deployment()), 0);
        hive.begin_night();
        hive.spawned = hive.wave.len();
        hive.end_wave();
        assert_eq!(hive.rerouted_brood(&hive.deployment()), 0);
        for phase in AssaultPhase::ALL {
            let settings = hive
                .wave_settings(phase)
                .toggle_approach(Approach::North)
                .toggle_approach(Approach::East)
                .toggle_approach(Approach::West);
            assert!(hive.change_wave(phase, settings));
        }
        assert_eq!(hive.rerouted_brood(&hive.deployment()), 7);
        let saved = ron::to_string(&hive).unwrap();
        let mut hive: Hive = ron::from_str(&saved).unwrap();
        hive.begin_night();
        for (slot, &hatch) in hive.wave.iter().enumerate() {
            let bonus = hive.planned_hatch_bonus(slot, hatch, hive.assault_schedule[slot].bonus);
            let expected = if slot == 0 { 1. } else { 0.8 };
            assert!((bonus.damage() - expected).abs() < 1e-5);
        }
        hive.spawned = hive.wave.len();
        hive.end_wave();
        assert_eq!(hive.rerouted_brood(&hive.deployment()), 0);
    }

    #[test]
    fn older_assault_assignments_extend_to_the_current_roster() {
        #[derive(Serialize)]
        struct LegacyWave {
            release: u8,
            formation: Formation,
            ability: WaveAbility,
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
                ability: WaveAbility::None,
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
        hive.restore_tactic_unlocks();
        assert_eq!(hive.essence(), 18);
        assert!(hive.tactic_unlocked(Tactic::Ability(WaveAbility::Frenzy)));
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
    settings.ability = WaveAbility::Rally;
    assert!(!hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    settings = settings.with_formation(Formation::Pincer);
    assert!(!hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    assert_eq!(hive.essence(), 18);
    assert!(hive.ready[super::Side::Hive.index()]);

    for _ in 0..14 {
        hive.dawn();
    }
    hive.restore_tactic_unlocks();
    hive.evolution_points = 0;
    settings = settings.with_ability(WaveAbility::None);
    let essence = hive.essence();
    assert!(!hive.apply(Order::ChangeWave(phase, settings), true, 0.));
    assert!(hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    assert_eq!(hive.essence(), essence - 16);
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
fn tactics_spend_essence_for_one_assault_and_refund_empty_waves() {
    use super::{Order, WorkerRole};

    let mut hive = Hive::default();
    let [opening, main, reserve] = AssaultPhase::ALL;
    hive.essence_gathered = 12;
    hive.restore_tactic_unlocks();
    let concentrated = hive
        .wave_settings(opening)
        .with_formation(Formation::Concentrated);
    let rally = concentrated.with_ability(WaveAbility::Rally);
    assert!(hive.apply(Order::ChangeWave(opening, concentrated), false, 0.));
    assert_eq!(hive.essence(), 0);
    let main_rally = hive.wave_settings(main).with_ability(WaveAbility::Rally);
    assert!(!hive.apply(Order::ChangeWave(main, main_rally), false, 0.));
    assert!(!hive.apply(Order::ChangeWave(opening, rally), false, 0.));
    hive.resources[2] = 8;
    assert!(hive.apply(Order::ChangeWave(opening, rally), false, 0.));
    assert_eq!(hive.essence(), 0);
    assert_eq!(hive.reserved_tactic_essence(), 16);
    assert_eq!(
        hive.wave_settings(opening).formation,
        Formation::Concentrated
    );

    assert!(hive.apply(
        Order::Assign {
            chamber: WorkerRole::Resin as usize,
            workers: 1
        },
        false,
        0.
    ));
    assert!(hive.apply(
        Order::Assign {
            chamber: WorkerRole::Essence as usize,
            workers: 3
        },
        false,
        0.
    ));
    let hatch = hive.hatch_for_purchase(Kind::WoodAnt);
    assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
    hive.begin_night();
    assert_eq!(hive.wave_settings(opening), rally);
    assert!((hive.assault_schedule[0].bonus.speed() - 1.15).abs() < 1e-5);
    hive.dawn();
    assert_eq!(hive.wave_settings(opening).ability, WaveAbility::None);
    assert_eq!(hive.essence(), 6);
    hive.dawn();
    let diversion = hive
        .wave_settings(reserve)
        .with_formation(Formation::Diversion);
    assert!(hive.apply(Order::ChangeWave(reserve, diversion), false, 0.));
    assert_eq!(hive.essence(), 0);
    hive.begin_night();
    assert_eq!(hive.essence(), 12);
    assert!(hive.tactic_unlocked(Tactic::Formation(Formation::Diversion)));
    assert!(!hive.tactic_unlocked(Tactic::Formation(Formation::Pincer)));
}

#[test]
fn tactic_discoveries_are_unique_and_survive_resets_and_saves() {
    use super::Order;
    let mut hive = Hive::default();
    let order = Order::DiscoverTactic;
    let total = Tactic::all().count();
    hive.resources[2] = TACTIC_DISCOVERY_COST - 1;
    assert!(!hive.apply(order, false, 0.));
    hive.resources[2] = TACTIC_DISCOVERY_COST * (total as u32 + 1);
    assert!(!hive.apply(order, true, 0.));
    let mut seen = Vec::new();
    for _ in 0..total {
        assert!(hive.apply(order, false, 0.));
        let tactic = hive.latest_tactic().unwrap();
        assert!(!seen.contains(&tactic));
        assert!(hive.tactic_unlocked(tactic));
        seen.push(tactic);
    }
    assert!(!hive.apply(order, false, 0.));
    let phase = AssaultPhase::Opening;
    let settings = hive.wave_settings(phase).toggle_approach(Approach::West);
    assert!(hive.apply(Order::ChangeWave(phase, settings), false, 0.));
    assert!(hive.apply(Order::ResetAssault, false, 0.));
    let saved = ron::to_string(&hive).unwrap();
    let hive: Hive = ron::from_str(&saved).unwrap();
    assert_eq!(hive.latest_tactic(), seen.last().copied());
    assert!(seen.into_iter().all(|tactic| hive.tactic_unlocked(tactic)));
    assert_eq!(hive.essence(), TACTIC_DISCOVERY_COST);
}
