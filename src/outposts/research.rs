use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::combat::{meters_to_world, world_to_meters};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::enum_variant_names)] // Variant names are part of the save format.
pub enum Research {
    Rangefinders,
    FuelRecovery,
    SalvageSorting,
    SurveyOptics,
    ClosedLoopStills,
    ReclamationBench,
    CommunityOutreach,
    RadioNetwork,
    Bazookas,
    PrecisionBallistics,
    HardenedCores,
    ExplosiveOrdnance,
    BlastEngineering,
    AreaDenial,
    #[serde(rename = "SustainedBarrage")]
    RetiredSustainedBarrage,
    AmmunitionWorks,
    CartridgePress,
    IndustrialSalvage,
    #[serde(alias = "FieldLogistics", alias = "FleetDispatch")]
    Jeep,
    RouteMapping,
    SearchlightDesign,
    #[serde(rename = "EfficientBallasts")]
    RetiredSearchlightUpgrade,
    CannonBlueprints,
    FlamethrowerBlueprints,
    HeavyMachineGunBlueprints,
    MortarBlueprints,
    ArtilleryBlueprints,
    MissileBlueprints,
    TurretBlueprints,
    MunitionsWorkshop,
    AmmunitionAssembly,
    FuelBlending,
    FuelRefinery,
    SalvageDepot,
    MaterialsReprocessing,
    WorkshopMethods,
    LabEquipment,
    ResearchLab,
    FieldRecovery,
    ElectronicsRecovery,
    ExtraBunks,
    Barracks,
    ShelterAnnex,
    CampExpansion,
    FieldEmplacements,
    BroadcastAntenna,
    MetalBarriers,
    TrapCapacity,
    Marines,
    // Preserve the variant name used by older saves.
    MachineGunBlueprints,
    GuardTowers,
    ExpandedTrapCapacity,
    StoneBarriers,
    SonicSpeakerDesign,
}

impl Research {
    pub const ALL: [Self; 54] = [
        Self::Rangefinders,
        Self::FuelRecovery,
        Self::SalvageSorting,
        Self::SurveyOptics,
        Self::ClosedLoopStills,
        Self::ReclamationBench,
        Self::CommunityOutreach,
        Self::RadioNetwork,
        Self::Bazookas,
        Self::PrecisionBallistics,
        Self::HardenedCores,
        Self::ExplosiveOrdnance,
        Self::BlastEngineering,
        Self::AreaDenial,
        Self::RetiredSustainedBarrage,
        Self::AmmunitionWorks,
        Self::CartridgePress,
        Self::IndustrialSalvage,
        Self::Jeep,
        Self::RouteMapping,
        Self::SearchlightDesign,
        Self::RetiredSearchlightUpgrade,
        Self::CannonBlueprints,
        Self::FlamethrowerBlueprints,
        Self::HeavyMachineGunBlueprints,
        Self::MortarBlueprints,
        Self::ArtilleryBlueprints,
        Self::MissileBlueprints,
        Self::TurretBlueprints,
        Self::MunitionsWorkshop,
        Self::AmmunitionAssembly,
        Self::FuelBlending,
        Self::FuelRefinery,
        Self::SalvageDepot,
        Self::MaterialsReprocessing,
        Self::WorkshopMethods,
        Self::LabEquipment,
        Self::ResearchLab,
        Self::FieldRecovery,
        Self::ElectronicsRecovery,
        Self::ExtraBunks,
        Self::Barracks,
        Self::ShelterAnnex,
        Self::CampExpansion,
        Self::FieldEmplacements,
        Self::BroadcastAntenna,
        Self::MetalBarriers,
        Self::TrapCapacity,
        Self::Marines,
        Self::MachineGunBlueprints,
        Self::GuardTowers,
        Self::ExpandedTrapCapacity,
        Self::StoneBarriers,
        Self::SonicSpeakerDesign,
    ];

    pub(crate) const fn available_in_workshop(self) -> bool {
        // Keep retired projects readable in saves, including their earned production bonuses.
        !matches!(
            self,
            Self::MachineGunBlueprints
                | Self::RetiredSustainedBarrage
                | Self::RetiredSearchlightUpgrade
                | Self::CartridgePress
                | Self::MunitionsWorkshop
                | Self::AmmunitionAssembly
                | Self::ClosedLoopStills
                | Self::FuelBlending
                | Self::FuelRefinery
                | Self::ReclamationBench
                | Self::IndustrialSalvage
                | Self::SalvageDepot
                | Self::MaterialsReprocessing
                | Self::LabEquipment
                | Self::ResearchLab
                | Self::ElectronicsRecovery
                | Self::ExtraBunks
                | Self::Barracks
                | Self::ShelterAnnex
                | Self::CampExpansion
        )
    }

    pub const fn prerequisite(self) -> Option<Self> {
        match self {
            Self::Rangefinders
            | Self::Jeep
            | Self::CommunityOutreach
            | Self::RetiredSustainedBarrage
            | Self::RetiredSearchlightUpgrade
            | Self::MachineGunBlueprints
            | Self::CannonBlueprints
            | Self::WorkshopMethods
            | Self::ExtraBunks
            | Self::HeavyMachineGunBlueprints => None,
            Self::AmmunitionWorks | Self::FuelRecovery | Self::SalvageSorting => {
                Some(Self::WorkshopMethods)
            }
            Self::RouteMapping => Some(Self::Jeep),
            Self::FieldRecovery => Some(Self::RouteMapping),
            Self::Bazookas => Some(Self::ExplosiveOrdnance),
            Self::Marines => Some(Self::Bazookas),
            Self::SurveyOptics => Some(Self::Rangefinders),
            Self::FieldEmplacements => Some(Self::SurveyOptics),
            Self::ClosedLoopStills => Some(Self::FuelRecovery),
            Self::ReclamationBench => Some(Self::SalvageSorting),
            Self::RadioNetwork => Some(Self::CommunityOutreach),
            Self::BroadcastAntenna => Some(Self::RadioNetwork),
            Self::PrecisionBallistics => Some(Self::Rangefinders),
            Self::HardenedCores => Some(Self::PrecisionBallistics),
            Self::ExplosiveOrdnance => Some(Self::CannonBlueprints),
            Self::BlastEngineering => Some(Self::ExplosiveOrdnance),
            Self::AreaDenial => Some(Self::Rangefinders),
            Self::CartridgePress => Some(Self::AmmunitionWorks),
            Self::IndustrialSalvage => Some(Self::ReclamationBench),
            Self::FlamethrowerBlueprints => Some(Self::AreaDenial),
            Self::MortarBlueprints => Some(Self::BlastEngineering),
            Self::ArtilleryBlueprints => Some(Self::HardenedCores),
            Self::MissileBlueprints => Some(Self::MortarBlueprints),
            Self::TurretBlueprints => Some(Self::ArtilleryBlueprints),
            Self::MunitionsWorkshop => Some(Self::CartridgePress),
            Self::AmmunitionAssembly => Some(Self::MunitionsWorkshop),
            Self::FuelBlending => Some(Self::ClosedLoopStills),
            Self::FuelRefinery => Some(Self::FuelBlending),
            Self::SalvageDepot => Some(Self::IndustrialSalvage),
            Self::MaterialsReprocessing => Some(Self::SalvageDepot),
            Self::LabEquipment => Some(Self::WorkshopMethods),
            Self::ResearchLab => Some(Self::LabEquipment),
            Self::ElectronicsRecovery => Some(Self::FieldRecovery),
            Self::Barracks => Some(Self::ExtraBunks),
            Self::ShelterAnnex => Some(Self::Barracks),
            Self::CampExpansion => Some(Self::ShelterAnnex),
            Self::SonicSpeakerDesign | Self::TrapCapacity | Self::MetalBarriers => {
                Some(Self::SalvageSorting)
            }
            Self::SearchlightDesign | Self::GuardTowers => Some(Self::SonicSpeakerDesign),
            Self::ExpandedTrapCapacity => Some(Self::TrapCapacity),
            Self::StoneBarriers => Some(Self::MetalBarriers),
        }
    }

    pub fn spec(self) -> ResearchSpec {
        fn sight_range_effect(sight: f32) -> String {
            format!("Sight range +{:.0} m.", world_to_meters(sight))
        }

        static RANGEFINDERS_EFFECT: LazyLock<String> =
            LazyLock::new(|| sight_range_effect(RANGEFINDERS_SIGHT_RANGE));
        static SURVEY_OPTICS_EFFECT: LazyLock<String> =
            LazyLock::new(|| sight_range_effect(SURVEY_OPTICS_SIGHT_RANGE));

        let (name, effect, points, scrap, image) = match self {
            Self::Rangefinders => (
                "Rangefinders",
                RANGEFINDERS_EFFECT.as_str(),
                6,
                48,
                "art/research/rangefinders.jpg",
            ),
            Self::FuelRecovery => (
                "Fuel recovery",
                "+2 fuel per scout.",
                4,
                33,
                "art/research/fuel-recovery.jpg",
            ),
            Self::SalvageSorting => (
                "Salvage sorting",
                "+2 scrap per engineer.",
                5,
                39,
                "art/research/salvage-sorting.jpg",
            ),
            Self::SurveyOptics => (
                "Survey optics",
                SURVEY_OPTICS_EFFECT.as_str(),
                9,
                74,
                "art/research/survey-optics.jpg",
            ),
            Self::ClosedLoopStills => ("Closed-loop stills", "+12 fuel per scout.", 7, 59, ""),
            Self::ReclamationBench => ("Reclamation bench", "+14 scrap per engineer.", 8, 68, ""),
            Self::CommunityOutreach => (
                "Outreach",
                "+2 survivors per day.",
                12,
                72,
                "art/research/community-outreach.jpg",
            ),
            Self::RadioNetwork => (
                "Radio net",
                "+2 survivors per day.",
                22,
                115,
                "art/research/radio-network.jpg",
            ),
            Self::BroadcastAntenna => (
                "Radio mast",
                "Builds a fuel-powered recruitment mast.",
                36,
                170,
                "art/research/broadcast-antenna.png",
            ),
            Self::Bazookas => (
                "Bazookas",
                "1 bazooka per 4 soldiers.",
                12,
                105,
                "art/research/bazookas.jpg",
            ),
            Self::Marines => (
                "Marines",
                "Upgrades all soldiers.\n+50% health and damage.",
                18,
                145,
                "art/research/marines.jpg",
            ),
            Self::PrecisionBallistics => (
                "Ballistics",
                "Bullets and armor-piercing rounds deal +15% damage.",
                9,
                64,
                "art/research/precision-ballistics.jpg",
            ),
            Self::HardenedCores => (
                "Harder cores",
                "Raises bullet and armor-piercing damage bonus to 30%.",
                15,
                112,
                "art/research/hardened-cores.jpg",
            ),
            Self::ExplosiveOrdnance => (
                "Ordnance",
                "Explosive weapons and mines deal +15% damage.",
                10,
                70,
                "art/research/explosive-ordnance.jpg",
            ),
            Self::BlastEngineering => (
                "Blast radius",
                "Explosive shell blast radius +20%.",
                17,
                122,
                "art/research/blast-engineering.jpg",
            ),
            Self::AreaDenial => (
                "Area denial",
                "Flame and cannon damage +15%.",
                10,
                68,
                "art/research/area-denial.jpg",
            ),
            Self::AmmunitionWorks => (
                "Ammo works",
                "Adds 6 ammo per armorer.",
                5,
                45,
                "art/research/ammunition-works.jpg",
            ),
            Self::CartridgePress => ("Cartridge press", "+35 ammo per armorer.", 10, 73, ""),
            Self::IndustrialSalvage => {
                ("Industrial salvage", "+16 scrap per engineer.", 15, 96, "")
            }
            Self::Jeep => (
                "Jeep",
                "Expeditions take 1 day less (minimum 1 day).",
                3,
                24,
                "art/research/field-logistics.jpg",
            ),
            Self::RouteMapping => (
                "Route maps",
                "Expeditions use 25% less fuel.",
                14,
                95,
                "art/research/route-mapping.jpg",
            ),
            Self::SearchlightDesign => (
                "Searchlight",
                "Unlocks wall-mounted searchlights.",
                6,
                40,
                "art/research/searchlight-design.jpg",
            ),
            Self::SonicSpeakerDesign => (
                "Sonic speaker",
                "Unlocks sonic speakers that confuse approaching brood.",
                4,
                28,
                "art/research/sonic-speaker-design.jpg",
            ),
            Self::RetiredSustainedBarrage | Self::RetiredSearchlightUpgrade => {
                ("Retired research", "", 0, 0, "")
            }
            Self::MachineGunBlueprints => (
                "Machine gun",
                "Unlocks machine gun construction.",
                0,
                14,
                "",
            ),
            Self::CannonBlueprints => (
                "Cannon",
                "Unlocks cannon construction.",
                3,
                22,
                "art/research/cannon.jpg",
            ),
            Self::FlamethrowerBlueprints => (
                "Flamethrower",
                "Unlocks flamethrower construction.",
                7,
                38,
                "art/research/flamethrower.jpg",
            ),
            Self::HeavyMachineGunBlueprints => (
                "Anti-air gun",
                "Unlocks anti-air gun construction.",
                6,
                34,
                "art/research/heavy-machine-gun.jpg",
            ),
            Self::MortarBlueprints => (
                "Mortar",
                "Unlocks mortar construction.",
                8,
                42,
                "art/research/mortar.jpg",
            ),
            Self::ArtilleryBlueprints => (
                "Artillery",
                "Unlocks artillery construction.",
                10,
                52,
                "art/research/artillery.jpg",
            ),
            Self::MissileBlueprints => (
                "Missiles",
                "Unlocks missile launcher construction.",
                16,
                80,
                "art/research/missile-launcher.jpg",
            ),
            Self::TurretBlueprints => (
                "Turret",
                "Unlocks turret construction.",
                18,
                88,
                "art/research/turret.jpg",
            ),
            Self::MunitionsWorkshop => ("Munitions workshop", "+47 ammo per armorer.", 16, 104, ""),
            Self::AmmunitionAssembly => {
                ("Ammunition assembly", "+59 ammo per armorer.", 25, 169, "")
            }
            Self::FuelBlending => ("Fuel blending", "+16 fuel per scout.", 12, 92, ""),
            Self::FuelRefinery => ("Fuel refinery", "+20 fuel per scout.", 22, 151, ""),
            Self::SalvageDepot => ("Salvage depot", "+21 scrap per engineer.", 19, 120, ""),
            Self::MaterialsReprocessing => (
                "Materials reprocessing",
                "+26 scrap per engineer.",
                26,
                175,
                "",
            ),
            Self::WorkshopMethods => (
                "Lab methods",
                "Each researcher earns 3 research points.",
                5,
                39,
                "art/research/workshop-methods.jpg",
            ),
            Self::LabEquipment => (
                "Lab equipment",
                "+4 research points per researcher.",
                13,
                83,
                "",
            ),
            Self::ResearchLab => (
                "Research lab",
                "+5 research points per researcher.",
                24,
                145,
                "",
            ),
            Self::FieldRecovery => (
                "Field recovery",
                "Expeditions are 10% more likely to discover new technology.",
                7,
                48,
                "art/research/field-recovery.jpg",
            ),
            Self::ElectronicsRecovery => (
                "Electronics recovery",
                "Adds 10% of the base expedition discovery chance.",
                16,
                97,
                "",
            ),
            Self::ExtraBunks => (
                "Extra bunks",
                "Camp capacity increases to 48 survivors.",
                6,
                50,
                "",
            ),
            Self::Barracks => (
                "Barracks",
                "Camp capacity increases to 72 survivors.",
                12,
                85,
                "",
            ),
            Self::ShelterAnnex => (
                "Shelter annex",
                "Camp capacity increases to 104 survivors.",
                21,
                136,
                "",
            ),
            Self::CampExpansion => (
                "Camp expansion",
                "Camp capacity increases to 144 survivors.",
                32,
                205,
                "",
            ),
            Self::FieldEmplacements => (
                "Field mounts",
                "Unlocks construction at field mounts.",
                5,
                40,
                "art/research/field-emplacements.jpg",
            ),
            Self::MetalBarriers => (
                "Metal barriers",
                "Unlocks metal barrier lines and upgrades existing standalone stakes.",
                8,
                45,
                "art/research/metal-barriers.png",
            ),
            Self::TrapCapacity => (
                "Trap capacity",
                "Raises the trap limit from 20 to 50.",
                8,
                45,
                "art/research/trap-capacity.jpg",
            ),
            Self::GuardTowers => (
                "Guard towers",
                "Unlocks guard tower construction.",
                10,
                60,
                "art/tower.png",
            ),
            Self::ExpandedTrapCapacity => (
                "Extra traps",
                "Raises the trap limit from 50 to 70.",
                12,
                70,
                "art/supply-stack.png",
            ),
            Self::StoneBarriers => (
                "Stone barriers",
                "Unlocks stone barrier lines.",
                12,
                70,
                "art/stone-barrier.png",
            ),
        };
        ResearchSpec {
            name,
            effect,
            points,
            scrap,
            image,
        }
    }
}

pub(crate) const RANGEFINDERS_SIGHT_RANGE: f32 = meters_to_world(20.);
pub(crate) const SURVEY_OPTICS_SIGHT_RANGE: f32 = meters_to_world(15.);

pub struct ResearchSpec {
    pub name: &'static str,
    pub effect: &'static str,
    pub points: u32,
    pub scrap: u32,
    pub image: &'static str,
}

pub(crate) enum ResearchBlocker {
    Complete,
    Retired,
    Daylight,
    Prerequisite(Research),
    Resources { scrap: u32, points: u32 },
}
