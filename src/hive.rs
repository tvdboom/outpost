use serde::{
    Deserialize, Deserializer, Serialize,
    de::{SeqAccess, Visitor},
};

use crate::battle::Kind;

mod evolution;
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
    Burrow,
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
            Self::Burrow => "Emerges from underground near the perimeter",
            Self::Leap => "Leaps over moats and stakes",
            Self::Split => "Releases three wood ants on death",
            Self::Rally => "Speeds up nearby brood",
            Self::Dive => "Flies in and dive-bombs soldiers",
            Self::Guard => "Reduces damage to nearby brood",
            Self::Queen => "Speeds up and protects nearby brood",
        }
    }
}

pub(crate) struct Brood {
    pub name: &'static str,
    pub tier: u32,
    pub cost: u32,
    pub health: f32,
    pub armor: f32,
    pub damage: f32,
    pub speed: f32,
    pub size: f32,
    pub interval: f32,
    pub ability: Trait,
}

const BROODS: [Brood; 19] = [
    Brood {
        name: "Wood ant",
        tier: 1,
        cost: 3,
        health: 44.,
        armor: 0.02,
        damage: 6.,
        speed: 114.,
        size: 66.,
        interval: 0.82,
        ability: Trait::Ground,
    },
    Brood {
        name: "Sand spider",
        tier: 1,
        cost: 4,
        health: 55.,
        armor: 0.05,
        damage: 9.,
        speed: 137.,
        size: 76.,
        interval: 1.1,
        ability: Trait::Ground,
    },
    Brood {
        name: "Stag beetle",
        tier: 2,
        cost: 8,
        health: 130.,
        armor: 0.36,
        damage: 22.,
        speed: 78.,
        size: 92.,
        interval: 1.25,
        ability: Trait::Ground,
    },
    Brood {
        name: "Fire wasp",
        tier: 2,
        cost: 9,
        health: 54.,
        armor: 0.03,
        damage: 12.,
        speed: 170.,
        size: 75.,
        interval: 1.16,
        ability: Trait::Winged,
    },
    Brood {
        name: "Venom tick",
        tier: 3,
        cost: 9,
        health: 87.,
        armor: 0.13,
        damage: 16.,
        speed: 92.,
        size: 84.,
        interval: 1.52,
        ability: Trait::Venom,
    },
    Brood {
        name: "Root grub",
        tier: 3,
        cost: 11,
        health: 142.,
        armor: 0.23,
        damage: 20.,
        speed: 69.,
        size: 76.,
        interval: 1.26,
        ability: Trait::Burrow,
    },
    Brood {
        name: "Spring cricket",
        tier: 4,
        cost: 10,
        health: 94.,
        armor: 0.12,
        damage: 15.,
        speed: 154.,
        size: 87.,
        interval: 0.85,
        ability: Trait::Leap,
    },
    Brood {
        name: "Red scorpion",
        tier: 4,
        cost: 13,
        health: 148.,
        armor: 0.31,
        damage: 28.,
        speed: 95.,
        size: 109.,
        interval: 1.02,
        ability: Trait::Ground,
    },
    Brood {
        name: "Rhino beetle",
        tier: 5,
        cost: 17,
        health: 255.,
        armor: 0.62,
        damage: 37.,
        speed: 65.,
        size: 122.,
        interval: 1.55,
        ability: Trait::Guard,
    },
    Brood {
        name: "Brood spider",
        tier: 5,
        cost: 15,
        health: 138.,
        armor: 0.19,
        damage: 19.,
        speed: 115.,
        size: 114.,
        interval: 0.98,
        ability: Trait::Split,
    },
    Brood {
        name: "Pulse cicada",
        tier: 6,
        cost: 17,
        health: 162.,
        armor: 0.25,
        damage: 17.,
        speed: 101.,
        size: 96.,
        interval: 1.23,
        ability: Trait::Rally,
    },
    Brood {
        name: "Dive dragonfly",
        tier: 6,
        cost: 18,
        health: 96.,
        armor: 0.14,
        damage: 42.,
        speed: 208.,
        size: 105.,
        interval: 1.85,
        ability: Trait::Dive,
    },
    Brood {
        name: "Slate centipede",
        tier: 7,
        cost: 20,
        health: 216.,
        armor: 0.32,
        damage: 29.,
        speed: 138.,
        size: 136.,
        interval: 0.91,
        ability: Trait::Burrow,
    },
    Brood {
        name: "Bombardier beetle",
        tier: 8,
        cost: 26,
        health: 240.,
        armor: 0.45,
        damage: 38.,
        speed: 81.,
        size: 124.,
        interval: 1.58,
        ability: Trait::Venom,
    },
    Brood {
        name: "Lantern moth",
        tier: 9,
        cost: 28,
        health: 210.,
        armor: 0.26,
        damage: 29.,
        speed: 142.,
        size: 141.,
        interval: 1.15,
        ability: Trait::Winged,
    },
    Brood {
        name: "Crown tarantula",
        tier: 10,
        cost: 40,
        health: 495.,
        armor: 0.55,
        damage: 54.,
        speed: 86.,
        size: 166.,
        interval: 1.34,
        ability: Trait::Queen,
    },
    Brood {
        name: "Dust mite",
        tier: 1,
        cost: 8,
        health: 5.,
        armor: 0.,
        damage: 0.65,
        speed: 110.,
        size: 27.,
        interval: 1.12,
        ability: Trait::Ground,
    },
    Brood {
        name: "Needle thrips",
        tier: 2,
        cost: 11,
        health: 9.,
        armor: 0.,
        damage: 1.2,
        speed: 146.,
        size: 34.,
        interval: 1.03,
        ability: Trait::Ground,
    },
    Brood {
        name: "Moss weevil",
        tier: 3,
        cost: 11,
        health: 33.,
        armor: 0.15,
        damage: 6.5,
        speed: 93.,
        size: 60.,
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

    pub(crate) const fn brood_index(self) -> Option<usize> {
        let index = (self as usize).wrapping_sub(Self::WoodAnt as usize);
        if index < BROODS.len() {
            Some(index)
        } else {
            None
        }
    }

    pub(crate) const fn brood(self) -> Option<&'static Brood> {
        match self.brood_index() {
            Some(index) => Some(&BROODS[index]),
            None => None,
        }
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
        self.brood().map_or(Trait::Ground, |brood| brood.ability)
    }

    pub(crate) fn flies(self) -> bool {
        matches!(self.ability(), Trait::Winged | Trait::Dive)
    }

    pub(crate) fn spits(self) -> bool {
        self == Self::Spitter || self.ability() == Trait::Venom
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

#[derive(Serialize, Deserialize)]
pub(crate) struct Hive {
    pub resources: [u32; 3],
    pub nests: u32,
    pub workers: [u32; 3],
    // Older saves unlocked brood by tier. Keep any hatchery access those players earned.
    #[serde(default, alias = "tier")]
    legacy_tier: u32,
    #[serde(default)]
    evolution: [bool; Evolution::ALL.len()],
    #[serde(default)]
    pub(super) fermented_today: bool,
    #[serde(deserialize_with = "deserialize_brood_array")]
    pub mutation: [u8; BROODS.len()],
    #[serde(default, deserialize_with = "deserialize_brood_array")]
    brood_plan: [[u8; Approach::ALL.len()]; BROODS.len()],
    #[serde(default, alias = "queue")]
    pub wave: Vec<Hatch>,
    pub spawned: usize,
    pub next_hatch: f64,
    pub charges: u8,
    pub rally_until: f64,
    pub ready: [bool; 2],
    pub winner: Option<Side>,
    pub soldier_kills: u32,
}

// Species are appended to the roster. Older saves have shorter mutation and plan tuples.
fn deserialize_brood_array<'de, D, T>(deserializer: D) -> Result<[T; BROODS.len()], D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    struct BroodArray<T>(std::marker::PhantomData<T>);

    impl<'de, T: Deserialize<'de> + Default> Visitor<'de> for BroodArray<T> {
        type Value = [T; BROODS.len()];

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(
                formatter,
                "a tuple with up to {} brood entries",
                BROODS.len()
            )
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

    deserializer.deserialize_tuple(BROODS.len(), BroodArray(std::marker::PhantomData))
}

impl Default for Hive {
    fn default() -> Self {
        Self {
            resources: [60, 25, 16],
            nests: 2,
            workers: [4, 2, 2],
            legacy_tier: 0,
            evolution: Default::default(),
            fermented_today: false,
            mutation: [1; BROODS.len()],
            brood_plan: Default::default(),
            wave: Vec::new(),
            spawned: 0,
            next_hatch: 0.,
            charges: 0,
            rally_until: 0.,
            ready: [false; 2],
            winner: None,
            soldier_kills: 0,
        }
    }
}

impl Hive {
    pub(crate) const NIGHTS: u32 = 7;
    pub(crate) const RESOURCE_NAMES: [&str; 3] = ["Biomass", "Resin", "Essence"];
    pub(crate) const FIRST_HATCH: f64 = 0.75;

    pub(crate) fn income(&self) -> [u32; 3] {
        let scavenging = u32::from(self.researched(Evolution::ScavengerCastes));
        [
            32 + self.workers[0] * 5 + scavenging * 18,
            6 + self.workers[1] * 4 + scavenging * 4,
            5 + self.workers[2] * 4,
        ]
    }

    pub(crate) fn free_workers(&self) -> u32 {
        let expansion = u32::from(self.researched(Evolution::NurseryExpansion));
        (self.nests * 4 + expansion * 4).saturating_sub(self.workers.iter().sum())
    }

    pub(crate) fn capacity(&self) -> usize {
        let expansion = usize::from(self.researched(Evolution::NurseryExpansion));
        (self.nests as usize * 9).min(60) + expansion * 6
    }

    pub(crate) fn planned_brood(&self) -> usize {
        self.brood_plan
            .iter()
            .flatten()
            .map(|&count| usize::from(count))
            .sum()
    }

    pub(crate) fn planned_kind(&self, kind: Kind) -> usize {
        self.brood_plan[kind.brood_index().unwrap()]
            .iter()
            .map(|&count| usize::from(count))
            .sum()
    }

    pub(crate) fn planned_at(&self, kind: Kind, approach: Approach) -> u8 {
        self.brood_plan[kind.brood_index().unwrap()][approach as usize]
    }

    pub(crate) fn can_add_brood(&self, kind: Kind) -> bool {
        kind.brood().is_some_and(|brood| {
            self.unlock_requirement(kind).is_none()
                && self.planned_brood() < self.capacity()
                && (brood.ability != Trait::Queen || self.planned_kind(kind) == 0)
        })
    }

    pub(crate) fn forecast(&self) -> (Vec<Hatch>, u32) {
        let mut wave = Vec::new();
        let mut biomass = self.resources[0];
        let mut remaining = self.brood_plan;
        loop {
            let before = wave.len();
            // Give each species a slot before repeating it, even across multiple approaches.
            for (kind, counts) in Kind::HIVE.into_iter().zip(&mut remaining) {
                let cost = kind.brood().unwrap().cost;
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
                self.resources[2] -= spec.essence;
                self.evolution[project as usize] = true;
                true
            }
            Order::Evolve(kind) if !night && self.can_evolve(kind) => {
                let index = kind.brood_index().unwrap();
                self.resources[2] -= self.mutation_price(kind);
                self.mutation[index] = self.mutation_level(kind) + 1;
                true
            }
            Order::Ferment if !night && self.can_ferment() => {
                self.resources[1] -= Self::FERMENT_RESIN;
                self.resources[0] = self.resources[0].saturating_add(Self::FERMENT_BIOMASS);
                self.fermented_today = true;
                true
            }
            Order::AddBrood(hatch) if !night && self.can_add_brood(hatch.kind) => {
                self.brood_plan[hatch.kind.brood_index().unwrap()][hatch.approach as usize] += 1;
                true
            }
            Order::RemoveBrood(hatch)
                if !night
                    && hatch.kind.brood_index().is_some()
                    && self.planned_at(hatch.kind, hatch.approach) > 0 =>
            {
                self.brood_plan[hatch.kind.brood_index().unwrap()][hatch.approach as usize] -= 1;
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
                self.rally_until = time + 5.;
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

    pub(crate) fn begin_automated_night(&mut self, night: u32, rng: &mut fastrand::Rng) {
        let night = night.clamp(1, Self::NIGHTS);
        let wave_size = 14 + (night as usize - 1) * 4;
        let mut kinds = Vec::with_capacity(wave_size + 1);
        let mut roster = Kind::HIVE;
        rng.shuffle(&mut roster);
        for level in (1..=night + 1).rev() {
            // Reserve half as many slots for each successive level. Fill the rest with level 1.
            let count = if level == 1 {
                wave_size - kinds.len()
            } else {
                wave_size.div_ceil(1 << level)
            };
            kinds.extend(
                roster
                    .into_iter()
                    .filter(|kind| kind.difficulty_level() == level)
                    .cycle()
                    .take(count),
            );
        }
        rng.shuffle(&mut kinds);
        if rng.bool() {
            kinds.extend(
                roster
                    .into_iter()
                    .find(|kind| kind.difficulty_level() == night + 2),
            );
        }

        let approach = Approach::ALL[(night - 1) as usize % 4];
        let reserve = Approach::ALL[(night + 1) as usize % 4];
        let wave = kinds
            .into_iter()
            .enumerate()
            .map(|(index, kind)| Hatch {
                kind,
                approach: if index % 5 == 4 { reserve } else { approach },
            })
            .collect();
        self.start_wave(wave);
    }

    pub(crate) fn begin_night(&mut self) {
        let (wave, biomass) = self.forecast();
        self.resources[0] -= biomass;
        self.start_wave(wave);
    }

    fn start_wave(&mut self, wave: Vec<Hatch>) {
        self.wave = wave;
        self.ready = [false; 2];
        self.charges = 2;
        self.spawned = 0;
        self.next_hatch = Self::FIRST_HATCH;
        self.rally_until = 0.;
    }

    pub(crate) fn restore_legacy_brood_plan(&mut self) {
        for hatch in std::mem::take(&mut self.wave) {
            if let Some(brood) = hatch.kind.brood() {
                self.resources[0] = self.resources[0].saturating_add(brood.cost);
                self.apply(Order::AddBrood(hatch), false, 0.);
            }
        }
    }

    pub(crate) fn dawn(&mut self) {
        let income = self.income();
        for (resource, income) in self.resources.iter_mut().zip(income) {
            *resource = resource.saturating_add(income);
        }
        self.end_wave();
    }

    pub(crate) fn end_wave(&mut self) {
        self.fermented_today = false;
        self.wave.clear();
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
