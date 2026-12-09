use crate::battle::{Battle, Phase, Research};
use serde::{Deserialize, Serialize};

const MIN_CACHE: u32 = 3;
const MAX_CACHE: u32 = 11;
pub const RESERVE_CREW: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    Scout,
    Convoy,
    Recon,
}

pub struct RouteSpec {
    pub name: &'static str,
    pub crew: u32,
    pub ammo: u32,
    pub fuel: u32,
    min_days: u32,
    lost: f32,
    pub tech_chance: f32,
    pub recruit_chance: f32,
}

impl Route {
    pub const ALL: [Self; 3] = [Self::Scout, Self::Convoy, Self::Recon];

    pub const fn spec(self) -> RouteSpec {
        match self {
            Self::Scout => RouteSpec {
                name: "Road scouts",
                crew: 2,
                ammo: 18,
                fuel: 28,
                min_days: 1,
                lost: 0.075,
                tech_chance: 0.40,
                recruit_chance: 0.35,
            },
            Self::Convoy => RouteSpec {
                name: "Salvage convoy",
                crew: 4,
                ammo: 34,
                fuel: 59,
                min_days: 2,
                lost: 0.14,
                tech_chance: 0.60,
                recruit_chance: 0.60,
            },
            Self::Recon => RouteSpec {
                name: "Deep recon",
                crew: 6,
                ammo: 60,
                fuel: 104,
                min_days: 3,
                lost: 0.23,
                tech_chance: 0.80,
                recruit_chance: 0.90,
            },
        }
    }

    fn reward_multiplier(self) -> u32 {
        3_u32.pow(self.spec().min_days - 1)
    }

    fn supplies(self, cache: u32) -> [u32; 3] {
        let scale = 6 * self.reward_multiplier();
        [cache * scale * 2, (cache + 3) * scale, (cache + 1) * scale]
    }

    pub fn supply_range(self) -> [[u32; 3]; 2] {
        [self.supplies(MIN_CACHE), self.supplies(MAX_CACHE)]
    }

    pub fn recruit_range(self) -> std::ops::RangeInclusive<u32> {
        let minimum = self.reward_multiplier();
        minimum..=2 * minimum
    }

    pub fn missing_chance(self) -> f32 {
        self.spec().lost
    }

    pub const CASUALTY_CHANCE: f32 = 0.29;

    fn days(self, jeep: bool) -> std::ops::RangeInclusive<u32> {
        let min = self.spec().min_days - u32::from(jeep);
        min.max(1)..=min + 1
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
    pub fuel_spent: Option<u32>,
    pub recruits: u32,
    pub resources: [u32; 4],
}

#[derive(Serialize, Deserialize)]
pub struct Expeditions {
    pub routes: [Option<Departure>; 3],
    pub technology: u32,
    #[serde(default, rename = "jeeps", skip_serializing)]
    pub(crate) legacy_jeeps: u32,
    #[serde(skip)]
    pub(crate) movements: Vec<ExpeditionMovement>,
    #[serde(skip)]
    pub(crate) returns: Vec<ExpeditionReturn>,
}

impl Default for Expeditions {
    fn default() -> Self {
        Self {
            routes: [None, None, None],
            technology: 0,
            legacy_jeeps: 0,
            movements: Vec::new(),
            returns: Vec::new(),
        }
    }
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

    pub(crate) fn expedition_tech_bonus(&self) -> u32 {
        u32::from(self.researched(Research::FieldRecovery))
            + u32::from(self.researched(Research::ElectronicsRecovery))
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
        });
        self.expeditions
            .movements
            .push(ExpeditionMovement::Departure { route, jeep });
        true
    }

    pub(crate) fn resolve_expeditions(&mut self) {
        for route in Route::ALL {
            let slot = &mut self.expeditions.routes[route as usize];
            if !slot
                .as_ref()
                .is_some_and(|departure| departure.return_day <= self.night)
            {
                continue;
            }
            let Some(departure) = slot.take() else {
                continue;
            };
            if self.rand() < route.missing_chance() {
                continue;
            }
            let loss = if self.rand() < Route::CASUALTY_CHANCE {
                1 + (departure.crew / 2 - 1).min((self.rand() * 3.) as u32)
            } else {
                0
            };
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
            let tech = if self.rand() < spec.tech_chance {
                let scale = spec.min_days * 3;
                1 + (self.rand() * scale as f32 * 0.8) as u32
            } else {
                0
            };
            let tech = tech + self.expedition_tech_bonus();
            let [ammo, fuel, scrap] = route.supplies(cache);
            let supplies = [ammo, fuel, scrap, tech];
            self.population = self.population.saturating_add(returning);
            self.population = self.population.saturating_add(recruits);
            self.ammo = self.ammo.saturating_add(ammo);
            self.fuel = self.fuel.saturating_add(fuel);
            self.scrap = self.scrap.saturating_add(scrap);
            self.expeditions.technology += supplies[3];
            self.expeditions.returns.push(ExpeditionReturn {
                route,
                jeep: departure.jeep,
                crew: departure.crew,
                lost: loss,
                fuel_spent: departure.fuel_spent,
                recruits,
                resources: supplies,
            });
        }
    }
}
