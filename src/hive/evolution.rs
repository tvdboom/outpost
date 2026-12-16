use serde::{Deserialize, Serialize};

use super::{BroodPath, Hive, Kind};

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
    #[serde(alias = "EssencePools")]
    QueenAttendants,
    #[serde(alias = "EssenceVeins")]
    RoyalNurses,
    IncubationBeds,
    // Keep the serialized project name used by existing saves.
    EggStudies,
    HatcheryTunnels,
    HuskBrood,
    VenomBrood,
    LeapingBrood,
    NestingBrood,
    ChanterBrood,
    ShroudedBrood,
    // Slot 34 held the retired Glasswing hatchery unlock.
    BurrowingBrood = 35,
    BastionBrood,
    MortarBrood,
    GravecoilBrood,
    ResinForaging,
    EssenceForaging,
    // Slots 41 through 50 held assault projects, and 51 through 55 held retired brood.
    FlintwingBrood = 56,
}

use Evolution::*;

pub(crate) struct EvolutionSpec {
    pub name: &'static str,
    pub effect: &'static str,
    pub image: &'static str,
    pub essence: u32,
    pub points: u32,
    pub prerequisite: Option<Evolution>,
    pub broods: &'static [Kind],
}

impl Evolution {
    pub(crate) const SLOTS: usize = Self::FlintwingBrood as usize + 1;
    pub(crate) const ALL: [Self; 41] = [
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
        QueenAttendants,
        RoyalNurses,
        IncubationBeds,
        EggStudies,
        HatcheryTunnels,
        HuskBrood,
        VenomBrood,
        LeapingBrood,
        NestingBrood,
        ChanterBrood,
        ShroudedBrood,
        BurrowingBrood,
        BastionBrood,
        MortarBrood,
        GravecoilBrood,
        ResinForaging,
        EssenceForaging,
        FlintwingBrood,
    ];

    pub(crate) const fn spec(self) -> EvolutionSpec {
        match self {
            ChitinBrood => EvolutionSpec {
                name: "Chitin Brood",
                effect: "Hatch gallowhorns, armored melee beetles.",
                image: "chitin-brood",
                essence: 3,
                points: 3,
                prerequisite: None,
                broods: &[Kind::StagBeetle],
            },
            SiegeBrood => EvolutionSpec {
                name: "Siege Brood",
                effect: "Hatch hooktails, heavily armored attackers.",
                image: "siege-brood",
                essence: 11,
                points: 11,
                prerequisite: Some(BurrowingBrood),
                broods: &[Kind::RedScorpion],
            },
            WingedBrood => EvolutionSpec {
                name: "Winged Brood",
                effect: "Hatch fast cinder lances whose needles slow watchtower crews.",
                image: "winged-brood",
                essence: 3,
                points: 3,
                prerequisite: None,
                broods: &[Kind::FireWasp],
            },
            SkyBrood => EvolutionSpec {
                name: "Sky Brood",
                effect: "Hatch pike darters that bank to evade fire and dive-bomb soldiers.",
                image: "sky-brood",
                essence: 12,
                points: 8,
                prerequisite: Some(WingedBrood),
                broods: &[Kind::DiveDragonfly],
            },
            FlintwingBrood => EvolutionSpec {
                name: "Flintwing Brood",
                effect: "Hatch armored flintwings that dive on garrison troops.",
                image: "flintwing-brood",
                essence: 10,
                points: 8,
                prerequisite: Some(Slipstream),
                broods: &[Kind::Flintwing],
            },
            DeepBrood => EvolutionSpec {
                name: "Swarm Brood",
                effect: "Hatch packs of fast, fragile vein awls.",
                image: "swarm-brood",
                essence: 4,
                points: 3,
                prerequisite: None,
                broods: &[Kind::NeedleThrips],
            },
            RoyalBrood => EvolutionSpec {
                name: "Royal Brood",
                effect: "Hatch heavily armored crown tarantulas.",
                image: "royal-brood",
                essence: 18,
                points: 18,
                prerequisite: Some(GravecoilBrood),
                broods: &[Kind::CrownTarantula],
            },
            SpringTendons => EvolutionSpec {
                name: "Spring Tendons",
                effect: "Swarm brood move 15% faster.",
                image: "spring-tendons",
                essence: 5,
                points: 5,
                prerequisite: Some(HuskBrood),
                broods: &[],
            },
            AdrenalGlands => EvolutionSpec {
                name: "Adrenal Glands",
                effect: "Swarm brood deal 15% more damage.",
                image: "adrenal-glands",
                essence: 9,
                points: 9,
                prerequisite: Some(SpringTendons),
                broods: &[],
            },
            LayeredCarapace => EvolutionSpec {
                name: "Layered Carapace",
                effect: "Armored brood gain 20% max health.",
                image: "layered-carapace",
                essence: 6,
                points: 6,
                prerequisite: Some(BurrowingBrood),
                broods: &[],
            },
            ScavengerCastes => EvolutionSpec {
                name: "Biomass Foraging",
                effect: "Each Biomass forager gathers 6 more Biomass at dawn.",
                image: "scavenger-castes",
                essence: 3,
                points: 3,
                prerequisite: Some(EggStudies),
                broods: &[],
            },
            FermentationChamber => EvolutionSpec {
                name: "Fermentation Chamber",
                effect: "Open the south chamber. Preserve up to 6 eggs and turn 8 Resin into 24 Biomass daily.",
                image: "fermentation-chamber",
                essence: 5,
                points: 5,
                prerequisite: Some(ScavengerCastes),
                broods: &[],
            },
            NurseryExpansion => EvolutionSpec {
                name: "Nursery Expansion",
                effect: "Add 4 breeding capacity each day.",
                image: "nursery-expansion",
                essence: 7,
                points: 7,
                prerequisite: Some(IncubationBeds),
                broods: &[],
            },
            SiegePlates => EvolutionSpec {
                name: "Siege Plates",
                effect: "Armored brood gain 15% max health. Stacks with carapace upgrades.",
                image: "siege-plates",
                essence: 15,
                points: 15,
                prerequisite: Some(RoyalBrood),
                broods: &[],
            },
            CrushingMandibles => EvolutionSpec {
                name: "Crushing Mandibles",
                effect: "Armored brood deal 12% more damage.",
                image: "crushing-mandibles",
                essence: 19,
                points: 19,
                prerequisite: Some(RoyalBrood),
                broods: &[],
            },
            RelentlessSwarm => EvolutionSpec {
                name: "Relentless Swarm",
                effect: "Swarm brood move 15% faster. Stacks with Spring Tendons.",
                image: "relentless-swarm",
                essence: 24,
                points: 20,
                prerequisite: Some(NestingBrood),
                broods: &[],
            },
            Slipstream => EvolutionSpec {
                name: "Slipstream",
                effect: "Flying brood move 20% faster.",
                image: "slipstream",
                essence: 15,
                points: 15,
                prerequisite: Some(ShroudedBrood),
                broods: &[],
            },
            RallyPheromones => EvolutionSpec {
                name: "Rally Pheromones",
                effect: "Rally lasts 8s.",
                image: "rally-pheromones",
                essence: 21,
                points: 16,
                prerequisite: Some(ChanterBrood),
                broods: &[],
            },
            ReinforcedCarapace => EvolutionSpec {
                name: "Reinforced Carapace",
                effect: "Layered Carapace grants 35% base health to armored brood.",
                image: "reinforced-carapace",
                essence: 13,
                points: 13,
                prerequisite: Some(LayeredCarapace),
                broods: &[],
            },
            EfficientFermentation => EvolutionSpec {
                name: "Efficient Fermentation",
                effect: "Fermentation produces 36 Biomass per batch.",
                image: "efficient-fermentation",
                essence: 9,
                points: 9,
                prerequisite: Some(FermentationChamber),
                broods: &[],
            },
            LarderChambers => EvolutionSpec {
                name: "Larder Chambers",
                effect: "Each Biomass forager gathers 5 more Biomass at dawn.",
                image: "larder-chambers",
                essence: 13,
                points: 10,
                prerequisite: Some(ScavengerCastes),
                broods: &[],
            },
            BroodProvisions => EvolutionSpec {
                name: "Brood Provisions",
                effect: "Each creature costs 1 less Biomass, to a minimum of 1.",
                image: "brood-provisions",
                essence: 19,
                points: 15,
                prerequisite: Some(ScavengerCastes),
                broods: &[],
            },
            DeepNurseries => EvolutionSpec {
                name: "Deep Nurseries",
                effect: "Add 4 more breeding capacity each day.",
                image: "deep-nurseries",
                essence: 12,
                points: 12,
                prerequisite: Some(NurseryExpansion),
                broods: &[],
            },
            ResinChannels => EvolutionSpec {
                name: "Resin Channels",
                effect: "Each Resin forager gathers 2 more Resin at dawn.",
                image: "resin-channels",
                essence: 5,
                points: 5,
                prerequisite: Some(ResinForaging),
                broods: &[],
            },
            QueenAttendants => EvolutionSpec {
                name: "Worker Growth",
                effect: "Each worker without a specialist assignment adds one extra worker at dawn.",
                image: "queen-attendants",
                essence: 4,
                points: 4,
                prerequisite: None,
                broods: &[],
            },
            RoyalNurses => EvolutionSpec {
                name: "Royal Nurses",
                effect: "Each worker without a specialist assignment adds another worker at dawn.",
                image: "royal-nurses",
                essence: 8,
                points: 8,
                prerequisite: Some(QueenAttendants),
                broods: &[],
            },
            IncubationBeds => EvolutionSpec {
                name: "Incubation Beds",
                effect: "Add 3 breeding capacity each day.",
                image: "incubation-beds",
                essence: 5,
                points: 5,
                prerequisite: None,
                broods: &[],
            },
            EggStudies => EvolutionSpec {
                name: "Pool Sampling",
                effect: "Each worker sampling the pools earns 3 Evolution Points at dawn.",
                image: "pool-sampling",
                essence: 3,
                points: 3,
                prerequisite: None,
                broods: &[],
            },
            HatcheryTunnels => EvolutionSpec {
                name: "Hatchery Tunnels",
                effect: "Start each night with 3 Hive orders.",
                image: "hatchery-tunnels",
                essence: 14,
                points: 14,
                prerequisite: Some(DeepNurseries),
                broods: &[],
            },
            HuskBrood => EvolutionSpec {
                name: "Husk Brood",
                effect: "Hatch packs of tough-shelled mire husks.",
                image: "husk-brood",
                essence: 6,
                points: 5,
                prerequisite: Some(DeepBrood),
                broods: &[Kind::MossWeevil],
            },
            VenomBrood => EvolutionSpec {
                name: "Venom Brood",
                effect: "Hatch bile drinkers that spit venom from range.",
                image: "venom-brood",
                essence: 9,
                points: 8,
                prerequisite: Some(HuskBrood),
                broods: &[Kind::VenomTick],
            },
            LeapingBrood => EvolutionSpec {
                name: "Leaping Brood",
                effect: "Hatch ditchvaults that leap over moats and stakes.",
                image: "leaping-brood",
                essence: 12,
                points: 11,
                prerequisite: Some(VenomBrood),
                broods: &[Kind::SpringCricket],
            },
            NestingBrood => EvolutionSpec {
                name: "Nesting Brood",
                effect: "Hatch hatchmothers that release grit gnawers on death.",
                image: "nesting-brood",
                essence: 17,
                points: 14,
                prerequisite: Some(LeapingBrood),
                broods: &[Kind::BroodSpider],
            },
            ChanterBrood => EvolutionSpec {
                name: "Chanter Brood",
                effect: "Hatch war chanters that speed up nearby brood.",
                image: "chanter-brood",
                essence: 13,
                points: 12,
                prerequisite: Some(AdrenalGlands),
                broods: &[Kind::PulseCicada],
            },
            ShroudedBrood => EvolutionSpec {
                name: "Shrouded Brood",
                effect: "Hatch ash shrouds that carry cinder lances over walls and shorten searchlight beams.",
                image: "shrouded-brood",
                essence: 15,
                points: 13,
                prerequisite: Some(SkyBrood),
                broods: &[Kind::LanternMoth],
            },
            BurrowingBrood => EvolutionSpec {
                name: "Burrowing Brood",
                effect: "Hatch undermaws that guide light brood under moats and outer fences.",
                image: "burrowing-brood",
                essence: 6,
                points: 5,
                prerequisite: Some(ChitinBrood),
                broods: &[Kind::RootGrub],
            },
            BastionBrood => EvolutionSpec {
                name: "Bastion Brood",
                effect: "Hatch iron bastions that shelter a slow-moving column from frontal shots and blasts.",
                image: "bastion-brood",
                essence: 12,
                points: 9,
                prerequisite: Some(GravecoilBrood),
                broods: &[Kind::RhinoBeetle],
            },
            MortarBrood => EvolutionSpec {
                name: "Mortar Brood",
                effect: "Hatch mortarbacks that lob acid and weaken barriers for melee brood.",
                image: "mortar-brood",
                essence: 15,
                points: 13,
                prerequisite: Some(BastionBrood),
                broods: &[Kind::Bombardier],
            },
            GravecoilBrood => EvolutionSpec {
                name: "Gravecoil Brood",
                effect: "Hatch gravecoils that tunnel under moats and attack fences.",
                image: "gravecoil-brood",
                essence: 15,
                points: 13,
                prerequisite: Some(SiegeBrood),
                broods: &[Kind::SlateCentipede],
            },
            ResinForaging => EvolutionSpec {
                name: "Resin Foraging",
                effect: "Each Resin forager gathers 2 more Resin at dawn.",
                image: "resin-foraging",
                essence: 3,
                points: 3,
                prerequisite: Some(EggStudies),
                broods: &[],
            },
            EssenceForaging => EvolutionSpec {
                name: "Essence Foraging",
                effect: "Each Essence forager gathers 1 more Essence at dawn.",
                image: "essence-foraging",
                essence: 3,
                points: 3,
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
    Resources { essence: u32, points: u32 },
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
        match kind.brood_path() {
            BroodPath::Swarm => {
                1. + (u8::from(self.fast) + u8::from(self.relentless_swarm)) as f32 * 0.15
            }
            BroodPath::Air if self.slipstream => 1.20,
            _ => 1.,
        }
    }

    pub(crate) fn damage(self, kind: Kind) -> f32 {
        match kind.brood_path() {
            BroodPath::Swarm if self.strong => 1.15,
            BroodPath::Armor if self.crushing_mandibles => 1.12,
            _ => 1.,
        }
    }

    pub(crate) fn health(self, kind: Kind) -> f32 {
        if kind.brood_path() != BroodPath::Armor {
            return 1.;
        }
        let base = if self.reinforced_carapace {
            1.35
        } else if self.hardy {
            1.20
        } else {
            1.
        };
        base + if self.siege_plates { 0.15 } else { 0. }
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
        self.evolution[project as usize]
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
        let essence = spec.essence.saturating_sub(self.essence());
        let points = spec.points.saturating_sub(self.evolution_points());
        (essence > 0 || points > 0).then_some(EvolutionBlocker::Resources { essence, points })
    }

    pub(crate) fn unlock_requirement(&self, kind: Kind) -> Option<Evolution> {
        if kind.brood().tier <= 1
            || kind.brood().tier <= self.legacy_tier
            || self.legacy_unlocks & (1 << kind.brood_index()) != 0
        {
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
            && self.essence() >= self.mutation_price(kind)
    }

    pub(crate) fn restore_legacy_colony(&mut self) {
        self.population = (self.nests * 4
            + 4 * (u32::from(self.researched(NurseryExpansion))
                + u32::from(self.researched(DeepNurseries))))
        .max(self.workers.iter().sum());
        // Keep access to species that moved and unlocks earned in the tier-based system.
        for (project, kinds) in [
            (
                ChitinBrood,
                &[Kind::StagBeetle, Kind::MossWeevil, Kind::RedScorpion][..],
            ),
            (SiegeBrood, &[Kind::RhinoBeetle, Kind::Bombardier]),
            (
                WingedBrood,
                &[Kind::NeedleThrips, Kind::FireWasp, Kind::SpringCricket],
            ),
            (SkyBrood, &[Kind::DiveDragonfly, Kind::LanternMoth]),
            (DeepBrood, &[Kind::VenomTick, Kind::RootGrub]),
            (
                RoyalBrood,
                &[
                    Kind::BroodSpider,
                    Kind::PulseCicada,
                    Kind::SlateCentipede,
                    Kind::CrownTarantula,
                ],
            ),
        ] {
            if self.researched(project)
                || kinds
                    .iter()
                    .all(|kind| kind.brood().tier <= self.legacy_tier)
            {
                self.evolution[project as usize] = true;
                for kind in kinds {
                    self.legacy_unlocks |= 1 << kind.brood_index();
                }
            }
        }
    }

    pub(crate) fn restore_split_evolutions(&mut self) {
        for (old, new) in [
            (DeepBrood, &[HuskBrood, VenomBrood][..]),
            (SpringTendons, &[LeapingBrood]),
            (AdrenalGlands, &[ChanterBrood]),
            (RelentlessSwarm, &[NestingBrood]),
            (Slipstream, &[ShroudedBrood]),
            (ChitinBrood, &[BurrowingBrood]),
            (SiegeBrood, &[BastionBrood]),
            (SiegePlates, &[MortarBrood]),
            (CrushingMandibles, &[GravecoilBrood]),
            (ScavengerCastes, &[ResinForaging, EssenceForaging]),
        ] {
            if self.researched(old) {
                for &project in new {
                    self.evolution[project as usize] = true;
                }
            }
        }
    }

    pub(crate) fn restore_consolidated_unlocks(&mut self, version: u32) {
        // The grouped projects in version 26 provided access before standalone unlocks.
        let grouped = [
            None,
            Some(ShroudedBrood),
            Some(GravecoilBrood),
            Some(SkyBrood),
            Some(MortarBrood),
            Some(ShroudedBrood),
        ];
        let old_unlocks = [34, 52, 55, 51, 54, 53];
        for ((kind, slot), project) in super::LEGACY_BROOD_RECIPIENTS
            .into_iter()
            .zip(old_unlocks)
            .zip(grouped)
        {
            let researched = std::mem::take(&mut self.evolution[slot]);
            if researched || (version == 26 && project.is_some_and(|p| self.researched(p))) {
                self.legacy_unlocks |= 1 << kind.brood_index();
            }
        }
    }
}

pub(crate) fn mutation_power(level: u8) -> f32 {
    1. + 0.12 * f32::from(level.saturating_sub(1))
}
