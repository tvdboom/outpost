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
}

use Evolution::*;

pub(crate) struct EvolutionSpec {
    pub name: &'static str,
    pub effect: &'static str,
    pub image: &'static str,
    pub resin: u32,
    pub essence: u32,
    pub prerequisite: Option<Evolution>,
    pub broods: &'static [Kind],
}

impl Evolution {
    pub(crate) const ALL: [Self; 12] = [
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
    ];

    pub(crate) const fn spec(self) -> EvolutionSpec {
        match self {
            ChitinBrood => EvolutionSpec {
                name: "Chitin Brood",
                effect: "Hatch stag beetles, moss weevils, and red scorpions.",
                image: "chitin-brood",
                resin: 5,
                essence: 6,
                prerequisite: None,
                broods: &[Kind::StagBeetle, Kind::MossWeevil, Kind::RedScorpion],
            },
            SiegeBrood => EvolutionSpec {
                name: "Siege Brood",
                effect: "Hatch rhino and bombardier beetles.",
                image: "siege-brood",
                resin: 18,
                essence: 22,
                prerequisite: Some(ChitinBrood),
                broods: &[Kind::RhinoBeetle, Kind::Bombardier],
            },
            WingedBrood => EvolutionSpec {
                name: "Winged Brood",
                effect: "Hatch needle thrips, fire wasps, and spring crickets.",
                image: "winged-brood",
                resin: 4,
                essence: 6,
                prerequisite: None,
                broods: &[Kind::NeedleThrips, Kind::FireWasp, Kind::SpringCricket],
            },
            SkyBrood => EvolutionSpec {
                name: "Sky Brood",
                effect: "Hatch dive dragonflies and lantern moths.",
                image: "sky-brood",
                resin: 16,
                essence: 24,
                prerequisite: Some(WingedBrood),
                broods: &[Kind::DiveDragonfly, Kind::LanternMoth],
            },
            DeepBrood => EvolutionSpec {
                name: "Deep Brood",
                effect: "Hatch venom ticks and root grubs.",
                image: "deep-brood",
                resin: 6,
                essence: 8,
                prerequisite: None,
                broods: &[Kind::VenomTick, Kind::RootGrub],
            },
            RoyalBrood => EvolutionSpec {
                name: "Royal Brood",
                effect: "Hatch brood spiders, pulse cicadas, slate centipedes, and the crown tarantula.",
                image: "royal-brood",
                resin: 24,
                essence: 36,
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
                essence: 10,
                prerequisite: None,
                broods: &[],
            },
            AdrenalGlands => EvolutionSpec {
                name: "Adrenal Glands",
                effect: "All brood deal 15% more damage.",
                image: "adrenal-glands",
                resin: 12,
                essence: 18,
                prerequisite: Some(SpringTendons),
                broods: &[],
            },
            LayeredCarapace => EvolutionSpec {
                name: "Layered Carapace",
                effect: "All brood gain 20% max health.",
                image: "layered-carapace",
                resin: 12,
                essence: 12,
                prerequisite: None,
                broods: &[],
            },
            ScavengerCastes => EvolutionSpec {
                name: "Scavenger Castes",
                effect: "Gain 18 Biomass and 4 Resin each dawn.",
                image: "scavenger-castes",
                resin: 8,
                essence: 6,
                prerequisite: None,
                broods: &[],
            },
            FermentationChamber => EvolutionSpec {
                name: "Fermentation Chamber",
                effect: "Grow a chamber that turns 8 Resin into 24 Biomass once per day.",
                image: "fermentation-chamber",
                resin: 10,
                essence: 10,
                prerequisite: Some(ScavengerCastes),
                broods: &[],
            },
            NurseryExpansion => EvolutionSpec {
                name: "Nursery Expansion",
                effect: "Add 4 worker slots and 6 brood slots.",
                image: "nursery-expansion",
                resin: 18,
                essence: 14,
                prerequisite: Some(ScavengerCastes),
                broods: &[],
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EvolutionBlocker {
    Complete,
    Prerequisite(Evolution),
    Resources { resin: u32, essence: u32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Adaptations {
    fast: bool,
    strong: bool,
    hardy: bool,
}

impl Adaptations {
    pub(crate) fn speed(self) -> f32 {
        if self.fast { 1.15 } else { 1. }
    }

    pub(crate) fn damage(self) -> f32 {
        if self.strong { 1.15 } else { 1. }
    }

    pub(crate) fn health(self) -> f32 {
        if self.hardy { 1.20 } else { 1. }
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Hive {
    pub(crate) const FERMENT_RESIN: u32 = 8;
    pub(crate) const FERMENT_BIOMASS: u32 = 24;

    pub(crate) fn researched(&self, project: Evolution) -> bool {
        let broods = project.spec().broods;
        self.evolution[project as usize]
            || (!broods.is_empty()
                && broods
                    .iter()
                    .all(|kind| kind.brood().unwrap().tier <= self.legacy_tier))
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
        let essence = spec.essence.saturating_sub(self.resources[2]);
        (resin > 0 || essence > 0).then_some(EvolutionBlocker::Resources { resin, essence })
    }

    pub(crate) fn unlock_requirement(&self, kind: Kind) -> Option<Evolution> {
        if kind.brood()?.tier <= self.legacy_tier.max(1) {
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
        }
    }

    pub(crate) fn mutation_level(&self, kind: Kind) -> u8 {
        kind.brood_index()
            .map_or(1, |index| self.mutation[index].max(1))
    }

    pub(crate) fn mutation_price(&self, kind: Kind) -> u32 {
        u32::from(self.mutation_level(kind)) * 5
    }

    pub(crate) fn can_evolve(&self, kind: Kind) -> bool {
        kind.brood().is_some()
            && self.unlock_requirement(kind).is_none()
            && self.mutation_level(kind) < 5
            && self.resources[2] >= self.mutation_price(kind)
    }
}

pub(crate) fn mutation_power(level: u8) -> f32 {
    1. + 0.12 * f32::from(level.saturating_sub(1))
}
