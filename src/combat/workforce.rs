use serde::{Deserialize, Serialize};

use crate::outposts::expeditions::RESERVE_CREW;

use super::{Battle, Phase, Research};

// The discriminants index the saved workforce and shelter portrait sheet.
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Job {
    Research,
    Engineering,
    Armory,
    Expeditions,
    Soldiers,
}

impl Job {
    pub(crate) const ALL: [Self; 5] = [
        Self::Armory,
        Self::Expeditions,
        Self::Engineering,
        Self::Research,
        Self::Soldiers,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Research => "Researchers",
            Self::Engineering => "Engineers",
            Self::Armory => "Armorers",
            Self::Expeditions => "Scouts",
            Self::Soldiers => "Soldiers",
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Workforce([u32; Job::ALL.len()]);

impl Workforce {
    pub(super) const STARTING: Self = Self([3, 3, 4, 2, 0]);

    pub(crate) fn assigned(self, battle: &Battle, job: Job) -> u32 {
        if job == Job::Soldiers {
            battle.population.saturating_sub(self.specialists())
        } else {
            self.0[job as usize]
        }
    }

    fn reassignable_soldiers(self, battle: &Battle) -> u32 {
        self.assigned(battle, Job::Soldiers)
            .saturating_sub(battle.minimum_soldiers())
    }

    pub(crate) fn job_limit(self, battle: &Battle, job: Job) -> u32 {
        self.assigned(battle, job) + self.reassignable_soldiers(battle)
    }

    pub(crate) fn assign(&mut self, battle: &Battle, job: Job, count: u32) {
        if job != Job::Soldiers {
            self.0[job as usize] = count.min(self.job_limit(battle, job));
        }
    }

    fn specialists(self) -> u32 {
        // The last entry was the explicit soldier count in older saves.
        self.0[..Job::Soldiers as usize].iter().copied().sum()
    }
}

// Older saves stored a single work focus. Keep its values for migration.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub(super) enum Work {
    #[default]
    Balanced,
    Ammo,
    Fuel,
    Scrap,
}

impl Work {
    fn migrate(self, population: u32) -> Workforce {
        let workers = population.saturating_sub(RESERVE_CREW);
        let weights = match self {
            Self::Balanced => [3, 3, 4, 2],
            Self::Ammo => [2, 2, 7, 1],
            Self::Fuel => [2, 2, 3, 5],
            Self::Scrap => [2, 6, 3, 1],
        };
        let [research, engineering, armory, expeditions] =
            weights.map(|weight| (u64::from(workers) * weight / 12) as u32);
        Workforce([research, engineering, armory, expeditions, 0])
    }
}

pub(crate) struct Income {
    pub(crate) supplies: [u32; 3],
    pub(crate) research: u32,
}

impl Battle {
    pub(crate) fn restore_workforce(&mut self) {
        if self.workforce.is_none() {
            self.workforce = Some(self.work.migrate(self.population));
            self.research_points = self.research_points.max(self.expeditions.technology);
        }
        if self.phase == Phase::Day {
            let specialist_limit = self.population.saturating_sub(self.minimum_soldiers());
            let workforce = self.workforce.as_mut().unwrap();
            let mut excess = workforce.specialists().saturating_sub(specialist_limit);
            // Fill defense posts first when loading an older save or replacing casualties at dawn.
            for count in &mut workforce.0[..Job::Soldiers as usize] {
                let released = (*count).min(excess);
                *count -= released;
                excess -= released;
            }
        }
    }

    pub(crate) fn workforce(&self) -> Workforce {
        self.workforce
            .unwrap_or_else(|| self.work.migrate(self.population))
    }

    pub(crate) fn assigned(&self, job: Job) -> u32 {
        self.workforce().assigned(self, job)
    }

    pub(crate) fn assign(&mut self, job: Job, count: u32) {
        if self.phase != Phase::Day || job == Job::Soldiers {
            return;
        }
        self.restore_workforce();
        let mut workforce = self.workforce();
        workforce.assign(self, job, count);
        self.workforce = Some(workforce);
    }

    pub(crate) fn expedition_crew(&self) -> u32 {
        self.workforce()
            .reassignable_soldiers(self)
            .min(self.population.saturating_sub(RESERVE_CREW))
    }

    pub(crate) fn send_expedition_crew(&mut self, crew: u32) {
        self.population -= crew;
    }

    pub(crate) fn production(&self) -> Income {
        self.production_for(self.workforce())
    }

    pub(crate) fn production_for(&self, workforce: Workforce) -> Income {
        let armorers = workforce.assigned(self, Job::Armory);
        let scouts = workforce.assigned(self, Job::Expeditions);
        let engineers = workforce.assigned(self, Job::Engineering);
        let (ammo_bonus, scrap_bonus) = if self.solo_opponent() == Some(crate::hive::Side::Hive) {
            (20, 17)
        } else {
            (0, 0)
        };
        let ammo_per_armorer = self.specialist_yield(
            23,
            &[
                (Research::AmmunitionWorks, 29),
                (Research::CartridgePress, 35),
                (Research::MunitionsWorkshop, 47),
                (Research::AmmunitionAssembly, 59),
            ],
        );
        let fuel_per_scout = self.specialist_yield(
            8,
            &[
                (Research::FuelRecovery, 10),
                (Research::ClosedLoopStills, 12),
                (Research::FuelBlending, 16),
                (Research::FuelRefinery, 20),
            ],
        );
        let scrap_per_engineer = self.specialist_yield(
            9,
            &[
                (Research::SalvageSorting, 11),
                (Research::ReclamationBench, 14),
                (Research::IndustrialSalvage, 16),
                (Research::SalvageDepot, 21),
                (Research::MaterialsReprocessing, 26),
            ],
        );
        let research_per_worker = self.specialist_yield(
            2,
            &[
                (Research::WorkshopMethods, 3),
                (Research::LabEquipment, 4),
                (Research::ResearchLab, 5),
            ],
        );
        Income {
            supplies: [
                armorers.saturating_mul(ammo_per_armorer + ammo_bonus),
                scouts.saturating_mul(fuel_per_scout),
                engineers.saturating_mul(scrap_per_engineer + scrap_bonus),
            ],
            research: workforce
                .assigned(self, Job::Research)
                .saturating_mul(research_per_worker),
        }
    }

    fn specialist_yield(&self, base: u32, upgrades: &[(Research, u32)]) -> u32 {
        upgrades
            .iter()
            .rev()
            .find(|&&(project, _)| self.researched(project))
            .map_or(base, |&(_, amount)| amount)
    }
}

#[test]
fn saves_with_no_soldiers_reassign_a_specialist() {
    use crate::platform::save;

    let mut battle = Battle::new(false);
    battle.workforce = Some(Workforce([7, 3, 4, 2, 0]));
    assert_eq!(battle.assigned(Job::Soldiers), 0);
    let bytes = save::encode_binary("All specialists", &battle).unwrap();
    let restored = save::load_bytes(&bytes).unwrap();
    assert_eq!(restored.assigned(Job::Soldiers), 1);
    assert_eq!(restored.assigned(Job::Research), 6);
    assert_eq!(restored.assigned(Job::Engineering), 3);
}
