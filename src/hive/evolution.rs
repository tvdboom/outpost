use serde::{Deserialize, Serialize};

use super::{Hive, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Evolution {
    ChitinBrood,
    SiegeBrood,
    WingedBrood,
    SkyBrood,
    DeepBrood,
    RoyalBrood,
    SpringTendons,
    AdrenalGlands,
    LayeredCarapace,
    ScavengerCastes,
    FermentationChamber,
    NurseryExpansion,
    SiegePlates,
    CrushingMandibles,
    RelentlessSwarm,
    Slipstream,
    RallyPheromones,
    ReinforcedCarapace,
    EfficientFermentation,
    LarderChambers,
    BroodProvisions,
    DeepNurseries,
    ResinChannels,
    EssencePools,
    EssenceVeins,
    IncubationBeds,
    EggStudies,
    HatcheryTunnels,
}

use Evolution::*;

pub(crate) struct EvolutionSpec {
    pub name: &'static str,
    pub effect: &'static str,
    pub image: &'static str,
    pub resin: u32,
    pub points: u32,
    pub prerequisite: Option<Evolution>,
    pub broods: &'static [Kind],
}

impl Evolution {
    pub(crate) const ALL: [Self; 28] = [
        ChitinBrood,
        SiegeBrood,
        WingedBrood,
        SkyBrood,
        DeepBrood,
        RoyalBrood,
        SpringTendons,
        AdrenalGlands,
        LayeredCarapace,
        ScavengerCastes,
        FermentationChamber,
        NurseryExpansion,
        SiegePlates,
        CrushingMandibles,
        RelentlessSwarm,
        Slipstream,
        RallyPheromones,
        ReinforcedCarapace,
        EfficientFermentation,
        LarderChambers,
        BroodProvisions,
        DeepNurseries,
        ResinChannels,
        EssencePools,
        EssenceVeins,
        IncubationBeds,
        EggStudies,
        HatcheryTunnels,
    ];

    pub(crate) const fn spec(self) -> EvolutionSpec {
        match self {
            ChitinBrood => EvolutionSpec {
                name: "Chitin Brood",
                effect: "Hatch gallowhorns, mire husks, and hooktails.",
                image: "chitin-brood",
                resin: 5,
                points: 3,
                prerequisite: None,
                broods: &[Kind::StagBeetle, Kind::MossWeevil, Kind::RedScorpion],
            },
            SiegeBrood => EvolutionSpec {
                name: "Siege Brood",
                effect: "Hatch iron bastions and mortarbacks.",
                image: "siege-brood",
                resin: 18,
                points: 11,
                prerequisite: Some(ChitinBrood),
                broods: &[Kind::RhinoBeetle, Kind::Bombardier],
            },
            WingedBrood => EvolutionSpec {
                name: "Winged Brood",
                effect: "Hatch vein awls, cinder lances, and ditchvaults.",
                image: "winged-brood",
                resin: 4,
                points: 3,
                prerequisite: None,
                broods: &[Kind::NeedleThrips, Kind::FireWasp, Kind::SpringCricket],
            },
            SkyBrood => EvolutionSpec {
                name: "Sky Brood",
                effect: "Hatch pike darters and ash shrouds.",
                image: "sky-brood",
                resin: 16,
                points: 12,
                prerequisite: Some(WingedBrood),
                broods: &[Kind::DiveDragonfly, Kind::LanternMoth],
            },
            DeepBrood => EvolutionSpec {
                name: "Deep Brood",
                effect: "Hatch bile drinkers and undermaws.",
                image: "deep-brood",
                resin: 6,
                points: 4,
                prerequisite: None,
                broods: &[Kind::VenomTick, Kind::RootGrub],
            },
            RoyalBrood => EvolutionSpec {
                name: "Royal Brood",
                effect: "Hatch hatchmothers, war chanters, gravecoils, and crown tarantulas.",
                image: "royal-brood",
                resin: 24,
                points: 18,
                prerequisite: Some(DeepBrood),
                broods: &[
                    Kind::BroodSpider,
                    Kind::PulseCicada,
                    Kind::SlateCentipede,
                    Kind::CrownTarantula,
                ],
            },
            SpringTendons => EvolutionSpec {
                name: "Spring Tendons",
                effect: "All brood move 15% faster.",
                image: "spring-tendons",
                resin: 5,
                points: 5,
                prerequisite: None,
                broods: &[],
            },
            AdrenalGlands => EvolutionSpec {
                name: "Adrenal Glands",
                effect: "All brood deal 15% more damage.",
                image: "adrenal-glands",
                resin: 12,
                points: 9,
                prerequisite: Some(SpringTendons),
                broods: &[],
            },
            LayeredCarapace => EvolutionSpec {
                name: "Layered Carapace",
                effect: "All brood gain 20% max health.",
                image: "layered-carapace",
                resin: 12,
                points: 6,
                prerequisite: None,
                broods: &[],
            },
            ScavengerCastes => EvolutionSpec {
                name: "Scavenger Castes",
                effect: "Gain 18 Biomass and 4 Resin each dawn.",
                image: "scavenger-castes",
                resin: 8,
                points: 3,
                prerequisite: None,
                broods: &[],
            },
            FermentationChamber => EvolutionSpec {
                name: "Fermentation Chamber",
                effect: "Grow a chamber that turns 8 Resin into 24 Biomass once per day.",
                image: "fermentation-chamber",
                resin: 10,
                points: 5,
                prerequisite: Some(ScavengerCastes),
                broods: &[],
            },
            NurseryExpansion => EvolutionSpec {
                name: "Nursery Expansion",
                effect: "Add 4 worker slots and 6 brood slots.",
                image: "nursery-expansion",
                resin: 18,
                points: 7,
                prerequisite: Some(ScavengerCastes),
                broods: &[],
            },
            SiegePlates => EvolutionSpec {
                name: "Siege Plates",
                effect: "Iron bastions and mortarbacks gain 15% max health.",
                image: "siege-brood",
                resin: 24,
                points: 15,
                prerequisite: Some(SiegeBrood),
                broods: &[],
            },
            CrushingMandibles => EvolutionSpec {
                name: "Crushing Mandibles",
                effect: "Ground brood deal 12% more damage.",
                image: "chitin-brood",
                resin: 30,
                points: 19,
                prerequisite: Some(SiegePlates),
                broods: &[],
            },
            RelentlessSwarm => EvolutionSpec {
                name: "Relentless Swarm",
                effect: "Ground brood move 15% faster.",
                image: "spring-tendons",
                resin: 38,
                points: 24,
                prerequisite: Some(CrushingMandibles),
                broods: &[],
            },
            Slipstream => EvolutionSpec {
                name: "Slipstream",
                effect: "Flying brood move 20% faster.",
                image: "sky-brood",
                resin: 21,
                points: 15,
                prerequisite: Some(SkyBrood),
                broods: &[],
            },
            RallyPheromones => EvolutionSpec {
                name: "Rally Pheromones",
                effect: "Rally lasts 8 seconds.",
                image: "royal-brood",
                resin: 28,
                points: 21,
                prerequisite: Some(RoyalBrood),
                broods: &[],
            },
            ReinforcedCarapace => EvolutionSpec {
                name: "Reinforced Carapace",
                effect: "Brood max health bonus rises to 35%.",
                image: "layered-carapace",
                resin: 20,
                points: 13,
                prerequisite: Some(LayeredCarapace),
                broods: &[],
            },
            EfficientFermentation => EvolutionSpec {
                name: "Efficient Fermentation",
                effect: "Fermentation produces 36 Biomass per batch.",
                image: "fermentation-chamber",
                resin: 16,
                points: 9,
                prerequisite: Some(FermentationChamber),
                broods: &[],
            },
            LarderChambers => EvolutionSpec {
                name: "Larder Chambers",
                effect: "Gain 16 Biomass each dawn.",
                image: "scavenger-castes",
                resin: 22,
                points: 13,
                prerequisite: Some(EfficientFermentation),
                broods: &[],
            },
            BroodProvisions => EvolutionSpec {
                name: "Brood Provisions",
                effect: "Each hatch costs 1 less Biomass.",
                image: "nursery-expansion",
                resin: 30,
                points: 19,
                prerequisite: Some(LarderChambers),
                broods: &[],
            },
            DeepNurseries => EvolutionSpec {
                name: "Deep Nurseries",
                effect: "Add 4 worker slots and 6 brood slots.",
                image: "nursery-expansion",
                resin: 26,
                points: 12,
                prerequisite: Some(NurseryExpansion),
                broods: &[],
            },
            ResinChannels => EvolutionSpec {
                name: "Resin Channels",
                effect: "Gain 4 Resin each dawn.",
                image: "worker-resin",
                resin: 8,
                points: 5,
                prerequisite: None,
                broods: &[],
            },
            EssencePools => EvolutionSpec {
                name: "Essence Pools",
                effect: "Gain 3 Essence each dawn.",
                image: "worker-essence",
                resin: 7,
                points: 4,
                prerequisite: None,
                broods: &[],
            },
            EssenceVeins => EvolutionSpec {
                name: "Essence Veins",
                effect: "Gain 4 more Essence each dawn.",
                image: "deep-brood",
                resin: 14,
                points: 8,
                prerequisite: Some(EssencePools),
                broods: &[],
            },
            IncubationBeds => EvolutionSpec {
                name: "Incubation Beds",
                effect: "Add 3 brood slots.",
                image: "winged-brood",
                resin: 10,
                points: 5,
                prerequisite: None,
                broods: &[],
            },
            EggStudies => EvolutionSpec {
                name: "Egg Studies",
                effect: "Evolution workers earn 3 points each dawn.",
                image: "worker-evolution",
                resin: 15,
                points: 8,
                prerequisite: Some(IncubationBeds),
                broods: &[],
            },
            HatcheryTunnels => EvolutionSpec {
                name: "Hatchery Tunnels",
                effect: "Start each night with 3 Hive orders.",
                image: "deep-brood",
                resin: 24,
                points: 14,
                prerequisite: Some(EggStudies),
                broods: &[],
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EvolutionBlocker {
    Complete,
    Prerequisite(Evolution),
    Resources { resin: u32, points: u32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Adaptations {
    fast: bool,
    strong: bool,
    hardy: bool,
    #[serde(default)]
    siege_plates: bool,
    #[serde(default)]
    crushing_mandibles: bool,
    #[serde(default)]
    relentless_swarm: bool,
    #[serde(default)]
    slipstream: bool,
    #[serde(default)]
    reinforced_carapace: bool,
}

impl Adaptations {
    pub(crate) fn speed(self, kind: Kind) -> f32 {
        let specialized = if kind.flies() {
            if self.slipstream { 0.20 } else { 0. }
        } else if self.relentless_swarm {
            0.15
        } else {
            0.
        };
        1. + if self.fast { 0.15 } else { 0. } + specialized
    }

    pub(crate) fn damage(self, kind: Kind) -> f32 {
        1. + if self.strong { 0.15 } else { 0. }
            + if self.crushing_mandibles && !kind.flies() {
                0.12
            } else {
                0.
            }
    }

    pub(crate) fn health(self, kind: Kind) -> f32 {
        let base = if self.reinforced_carapace {
            1.35
        } else if self.hardy {
            1.20
        } else {
            1.
        };
        base + if self.siege_plates && matches!(kind, Kind::RhinoBeetle | Kind::Bombardier) {
            0.15
        } else {
            0.
        }
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Hive {
    pub(crate) const FERMENT_RESIN: u32 = 8;
    pub(crate) fn ferment_biomass(&self) -> u32 {
        if self.researched(EfficientFermentation) {
            36
        } else {
            24
        }
    }

    pub(crate) fn researched(&self, project: Evolution) -> bool {
        let broods = project.spec().broods;
        self.evolution[project as usize]
            || (!broods.is_empty()
                && broods
                    .iter()
                    .all(|kind| kind.brood().tier <= self.legacy_tier))
    }

    pub(crate) fn evolution_blocker(&self, project: Evolution) -> Option<EvolutionBlocker> {
        if self.researched(project) {
            return Some(EvolutionBlocker::Complete);
        }
        let spec = project.spec();
        if let Some(parent) = spec.prerequisite
            && !self.researched(parent)
        {
            return Some(EvolutionBlocker::Prerequisite(parent));
        }
        let resin = spec.resin.saturating_sub(self.resources[1]);
        let points = spec.points.saturating_sub(self.research_points);
        (resin > 0 || points > 0).then_some(EvolutionBlocker::Resources { resin, points })
    }

    pub(crate) fn unlock_requirement(&self, kind: Kind) -> Option<Evolution> {
        if kind.brood().tier <= self.legacy_tier.max(1) {
            return None;
        }
        Evolution::ALL
            .into_iter()
            .find(|&project| project.spec().broods.contains(&kind) && !self.researched(project))
    }

    pub(crate) fn can_ferment(&self) -> bool {
        self.researched(FermentationChamber)
            && !self.fermented_today
            && self.resources[1] >= Self::FERMENT_RESIN
    }

    pub(crate) fn adaptations(&self) -> Adaptations {
        Adaptations {
            fast: self.researched(SpringTendons),
            strong: self.researched(AdrenalGlands),
            hardy: self.researched(LayeredCarapace),
            siege_plates: self.researched(SiegePlates),
            crushing_mandibles: self.researched(CrushingMandibles),
            relentless_swarm: self.researched(RelentlessSwarm),
            slipstream: self.researched(Slipstream),
            reinforced_carapace: self.researched(ReinforcedCarapace),
        }
    }

    pub(crate) fn mutation_level(&self, kind: Kind) -> u8 {
        self.mutation[kind.brood_index()].max(1)
    }

    pub(crate) fn mutation_price(&self, kind: Kind) -> u32 {
        u32::from(self.mutation_level(kind)) * 5
    }

    pub(crate) fn can_evolve(&self, kind: Kind) -> bool {
        self.unlock_requirement(kind).is_none()
            && self.mutation_level(kind) < 5
            && self.resources[2] >= self.mutation_price(kind)
    }
}

pub(crate) fn mutation_power(level: u8) -> f32 {
    1. + 0.12 * f32::from(level.saturating_sub(1))
}
