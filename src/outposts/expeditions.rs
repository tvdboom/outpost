use crate::{
    combat::{Battle, Phase},
    outposts::research::Research,
};
use serde::{Deserialize, Serialize};

const MIN_CACHE: u32 = 3;
const MAX_CACHE: u32 = 11;
pub const RESERVE_CREW: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    // The route index is the number of extra nights compared with a scout.
    Scout,
    Convoy,
    Recon,
}

pub struct RouteSpec {
    pub name: &'static str,
    pub crew: u32,
    pub ammo: u32,
    pub fuel: u32,
    lost: f32,
    tech_chance: f32,
    pub recruit_chance: f32,
}

impl Route {
    pub const ALL: [Self; 3] = [Self::Scout, Self::Convoy, Self::Recon];

    pub const fn spec(self) -> RouteSpec {
        let (name, crew, ammo, fuel, lost, tech_chance, recruit_chance) = match self {
            Self::Scout => ("Road scouts", 2, 18, 36, 0.075, 0.40, 0.35),
            Self::Convoy => ("Salvage convoy", 4, 45, 80, 0.14, 0.60, 0.60),
            Self::Recon => ("Deep recon", 6, 95, 180, 0.23, 0.80, 0.90),
        };
        RouteSpec {
            name,
            crew,
            ammo,
            fuel,
            lost,
            tech_chance,
            recruit_chance,
        }
    }

    pub(crate) const fn cost_multiplier(self) -> u32 {
        3_u32.pow(self as u32)
    }

    fn haul_multiplier(self) -> u32 {
        // Longer routes trade crew time and supplies for larger hauls and recruit pools.
        match self {
            Self::Scout => 1,
            Self::Convoy => 3,
            Self::Recon => 7,
        }
    }

    fn supplies(self, cache: u32) -> [u32; 3] {
        let scale = 6 * self.haul_multiplier();
        [cache * scale * 2, (cache + 3) * scale, (cache + 1) * scale]
    }

    pub fn supply_range(self) -> [[u32; 3]; 2] {
        [self.supplies(MIN_CACHE), self.supplies(MAX_CACHE)]
    }

    pub fn recruit_range(self) -> std::ops::RangeInclusive<u32> {
        let minimum = 3_u32.pow(self as u32);
        minimum..=2 * minimum
    }

    pub fn missing_chance(self) -> f32 {
        self.spec().lost
    }

    pub const CASUALTY_CHANCE: f32 = 0.29;

    pub(crate) fn days(self, jeep: bool) -> std::ops::RangeInclusive<u32> {
        let min = 1 + self as u32 - u32::from(jeep);
        min.max(1)..=min + 1
    }

    pub(crate) fn discovery_chance(self) -> f32 {
        self.spec().tech_chance
    }

    pub(crate) fn roll_casualties(mut roll: impl FnMut() -> f32, crew: u32) -> u32 {
        if roll() < Self::CASUALTY_CHANCE {
            1 + (crew / 2 - 1).min((roll() * 3.) as u32)
        } else {
            0
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Departure {
    #[serde(alias = "dawn")]
    pub return_day: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dispatched_on: Option<u32>,
    pub crew: u32,
    pub jeep: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fuel_spent: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ammo_spent: Option<u32>,
}

impl Departure {
    pub(crate) fn return_window(&self, route: Route, today: u32) -> (u32, u32) {
        let (short, long) = route.days(self.jeep).into_inner();
        if let Some(day) = self.dispatched_on {
            return (day.saturating_add(short), day.saturating_add(long));
        }

        // Older saves record the scheduled arrival but omit the dispatch day.
        let spread = long - short;
        let earliest = self
            .return_day
            .saturating_sub(spread)
            .max(today.saturating_add(1));
        (earliest, earliest.saturating_add(spread))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ExpeditionMovement {
    Departure { route: Route, jeep: bool },
    Return(ExpeditionReturn),
}

impl ExpeditionMovement {
    pub(crate) fn uses_jeep(self) -> bool {
        match self {
            Self::Departure { jeep, .. } => jeep,
            Self::Return(result) => result.jeep,
        }
    }

    pub(crate) fn returning(self) -> bool {
        matches!(self, Self::Return(_))
    }

    pub(crate) fn soldiers(self) -> u32 {
        match self {
            Self::Departure { route, .. } => route.spec().crew,
            Self::Return(result) => result.crew - result.lost,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ExpeditionReturn {
    pub route: Route,
    pub jeep: bool,
    pub crew: u32,
    pub lost: u32,
    pub ammo_spent: u32,
    pub fuel_spent: Option<u32>,
    pub recruits: u32,
    pub resources: [u32; 3],
    pub technology: Option<Research>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Expeditions {
    pub routes: [Option<Departure>; 3],
    // Older saves used this count as a research balance before workforce assignments.
    pub technology: u32,
    #[serde(default, rename = "jeeps", skip_serializing)]
    pub(crate) legacy_jeeps: u32,
    #[serde(skip)]
    pub(crate) movements: Vec<ExpeditionMovement>,
    #[serde(skip)]
    pub(crate) returns: Vec<ExpeditionReturn>,
}

impl Expeditions {
    pub(crate) fn has_active(&self) -> bool {
        self.routes.iter().any(Option::is_some)
    }
}

impl Battle {
    pub(crate) fn jeep_parked(&self) -> bool {
        self.researched(Research::Jeep)
            && !self
                .expeditions
                .routes
                .iter()
                .flatten()
                .any(|route| route.jeep)
    }

    pub(crate) fn expedition_tech_chance(&self, route: Route) -> f32 {
        if self.discoverable_technologies().next().is_none() {
            return 0.;
        }
        let upgrades = [Research::FieldRecovery, Research::ElectronicsRecovery]
            .into_iter()
            .filter(|&research| self.researched(research))
            .count();
        (route.discovery_chance() * (1. + 0.10 * upgrades as f32)).min(1.)
    }

    pub(crate) fn has_undiscovered_technologies(&self) -> bool {
        self.undiscovered_technologies().next().is_some()
    }

    fn undiscovered_technologies(&self) -> impl Iterator<Item = Research> + '_ {
        Research::ALL
            .into_iter()
            .filter(|&research| research.available_in_workshop() && !self.researched(research))
    }

    fn discoverable_technologies(&self) -> impl Iterator<Item = Research> + '_ {
        self.undiscovered_technologies().filter(|&research| {
            research
                .prerequisite()
                .is_none_or(|required| self.researched(required))
        })
    }

    fn discover_expedition_technology(&mut self, route: Route) -> Option<Research> {
        let chance = self.expedition_tech_chance(route);
        if self.rand() >= chance {
            return None;
        }

        let roll = self.rand();
        let candidates: Vec<_> = self.discoverable_technologies().collect();
        let technology = candidates[(roll * candidates.len() as f32) as usize];
        self.mark_researched(technology);
        Some(technology)
    }

    pub(crate) fn expedition_days(&self, route: Route) -> std::ops::RangeInclusive<u32> {
        route.days(self.researched(Research::Jeep))
    }

    fn expedition_fuel(&self, route: Route) -> u32 {
        let cost = route.spec().fuel;
        cost - if self.researched(Research::RouteMapping) {
            cost / 4
        } else {
            0
        }
    }

    pub fn quote_expedition(&self, route: Route) -> (bool, u32) {
        let spec = route.spec();
        let fuel = self.expedition_fuel(route);
        let allowed = self.phase == Phase::Day
            && !self.expeditions.has_active()
            && self.expedition_crew() >= spec.crew
            && self.ammo >= spec.ammo
            && self.fuel >= fuel;
        (allowed, fuel)
    }

    pub fn launch_expedition(&mut self, route: Route) -> bool {
        let (allowed, fuel) = self.quote_expedition(route);
        if !allowed {
            return false;
        }
        let spec = route.spec();
        self.ammo -= spec.ammo;
        self.fuel -= fuel;
        self.send_expedition_crew(spec.crew);
        let jeep = self.researched(Research::Jeep);
        let return_day = self.expedition_return_day(route);
        self.expeditions.routes[route as usize] = Some(Departure {
            return_day,
            dispatched_on: Some(self.night),
            crew: spec.crew,
            jeep,
            fuel_spent: Some(fuel),
            ammo_spent: Some(spec.ammo),
        });
        self.expeditions
            .movements
            .push(ExpeditionMovement::Departure { route, jeep });
        true
    }

    pub(crate) fn resolve_expeditions(&mut self) {
        for route in Route::ALL {
            let slot = &mut self.expeditions.routes[route as usize];
            if slot
                .as_ref()
                .is_none_or(|departure| departure.return_day > self.night)
            {
                continue;
            }
            let Some(departure) = slot.take() else {
                continue;
            };
            if self.rand() < route.missing_chance() {
                continue;
            }
            let loss = Route::roll_casualties(|| self.rand(), departure.crew);
            let returning = departure.crew - loss;
            let spec = route.spec();
            let recruits = if self.rand() < spec.recruit_chance {
                let (low, high) = route.recruit_range().into_inner();
                low + (self.rand() * (high - low + 1) as f32) as u32
            } else {
                0
            };
            let cache =
                (MIN_CACHE as f32 + self.rand() * (MAX_CACHE - MIN_CACHE + 1) as f32) as u32;
            let [ammo, fuel, scrap] = route.supplies(cache);
            let result = ExpeditionReturn {
                route,
                jeep: departure.jeep,
                crew: departure.crew,
                lost: loss,
                // Saves before the cost rebalance omit the starting ammo cost.
                ammo_spent: departure.ammo_spent.unwrap_or(match route {
                    Route::Scout => 18,
                    Route::Convoy => 34,
                    Route::Recon => 60,
                }),
                fuel_spent: departure.fuel_spent,
                recruits,
                resources: [ammo, fuel, scrap],
                technology: self.discover_expedition_technology(route),
            };
            self.population = self.population.saturating_add(returning);
            self.population = self.population.saturating_add(result.recruits);
            self.ammo = self.ammo.saturating_add(ammo);
            self.fuel = self.fuel.saturating_add(fuel);
            self.scrap = self.scrap.saturating_add(scrap);
            self.expeditions.returns.push(result);
        }
    }
}
