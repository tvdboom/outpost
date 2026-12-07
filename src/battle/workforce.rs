use serde::{Deserialize, Serialize};

use crate::expeditions::RESERVE_CREW;

use super::{Battle, Phase, Research, guard::MAX_GUARDS};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Job {
    Research,
    Engineering,
    Armory,
    Expeditions,
    Soldiers,
}

impl Job {
    pub(crate) const ALL: [Self; 5] = [
        Self::Research,
        Self::Engineering,
        Self::Armory,
        Self::Expeditions,
        Self::Soldiers,
    ];

    pub(crate) const fn details(self) -> (&'static str, &'static str) {
        match self {
            Self::Research => ("Research", "+2 research points per worker"),
            Self::Engineering => ("Engineering", "+9 scrap per worker"),
            Self::Armory => ("Armory", "+23 ammo per worker"),
            Self::Expeditions => ("Expeditions", "+8 fuel per worker · available for trips"),
            Self::Soldiers => ("Soldiers", "Defend the outpost using shared ammo"),
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Workforce([u32; Job::ALL.len()]);

impl Workforce {
    pub(super) const STARTING: Self = Self([3, 3, 4, 2, 0]);

    fn count(self, job: Job) -> u32 {
        self.0[job as usize]
    }

    fn assigned(self) -> u32 {
        self.0.iter().copied().sum()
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
    pub(crate) fn restore_legacy_workforce(&mut self) {
        if self.workforce.is_none() {
            self.workforce = Some(self.work.migrate(self.population));
            self.research_points = self.research_points.max(self.expeditions.technology);
        }
    }

    fn workforce(&self) -> Workforce {
        self.workforce
            .unwrap_or_else(|| self.work.migrate(self.population))
    }

    pub(crate) fn assigned(&self, job: Job) -> u32 {
        self.workforce().count(job)
    }

    pub(crate) fn unassigned(&self) -> u32 {
        self.population.saturating_sub(self.workforce().assigned())
    }

    pub(crate) fn job_limit(&self, job: Job) -> u32 {
        let room = self.assigned(job) + self.unassigned();
        if job == Job::Soldiers {
            room.min(MAX_GUARDS as u32)
        } else {
            room
        }
    }

    pub(crate) fn assign(&mut self, job: Job, count: u32) {
        if self.phase != Phase::Day {
            return;
        }
        self.restore_legacy_workforce();
        let mut workforce = self.workforce();
        workforce.0[job as usize] = count.min(self.job_limit(job));
        self.workforce = Some(workforce);
    }

    pub(crate) fn expedition_crew(&self) -> u32 {
        (self.unassigned() + self.assigned(Job::Expeditions))
            .min(self.population.saturating_sub(RESERVE_CREW))
    }

    pub(crate) fn send_expedition_crew(&mut self, crew: u32) {
        let staffed = crew.saturating_sub(self.unassigned());
        self.assign(Job::Expeditions, self.assigned(Job::Expeditions) - staffed);
        self.population -= crew;
    }

    pub(crate) fn production(&self) -> Income {
        let reserve = self.unassigned();
        let ammo = 48_u32
            .saturating_add(reserve.saturating_mul(5))
            .saturating_add(self.assigned(Job::Armory).saturating_mul(23));
        let fuel = 9_u32
            .saturating_add(reserve)
            .saturating_add(self.assigned(Job::Expeditions).saturating_mul(8));
        let scrap = 8_u32
            .saturating_add(reserve)
            .saturating_add(self.assigned(Job::Engineering).saturating_mul(9));
        let fuel_bonus = if self.researched(Research::ClosedLoopStills) {
            fuel / 2
        } else if self.researched(Research::FuelRecovery) {
            fuel / 4
        } else {
            0
        };
        let scrap_bonus = if self.researched(Research::ReclamationBench) {
            scrap / 2
        } else if self.researched(Research::SalvageSorting) {
            scrap / 4
        } else {
            0
        };
        Income {
            supplies: [
                ammo,
                fuel.saturating_add(fuel_bonus),
                scrap.saturating_add(scrap_bonus),
            ],
            research: self.assigned(Job::Research).saturating_mul(2),
        }
    }
}
