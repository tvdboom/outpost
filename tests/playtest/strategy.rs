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
    Variant(u16),
    Expedition(u8),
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
    SearchlightDesign,
    GuardTowers,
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
    pub(super) const VARIANT_COUNT: u16 = Gun::ALL.len() as u16 * 4 * 4 * 4 * 4;
    pub(super) const EXPEDITIONS: [Self; 3] = [
        Self::Expedition(0),
        Self::Expedition(1),
        Self::Expedition(2),
    ];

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
            Self::Variant(index) => TrialPlan::new(index).name(),
            Self::Expedition(index) => {
                ["combined-scout", "combined-convoy", "combined-recon"][index as usize]
            }
        }
    }

    pub(super) fn variant(self) -> Option<u16> {
        match self {
            Self::Variant(index) => Some(index),
            _ => None,
        }
    }

    pub(super) fn prepare(self, battle: &mut Battle) {
        if let Self::Variant(index) = self {
            TrialPlan::new(index).prepare(battle);
            return;
        }
        if let Self::Expedition(index) = self {
            Self::Combined.prepare(battle);
            let route = Route::ALL[index as usize];
            if can_spare_expedition_supplies(battle, route) {
                if battle.fuel < route.spec().fuel + 20 {
                    let moved = battle.assigned(Job::Engineering).saturating_sub(2).min(3);
                    battle.issue_fort(FortOrder::Assign(
                        Job::Engineering,
                        battle.assigned(Job::Engineering) - moved,
                    ));
                    battle.issue_fort(FortOrder::Assign(
                        Job::Expeditions,
                        battle.assigned(Job::Expeditions) + moved,
                    ));
                }
                launch_with_reserves(battle, route, 20);
            }
            return;
        }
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
        if let Self::Variant(index) = self {
            TrialPlan::new(index).set_firing(battle);
            return;
        }
        if matches!(self, Self::Expedition(_)) {
            Self::Combined.set_firing(battle);
            return;
        }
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
                battle.issue_fort(FortOrder::Firing(gun, setting));
            }
        }
    }

    pub(super) fn resupply(self, battle: &mut Battle) -> (u32, u32) {
        if self == Self::Stock {
            return (0, 0);
        }
        let ammo = battle.ammo < 12 && battle.issue_fort(FortOrder::Resupply(Resupply::Ammo));
        let fuel = battle.fuel < 3
            && (self.powers_fence() && battle.fence.electric
                || self
                    .variant()
                    .is_some_and(|index| TrialPlan::new(index).needs_fuel()))
            && battle.issue_fort(FortOrder::Resupply(Resupply::Fuel));
        (u32::from(ammo), u32::from(fuel))
    }

    fn powers_fence(self) -> bool {
        matches!(self, Self::Perimeter | Self::Electric)
    }
}

#[derive(Clone, Copy)]
struct TrialPlan {
    weapon: Gun,
    fortification: usize,
    trap: TrapKind,
    staffing: usize,
    route: Option<Route>,
}

impl TrialPlan {
    const fn new(index: u16) -> Self {
        // Permute the combination IDs so small samples cover all five choices.
        let index = index as usize * 157 % Strategy::VARIANT_COUNT as usize;
        Self {
            weapon: Gun::ALL[index % Gun::ALL.len()],
            fortification: (index >> 3) & 3,
            trap: [
                TrapKind::Mine,
                TrapKind::Pit,
                TrapKind::Fire,
                TrapKind::Shock,
            ][(index >> 5) & 3],
            staffing: (index >> 7) & 3,
            route: [
                None,
                Some(Route::Scout),
                Some(Route::Convoy),
                Some(Route::Recon),
            ][(index >> 9) & 3],
        }
    }

    const fn name(self) -> &'static str {
        [
            "variant-machine-gun",
            "variant-cannon",
            "variant-anti-air",
            "variant-flamethrower",
            "variant-artillery",
            "variant-mortar",
            "variant-turret",
            "variant-missile",
        ][self.weapon as usize]
    }

    fn needs_fuel(self) -> bool {
        self.weapon == Gun::Flamethrower || self.fortification == 2
    }

    fn prepare(self, battle: &mut Battle) {
        repair_wall(battle, self.fortification != 1);
        match self.fortification {
            1 => {
                battle.issue_fort(FortOrder::UpgradeMaterial);
                if battle.night > 2 {
                    battle.issue_fort(FortOrder::Reinforce);
                }
            }
            2 if !battle.fence.built => {
                battle.issue_fort(FortOrder::BuildFence);
            }
            2 if !battle.fence.electric => {
                battle.issue_fort(FortOrder::Electrify);
            }
            2 => upgrade_or_repair_fence(battle),
            3 if !battle.moat => {
                battle.issue_fort(FortOrder::DigMoat);
            }
            3 => add_barriers(battle, 140),
            _ => {}
        }

        // If ammo is accumulating, spend some scrap on mounts before the next research project.
        if battle.night > 1 && battle.ammo >= 330 {
            let gun = if self
                .weapon
                .blueprint()
                .is_none_or(|project| battle.researched(project))
            {
                self.weapon
            } else {
                Gun::MachineGun
            };
            let reserve = if battle.ammo >= 550 { 45 } else { 75 };
            for per_side in 1..=if battle.ammo >= 550 { 3 } else { 2 } {
                fill_wall(battle, gun, per_side, reserve);
            }
            fit_camp(battle, &[gun; 3], reserve);
        }

        let production = if self.needs_fuel() || self.route.is_some() {
            FuelRecovery
        } else {
            AmmunitionWorks
        };
        let mut projects = vec![WorkshopMethods, production, SalvageSorting];
        let first = if self.staffing >= 2 {
            Some(Marines)
        } else {
            self.weapon.blueprint()
        };
        for target in first.into_iter().chain(self.weapon.blueprint()) {
            let chain: Vec<_> =
                std::iter::successors(Some(target), |project| project.prerequisite()).collect();
            projects.extend(chain.into_iter().rev());
        }
        let mut reserve = research_next(battle, &projects, 0);
        if battle.ammo < 160 && battle.night > 1 {
            reserve += Resupply::Ammo.cost();
        }
        fill_wall(battle, self.weapon, 2, reserve);
        fit_camp(battle, &[self.weapon; 3], reserve);
        upgrade_mounts(battle, &[self.weapon], reserve + 45);
        if battle
            .mounts
            .iter()
            .filter(|mount| mount.gun == Some(self.weapon))
            .count()
            >= 3
            && self.weapon != Gun::MachineGun
        {
            for slot in 0..battle.mounts.len() {
                if battle.mounts[slot].gun == Some(Gun::MachineGun) {
                    battle.issue_fort(FortOrder::SellGun(slot));
                }
            }
        }
        for side in WALL_SIDES {
            let pos = side * (FORT + 80.) + side.perp() * 105.;
            if battle.scrap >= self.trap.cost()[0] + reserve
                && battle.can_place_trap(self.trap, pos)
            {
                battle.issue_fort(FortOrder::PlaceTrap(self.trap, pos));
                break;
            }
        }

        let population = battle.population;
        let shares = [35, 55, 75, 100];
        let workers = population
            - (population * shares[self.staffing] / 100)
                .max(4)
                .min(population);
        let research = if self.staffing == 0 { 5 } else { 3 }.min(workers / 2);
        let expedition = self
            .route
            .filter(|&route| can_spare_expedition_supplies(battle, route));
        let fuel_needed = expedition.map_or(80, |route| route.spec().fuel + 48);
        let scouts = if (self.needs_fuel() || expedition.is_some()) && battle.fuel < fuel_needed {
            (workers - research) / 2
        } else {
            0
        };
        let productive = workers - research - scouts;
        let armorers = if battle.ammo > 650 {
            productive / 3
        } else {
            productive * 2 / 3
        };
        let assignments = [
            (Job::Research, research),
            (Job::Engineering, productive - armorers),
            (Job::Armory, armorers),
            (Job::Expeditions, scouts),
        ];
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
        if let Some(route) = expedition {
            launch_with_reserves(battle, route, u32::from(self.needs_fuel()) * 30);
        }
    }

    fn set_firing(self, battle: &mut Battle) {
        if self.fortification == 2 && battle.fence.electric && !battle.fence_power_enabled() {
            battle.issue_fort(FortOrder::FencePower);
        }
        for (gun, setting) in [
            (
                Gun::MachineGun,
                FiringSetting::Speed(if self.staffing == 2 { 2. } else { 1. }),
            ),
            (
                Gun::Flamethrower,
                FiringSetting::FlamePower([1, 2, 4, 5][self.staffing]),
            ),
            (Gun::Mortar, FiringSetting::SalvoSize(1)),
            (Gun::Missile, FiringSetting::SalvoSize(1)),
        ] {
            if battle.mounts.iter().any(|mount| mount.gun == Some(gun)) {
                battle.issue_fort(FortOrder::Firing(gun, setting));
            }
        }
    }
}

fn can_spare_expedition_supplies(battle: &Battle, route: Route) -> bool {
    let spec = route.spec();
    let reserve = 120 + 30 * route as u32 + 8 * battle.night.min(24);
    battle.population >= 12 + spec.crew * 3 && battle.ammo >= spec.ammo + reserve
}

fn launch_with_reserves(battle: &mut Battle, route: Route, fuel_reserve: u32) {
    let spec = route.spec();
    if battle.field_soldiers() >= 4 + 2 * spec.crew && battle.fuel >= spec.fuel + fuel_reserve {
        battle.issue_fort(FortOrder::Launch(route));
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
