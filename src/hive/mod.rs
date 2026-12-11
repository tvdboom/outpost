use serde::{
    Deserialize, Deserializer, Serialize,
    de::{SeqAccess, Visitor},
};

use crate::combat::Kind;

pub(crate) mod animation;
mod evolution;
pub(crate) mod solo;
use Evolution::*;
pub(crate) use evolution::{Adaptations, Evolution, EvolutionBlocker, mutation_power};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Side {
    #[default]
    Outpost,
    Hive,
}

impl Side {
    pub(crate) const ALL: [Self; 2] = [Self::Outpost, Self::Hive];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Outpost => "Outpost",
            Self::Hive => "Hive",
        }
    }

    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    pub(crate) const fn other(self) -> Self {
        Self::ALL[1 - self.index()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Approach {
    North,
    East,
    South,
    West,
}

impl Approach {
    pub(crate) const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];
    pub(crate) const NAMES: [&str; 4] = ["North", "East", "South", "West"];

    pub(crate) fn bearing(self) -> bevy::math::Vec2 {
        use bevy::math::Vec2;
        [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trait {
    Ground,
    Winged,
    Venom,
    Mortar,
    Burrow,
    MoatBurrow,
    Leap,
    Split,
    Rally,
    Dive,
    Guard,
    Queen,
}

impl Trait {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Ground => "Ground",
            Self::Winged => "Flies directly to the garrison",
            Self::Venom => "Spits venom from range",
            Self::Mortar => "Lobs acid at distant targets",
            Self::Burrow => "Tunnels under moats and outer fences",
            Self::MoatBurrow => "Tunnels under moats and attacks outer fences",
            Self::Leap => "Leaps over moats and stakes",
            Self::Split => "Carries six grit gnawers that spill out on death",
            Self::Rally => "Speeds up nearby brood",
            Self::Dive => "Flies in and dive-bombs soldiers",
            Self::Guard => "Reduces damage to nearby brood",
            Self::Queen => "Boosts the speed, damage, and protection of nearby brood",
        }
    }
}

pub(crate) struct Brood {
    pub name: &'static str,
    pub tier: u32,
    pub cost: u32,
    pub stats: BroodStats,
    boss: BroodStats,
    pub speed: f32,
    pub interval: f32,
    pub ability: Trait,
}

#[derive(Clone, Copy)]
pub(crate) struct BroodStats {
    pub health: f32,
    pub damage: f32,
    pub armor: f32,
    pub size: f32,
}

const fn stats(health: f32, damage: f32, armor: f32, size: f32) -> BroodStats {
    BroodStats {
        health,
        damage,
        armor,
        size,
    }
}

// Each pair gives health, damage per strike, armor and size for the brood and its boss.
const BROODS: [Brood; 19] = [
    Brood {
        name: "Bark ripper",
        tier: 1,
        cost: 3,
        stats: stats(50.6, 6.6, 0.02, 66.),
        boss: stats(92., 11., 0.17, 76.56),
        speed: 114.,
        interval: 0.82,
        ability: Trait::Ground,
    },
    Brood {
        name: "Silt widow",
        tier: 1,
        cost: 4,
        stats: stats(64., 10., 0.05, 76.),
        boss: stats(110., 16., 0.2, 88.16),
        speed: 137.,
        interval: 1.1,
        ability: Trait::Ground,
    },
    Brood {
        name: "Gallowhorn",
        tier: 2,
        cost: 8,
        stats: stats(182., 28., 0.36, 92.),
        boss: stats(270., 42., 0.51, 106.72),
        speed: 78.,
        interval: 1.25,
        ability: Trait::Ground,
    },
    Brood {
        name: "Cinder lance",
        tier: 2,
        cost: 9,
        stats: stats(76., 16., 0.03, 75.),
        boss: stats(110., 23., 0.18, 87.),
        speed: 170.,
        interval: 1.16,
        ability: Trait::Winged,
    },
    Brood {
        name: "Bile drinker",
        tier: 3,
        cost: 9,
        stats: stats(155., 25., 0.13, 84.),
        boss: stats(205., 36., 0.28, 97.44),
        speed: 92.,
        interval: 1.52,
        ability: Trait::Venom,
    },
    Brood {
        name: "Undermaw",
        tier: 3,
        cost: 11,
        stats: stats(250., 33., 0.23, 76.),
        boss: stats(335., 48., 0.38, 88.16),
        speed: 69.,
        interval: 1.26,
        ability: Trait::Burrow,
    },
    Brood {
        name: "Ditchvault",
        tier: 4,
        cost: 10,
        stats: stats(230., 32., 0.12, 87.),
        boss: stats(295., 44., 0.27, 100.92),
        speed: 154.,
        interval: 0.85,
        ability: Trait::Leap,
    },
    Brood {
        name: "Hooktail",
        tier: 4,
        cost: 13,
        stats: stats(365., 60., 0.31, 109.),
        boss: stats(460., 85., 0.46, 126.44),
        speed: 95.,
        interval: 1.02,
        ability: Trait::Ground,
    },
    Brood {
        name: "Iron bastion",
        tier: 5,
        cost: 17,
        stats: stats(850., 110., 0.62, 122.),
        boss: stats(1040., 155., 0.77, 141.52),
        speed: 65.,
        interval: 1.55,
        ability: Trait::Guard,
    },
    Brood {
        name: "Hatchmother",
        tier: 5,
        cost: 15,
        stats: stats(460., 57., 0.19, 114.),
        boss: stats(560., 79., 0.34, 132.24),
        speed: 115.,
        interval: 0.98,
        ability: Trait::Split,
    },
    Brood {
        name: "War chanter",
        tier: 6,
        cost: 16,
        stats: stats(710., 72., 0.25, 96.),
        boss: stats(970., 100., 0.4, 111.36),
        speed: 101.,
        interval: 1.23,
        ability: Trait::Rally,
    },
    Brood {
        name: "Pike darter",
        tier: 6,
        cost: 18,
        stats: stats(420., 165., 0.14, 105.),
        boss: stats(590., 230., 0.29, 121.8),
        speed: 208.,
        interval: 1.85,
        ability: Trait::Dive,
    },
    Brood {
        name: "Gravecoil",
        tier: 7,
        cost: 20,
        stats: stats(1250., 150., 0.32, 106.),
        boss: stats(1660., 210., 0.47, 118.),
        speed: 138.,
        interval: 0.91,
        ability: Trait::MoatBurrow,
    },
    Brood {
        name: "Mortarback",
        tier: 8,
        cost: 26,
        stats: stats(1780., 225., 0.45, 124.),
        boss: stats(2300., 315., 0.6, 143.84),
        speed: 81.,
        interval: 1.58,
        ability: Trait::Mortar,
    },
    Brood {
        name: "Ash shroud",
        tier: 9,
        cost: 28,
        stats: stats(1940., 210., 0.26, 141.),
        boss: stats(2600., 285., 0.41, 163.56),
        speed: 142.,
        interval: 1.15,
        ability: Trait::Winged,
    },
    Brood {
        name: "Crown tarantula",
        tier: 10,
        cost: 40,
        stats: stats(5600., 470., 0.55, 240.),
        boss: stats(20000., 1520., 0.7, 348.),
        speed: 86.,
        interval: 1.34,
        ability: Trait::Queen,
    },
    Brood {
        name: "Grit gnawer",
        tier: 1,
        cost: 8,
        stats: stats(6., 0.72, 0., 27.),
        boss: stats(10., 1.1, 0.15, 31.32),
        speed: 110.,
        interval: 1.12,
        ability: Trait::Ground,
    },
    Brood {
        name: "Vein awl",
        tier: 2,
        cost: 11,
        stats: stats(12., 1.6, 0., 34.),
        boss: stats(16., 2.2, 0.15, 39.44),
        speed: 146.,
        interval: 1.03,
        ability: Trait::Ground,
    },
    Brood {
        name: "Mire husk",
        tier: 3,
        cost: 11,
        stats: stats(60., 10., 0.15, 60.),
        boss: stats(82., 14., 0.3, 69.6),
        speed: 93.,
        interval: 1.18,
        ability: Trait::Ground,
    },
];

impl Kind {
    pub(crate) const HIVE: [Self; BROODS.len()] = [
        Self::WoodAnt,
        Self::SandSpider,
        Self::StagBeetle,
        Self::FireWasp,
        Self::VenomTick,
        Self::RootGrub,
        Self::SpringCricket,
        Self::RedScorpion,
        Self::RhinoBeetle,
        Self::BroodSpider,
        Self::PulseCicada,
        Self::DiveDragonfly,
        Self::SlateCentipede,
        Self::Bombardier,
        Self::LanternMoth,
        Self::CrownTarantula,
        Self::DustMite,
        Self::NeedleThrips,
        Self::MossWeevil,
    ];

    pub(crate) const fn brood_index(self) -> usize {
        self as usize
    }

    pub(crate) const fn brood(self) -> &'static Brood {
        &BROODS[self.brood_index()]
    }

    pub(crate) const fn stats(self, boss: bool) -> BroodStats {
        let brood = self.brood();
        let mut stats = if boss { brood.boss } else { brood.stats };
        if !matches!(self, Self::CrownTarantula) {
            stats.health *= 1. + 0.5 * (brood.tier - 1) as f32;
        }
        stats
    }

    pub(crate) const fn hatch_count(self) -> usize {
        match self {
            Self::DustMite => 12,
            Self::NeedleThrips => 8,
            Self::MossWeevil => 3,
            _ => 1,
        }
    }

    pub(crate) fn ability(self) -> Trait {
        self.brood().ability
    }

    pub(crate) fn burrows(self) -> bool {
        matches!(self.ability(), Trait::Burrow | Trait::MoatBurrow)
    }

    pub(crate) fn flies(self) -> bool {
        matches!(self.ability(), Trait::Winged | Trait::Dive)
    }

    pub(crate) fn spits(self) -> bool {
        matches!(self.ability(), Trait::Venom | Trait::Mortar)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Hatch {
    pub kind: Kind,
    pub approach: Approach,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Order {
    Assign { chamber: usize, workers: u32 },
    Expand,
    Research(Evolution),
    Evolve(Kind),
    AddBrood(Hatch),
    RemoveBrood(Hatch),
    Redirect(Approach),
    Surge,
    Rally,
    Ferment,
}

#[derive(Clone, Copy)]
pub(crate) enum WorkerRole {
    Biomass,
    Resin,
    Essence,
    Evolution,
}

impl WorkerRole {
    pub(crate) const ALL: [Self; 4] = [Self::Biomass, Self::Resin, Self::Essence, Self::Evolution];
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Hive {
    pub resources: [u32; 3],
    pub nests: u32,
    #[serde(deserialize_with = "deserialize_growing_array")]
    workers: [u32; WorkerRole::ALL.len()],
    #[serde(default)]
    pub research_points: u32,
    // Older saves unlocked brood by tier. Keep any hatchery access those players earned.
    #[serde(default, alias = "tier")]
    legacy_tier: u32,
    #[serde(default, deserialize_with = "deserialize_growing_array")]
    evolution: [bool; Evolution::ALL.len()],
    #[serde(default)]
    pub(super) fermented_today: bool,
    #[serde(deserialize_with = "deserialize_growing_array")]
    pub mutation: [u8; BROODS.len()],
    #[serde(default, deserialize_with = "deserialize_growing_array")]
    brood_plan: [[u8; Approach::ALL.len()]; BROODS.len()],
    #[serde(default, alias = "queue")]
    pub wave: Vec<Hatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) solo_wave_tier: Option<u32>,
    pub spawned: usize,
    pub next_hatch: f64,
    pub charges: u8,
    pub rally_until: f64,
    pub ready: [bool; 2],
    pub soldier_kills: u32,
}

// New entries are appended after the saved entries. Shorter arrays keep their existing values.
fn deserialize_growing_array<'de, D, T, const N: usize>(deserializer: D) -> Result<[T; N], D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    struct GrowingArray<T, const N: usize>(std::marker::PhantomData<T>);

    impl<'de, T: Deserialize<'de> + Default, const N: usize> Visitor<'de> for GrowingArray<T, N> {
        type Value = [T; N];

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(formatter, "a tuple with up to {N} entries")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut entries: A) -> Result<Self::Value, A::Error> {
            let mut values = std::array::from_fn(|_| T::default());
            for value in &mut values {
                let Some(entry) = entries.next_element()? else {
                    break;
                };
                *value = entry;
            }
            Ok(values)
        }
    }

    deserializer.deserialize_tuple(N, GrowingArray(std::marker::PhantomData))
}

impl Default for Hive {
    fn default() -> Self {
        Self {
            resources: [60, 25, 16],
            nests: 2,
            workers: [3, 2, 1, 2],
            research_points: 8,
            legacy_tier: 0,
            evolution: Default::default(),
            fermented_today: false,
            mutation: [1; BROODS.len()],
            brood_plan: Default::default(),
            wave: Vec::new(),
            solo_wave_tier: None,
            spawned: 0,
            next_hatch: 0.,
            charges: 0,
            rally_until: 0.,
            ready: [false; 2],
            soldier_kills: 0,
        }
    }
}

impl Hive {
    pub(crate) const FIRST_HATCH: f64 = 0.75;

    pub(crate) fn apply_cheat(&mut self, full_bonuses: bool) {
        const RESOURCE_BONUS: u32 = 10_000;

        for resource in &mut self.resources {
            *resource = resource.saturating_add(RESOURCE_BONUS);
        }
        self.research_points = self.research_points.saturating_add(RESOURCE_BONUS);
        if full_bonuses {
            self.evolution.fill(true);
        }
    }

    pub(crate) fn income(&self) -> [u32; 3] {
        let bonus = |project, amount| u32::from(self.researched(project)) * amount;
        [
            32 + self.assigned(WorkerRole::Biomass) * 5
                + bonus(ScavengerCastes, 18)
                + bonus(LarderChambers, 16),
            6 + self.assigned(WorkerRole::Resin) * 4
                + bonus(ScavengerCastes, 4)
                + bonus(ResinChannels, 4),
            5 + self.assigned(WorkerRole::Essence) * 4
                + bonus(EssencePools, 3)
                + bonus(EssenceVeins, 4),
        ]
    }

    pub(crate) fn research_income(&self) -> u32 {
        let per_worker = if self.researched(EggStudies) { 3 } else { 2 };
        self.assigned(WorkerRole::Evolution) * per_worker
    }

    pub(crate) fn assigned(&self, role: WorkerRole) -> u32 {
        self.workers[role as usize]
    }

    pub(crate) fn worker_capacity(&self) -> u32 {
        let expansions = u32::from(self.researched(NurseryExpansion))
            + u32::from(self.researched(DeepNurseries));
        self.nests * 4 + expansions * 4
    }

    pub(crate) fn free_workers(&self) -> u32 {
        self.worker_capacity()
            .saturating_sub(self.workers.iter().sum())
    }

    pub(crate) fn capacity(&self) -> usize {
        let expansions = usize::from(self.researched(NurseryExpansion))
            + usize::from(self.researched(DeepNurseries));
        (self.nests as usize * 9).min(60)
            + expansions * 6
            + usize::from(self.researched(IncubationBeds)) * 3
    }

    pub(crate) fn hatch_cost(&self, kind: Kind) -> u32 {
        kind.brood().cost - u32::from(self.researched(BroodProvisions))
    }

    pub(crate) fn planned_brood(&self) -> usize {
        self.brood_plan
            .iter()
            .flatten()
            .map(|&count| usize::from(count))
            .sum()
    }

    pub(crate) fn planned_kind(&self, kind: Kind) -> usize {
        self.brood_plan[kind.brood_index()]
            .iter()
            .map(|&count| usize::from(count))
            .sum()
    }

    pub(crate) fn planned_at(&self, kind: Kind, approach: Approach) -> u8 {
        self.brood_plan[kind.brood_index()][approach as usize]
    }

    pub(crate) fn can_add_brood(&self, kind: Kind) -> bool {
        self.unlock_requirement(kind).is_none()
            && self.planned_brood() < self.capacity()
            && (kind.ability() != Trait::Queen || self.planned_kind(kind) == 0)
    }

    pub(crate) fn forecast(&self) -> (Vec<Hatch>, u32) {
        let mut wave = Vec::new();
        let mut biomass = self.resources[0];
        let mut remaining = self.brood_plan;
        loop {
            let before = wave.len();
            // Give each species a slot before repeating it, even across multiple approaches.
            for (kind, counts) in Kind::HIVE.into_iter().zip(&mut remaining) {
                let cost = self.hatch_cost(kind);
                if biomass >= cost
                    && let Some((direction, count)) = counts
                        .iter_mut()
                        .enumerate()
                        .max_by_key(|(_, count)| **count)
                    && *count > 0
                {
                    wave.push(Hatch {
                        kind,
                        approach: Approach::ALL[direction],
                    });
                    *count -= 1;
                    biomass -= cost;
                }
            }
            if wave.len() == before {
                break;
            }
        }
        (wave, self.resources[0] - biomass)
    }

    pub(crate) fn apply(&mut self, order: Order, night: bool, time: f64) -> bool {
        let changed = match order {
            Order::Assign { chamber, workers }
                if !night
                    && chamber < self.workers.len()
                    && workers != self.workers[chamber]
                    && workers <= self.workers[chamber] + self.free_workers() =>
            {
                self.workers[chamber] = workers;
                true
            }
            Order::Expand if !night && self.nests < 7 && self.resources[1] >= 22 => {
                self.resources[1] -= 22;
                self.nests += 1;
                true
            }
            Order::Research(project) if !night && self.evolution_blocker(project).is_none() => {
                let spec = project.spec();
                self.resources[1] -= spec.resin;
                self.research_points -= spec.points;
                self.evolution[project as usize] = true;
                true
            }
            Order::Evolve(kind) if !night && self.can_evolve(kind) => {
                let index = kind.brood_index();
                self.resources[2] -= self.mutation_price(kind);
                self.mutation[index] = self.mutation_level(kind) + 1;
                true
            }
            Order::Ferment if !night && self.can_ferment() => {
                self.resources[1] -= Self::FERMENT_RESIN;
                self.resources[0] = self.resources[0].saturating_add(self.ferment_biomass());
                self.fermented_today = true;
                true
            }
            Order::AddBrood(hatch) if !night && self.can_add_brood(hatch.kind) => {
                self.brood_plan[hatch.kind.brood_index()][hatch.approach as usize] += 1;
                true
            }
            Order::RemoveBrood(hatch)
                if !night && self.planned_at(hatch.kind, hatch.approach) > 0 =>
            {
                self.brood_plan[hatch.kind.brood_index()][hatch.approach as usize] -= 1;
                true
            }
            Order::Redirect(approach)
                if night
                    && self.charges > 0
                    && self.spawned < self.wave.len()
                    && self.wave[self.spawned].approach != approach =>
            {
                self.wave[self.spawned].approach = approach;
                self.charges -= 1;
                true
            }
            Order::Surge
                if night
                    && self.charges > 0
                    && self.spawned < self.wave.len()
                    && self.next_hatch > time =>
            {
                self.next_hatch = time;
                self.charges -= 1;
                true
            }
            Order::Rally if night && self.charges > 0 && self.rally_until <= time => {
                let duration = if self.researched(RallyPheromones) {
                    8.
                } else {
                    5.
                };
                self.rally_until = time + duration;
                self.charges -= 1;
                true
            }
            _ => false,
        };
        if changed && !night {
            self.ready[Side::Hive.index()] = false;
        }
        changed
    }

    pub(crate) fn begin_night(&mut self) {
        let (wave, biomass) = self.forecast();
        self.resources[0] -= biomass;
        self.start_wave(wave, 2 + u8::from(self.researched(HatcheryTunnels)));
    }

    fn start_wave(&mut self, wave: Vec<Hatch>, charges: u8) {
        self.wave = wave;
        self.solo_wave_tier = None;
        self.ready = [false; 2];
        self.charges = charges;
        self.spawned = 0;
        self.next_hatch = Self::FIRST_HATCH;
        self.rally_until = 0.;
    }

    pub(crate) fn restore_legacy_brood_plan(&mut self) {
        for hatch in std::mem::take(&mut self.wave) {
            self.resources[0] = self.resources[0].saturating_add(hatch.kind.brood().cost);
            self.apply(Order::AddBrood(hatch), false, 0.);
        }
    }

    pub(crate) fn dawn(&mut self) {
        self.research_points = self.research_points.saturating_add(self.research_income());
        let income = self.income();
        for (resource, income) in self.resources.iter_mut().zip(income) {
            *resource = resource.saturating_add(income);
        }
        self.end_wave();
    }

    pub(crate) fn end_wave(&mut self) {
        self.fermented_today = false;
        self.wave.clear();
        self.solo_wave_tier = None;
        self.spawned = 0;
    }
}

#[cfg(test)]
#[test]
fn legacy_hive_roster_loads_with_room_for_new_species() {
    let mut hive = Hive::default();
    hive.mutation[0] = 4;
    hive.brood_plan[0][Approach::West as usize] = 2;
    let assert_roster = |loaded: Hive| {
        assert_eq!(loaded.mutation_level(Kind::WoodAnt), 4);
        assert_eq!(loaded.planned_at(Kind::WoodAnt, Approach::West), 2);
        for kind in [Kind::DustMite, Kind::NeedleThrips, Kind::MossWeevil] {
            assert_eq!(loaded.mutation_level(kind), 1);
            assert_eq!(loaded.planned_kind(kind), 0);
        }
    };

    let current_mutations = ron::to_string(&hive.mutation).unwrap();
    let current_plan = ron::to_string(&hive.brood_plan).unwrap();
    let legacy_mutations: [u8; 16] = hive.mutation[..16].try_into().unwrap();
    let legacy_plan: [[u8; 4]; 16] = hive.brood_plan[..16].try_into().unwrap();
    let legacy_ron = ron::to_string(&hive)
        .unwrap()
        .replace(
            &current_mutations,
            &ron::to_string(&legacy_mutations).unwrap(),
        )
        .replace(&current_plan, &ron::to_string(&legacy_plan).unwrap());
    assert_roster(ron::from_str(&legacy_ron).unwrap());

    use ciborium::value::Value;
    let mut legacy_binary = Value::serialized(&hive).unwrap();
    for (field, entries) in legacy_binary.as_map_mut().unwrap() {
        if matches!(field.as_text(), Some("mutation" | "brood_plan")) {
            entries.as_array_mut().unwrap().truncate(16);
        }
    }
    assert_roster(legacy_binary.deserialized().unwrap());
}

#[test]
fn legacy_hive_research_and_workers_load_in_both_save_formats() {
    let mut hive = Hive {
        workers: [4, 2, 2, 0],
        ..Default::default()
    };
    hive.evolution[ScavengerCastes as usize] = true;
    let assert_legacy = |loaded: Hive| {
        assert_eq!(loaded.workers, [4, 2, 2, 0]);
        assert_eq!(loaded.research_points, 0);
        assert!(loaded.researched(ScavengerCastes));
        assert!(!loaded.researched(EggStudies));
    };

    let current = ron::to_string(&hive).unwrap();
    let workers: [u32; 3] = hive.workers[..3].try_into().unwrap();
    let workers = ron::to_string(&workers).unwrap();
    let evolution: [bool; 12] = hive.evolution[..12].try_into().unwrap();
    let legacy = current
        .replace(
            &format!("workers:{}", ron::to_string(&hive.workers).unwrap()),
            &format!("workers:{workers}"),
        )
        .replace(
            &format!("evolution:{}", ron::to_string(&hive.evolution).unwrap()),
            &format!("evolution:{}", ron::to_string(&evolution).unwrap()),
        )
        .replace(&format!("research_points:{},", hive.research_points), "");
    assert_legacy(ron::from_str(&legacy).unwrap());

    let mut binary = ciborium::value::Value::serialized(&hive).unwrap();
    let fields = binary.as_map_mut().unwrap();
    fields.retain(|(field, _)| field.as_text() != Some("research_points"));
    for (field, entries) in fields {
        match field.as_text() {
            Some("workers") => entries.as_array_mut().unwrap().truncate(3),
            Some("evolution") => entries.as_array_mut().unwrap().truncate(12),
            _ => {}
        }
    }
    assert_legacy(binary.deserialized().unwrap());
}

#[test]
fn evolution_workers_fund_research_and_late_upgrades_require_earlier_tiers() {
    let mut hive = Hive {
        research_points: 0,
        ..Default::default()
    };
    let assign = |role: WorkerRole, workers| Order::Assign {
        chamber: role as usize,
        workers,
    };
    assert!(!hive.apply(assign(WorkerRole::Evolution, 3), false, 0.));
    assert!(hive.apply(assign(WorkerRole::Biomass, 2), false, 0.));
    assert!(hive.apply(assign(WorkerRole::Evolution, 3), false, 0.));
    assert!(!hive.apply(Order::Research(ChitinBrood), false, 0.));

    hive.dawn();
    assert_eq!(hive.research_points, 6);
    let essence = hive.resources[2];
    assert!(hive.apply(Order::Research(ChitinBrood), false, 0.));
    assert_eq!(hive.research_points, 3);
    assert_eq!(hive.resources[2], essence);

    hive.resources[1] = 160;
    hive.research_points = 120;
    let chain = [SiegeBrood, SiegePlates, CrushingMandibles, RelentlessSwarm];
    for project in chain.into_iter().skip(1) {
        assert!(!hive.apply(Order::Research(project), false, 0.));
    }
    for project in chain {
        assert!(hive.apply(Order::Research(project), false, 0.));
    }
    let adaptations = hive.adaptations();
    assert_eq!(adaptations.speed(Kind::RhinoBeetle), 1.15);
    assert_eq!(adaptations.damage(Kind::RhinoBeetle), 1.12);
    assert_eq!(adaptations.health(Kind::RhinoBeetle), 1.15);
    assert_eq!(adaptations.speed(Kind::FireWasp), 1.);
}
