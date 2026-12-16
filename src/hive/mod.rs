use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, SeqAccess, Visitor},
};

use crate::combat::Kind;

pub(crate) mod animation;
mod assault;
mod evolution;
mod scavenging;
pub(crate) mod solo;
use Evolution::*;
pub(crate) use assault::{
    ArmyCapacity, AssaultBonus, AssaultHatch, AssaultMemory, AssaultPhase, DIRECTION_STEP,
    Formation, MEMORY_NIGHTS, OrderCategory, TACTIC_DISCOVERY_COST, TACTIC_STEP, Tactic, WaveOrder,
    WaveSettings,
};
use assault::{AssaultPlan, TacticProgress};
pub(crate) use evolution::{Adaptations, Evolution, EvolutionBlocker, mutation_power};
pub(crate) use scavenging::{ScavengeDeparture, ScavengeReturn, ScavengeReward, ScavengeRoute};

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
    Carapace,
    Queen,
    Transport,
    Bank,
    Passage,
    Needles,
    Etch,
    Dust,
    Web,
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
            Self::Carapace => "Shelters up to four ground brood from frontal shots and blasts",
            Self::Transport => "Carries three light fliers over the wall",
            Self::Bank => "Banks sideways in flight to dodge incoming shots",
            Self::Passage => "Tunnels past the perimeter with up to three light ground brood",
            Self::Needles => "Fires needle volleys that slow watchtower crews",
            Self::Etch => "Weakens a struck barrier against melee attacks",
            Self::Dust => "Shortens an active searchlight beam",
            Self::Queen => "Boosts the speed, damage, and protection of nearby brood",
            Self::Web => "Webs, reels in, and devours up to five ground soldiers in front of it",
        }
    }
}

pub(crate) struct Brood {
    pub name: &'static str,
    pub description: &'static str,
    pub tier: u32,
    pub cost: u32,
    pub resin: u32,
    pub breeding: u32,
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

pub(crate) const BROOD_SIZE_SCALE: f32 = 0.5;

const fn stats(health: f32, damage: f32, armor: f32, size: f32) -> BroodStats {
    BroodStats {
        health,
        damage,
        armor,
        size: size * BROOD_SIZE_SCALE,
    }
}

// Each pair gives health, damage per strike, armor and size for the brood and its boss.
const BROODS: [Brood; 20] = [
    Brood {
        name: "Bark ripper",
        description: "An inexpensive melee attacker that strikes quickly. Send several together to put pressure on a weak stretch of wall.",
        tier: 1,
        cost: 3,
        resin: 0,
        breeding: 1,
        stats: stats(50.6, 6.6, 0.02, 66.),
        boss: stats(92., 11., 0.17, 76.56),
        speed: 114.,
        interval: 0.82,
        ability: Trait::Ground,
    },
    Brood {
        name: "Silt widow",
        description: "A fast melee attacker with more staying power than a bark ripper. Send it through gaps before the defenders can shift their fire.",
        tier: 1,
        cost: 4,
        resin: 0,
        breeding: 1,
        stats: stats(64., 10., 0.05, 76.),
        boss: stats(110., 16., 0.2, 88.16),
        speed: 137.,
        interval: 1.1,
        ability: Trait::Ground,
    },
    Brood {
        name: "Gallowhorn",
        description: "A heavily armored beetle that deals strong blows up close. Put it at the front so lighter brood can follow.",
        tier: 2,
        cost: 12,
        resin: 3,
        breeding: 4,
        stats: stats(182., 28., 0.36, 92.),
        boss: stats(270., 42., 0.51, 106.72),
        speed: 78.,
        interval: 1.25,
        ability: Trait::Ground,
    },
    Brood {
        name: "Cinder lance",
        description: "A fast flier that volleys needles from range. It prioritizes nearby watchtowers and briefly slows the crew's firing.",
        tier: 2,
        cost: 11,
        resin: 2,
        breeding: 3,
        stats: stats(76., 16., 0.03, 75.),
        boss: stats(110., 23., 0.18, 87.),
        speed: 170.,
        interval: 1.16,
        ability: Trait::Winged,
    },
    Brood {
        name: "Bile drinker",
        description: "Spits venom at defenders from a distance. Send tougher brood ahead to draw fire while it attacks from behind them.",
        tier: 3,
        cost: 13,
        resin: 1,
        breeding: 3,
        stats: stats(155., 25., 0.13, 84.),
        boss: stats(205., 36., 0.28, 97.44),
        speed: 92.,
        interval: 1.52,
        ability: Trait::Venom,
    },
    Brood {
        name: "Undermaw",
        description: "Tunnels under moats and outer fences. Up to three nearby light ground brood from the same wave and approach can follow it on its first group crossing.",
        tier: 3,
        cost: 16,
        resin: 3,
        breeding: 4,
        stats: stats(250., 33., 0.35, 76.),
        boss: stats(335., 48., 0.50, 88.16),
        speed: 69.,
        interval: 1.26,
        ability: Trait::Burrow,
    },
    Brood {
        name: "Ditchvault",
        description: "Leaps over moats and stakes to close the distance quickly. Use it to keep pressure on a defended approach.",
        tier: 4,
        cost: 15,
        resin: 2,
        breeding: 3,
        stats: stats(230., 32., 0.12, 87.),
        boss: stats(295., 44., 0.27, 100.92),
        speed: 154.,
        interval: 0.85,
        ability: Trait::Leap,
    },
    Brood {
        name: "Hooktail",
        description: "An armored melee attacker that delivers heavy, frequent blows. Send it where you need to break through a tough barrier.",
        tier: 4,
        cost: 22,
        resin: 5,
        breeding: 5,
        stats: stats(365., 60., 0.42, 109.),
        boss: stats(460., 85., 0.57, 126.44),
        speed: 95.,
        interval: 1.02,
        ability: Trait::Ground,
    },
    Brood {
        name: "Iron bastion",
        description: "Unfolds its shell to shield up to four ground brood following behind it from the same wave and approach. Sheltered brood match its pace and are protected from frontal shots and blasts. Rear attacks and ground traps bypass the shell.",
        tier: 5,
        cost: 28,
        resin: 8,
        breeding: 7,
        stats: stats(850., 110., 0.62, 122.),
        boss: stats(1040., 155., 0.77, 141.52),
        speed: 53.,
        interval: 1.55,
        ability: Trait::Carapace,
    },
    Brood {
        name: "Hatchmother",
        description: "Releases six grit gnawers when it dies. Send it with the front line so the gnawers emerge close to the defenses.",
        tier: 5,
        cost: 24,
        resin: 4,
        breeding: 6,
        stats: stats(460., 57., 0.19, 114.),
        boss: stats(560., 79., 0.34, 132.24),
        speed: 115.,
        interval: 0.98,
        ability: Trait::Split,
    },
    Brood {
        name: "War chanter",
        description: "Speeds up nearby brood as they advance. Send it with heavier creatures to help them close the distance.",
        tier: 6,
        cost: 21,
        resin: 4,
        breeding: 5,
        stats: stats(710., 72., 0.25, 96.),
        boss: stats(970., 100., 0.4, 111.36),
        speed: 101.,
        interval: 1.23,
        ability: Trait::Rally,
    },
    Brood {
        name: "Pike darter",
        description: "Banks from side to side to evade incoming shots on approach, then steadies itself to dive-bomb soldiers.",
        tier: 6,
        cost: 26,
        resin: 6,
        breeding: 6,
        stats: stats(420., 165., 0.14, 105.),
        boss: stats(590., 230., 0.29, 121.8),
        speed: 208.,
        interval: 1.85,
        ability: Trait::Dive,
    },
    Brood {
        name: "Gravecoil",
        description: "Tunnels under moats and attacks outer fences. Its armor and quick strikes help it break through defended fence lines.",
        tier: 7,
        cost: 35,
        resin: 9,
        breeding: 8,
        stats: stats(1250., 150., 0.50, 106.),
        boss: stats(1660., 210., 0.65, 118.),
        speed: 138.,
        interval: 0.91,
        ability: Trait::MoatBurrow,
    },
    Brood {
        name: "Mortarback",
        description: "Lobs acid from long range. Acid coats walls, outer fences, and field barriers for a few seconds, making melee strikes deal more damage to them.",
        tier: 8,
        cost: 42,
        resin: 12,
        breeding: 10,
        stats: stats(1780., 225., 0.55, 124.),
        boss: stats(2300., 315., 0.70, 143.84),
        speed: 81.,
        interval: 1.58,
        ability: Trait::Mortar,
    },
    Brood {
        name: "Ash shroud",
        description: "Carries three cinder lances over the wall. If shot down early, it releases them injured. It also sheds scales into a searchlight beam to shorten its reach.",
        tier: 9,
        cost: 44,
        resin: 13,
        breeding: 11,
        stats: stats(1940., 210., 0.26, 141.),
        boss: stats(2600., 285., 0.41, 163.56),
        speed: 142.,
        interval: 1.15,
        ability: Trait::Winged,
    },
    Brood {
        name: "Crown tarantula",
        description: "A siege brute that speeds up, protects, and strengthens nearby brood. It fires a web over groups of soldiers, then reels them in and devours them.",
        tier: 10,
        cost: 65,
        resin: 20,
        breeding: 15,
        stats: stats(5600., 470., 0.55, 240.),
        boss: stats(20000., 1520., 0.78, 348.),
        speed: 86.,
        interval: 1.34,
        ability: Trait::Queen,
    },
    Brood {
        name: "Grit gnawer",
        description: "A tiny, unarmored attacker best used in numbers. Send it alongside tougher brood to distract ground defenses.",
        tier: 1,
        cost: 1,
        resin: 0,
        breeding: 1,
        stats: stats(6., 0.72, 0., 27.),
        boss: stats(10., 1.1, 0.15, 31.32),
        speed: 110.,
        interval: 1.12,
        ability: Trait::Ground,
    },
    Brood {
        name: "Vein awl",
        description: "A quick, fragile attacker that reaches openings ahead of most ground brood. Use it where heavier units have already drawn the defenders' fire.",
        tier: 2,
        cost: 2,
        resin: 0,
        breeding: 1,
        stats: stats(12., 1.6, 0., 34.),
        boss: stats(16., 2.2, 0.15, 39.44),
        speed: 146.,
        interval: 1.03,
        ability: Trait::Ground,
    },
    Brood {
        name: "Mire husk",
        description: "A small melee creature with a tough shell for its size. Use it to reinforce a swarm that needs more staying power.",
        tier: 3,
        cost: 4,
        resin: 1,
        breeding: 1,
        stats: stats(60., 10., 0.15, 60.),
        boss: stats(82., 14., 0.3, 69.6),
        speed: 93.,
        interval: 1.18,
        ability: Trait::Ground,
    },
    Brood {
        name: "Flintwing",
        description: "An armored beetle that flies over the wall and dives on garrison troops. Its thick shell helps it withstand sustained fire on the approach.",
        tier: 7,
        cost: 30,
        resin: 8,
        breeding: 7,
        stats: stats(520., 105., 0.34, 112.),
        boss: stats(690., 150., 0.49, 129.),
        speed: 116.,
        interval: 1.6,
        ability: Trait::Dive,
    },
];

// Version 27 appended these six brood to the save arrays in this order.
const LEGACY_BROOD_RECIPIENTS: [Kind; 6] = [
    Kind::DiveDragonfly,
    Kind::LanternMoth,
    Kind::RootGrub,
    Kind::FireWasp,
    Kind::Bombardier,
    Kind::LanternMoth,
];
const LEGACY_BROOD_SLOT_START: usize = Kind::MossWeevil as usize + 1;
const LEGACY_BROOD_SLOT_END: usize = LEGACY_BROOD_SLOT_START + LEGACY_BROOD_RECIPIENTS.len();
const SAVED_BROOD_SLOTS: usize = BROODS.len() + LEGACY_BROOD_RECIPIENTS.len();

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
        Self::Flintwing,
    ];

    pub(crate) const fn brood_index(self) -> usize {
        self as usize
    }

    pub(crate) const fn brood(self) -> &'static Brood {
        &BROODS[self.brood_index()]
    }

    pub(crate) const fn breeding_cost(self) -> usize {
        self.brood().breeding as usize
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

    pub(crate) const fn brood_path(self) -> BroodPath {
        match self {
            Self::FireWasp | Self::DiveDragonfly | Self::LanternMoth | Self::Flintwing => {
                BroodPath::Air
            }
            Self::StagBeetle
            | Self::RootGrub
            | Self::RedScorpion
            | Self::RhinoBeetle
            | Self::SlateCentipede
            | Self::Bombardier
            | Self::CrownTarantula => BroodPath::Armor,
            _ => BroodPath::Swarm,
        }
    }

    pub(crate) fn ability(self) -> Trait {
        self.brood().ability
    }

    pub(crate) fn special_abilities(self) -> &'static [Trait] {
        match self {
            Self::FireWasp => &[Trait::Needles],
            Self::RootGrub => &[Trait::Passage],
            Self::DiveDragonfly => &[Trait::Bank],
            Self::Bombardier => &[Trait::Etch],
            Self::LanternMoth => &[Trait::Transport, Trait::Dust],
            Self::CrownTarantula => &[Trait::Web],
            _ => &[],
        }
    }

    pub(crate) fn has_special_ability(self, ability: Trait) -> bool {
        self.special_abilities().contains(&ability)
    }

    pub(crate) fn burrows(self) -> bool {
        matches!(self.ability(), Trait::Burrow | Trait::MoatBurrow)
    }

    pub(crate) fn flies(self) -> bool {
        self.brood_path() == BroodPath::Air
    }

    pub(crate) fn spits(self) -> bool {
        matches!(self.ability(), Trait::Venom | Trait::Mortar)
            || self.has_special_ability(Trait::Needles)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BroodPath {
    Swarm,
    Air,
    Armor,
}

impl BroodPath {
    pub(crate) const ALL: [Self; 3] = [Self::Swarm, Self::Air, Self::Armor];
    pub(crate) const NAMES: [&str; 3] = ["Swarm", "Air", "Armor"];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Hatch {
    pub kind: Kind,
    pub approach: Approach,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum BarrierTactic {
    #[default]
    Detour,
    Break,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Order {
    Assign {
        chamber: usize,
        workers: u32,
    },
    Research(Evolution),
    Evolve(Kind),
    AddBrood(Hatch, u32),
    RemoveBrood(Kind, u32),
    Redirect(Approach),
    Surge,
    Rally,
    Ferment,
    UndoBroodPurchases,
    BarrierTactic(BarrierTactic),
    ChangeWave(AssaultPhase, WaveSettings),
    MoveBrood {
        kind: Kind,
        from: AssaultPhase,
        to: AssaultPhase,
        count: usize,
    },
    ResetAssault,
    Scavenge(ScavengeRoute),
    Discover(OrderCategory),
    SetWaveBrood {
        kind: Kind,
        phase: AssaultPhase,
        count: usize,
    },
    SetHatcheryEggs(u32),
    HatchWorker,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WorkerRole {
    Biomass,
    Resin,
    Queen,
    Evolution,
    Essence,
}

impl WorkerRole {
    pub(crate) const ALL: [Self; 5] = [
        Self::Biomass,
        Self::Resin,
        Self::Queen,
        Self::Evolution,
        Self::Essence,
    ];
    pub(crate) const FORAGERS: [Self; 3] = [Self::Biomass, Self::Resin, Self::Essence];
    pub(crate) const SPECIALISTS: [Self; 4] =
        [Self::Biomass, Self::Resin, Self::Essence, Self::Evolution];
}

#[derive(Serialize, Deserialize)]
struct BroodPurchase {
    hatch: Hatch,
    paid: [u32; 2],
    #[serde(default)]
    breeding: u32,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Hive {
    #[serde(deserialize_with = "deserialize_resources")]
    pub resources: [u32; 3],
    // Keep nest upgrades earned in existing games.
    pub nests: u32,
    // Keep the former queen assignment slot for save compatibility.
    #[serde(deserialize_with = "deserialize_growing_array")]
    workers: [u32; WorkerRole::ALL.len()],
    #[serde(default)]
    population: u32,
    #[serde(default, rename = "research_points", skip_serializing)]
    legacy_research_points: u32,
    #[serde(default = "starting_evolution_points")]
    evolution_points: u32,
    #[serde(default)]
    essence_gathered: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) scavenging: Option<ScavengeDeparture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_scavenge: Option<ScavengeReturn>,
    // Older saves unlocked brood by tier. Keep any hatchery access those players earned.
    #[serde(default, alias = "tier")]
    legacy_tier: u32,
    #[serde(default)]
    legacy_unlocks: u32,
    #[serde(
        default = "empty_evolution",
        serialize_with = "serialize_array",
        deserialize_with = "deserialize_growing_array"
    )]
    evolution: [bool; Evolution::SLOTS],
    #[serde(default)]
    pub(super) fermented_today: bool,
    // Eggs assigned to the Hatchery are part of this stock until purchases settle at dusk.
    #[serde(default)]
    preserved_eggs: u32,
    #[serde(default)]
    hatchery_eggs: u32,
    #[serde(
        serialize_with = "serialize_brood_array",
        deserialize_with = "deserialize_mutation"
    )]
    pub mutation: [u8; BROODS.len()],
    #[serde(
        default,
        alias = "brood_plan",
        serialize_with = "serialize_brood_array",
        deserialize_with = "deserialize_army"
    )]
    army: [[u32; Approach::ALL.len()]; BROODS.len()],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    purchases: Vec<BroodPurchase>,
    #[serde(default, skip_serializing_if = "AssaultPlan::is_default")]
    assault: AssaultPlan,
    #[serde(default)]
    tactic_progress: TacticProgress,
    #[serde(default, skip_serializing, rename = "previous_assault_directions")]
    legacy_directions: [usize; Approach::ALL.len()],
    #[serde(default, skip_serializing_if = "AssaultMemory::is_empty")]
    pub(crate) memory: AssaultMemory,
    #[serde(default, alias = "queue")]
    pub wave: Vec<Hatch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) assault_schedule: Vec<AssaultHatch>,
    #[serde(default)]
    individual_hatches: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) solo_wave_tier: Option<u32>,
    pub spawned: usize,
    pub next_hatch: f64,
    pub charges: u8,
    pub rally_until: f64,
    #[serde(default)]
    pub barrier_tactic: BarrierTactic,
    pub ready: [bool; 2],
    pub soldier_kills: u32,
}

fn deserialize_resources<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u32; 3], D::Error> {
    struct Resources;

    impl<'de> Visitor<'de> for Resources {
        type Value = [u32; 3];

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("Biomass and Resin balances, with an optional Essence balance")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut entries: A) -> Result<Self::Value, A::Error> {
            let biomass = entries
                .next_element()?
                .ok_or_else(|| de::Error::invalid_length(0, &self))?;
            let resin = entries
                .next_element()?
                .ok_or_else(|| de::Error::invalid_length(1, &self))?;
            let essence = entries.next_element()?.unwrap_or_default();
            Ok([biomass, resin, essence])
        }
    }

    deserializer.deserialize_tuple(3, Resources)
}

// New entries are appended after the saved entries. Shorter arrays keep their existing values.
fn serialize_array<S, T, const N: usize>(values: &[T; N], serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
    T: Serialize,
{
    use serde::ser::SerializeTuple;

    let mut tuple = serializer.serialize_tuple(N)?;
    for value in values {
        tuple.serialize_element(value)?;
    }
    tuple.end()
}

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

fn serialize_brood_array<S, T>(values: &[T; BROODS.len()], serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
    T: Serialize + Copy + Default,
{
    // Keep retired slots reserved on disk so new brood cannot be mistaken for legacy brood.
    let mut saved = [T::default(); SAVED_BROOD_SLOTS];
    let (original, added) = values.split_at(LEGACY_BROOD_SLOT_START);
    saved[..LEGACY_BROOD_SLOT_START].copy_from_slice(original);
    saved[LEGACY_BROOD_SLOT_END..].copy_from_slice(added);
    serialize_array(&saved, serializer)
}

fn deserialize_brood_array<'de, D, T>(
    deserializer: D,
    merge: impl Fn(&mut T, T),
) -> Result<[T; BROODS.len()], D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Copy + Default,
{
    let saved = deserialize_growing_array::<_, T, SAVED_BROOD_SLOTS>(deserializer)?;
    let mut current = [T::default(); BROODS.len()];
    let (original, added) = current.split_at_mut(LEGACY_BROOD_SLOT_START);
    original.copy_from_slice(&saved[..LEGACY_BROOD_SLOT_START]);
    added.copy_from_slice(&saved[LEGACY_BROOD_SLOT_END..]);
    let retired = &saved[LEGACY_BROOD_SLOT_START..LEGACY_BROOD_SLOT_END];
    for (kind, &entry) in LEGACY_BROOD_RECIPIENTS.into_iter().zip(retired) {
        merge(&mut current[kind.brood_index()], entry);
    }
    Ok(current)
}

fn deserialize_mutation<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<[u8; BROODS.len()], D::Error> {
    deserialize_brood_array(deserializer, |level: &mut u8, legacy| {
        *level = (*level).max(legacy)
    })
}

fn deserialize_army<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<[[u32; Approach::ALL.len()]; BROODS.len()], D::Error> {
    deserialize_brood_array(
        deserializer,
        |counts: &mut [u32; Approach::ALL.len()], legacy| {
            for (count, old) in counts.iter_mut().zip(legacy) {
                *count = count.saturating_add(old);
            }
        },
    )
}

fn starting_evolution_points() -> u32 {
    8
}

fn empty_evolution() -> [bool; Evolution::SLOTS] {
    [false; Evolution::SLOTS]
}

impl Default for Hive {
    fn default() -> Self {
        Self {
            resources: [60, 25, 8],
            nests: 2,
            workers: [3, 2, 0, 1, 1],
            population: 8,
            legacy_research_points: 0,
            evolution_points: starting_evolution_points(),
            essence_gathered: 0,
            scavenging: None,
            last_scavenge: None,
            legacy_tier: 0,
            legacy_unlocks: 0,
            evolution: empty_evolution(),
            fermented_today: false,
            preserved_eggs: 0,
            hatchery_eggs: 0,
            mutation: [1; BROODS.len()],
            army: Default::default(),
            purchases: Vec::new(),
            assault: AssaultPlan::default(),
            tactic_progress: TacticProgress::default(),
            legacy_directions: Default::default(),
            memory: AssaultMemory::default(),
            wave: Vec::new(),
            assault_schedule: Vec::new(),
            individual_hatches: false,
            solo_wave_tier: None,
            spawned: 0,
            next_hatch: 0.,
            charges: 0,
            rally_until: 0.,
            barrier_tactic: BarrierTactic::default(),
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
        self.evolution_points = self.evolution_points.saturating_add(RESOURCE_BONUS);
        self.population = self.population.saturating_add(3);
        if full_bonuses {
            for project in Evolution::ALL {
                self.evolution[project as usize] = true;
            }
            self.essence_gathered = self.essence_gathered.saturating_add(RESOURCE_BONUS);
            self.unlock_all_orders();
        }
    }

    pub(crate) fn grant_brood(&mut self, count_per_kind: u32) {
        for kind in Kind::HIVE {
            for _ in 0..count_per_kind {
                let approach = self.hatch_for_purchase(kind).approach;
                let count = &mut self.army[kind.brood_index()][approach as usize];
                *count = count.saturating_add(1);
            }
        }
    }

    pub(crate) fn worker_production(&self, role: WorkerRole) -> u32 {
        let researched = |project| u32::from(self.researched(project));
        let per_worker = match role {
            WorkerRole::Biomass => {
                10 + 6 * researched(ScavengerCastes) + 5 * researched(LarderChambers)
            }
            WorkerRole::Resin => 6 + 2 * researched(ResinForaging) + 2 * researched(ResinChannels),
            WorkerRole::Queen => 1 + researched(QueenAttendants) + researched(RoyalNurses),
            WorkerRole::Evolution => 2 + researched(EggStudies),
            WorkerRole::Essence => 2 + researched(EssenceForaging),
        };
        self.assigned(role).saturating_mul(per_worker)
    }

    pub(crate) fn income(&self) -> [u32; 3] {
        WorkerRole::FORAGERS.map(|role| self.worker_production(role))
    }

    pub(crate) fn evolution_income(&self) -> u32 {
        self.worker_production(WorkerRole::Evolution)
    }

    pub(crate) fn evolution_points(&self) -> u32 {
        self.evolution_points
    }

    pub(crate) fn essence(&self) -> u32 {
        self.resources[2]
    }

    pub(crate) fn restore_legacy_essence(&mut self, had_essence_foragers: bool) {
        if had_essence_foragers {
            self.workers[WorkerRole::Essence as usize] =
                std::mem::take(&mut self.workers[WorkerRole::Queen as usize]);
        }
        self.resources[2] = self.resources[2].saturating_add(self.legacy_research_points);
        self.legacy_research_points = 0;
    }

    pub(crate) fn assigned(&self, role: WorkerRole) -> u32 {
        if matches!(role, WorkerRole::Queen) {
            WorkerRole::SPECIALISTS
                .into_iter()
                .fold(self.population, |remaining, specialist| {
                    remaining.saturating_sub(self.workers[specialist as usize])
                })
        } else {
            self.workers[role as usize]
        }
    }

    pub(crate) fn population(&self) -> u32 {
        self.population
    }

    pub(crate) fn worker_growth(&self) -> u32 {
        self.worker_production(WorkerRole::Queen)
    }

    pub(crate) fn worker_limit(&self, role: WorkerRole) -> u32 {
        self.assigned(role) + self.assigned(WorkerRole::Queen)
    }

    pub(crate) const EGG_LIMIT: u32 = 6;
    pub(crate) const EGGS_PER_WORKER: u32 = 3;

    pub(crate) fn stored_eggs(&self) -> u32 {
        self.preserved_eggs - self.hatchery_eggs
    }

    pub(crate) fn eggs_at_dusk(&self) -> u32 {
        if self.researched(FermentationChamber) {
            (self.stored_eggs() + self.breeding_remaining()).min(Self::EGG_LIMIT)
        } else {
            0
        }
    }

    pub(crate) fn hatchery_eggs(&self) -> u32 {
        self.hatchery_eggs
    }

    pub(crate) fn hatchery_egg_range(&self) -> std::ops::RangeInclusive<u32> {
        // Only a refund can release eggs already used to buy brood.
        self.breeding_used()
            .saturating_sub(self.daily_breeding_capacity())..=self.preserved_eggs
    }

    pub(crate) fn can_hatch_worker(&self) -> bool {
        self.researched(FermentationChamber)
            && self.stored_eggs() >= Self::EGGS_PER_WORKER
            && self.population < u32::MAX
    }

    pub(crate) fn daily_breeding_capacity(&self) -> u32 {
        let expansions = u32::from(self.researched(NurseryExpansion))
            + u32::from(self.researched(DeepNurseries));
        10 + self.nests.saturating_sub(2).min(5) * 3
            + expansions * 4
            + u32::from(self.researched(IncubationBeds)) * 3
    }

    pub(crate) fn breeding_capacity(&self) -> u32 {
        self.daily_breeding_capacity() + self.hatchery_eggs
    }

    pub(crate) fn breeding_used(&self) -> u32 {
        self.purchases
            .iter()
            .map(|purchase| purchase.breeding)
            .sum()
    }

    pub(crate) fn breeding_remaining(&self) -> u32 {
        self.breeding_capacity()
            .saturating_sub(self.breeding_used())
    }

    pub(crate) fn hatch_price(&self, kind: Kind) -> [u32; 2] {
        let brood = kind.brood();
        [
            brood
                .cost
                .saturating_sub(u32::from(self.researched(BroodProvisions)))
                .max(1),
            brood.resin,
        ]
    }

    pub(crate) fn army_size(&self) -> usize {
        Kind::HIVE
            .into_iter()
            .map(|kind| self.army_kind(kind))
            .sum()
    }

    pub(crate) fn army_kind(&self, kind: Kind) -> usize {
        self.army[kind.brood_index()]
            .iter()
            .map(|&count| count as usize)
            .sum()
    }

    pub(crate) fn army_at(&self, hatch: Hatch) -> usize {
        self.army[hatch.kind.brood_index()][hatch.approach as usize] as usize
    }

    pub(crate) fn refundable_brood(&self, kind: Kind) -> u32 {
        self.purchases
            .iter()
            .filter(|purchase| purchase.hatch.kind == kind)
            .count() as u32
    }

    pub(crate) fn hatch_for_purchase(&self, kind: Kind) -> Hatch {
        let approach = Approach::ALL
            .into_iter()
            .min_by_key(|&approach| {
                Kind::HIVE
                    .into_iter()
                    .map(|kind| self.army_at(Hatch { kind, approach }) * kind.breeding_cost())
                    .sum::<usize>()
            })
            .unwrap_or(Approach::North);
        Hatch { kind, approach }
    }

    pub(crate) fn affordable_brood(&self, kind: Kind) -> u32 {
        if self.unlock_requirement(kind).is_some() {
            return 0;
        }
        let [biomass, resin] = self.hatch_price(kind);
        let mut count = self.breeding_remaining() / kind.brood().breeding;
        count = count.min(self.resources[0] / biomass);
        if let Some(resin_limit) = self.resources[1].checked_div(resin) {
            count = count.min(resin_limit);
        }
        count
    }

    fn add_brood(&mut self, mut hatch: Hatch, count: u32) -> bool {
        let count = count.min(self.affordable_brood(hatch.kind));
        let paid = self.hatch_price(hatch.kind);
        let breeding = hatch.kind.brood().breeding;
        for index in 0..count {
            if index > 0 {
                hatch = self.hatch_for_purchase(hatch.kind);
            }
            self.army[hatch.kind.brood_index()][hatch.approach as usize] += 1;
            self.purchases.push(BroodPurchase {
                hatch,
                paid,
                breeding,
            });
        }
        for (resource, cost) in self.resources.iter_mut().zip(paid) {
            *resource -= count * cost;
        }
        count > 0
    }

    fn remove_brood(&mut self, kind: Kind, count: u32) -> bool {
        let mut removed = 0;
        while removed < count
            && let Some(index) = self
                .purchases
                .iter()
                .rposition(|purchase| purchase.hatch.kind == kind)
        {
            let purchase = self.purchases.remove(index);
            self.refund_purchase(purchase);
            removed += 1;
        }
        removed > 0
    }

    pub(crate) fn hatch_size(&self, kind: Kind) -> usize {
        if self.individual_hatches {
            1
        } else {
            kind.hatch_count()
        }
    }

    fn army_wave(&self) -> Vec<Hatch> {
        let mut wave = Vec::new();
        let mut remaining = self.army;
        loop {
            let before = wave.len();
            // Give each species a slot before repeating it, even across multiple approaches.
            for (kind, counts) in Kind::HIVE.into_iter().zip(&mut remaining) {
                if let Some((direction, count)) = counts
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
                }
            }
            if wave.len() == before {
                break;
            }
        }
        wave
    }

    fn refund_purchase(&mut self, purchase: BroodPurchase) {
        let hatch = purchase.hatch;
        self.army[hatch.kind.brood_index()][hatch.approach as usize] -= 1;
        self.refund_deployment_brood(hatch.kind);
        for (resource, paid) in self.resources.iter_mut().zip(purchase.paid) {
            *resource = resource.saturating_add(paid);
        }
    }

    pub(crate) fn apply(&mut self, order: Order, night: bool, time: f64) -> bool {
        let changed = match order {
            Order::Assign { chamber, workers }
                if !night
                    && let Some(&role) = WorkerRole::ALL.get(chamber)
                    && !matches!(role, WorkerRole::Queen)
                    && workers != self.assigned(role)
                    && workers <= self.worker_limit(role) =>
            {
                self.workers[chamber] = workers;
                true
            }
            Order::Research(project) if !night && self.evolution_blocker(project).is_none() => {
                let spec = project.spec();
                self.resources[2] -= spec.essence;
                self.evolution_points -= spec.points;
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
            Order::SetHatcheryEggs(count)
                if !night
                    && self.researched(FermentationChamber)
                    && count != self.hatchery_eggs
                    && self.hatchery_egg_range().contains(&count) =>
            {
                self.hatchery_eggs = count;
                true
            }
            Order::HatchWorker if !night && self.can_hatch_worker() => {
                self.preserved_eggs -= Self::EGGS_PER_WORKER;
                self.population += 1;
                true
            }
            Order::AddBrood(hatch, count) if !night => self.add_brood(hatch, count),
            Order::RemoveBrood(kind, count) if !night => self.remove_brood(kind, count),
            Order::UndoBroodPurchases if !night && !self.purchases.is_empty() => {
                for purchase in std::mem::take(&mut self.purchases) {
                    self.refund_purchase(purchase);
                }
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
            Order::Surge if night && self.can_surge(time) => {
                self.surge(time);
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
            Order::BarrierTactic(tactic) if tactic != self.barrier_tactic => {
                self.barrier_tactic = tactic;
                true
            }
            Order::ChangeWave(phase, settings) if !night => self.change_wave(phase, settings),
            Order::MoveBrood {
                kind,
                from,
                to,
                count,
            } if !night => self.move_brood(kind, from, to, count),
            Order::SetWaveBrood { kind, phase, count } if !night => {
                self.set_wave_brood(kind, phase, count)
            }
            Order::ResetAssault if !night => self.reset_assault(),
            Order::Discover(category) if !night => self.discover(category),
            _ => false,
        };
        if changed && !night {
            self.ready[Side::Hive.index()] = false;
        }
        changed
    }

    pub(crate) fn begin_night(&mut self) {
        self.preserved_eggs = self.eggs_at_dusk();
        self.hatchery_eggs = 0;
        self.purchases.clear();
        let (wave, schedule) = self.schedule_assault();
        self.start_wave(wave, 2 + u8::from(self.researched(HatcheryTunnels)), true);
        if let Some(first) = schedule.first() {
            self.next_hatch = first.time;
        }
        self.assault_schedule = schedule;
    }

    fn start_wave(&mut self, wave: Vec<Hatch>, charges: u8, individual_hatches: bool) {
        self.wave = wave;
        self.assault_schedule.clear();
        self.individual_hatches = individual_hatches;
        self.solo_wave_tier = None;
        self.ready = [false; 2];
        self.charges = charges;
        self.spawned = 0;
        self.next_hatch = Self::FIRST_HATCH;
        self.rally_until = 0.;
    }

    pub(crate) fn restore_legacy_hatch_queue(&mut self, day: bool) {
        for hatch in &self.wave {
            self.army[hatch.kind.brood_index()][hatch.approach as usize] += 1;
        }
        if day {
            self.wave.clear();
        }
    }

    pub(crate) fn restore_legacy_brood_counts(&mut self) {
        for (kind, counts) in Kind::HIVE.into_iter().zip(&mut self.army) {
            for count in counts {
                *count *= kind.hatch_count() as u32;
            }
        }
        self.purchases = std::mem::take(&mut self.purchases)
            .into_iter()
            .flat_map(|purchase| {
                let kind = purchase.hatch.kind;
                let count = kind.hatch_count() as u32;
                let breeding = if count > 1 { 2 } else { kind.brood().breeding };
                (0..count).map(move |index| {
                    // Spread the original charge across the brood, keeping the total exact.
                    let share = |total| total / count + u32::from(index >= count - total % count);
                    BroodPurchase {
                        hatch: purchase.hatch,
                        paid: purchase.paid.map(share),
                        breeding: share(breeding),
                    }
                })
            })
            .collect();
    }

    pub(crate) fn dawn(&mut self) {
        self.population = self.population.saturating_add(self.worker_growth());
        self.evolution_points = self
            .evolution_points
            .saturating_add(self.evolution_income());
        let income = self.income();
        self.essence_gathered = self.essence_gathered.saturating_add(income[2]);
        for (resource, income) in self.resources.iter_mut().zip(income) {
            *resource = resource.saturating_add(income);
        }
        self.end_wave();
    }

    pub(crate) fn end_wave(&mut self) {
        self.memory = self.memory_after(
            self.wave
                .iter()
                .zip(&self.assault_schedule)
                .take(self.spawned)
                .map(|(hatch, slot)| (slot.phase, *hatch)),
        );
        self.fermented_today = false;
        self.wave.clear();
        self.assault_schedule.clear();
        self.solo_wave_tier = None;
        self.spawned = 0;
    }
}

#[cfg(test)]
#[test]
fn legacy_hive_roster_loads_with_room_for_new_species() {
    let mut hive = Hive::default();
    hive.mutation[0] = 4;
    hive.army[0][Approach::West as usize] = 2;
    let assert_roster = |loaded: Hive| {
        assert_eq!(loaded.mutation_level(Kind::WoodAnt), 4);
        assert_eq!(
            loaded.army_at(Hatch {
                kind: Kind::WoodAnt,
                approach: Approach::West
            }),
            2
        );
        for kind in [Kind::DustMite, Kind::NeedleThrips, Kind::MossWeevil] {
            assert_eq!(loaded.mutation_level(kind), 1);
            assert_eq!(loaded.army_kind(kind), 0);
        }
    };

    let current_mutations = ron::to_string(&hive.mutation).unwrap();
    let current_plan = ron::to_string(&hive.army).unwrap();
    let legacy_mutations: [u8; 16] = hive.mutation[..16].try_into().unwrap();
    let legacy_plan: [[u32; 4]; 16] = hive.army[..16].try_into().unwrap();
    let legacy_ron = ron::to_string(&hive)
        .unwrap()
        .replace(
            &current_mutations,
            &ron::to_string(&legacy_mutations).unwrap(),
        )
        .replace(
            &format!("army:{current_plan}"),
            &format!("brood_plan:{}", ron::to_string(&legacy_plan).unwrap()),
        );
    assert_roster(ron::from_str(&legacy_ron).unwrap());

    use ciborium::value::Value;
    let mut legacy_binary = Value::serialized(&hive).unwrap();
    for (field, entries) in legacy_binary.as_map_mut().unwrap() {
        if matches!(field.as_text(), Some("mutation" | "army")) {
            entries.as_array_mut().unwrap().truncate(16);
        }
        if field.as_text() == Some("army") {
            *field = Value::Text("brood_plan".into());
        }
    }
    assert_roster(legacy_binary.deserialized().unwrap());
}

#[test]
fn legacy_hive_research_and_workers_load_in_both_save_formats() {
    let mut hive = Hive {
        workers: [4, 2, 2, 0, 0],
        ..Default::default()
    };
    hive.evolution[ScavengerCastes as usize] = true;
    let assert_legacy = |mut loaded: Hive| {
        loaded.restore_legacy_essence(true);
        assert_eq!(loaded.workers, [4, 2, 0, 0, 2]);
        assert_eq!(loaded.resources, [60, 25, 16]);
        assert!(loaded.researched(ScavengerCastes));
        assert!(!loaded.researched(EggStudies));
    };

    let mut legacy = ron::to_string(&hive).unwrap();
    let evolution: [bool; 12] = hive.evolution[..12].try_into().unwrap();
    let start = legacy.find("evolution:").unwrap() + "evolution:".len();
    let end = legacy[start..].find(')').unwrap() + start + 1;
    legacy.replace_range(start..end, &ron::to_string(&evolution).unwrap());
    let legacy = legacy
        .replace("resources:(60,25,8)", "resources:(60,25,16)")
        .replace("workers:(4,2,2,0,0)", "workers:(4,2,2)");
    assert_legacy(ron::from_str(&legacy).unwrap());

    let mut binary = ciborium::value::Value::serialized(&hive).unwrap();
    let fields = binary.as_map_mut().unwrap();
    for (field, entries) in fields {
        match field.as_text() {
            Some("evolution") => entries.as_array_mut().unwrap().truncate(12),
            Some("resources") => entries.as_array_mut().unwrap()[2] = 16u32.into(),
            Some("workers") => entries.as_array_mut().unwrap().truncate(3),
            _ => {}
        }
    }
    assert_legacy(binary.deserialized().unwrap());
}

#[test]
fn fermentation_preserves_only_unused_capacity_after_research() {
    let mut hive = Hive::default();
    for _ in 0..2 {
        hive.begin_night();
        hive.dawn();
    }
    assert_eq!(hive.stored_eggs(), 0);
    for order in [
        Order::Ferment,
        Order::SetHatcheryEggs(1),
        Order::HatchWorker,
    ] {
        assert!(!hive.apply(order, false, 0.));
    }
    for project in [EggStudies, ScavengerCastes, FermentationChamber] {
        assert!(hive.apply(Order::Research(project), false, 0.));
    }
    let ant = hive.hatch_for_purchase(Kind::WoodAnt);
    assert!(hive.apply(Order::AddBrood(ant, 7), false, 0.));
    assert_eq!((hive.stored_eggs(), hive.eggs_at_dusk()), (0, 3));
    hive.begin_night();
    assert_eq!(hive.stored_eggs(), 3);
    assert!(!hive.apply(Order::SetHatcheryEggs(1), true, 0.));
    assert!(!hive.apply(Order::HatchWorker, true, 0.));
    hive.dawn();
    assert!(!hive.apply(Order::SetHatcheryEggs(4), false, 0.));
    assert!(hive.apply(Order::SetHatcheryEggs(3), false, 0.));
    assert_eq!(hive.breeding_remaining(), 13);
    assert_eq!(hive.stored_eggs(), 0);
    assert!(hive.apply(Order::AddBrood(ant, 12), false, 0.));
    assert!(!hive.apply(Order::SetHatcheryEggs(1), false, 0.));
    assert!(hive.apply(Order::SetHatcheryEggs(2), false, 0.));
    assert_eq!(hive.eggs_at_dusk(), 1);
    assert!(!hive.apply(Order::HatchWorker, false, 0.));
    assert!(hive.apply(Order::RemoveBrood(Kind::WoodAnt, 1), false, 0.));
    assert!(hive.apply(Order::SetHatcheryEggs(1), false, 0.));
    hive.begin_night();
    hive.dawn();
    assert_eq!((hive.stored_eggs(), hive.breeding_remaining()), (2, 10));
    hive.begin_night();
    hive.dawn();
    assert_eq!(hive.stored_eggs(), Hive::EGG_LIMIT);
    let workers = hive.population();
    let attendants = hive.assigned(WorkerRole::Queen);
    hive.ready = [true; 2];
    assert!(hive.apply(Order::HatchWorker, false, 0.));
    assert_eq!(hive.ready, [true, false]);
    assert_eq!(hive.population(), workers + 1);
    assert_eq!(hive.assigned(WorkerRole::Queen), attendants + 1);
    assert_eq!(hive.stored_eggs(), 3);
}

#[test]
fn hive_worker_production_scales_from_zero_at_dawn() {
    for (projects, rates) in [
        (&[][..], [10, 6, 1, 2, 2]),
        (
            &[
                ScavengerCastes,
                LarderChambers,
                ResinForaging,
                ResinChannels,
                EssenceForaging,
                QueenAttendants,
                RoyalNurses,
                EggStudies,
            ][..],
            [21, 10, 3, 3, 3],
        ),
    ] {
        for count in 0..=3 {
            let mut hive = Hive {
                workers: [0; WorkerRole::ALL.len()],
                population: 12,
                ..Default::default()
            };
            for &project in projects {
                hive.evolution[project as usize] = true;
            }
            for role in WorkerRole::SPECIALISTS {
                let assign = Order::Assign {
                    chamber: role as usize,
                    workers: count,
                };
                assert_eq!(hive.apply(assign, false, 0.), count > 0);
            }
            let attendants = 12 - 4 * count;
            let [biomass, resin, _, study, forage] = rates.map(|rate| rate * count);
            let workers = rates[WorkerRole::Queen as usize] * attendants;
            let income = [biomass, resin, forage];
            assert_eq!(hive.income(), income);
            assert_eq!(hive.evolution_income(), study);
            assert_eq!(hive.assigned(WorkerRole::Queen), attendants);
            assert_eq!(hive.worker_growth(), workers);

            let stored = hive.resources;
            let points = hive.evolution_points();
            let population = hive.population();
            hive.dawn();
            assert_eq!(
                hive.resources,
                std::array::from_fn(|i| stored[i] + income[i])
            );
            assert_eq!(hive.evolution_points(), points + study);
            assert_eq!(hive.population(), population + workers);
            assert_eq!(hive.assigned(WorkerRole::Queen), attendants + workers);
        }
    }
}

#[test]
fn dawn_funds_research_and_late_upgrades_require_earlier_tiers() {
    let mut hive = Hive {
        evolution_points: 0,
        ..Default::default()
    };
    hive.resources[2] = 0;
    let study = |workers| Order::Assign {
        chamber: WorkerRole::Evolution as usize,
        workers,
    };
    assert!(!hive.apply(study(3), false, 0.));
    assert!(!hive.apply(
        Order::Assign {
            chamber: WorkerRole::Queen as usize,
            workers: 0,
        },
        false,
        0.,
    ));
    assert_eq!(
        hive.evolution_blocker(ChitinBrood),
        Some(EvolutionBlocker::Resources {
            essence: 3,
            points: 3
        })
    );
    assert!(!hive.apply(Order::Research(ChitinBrood), false, 0.));

    hive.dawn();
    assert_eq!(hive.essence(), 2);
    assert_eq!(hive.evolution_points(), 2);
    assert_eq!(hive.population(), 9);
    assert_eq!(hive.assigned(WorkerRole::Queen), 2);
    assert!(!hive.apply(study(2), true, 0.));
    assert!(hive.apply(study(2), false, 0.));
    assert_eq!(hive.assigned(WorkerRole::Queen), 1);
    hive.resources[1] = 0;
    hive.resources[2] += 1;
    assert!(!hive.apply(Order::Research(ChitinBrood), false, 0.));
    assert_eq!(hive.essence(), 3);
    hive.evolution_points += 1;
    hive.resources[2] -= 1;
    assert!(!hive.apply(Order::Research(ChitinBrood), false, 0.));
    assert_eq!(hive.evolution_points(), 3);
    hive.resources[2] += 1;
    let [biomass, resin, _] = hive.resources;
    assert!(hive.apply(Order::Research(ChitinBrood), false, 0.));
    assert_eq!(hive.resources, [biomass, resin, 0]);
    assert_eq!(hive.evolution_points(), 0);

    hive.resources[2] = 200;
    hive.evolution_points = 200;
    assert!(!hive.apply(Order::Research(HatcheryTunnels), false, 0.));
    assert!(hive.apply(Order::Research(IncubationBeds), false, 0.));
    assert!(hive.apply(Order::Research(NurseryExpansion), false, 0.));
    assert!(hive.apply(Order::Research(DeepNurseries), false, 0.));
    assert!(hive.apply(Order::Research(EggStudies), false, 0.));
    let before = (hive.essence(), hive.evolution_points());
    assert!(hive.apply(Order::Research(HatcheryTunnels), false, 0.));
    assert_eq!(hive.essence(), before.0 - HatcheryTunnels.spec().essence);
    assert_eq!(
        hive.evolution_points(),
        before.1 - HatcheryTunnels.spec().points
    );
    hive.begin_night();
    assert_eq!(hive.charges, 3);
    let essence = hive.essence();
    let points = hive.evolution_points();
    hive.dawn();
    assert_eq!(hive.essence(), essence + 2);
    assert_eq!(hive.evolution_points(), points + 6);
    assert!(hive.apply(study(0), false, 0.));
    let essence = hive.essence();
    hive.dawn();
    assert_eq!(hive.essence(), essence + 2);
    assert_eq!(hive.evolution_points(), points + 6);
    let chain = [BurrowingBrood, SiegeBrood, GravecoilBrood, RoyalBrood];
    for project in chain.into_iter().skip(1) {
        assert!(!hive.apply(Order::Research(project), false, 0.));
    }
    for project in chain {
        assert!(hive.apply(Order::Research(project), false, 0.));
    }
    for project in [
        LayeredCarapace,
        ReinforcedCarapace,
        SiegePlates,
        BastionBrood,
        MortarBrood,
        CrushingMandibles,
    ] {
        assert!(hive.apply(Order::Research(project), false, 0.));
    }
    let adaptations = hive.adaptations();
    assert_eq!(adaptations.speed(Kind::RhinoBeetle), 1.);
    assert_eq!(adaptations.damage(Kind::RhinoBeetle), 1.12);
    assert_eq!(adaptations.health(Kind::RhinoBeetle), 1.50);
    assert_eq!(adaptations.speed(Kind::FireWasp), 1.);
}
