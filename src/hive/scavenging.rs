use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::{Evolution, Hive, Side, WorkerRole};
use crate::{
    combat::{Battle, Phase},
    outposts::expeditions::Route,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ScavengeRoute {
    RootHollows,
    FallenPalisade,
    DeepRavine,
}

impl ScavengeRoute {
    pub(crate) const ALL: [Self; 3] = [Self::RootHollows, Self::FallenPalisade, Self::DeepRavine];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::RootHollows => "Nearby tunnels",
            Self::FallenPalisade => "Distant tunnels",
            Self::DeepRavine => "Remote tunnels",
        }
    }

    pub(crate) fn profile(self) -> Route {
        match self {
            Self::RootHollows => Route::Scout,
            Self::FallenPalisade => Route::Convoy,
            Self::DeepRavine => Route::Recon,
        }
    }

    pub(crate) fn costs(self) -> [u32; 2] {
        let cost = self.profile().cost_multiplier();
        [10 * cost, 3 * cost]
    }

    pub(crate) fn supply_ranges(self) -> [RangeInclusive<u32>; 3] {
        let haul = 4_u32.pow(self.profile() as u32);
        [
            26 * haul..=42 * haul,
            8 * haul..=14 * haul,
            3 * haul..=6 * haul,
        ]
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct ScavengeDeparture {
    pub route: ScavengeRoute,
    pub sent_on: u32,
    pub return_day: u32,
    pub crew: u32,
}

impl ScavengeDeparture {
    pub(crate) fn return_window(self) -> (u32, u32) {
        let (short, long) = self.route.profile().days(false).into_inner();
        (
            self.sent_on.saturating_add(short),
            self.sent_on.saturating_add(long),
        )
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) enum ScavengeReward {
    Supplies([u32; 3]),
    // Older saves can have a discovery without a haul.
    Discovery(Evolution),
    Missing,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct ScavengeReturn {
    pub route: ScavengeRoute,
    pub day: u32,
    pub returned: u32,
    pub lost: u32,
    pub reward: ScavengeReward,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery: Option<Evolution>,
}

impl Hive {
    pub(crate) fn can_scavenge(&self, route: ScavengeRoute) -> bool {
        let [biomass, resin] = route.costs();
        self.scavenging.is_none()
            && self.assigned(WorkerRole::Queen) >= route.profile().spec().crew
            && self.resources[0] >= biomass
            && self.resources[1] >= resin
    }

    fn discoverable_evolutions(&self) -> impl Iterator<Item = Evolution> + '_ {
        Evolution::ALL.into_iter().filter(|&project| {
            !self.researched(project)
                && project
                    .spec()
                    .prerequisite
                    .is_none_or(|parent| self.researched(parent))
        })
    }

    pub(crate) fn scavenge_discovery_chance(&self, route: ScavengeRoute) -> f32 {
        if self.discoverable_evolutions().next().is_some() {
            route.profile().discovery_chance()
        } else {
            0.
        }
    }

    pub(crate) fn resolve_scavenging(&mut self, day: u32, mut roll: impl FnMut() -> f32) {
        let Some(departure) = self.scavenging.filter(|trip| trip.return_day <= day) else {
            return;
        };
        self.scavenging = None;
        let route = departure.route;
        let profile = route.profile();
        let (lost, reward, discovery) = if roll() < profile.missing_chance() {
            (departure.crew, ScavengeReward::Missing, None)
        } else {
            let lost = Route::roll_casualties(&mut roll, departure.crew);
            let discovery = if roll() < self.scavenge_discovery_chance(route) {
                let eligible: Vec<_> = self.discoverable_evolutions().collect();
                let discovery = eligible[(roll() * eligible.len() as f32) as usize];
                self.evolution[discovery as usize] = true;
                Some(discovery)
            } else {
                None
            };
            let supplies = route.supply_ranges().map(|range| {
                let (low, high) = range.into_inner();
                low + (roll() * (high - low + 1) as f32) as u32
            });
            for (balance, amount) in self.resources.iter_mut().zip(supplies) {
                *balance = balance.saturating_add(amount);
            }
            self.essence_gathered = self.essence_gathered.saturating_add(supplies[2]);
            (lost, ScavengeReward::Supplies(supplies), discovery)
        };
        let returned = departure.crew - lost;
        self.population = self.population.saturating_add(returned);
        self.last_scavenge = Some(ScavengeReturn {
            route,
            day,
            returned,
            lost,
            reward,
            discovery,
        });
    }
}

impl Battle {
    pub(crate) fn launch_scavenging(&mut self, route: ScavengeRoute) -> bool {
        if self.phase != Phase::Day {
            return false;
        }
        let return_day = self.mission_return_day(route.profile().days(false));
        let Some(hive) = self.hive.as_mut().filter(|hive| hive.can_scavenge(route)) else {
            return false;
        };
        let [biomass, resin] = route.costs();
        let crew = route.profile().spec().crew;
        hive.resources[0] -= biomass;
        hive.resources[1] -= resin;
        hive.population -= crew;
        hive.scavenging = Some(ScavengeDeparture {
            route,
            sent_on: self.night,
            return_day,
            crew,
        });
        hive.ready[Side::Hive.index()] = false;
        true
    }
}

#[test]
fn longer_scavenging_missions_cost_more_and_award_larger_hauls_with_discoveries() {
    for (route, cost, haul) in [
        (ScavengeRoute::RootHollows, 1, 1),
        (ScavengeRoute::FallenPalisade, 3, 4),
        (ScavengeRoute::DeepRavine, 9, 16),
    ] {
        let crew = route.profile().spec().crew;
        let [biomass, resin] = [10 * cost, 3 * cost];
        let minimum = [26, 8, 3].map(|amount| amount * haul);
        let maximum = [42, 14, 6].map(|amount| amount * haul);
        let high = 0.999_999;
        for (rolls, expected_lost, expected_haul, found_project) in [
            ([high, high, high, 0., 0., 0., 0., 0.], 0, minimum, false),
            ([high, 0., 0., 0., 0., high, high, high], 1, maximum, true),
            ([0.; 8], crew, [0; 3], false),
        ] {
            let mut battle = Battle::siege(Side::Hive);
            let hive = battle.hive.as_mut().unwrap();
            hive.workers.fill(0);
            hive.resources = [biomass - 1, resin, 8];
            assert!(!battle.launch_scavenging(route));
            battle.hive.as_mut().unwrap().resources[0] += 1;
            assert!(battle.launch_scavenging(route));
            let hive = battle.hive.as_mut().unwrap();
            assert_eq!(hive.resources, [0, 0, 8]);
            let points = hive.evolution_points();
            let return_day = hive.scavenging.unwrap().return_day;
            let mut rolls = rolls.into_iter();
            hive.resolve_scavenging(return_day, || rolls.next().unwrap());
            let result = hive.last_scavenge.unwrap();
            assert_eq!(result.lost, expected_lost);
            assert_eq!(hive.population(), 8 - expected_lost);
            assert_eq!(hive.evolution_points(), points);
            let [biomass, resin, essence] = expected_haul;
            assert_eq!(hive.resources, [biomass, resin, 8 + essence]);
            assert_eq!(hive.essence_gathered, essence);
            match result.reward {
                ScavengeReward::Supplies(haul) => assert_eq!(haul, expected_haul),
                ScavengeReward::Missing => assert_eq!(expected_lost, crew),
                ScavengeReward::Discovery(_) => panic!("a new discovery also includes supplies"),
            }
            assert_eq!(result.discovery.is_some(), found_project);
            if let Some(project) = result.discovery {
                assert!(hive.researched(project));
                assert_eq!(project.spec().prerequisite, None);
            }
        }
    }
}
