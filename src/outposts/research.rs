use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::combat::world_to_meters;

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
    SustainedBarrage,
    AmmunitionWorks,
    CartridgePress,
    IndustrialSalvage,
    #[serde(alias = "FieldLogistics", alias = "FleetDispatch")]
    Jeep,
    RouteMapping,
    SearchlightDesign,
    EfficientBallasts,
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
}

impl Research {
    pub const ALL: [Self; 49] = [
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
        Self::SustainedBarrage,
        Self::AmmunitionWorks,
        Self::CartridgePress,
        Self::IndustrialSalvage,
        Self::Jeep,
        Self::RouteMapping,
        Self::SearchlightDesign,
        Self::EfficientBallasts,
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
    ];

    pub(crate) const fn available_in_workshop(self) -> bool {
        // Keep retired projects readable in saves, including their earned production bonuses.
        !matches!(
            self,
            Self::MachineGunBlueprints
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
            | Self::SearchlightDesign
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
            Self::ClosedLoopStills => Some(Self::FuelRecovery),
            Self::ReclamationBench => Some(Self::SalvageSorting),
            Self::RadioNetwork => Some(Self::CommunityOutreach),
            Self::BroadcastAntenna => Some(Self::RadioNetwork),
            Self::PrecisionBallistics => Some(Self::Rangefinders),
            Self::HardenedCores => Some(Self::PrecisionBallistics),
            Self::ExplosiveOrdnance => Some(Self::CannonBlueprints),
            Self::BlastEngineering => Some(Self::ExplosiveOrdnance),
            Self::AreaDenial => Some(Self::Rangefinders),
            Self::SustainedBarrage => Some(Self::AreaDenial),
            Self::CartridgePress => Some(Self::AmmunitionWorks),
            Self::IndustrialSalvage => Some(Self::ReclamationBench),
            Self::EfficientBallasts => Some(Self::SearchlightDesign),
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
            Self::FieldEmplacements => Some(Self::FlamethrowerBlueprints),
            Self::TrapCapacity | Self::MetalBarriers => Some(Self::SalvageSorting),
        }
    }

    pub fn spec(self) -> ResearchSpec {
        fn range_effect(weapon: f32, sight: f32) -> String {
            format!(
                "Weapon range +{:.1} m\nSight range +{:.1} m",
                world_to_meters(weapon),
                world_to_meters(sight),
            )
        }

        static RANGEFINDERS_EFFECT: LazyLock<String> =
            LazyLock::new(|| range_effect(RANGEFINDERS_WEAPON_RANGE, RANGEFINDERS_SIGHT_RANGE));
        static SURVEY_OPTICS_EFFECT: LazyLock<String> =
            LazyLock::new(|| range_effect(SURVEY_OPTICS_WEAPON_RANGE, SURVEY_OPTICS_SIGHT_RANGE));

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
                "+10 fuel per Scout",
                4,
                33,
                "art/research/fuel-recovery.jpg",
            ),
            Self::SalvageSorting => (
                "Salvage sorting",
                "Adds 2 scrap per Engineer",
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
            Self::ClosedLoopStills => (
                "Closed-loop stills",
                "+12 fuel per Scout",
                7,
                59,
                "art/research/closed-loop-stills.jpg",
            ),
            Self::ReclamationBench => (
                "Reclamation bench",
                "+14 scrap per Engineer",
                8,
                68,
                "art/research/reclamation-bench.jpg",
            ),
            Self::CommunityOutreach => (
                "Community outreach",
                "+2 survivors",
                12,
                72,
                "art/research/community-outreach.jpg",
            ),
            Self::RadioNetwork => (
                "Radio network",
                "+3 survivors/day",
                22,
                115,
                "art/research/radio-network.jpg",
            ),
            Self::BroadcastAntenna => (
                "Broadcast antenna",
                "Builds a fuel-powered recruitment mast",
                36,
                170,
                "art/research/broadcast-antenna.png",
            ),
            Self::Bazookas => (
                "Bazookas",
                "1 bazooka per 4 soldiers",
                12,
                105,
                "art/research/bazookas.jpg",
            ),
            Self::Marines => (
                "Marines",
                "Upgrades all soldiers\n+50% health and damage",
                18,
                145,
                "art/research/marines.jpg",
            ),
            Self::PrecisionBallistics => (
                "Precision ballistics",
                "Bullets and armor-piercing rounds deal +15% damage",
                9,
                64,
                "art/research/precision-ballistics.jpg",
            ),
            Self::HardenedCores => (
                "Hardened cores",
                "Raises bullet and armor-piercing damage bonus to 30%",
                15,
                112,
                "art/research/hardened-cores.jpg",
            ),
            Self::ExplosiveOrdnance => (
                "Explosive ordnance",
                "Explosive weapons and mines deal +15% damage",
                10,
                70,
                "art/research/explosive-ordnance.jpg",
            ),
            Self::BlastEngineering => (
                "Blast engineering",
                "Explosive shell blast radius +20%",
                17,
                122,
                "art/research/blast-engineering.jpg",
            ),
            Self::AreaDenial => (
                "Area denial",
                "Flame and cannon damage +15%",
                10,
                68,
                "art/research/area-denial.jpg",
            ),
            Self::SustainedBarrage => (
                "Sustained barrage",
                "Flame and cannon fire 20% more often",
                17,
                115,
                "art/research/sustained-barrage.jpg",
            ),
            Self::AmmunitionWorks => (
                "Ammunition works",
                "Adds 6 ammo per Armorer",
                5,
                45,
                "art/research/ammunition-works.jpg",
            ),
            Self::CartridgePress => (
                "Cartridge press",
                "+35 ammo per Armorer",
                10,
                73,
                "art/research/cartridge-press.jpg",
            ),
            Self::IndustrialSalvage => (
                "Industrial salvage",
                "+16 scrap per Engineer",
                15,
                96,
                "art/research/industrial-salvage.jpg",
            ),
            Self::Jeep => (
                "Jeep",
                "Expeditions take 1 day less (minimum 1 day)",
                3,
                24,
                "art/research/field-logistics.jpg",
            ),
            Self::RouteMapping => (
                "Route mapping",
                "Expeditions use 25% less fuel",
                14,
                95,
                "art/research/route-mapping.jpg",
            ),
            Self::SearchlightDesign => (
                "Searchlight design",
                "Unlocks wall-mounted searchlights",
                6,
                40,
                "art/research/searchlight-design.jpg",
            ),
            Self::EfficientBallasts => (
                "Efficient ballasts",
                "Lights run 6 sec per fuel instead of 4",
                12,
                86,
                "art/research/efficient-ballasts.jpg",
            ),
            Self::MachineGunBlueprints => {
                ("Machine gun", "Unlocks machine gun construction", 0, 14, "")
            }
            Self::CannonBlueprints => (
                "Cannon",
                "Unlocks cannon construction",
                3,
                22,
                "art/research/cannon.jpg",
            ),
            Self::FlamethrowerBlueprints => (
                "Flamethrower",
                "Unlocks flamethrower construction",
                7,
                38,
                "art/research/flamethrower.jpg",
            ),
            Self::HeavyMachineGunBlueprints => (
                "Anti-air",
                "Unlocks anti-air construction",
                6,
                34,
                "art/research/heavy-machine-gun.jpg",
            ),
            Self::MortarBlueprints => (
                "Mortar",
                "Unlocks mortar construction",
                8,
                42,
                "art/research/mortar.jpg",
            ),
            Self::ArtilleryBlueprints => (
                "Artillery",
                "Unlocks artillery construction",
                10,
                52,
                "art/research/artillery.jpg",
            ),
            Self::MissileBlueprints => (
                "Missile launcher",
                "Unlocks missile launcher construction",
                16,
                80,
                "art/research/missile-launcher.jpg",
            ),
            Self::TurretBlueprints => (
                "Turret",
                "Unlocks turret construction",
                18,
                88,
                "art/research/turret.jpg",
            ),
            Self::MunitionsWorkshop => (
                "Munitions workshop",
                "+47 ammo per Armorer",
                16,
                104,
                "art/research/munitions-workshop.jpg",
            ),
            Self::AmmunitionAssembly => (
                "Ammunition assembly",
                "+59 ammo per Armorer",
                25,
                169,
                "art/research/ammunition-assembly.jpg",
            ),
            Self::FuelBlending => (
                "Fuel blending",
                "+16 fuel per Scout",
                12,
                92,
                "art/research/fuel-blending.jpg",
            ),
            Self::FuelRefinery => (
                "Fuel refinery",
                "+20 fuel per Scout",
                22,
                151,
                "art/research/fuel-refinery.jpg",
            ),
            Self::SalvageDepot => (
                "Salvage depot",
                "+21 scrap per Engineer",
                19,
                120,
                "art/research/salvage-depot.jpg",
            ),
            Self::MaterialsReprocessing => (
                "Materials reprocessing",
                "+26 scrap per Engineer",
                26,
                175,
                "art/research/materials-reprocessing.jpg",
            ),
            Self::WorkshopMethods => (
                "Workshop methods",
                "+3 research points per Researcher",
                5,
                39,
                "art/research/workshop-methods.jpg",
            ),
            Self::LabEquipment => (
                "Lab equipment",
                "+4 research points per Researcher",
                13,
                83,
                "art/research/lab-equipment.jpg",
            ),
            Self::ResearchLab => (
                "Research lab",
                "+5 research points per Researcher",
                24,
                145,
                "art/research/research-lab.jpg",
            ),
            Self::FieldRecovery => (
                "Field recovery",
                "Adds 10% of the base expedition discovery chance",
                7,
                48,
                "art/research/field-recovery.jpg",
            ),
            Self::ElectronicsRecovery => (
                "Electronics recovery",
                "Adds 10% of the base expedition discovery chance",
                16,
                97,
                "art/research/electronics-recovery.jpg",
            ),
            Self::ExtraBunks => (
                "Extra bunks",
                "Camp capacity increases to 48 survivors",
                6,
                50,
                "art/research/extra-bunks.jpg",
            ),
            Self::Barracks => (
                "Barracks",
                "Camp capacity increases to 72 survivors",
                12,
                85,
                "art/research/barracks.jpg",
            ),
            Self::ShelterAnnex => (
                "Shelter annex",
                "Camp capacity increases to 104 survivors",
                21,
                136,
                "art/research/shelter-annex.jpg",
            ),
            Self::CampExpansion => (
                "Camp expansion",
                "Camp capacity increases to 144 survivors",
                32,
                205,
                "art/research/camp-expansion.jpg",
            ),
            Self::FieldEmplacements => (
                "Field emplacements",
                "Unlocks construction at field mounts",
                5,
                40,
                "art/research/field-emplacements.jpg",
            ),
            Self::MetalBarriers => (
                "Metal barriers",
                "Replaces all wooden stakes with metal barriers",
                8,
                45,
                "art/research/metal-barriers.png",
            ),
            Self::TrapCapacity => (
                "Trap capacity",
                "Raises the trap limit from 24 to 36",
                8,
                45,
                "art/research/trap-capacity.jpg",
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

pub(crate) const RANGEFINDERS_WEAPON_RANGE: f32 = 50.;
pub(crate) const RANGEFINDERS_SIGHT_RANGE: f32 = 190.;
pub(crate) const SURVEY_OPTICS_WEAPON_RANGE: f32 = 35.;
pub(crate) const SURVEY_OPTICS_SIGHT_RANGE: f32 = 150.;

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
