use crate::{
    combat::{
        Battle, BroadcastPower, FORT, FencePanel, FiringSetting, Gun, Job, Resupply, TrapKind,
        WALL_SIDES, WallEquipment, WallTile, orders::FortOrder,
    },
    outposts::{expeditions::Route, research::Research},
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Strategy {
    Stock,
    Starter,
    Perimeter,
    Gunline,
    Infantry,
    Combined,
    Fortress,
    Electric,
    Logistics,
    Salvage,
}

use Research::*;

const GUNLINE_RESEARCH: &[Research] = &[
    CannonBlueprints,
    Rangefinders,
    WorkshopMethods,
    AmmunitionWorks,
    ExplosiveOrdnance,
    BlastEngineering,
    MortarBlueprints,
    SalvageSorting,
    HeavyMachineGunBlueprints,
    MissileBlueprints,
    CommunityOutreach,
    RadioNetwork,
    PrecisionBallistics,
    HardenedCores,
    ArtilleryBlueprints,
    TurretBlueprints,
];
const INFANTRY_RESEARCH: &[Research] = &[
    CannonBlueprints,
    ExplosiveOrdnance,
    Bazookas,
    Marines,
    CommunityOutreach,
    RadioNetwork,
    WorkshopMethods,
    AmmunitionWorks,
    SalvageSorting,
    FuelRecovery,
    BroadcastAntenna,
];
const COMBINED_RESEARCH: &[Research] = &[
    WorkshopMethods,
    CannonBlueprints,
    CommunityOutreach,
    SalvageSorting,
    RadioNetwork,
    AmmunitionWorks,
    ExplosiveOrdnance,
    Bazookas,
    Marines,
    BlastEngineering,
    MortarBlueprints,
    Rangefinders,
    HeavyMachineGunBlueprints,
    MissileBlueprints,
    FuelRecovery,
    BroadcastAntenna,
];
const PERIMETER_RESEARCH: &[Research] = &[
    WorkshopMethods,
    SalvageSorting,
    MetalBarriers,
    CannonBlueprints,
    Rangefinders,
    AmmunitionWorks,
    FuelRecovery,
    CommunityOutreach,
    RadioNetwork,
];
const FORTRESS_RESEARCH: &[Research] = &[
    CannonBlueprints,
    WorkshopMethods,
    AmmunitionWorks,
    SalvageSorting,
    CommunityOutreach,
    RadioNetwork,
    ExplosiveOrdnance,
    Bazookas,
    Marines,
    BlastEngineering,
    MortarBlueprints,
    Rangefinders,
];
const LOGISTICS_RESEARCH: &[Research] = &[
    WorkshopMethods,
    AmmunitionWorks,
    CannonBlueprints,
    ExplosiveOrdnance,
    Bazookas,
    Marines,
    CommunityOutreach,
    RadioNetwork,
    SalvageSorting,
    BlastEngineering,
    MortarBlueprints,
];

impl Strategy {
    pub(super) const ALL: [Self; 10] = [
        Self::Stock,
        Self::Starter,
        Self::Perimeter,
        Self::Gunline,
        Self::Infantry,
        Self::Combined,
        Self::Fortress,
        Self::Electric,
        Self::Logistics,
        Self::Salvage,
    ];

    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Stock => "stock",
            Self::Starter => "starter",
            Self::Perimeter => "perimeter",
            Self::Gunline => "gunline",
            Self::Infantry => "infantry",
            Self::Combined => "combined",
            Self::Fortress => "fortress",
            Self::Electric => "electric",
            Self::Logistics => "logistics",
            Self::Salvage => "salvage",
        }
    }

    pub(super) fn prepare(self, battle: &mut Battle) {
        if self == Self::Stock {
            return;
        }
        if self == Self::Fortress {
            battle.issue_fort(FortOrder::UpgradeMaterial);
        }
        repair_wall(
            battle,
            matches!(self, Self::Fortress | Self::Logistics | Self::Salvage),
        );
        if self == Self::Starter {
            fill_wall(battle, Gun::MachineGun, 2, 0);
            return;
        }

        match self {
            Self::Perimeter => {
                if !battle.moat {
                    battle.issue_fort(FortOrder::DigMoat);
                } else if !battle.fence.built {
                    battle.issue_fort(FortOrder::BuildFence);
                } else if !battle.fence.electric {
                    battle.issue_fort(FortOrder::Electrify);
                } else {
                    upgrade_or_repair_fence(battle);
                }
            }
            Self::Electric => {
                if !battle.fence.built {
                    battle.issue_fort(FortOrder::BuildFence);
                }
                if !battle.fence.electric {
                    battle.issue_fort(FortOrder::Electrify);
                } else {
                    upgrade_or_repair_fence(battle);
                }
            }
            Self::Combined if battle.night >= 3 && !battle.moat => {
                battle.issue_fort(FortOrder::DigMoat);
            }
            _ => {}
        }

        let research = match self {
            Self::Perimeter | Self::Electric => PERIMETER_RESEARCH,
            Self::Gunline => GUNLINE_RESEARCH,
            Self::Infantry => INFANTRY_RESEARCH,
            Self::Combined => COMBINED_RESEARCH,
            Self::Fortress => FORTRESS_RESEARCH,
            Self::Logistics | Self::Salvage => LOGISTICS_RESEARCH,
            _ => unreachable!(),
        };
        let reserve = if self == Self::Gunline && battle.night == 2 {
            research_next(battle, &[CannonBlueprints], 0)
        } else if self == Self::Fortress && battle.night <= 3 {
            research_next(battle, &[CannonBlueprints], 30)
        } else {
            let emergency = if matches!(self, Self::Logistics | Self::Salvage)
                && battle.night >= 3
                && battle.ammo < 450
            {
                Resupply::Ammo.cost()
            } else {
                0
            };
            research_next(battle, research, emergency) + emergency
        };
        match self {
            Self::Perimeter | Self::Electric => {
                fill_wall(battle, Gun::Cannon, 1, reserve + 10);
                if battle.scrap >= reserve + 110 {
                    battle.issue_fort(FortOrder::UpgradeMaterial);
                }
                if battle.scrap >= reserve + battle.wall_level * 32 {
                    battle.issue_fort(FortOrder::Reinforce);
                }
                add_barriers(battle, reserve + 10);
            }
            Self::Gunline => {
                fill_wall(battle, Gun::Cannon, 1, reserve + 8);
                fill_wall(battle, Gun::HeavyMachineGun, 1, reserve + 8);
                fit_camp(
                    battle,
                    &[Gun::Mortar, Gun::Missile, Gun::Artillery],
                    reserve + 8,
                );
                if battle.ammo > 240 {
                    upgrade_mounts(
                        battle,
                        &[Gun::Cannon, Gun::Mortar, Gun::Missile],
                        reserve + 20,
                    );
                }
            }
            Self::Infantry => {
                if battle.scrap >= reserve + 48 && battle.wall_level < 2 {
                    battle.issue_fort(FortOrder::Reinforce);
                }
            }
            Self::Combined => {
                fill_wall(battle, Gun::Cannon, 1, reserve + 30);
                fit_camp(
                    battle,
                    &[Gun::Mortar, Gun::Missile, Gun::Mortar],
                    reserve + 30,
                );
                fill_wall(battle, Gun::HeavyMachineGun, 1, reserve + 50);
                if battle.scrap >= reserve + 135 {
                    battle.issue_fort(FortOrder::UpgradeMaterial);
                }
                if battle.ammo > 440 {
                    upgrade_mounts(battle, &[Gun::Cannon, Gun::Mortar], reserve + 80);
                }
                if battle.scrap >= reserve + 160 && battle.assigned(Job::Soldiers) >= 10 {
                    add_tower(battle);
                }
            }
            Self::Fortress => {
                fill_wall(battle, Gun::Cannon, 1, reserve + 10);
                fit_camp(
                    battle,
                    &[Gun::Mortar, Gun::Mortar, Gun::Mortar],
                    reserve + 20,
                );
                if battle.scrap >= reserve + 45 + battle.wall_level * 32 {
                    battle.issue_fort(FortOrder::Reinforce);
                }
            }
            Self::Logistics | Self::Salvage => {
                if battle
                    .material
                    .upgrade()
                    .is_some_and(|(_, cost, _)| battle.scrap >= cost + reserve)
                {
                    battle.issue_fort(FortOrder::UpgradeMaterial);
                }
                fill_wall(battle, Gun::Cannon, 1, reserve + 10);
                fit_camp(
                    battle,
                    &[Gun::Mortar, Gun::Mortar, Gun::Mortar],
                    reserve + 10,
                );
            }
            _ => unreachable!(),
        }

        if battle.has_broadcast_antenna() {
            battle.issue_fort(FortOrder::Broadcast(BroadcastPower::High));
        }
        self.staff(battle, research);
        if self == Self::Salvage && battle.night != 3 && battle.field_soldiers() >= 7 {
            // Launch after staffing so the chosen field roster includes the expedition crew.
            battle.issue_fort(FortOrder::Launch(Route::Scout));
        }
    }

    fn staff(self, battle: &mut Battle, research: &[Research]) {
        let projects_left = research.iter().any(|&project| !battle.researched(project));
        let researchers = if !projects_left || battle.research_points >= 60 {
            0
        } else {
            3 + u32::from(battle.night > 1)
        };
        let population = battle.population;
        let soldiers = match self {
            Self::Perimeter | Self::Electric => (population / 3).max(6),
            Self::Gunline => (population / 3).max(if battle.night == 1 { 4 } else { 7 }),
            Self::Infantry => (population * 55 / 100).max(9),
            Self::Combined => (population * 40 / 100).max(6),
            Self::Fortress => {
                if battle.night == 1 {
                    3
                } else {
                    (population / 2).max(8)
                }
            }
            Self::Logistics => (population * 55 / 100).max(8),
            Self::Salvage => (population * 60 / 100).max(9),
            _ => unreachable!(),
        }
        .max(battle.minimum_soldiers())
        .min(population);
        let available = population - soldiers;
        let researchers = researchers.min(available / 2);
        let scouts = (if self.powers_fence() {
            u32::from(battle.fuel < 80) * 5 + 2
        } else if battle.has_broadcast_antenna() && battle.fuel < 140 {
            5
        } else if self == Self::Salvage && battle.fuel < 55 {
            3
        } else {
            0
        })
        .min((available - researchers) / 3);
        let productive = available - researchers - scouts;
        let armor_share = match self {
            Self::Infantry if battle.ammo > 500 => 30,
            Self::Infantry => 55,
            Self::Logistics | Self::Salvage if battle.ammo < 480 => 85,
            _ if battle.ammo > 1_000 => 35,
            _ => 60,
        };
        let armorers = productive * armor_share / 100;
        let mut assignments = [
            (Job::Research, researchers),
            (Job::Engineering, productive - armorers),
            (Job::Armory, armorers),
            (Job::Expeditions, scouts),
        ];
        match (self, battle.night) {
            (Self::Fortress, 1) => {
                assignments = [
                    (Job::Research, 0),
                    (Job::Engineering, 13),
                    (Job::Armory, 0),
                    (Job::Expeditions, 0),
                ]
            }
            (Self::Gunline, 1) => {
                assignments = [
                    (Job::Research, 2),
                    (Job::Engineering, 7),
                    (Job::Armory, 3),
                    (Job::Expeditions, 0),
                ]
            }
            (Self::Logistics, 1) => {
                assignments = [
                    (Job::Research, 3),
                    (Job::Engineering, 1),
                    (Job::Armory, 6),
                    (Job::Expeditions, 0),
                ];
            }
            _ => {}
        }
        // Free up people first, so the shelter never clamps the intended increases.
        for (job, count) in assignments {
            if count < battle.assigned(job) {
                battle.issue_fort(FortOrder::Assign(job, count));
            }
        }
        for (job, count) in assignments {
            if count > battle.assigned(job) {
                battle.issue_fort(FortOrder::Assign(job, count));
            }
        }
    }

    pub(super) fn set_firing(self, battle: &mut Battle) {
        if self.powers_fence() && battle.fence.electric && !battle.fence_power_enabled() {
            battle.issue_fort(FortOrder::FencePower);
        }
        let setup: &[(Gun, FiringSetting)] = match self {
            Self::Stock | Self::Starter => &[],
            Self::Fortress if battle.night == 1 => &[],
            Self::Infantry | Self::Logistics | Self::Salvage => &[
                (Gun::MachineGun, FiringSetting::Hold),
                (Gun::Mortar, FiringSetting::SalvoSize(1)),
            ],
            _ => &[
                (Gun::MachineGun, FiringSetting::Speed(1.)),
                (Gun::Mortar, FiringSetting::SalvoSize(1)),
                (Gun::Missile, FiringSetting::SalvoSize(1)),
            ],
        };
        for &(gun, setting) in setup {
            if battle.mounts.iter().any(|mount| mount.gun == Some(gun)) {
                battle.issue_fort(FortOrder::Firing(None, gun, setting));
            }
        }
    }

    pub(super) fn resupply(self, battle: &mut Battle) -> (u32, u32) {
        if self == Self::Stock {
            return (0, 0);
        }
        let ammo = battle.ammo < 12 && battle.issue_fort(FortOrder::Resupply(Resupply::Ammo));
        let fuel = battle.fuel < 3
            && self.powers_fence()
            && battle.fence.electric
            && battle.issue_fort(FortOrder::Resupply(Resupply::Fuel));
        (u32::from(ammo), u32::from(fuel))
    }

    fn powers_fence(self) -> bool {
        matches!(self, Self::Perimeter | Self::Electric)
    }
}

fn repair_wall(battle: &mut Battle, damaged_only: bool) {
    if !damaged_only && battle.wall_repair_cost() <= battle.scrap {
        battle.issue_fort(FortOrder::Repair);
        return;
    }
    let mut tiles: Vec<_> = WallTile::all().collect();
    tiles.sort_by(|&a, &b| {
        battle
            .wall_section(a)
            .integrity
            .total_cmp(&battle.wall_section(b).integrity)
    });
    for tile in tiles {
        let integrity = battle.wall_section(tile).integrity;
        if integrity < if damaged_only { 0.6 } else { 1. } {
            battle.issue_fort(FortOrder::RepairWallSection(tile));
        }
    }
}

fn upgrade_or_repair_fence(battle: &mut Battle) {
    if battle
        .fence
        .tier
        .upgrade()
        .is_some_and(|(_, cost)| cost <= battle.scrap)
    {
        battle.issue_fort(FortOrder::UpgradeFence);
    } else if battle.fence_repair_cost() <= battle.scrap {
        battle.issue_fort(FortOrder::RepairFence);
    } else {
        for panel in FencePanel::all() {
            if battle.fence_panel_repair_cost(panel) > 0 {
                battle.issue_fort(FortOrder::RepairFencePanel(panel));
            }
        }
    }
}

fn research_next(battle: &mut Battle, projects: &[Research], reserve: u32) -> u32 {
    for &project in projects {
        if battle.researched(project) {
            continue;
        }
        if !battle.can_research(project) || battle.scrap < project.spec().scrap + reserve {
            // Hold scrap for a near-term project, leaving some room for early construction.
            return if battle.night > 1 && battle.research_points >= project.spec().points {
                project.spec().scrap
            } else {
                0
            };
        }
        battle.issue_fort(FortOrder::Research(project));
    }
    0
}

fn fill_wall(battle: &mut Battle, gun: Gun, per_side: usize, reserve: u32) {
    for outward in WALL_SIDES {
        let count = battle
            .mounts
            .iter()
            .filter(|mount| {
                mount.wall_tile().is_some() && mount.outward == outward && mount.gun == Some(gun)
            })
            .count();
        for _ in count..per_side {
            if battle.scrap < gun.spec().build + reserve {
                return;
            }
            let slot = (0..battle.mounts.len()).find(|&slot| {
                let mount = battle.mounts[slot];
                mount.outward == outward
                    && mount.wall_tile().is_some()
                    && mount.gun.is_none()
                    && battle.can_install(slot, gun)
            });
            let Some(slot) = slot else { break };
            battle.issue_fort(FortOrder::Install(slot, gun));
        }
    }
}

fn fit_camp(battle: &mut Battle, guns: &[Gun], reserve: u32) {
    for (slot, &gun) in battle
        .mounts
        .iter()
        .enumerate()
        .filter_map(|(slot, mount)| mount.in_camp().then_some(slot))
        .collect::<Vec<_>>()
        .into_iter()
        .zip(guns)
    {
        if battle.mounts[slot].gun.is_none() && battle.scrap >= gun.spec().build + reserve {
            battle.issue_fort(FortOrder::Install(slot, gun));
        }
    }
}

fn upgrade_mounts(battle: &mut Battle, guns: &[Gun], reserve: u32) {
    for &gun in guns {
        if battle.mounts.iter().any(|mount| mount.gun == Some(gun))
            && battle
                .gun_upgrade_cost(gun)
                .is_some_and(|cost| battle.scrap >= cost + reserve)
        {
            battle.issue_fort(FortOrder::UpgradeGun(gun));
        }
    }
}

fn add_barriers(battle: &mut Battle, reserve: u32) {
    let kind = battle.trap_for_construction(TrapKind::Stakes);
    for offset in [0., -85., 85., -160., 160.] {
        for side in WALL_SIDES {
            let pos = side * (FORT + 70.) + side.perp() * offset;
            if battle.scrap >= kind.cost()[0] + reserve && battle.can_place_trap(kind, pos) {
                battle.issue_fort(FortOrder::PlaceTrap(kind, pos));
                return;
            }
        }
    }
}

fn add_tower(battle: &mut Battle) {
    let tower = WallEquipment::Watchtower;
    let slot = WallEquipment::tiles().find(|&tile| {
        battle
            .watchtowers()
            .all(|built| built.tile.side() != tile.side())
            && battle.can_place_wall_equipment(tower, tile)
    });
    if let Some(tile) = slot {
        battle.issue_fort(FortOrder::WallEquipment(tower, tile));
    }
}
