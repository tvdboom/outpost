use crate::battle::{Battle, Phase};
use serde::{Deserialize, Serialize};

const MIN_CACHE: u32 = 3;
const MAX_CACHE: u32 = 11;
const TECH_CHANCE: f32 = 0.61;
const RECRUIT_CHANCE: f32 = 0.42;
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
    pub nights: u32,
    lost: f32,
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
                nights: 1,
                lost: 0.075,
            },
            Self::Convoy => RouteSpec {
                name: "Salvage convoy",
                crew: 4,
                ammo: 34,
                fuel: 59,
                nights: 2,
                lost: 0.14,
            },
            Self::Recon => RouteSpec {
                name: "Deep recon",
                crew: 6,
                ammo: 60,
                fuel: 104,
                nights: 3,
                lost: 0.23,
            },
        }
    }

    fn haul_scale(self, jeep: bool) -> u32 {
        (self as u32 + 1) * if jeep { 4 } else { 3 }
    }

    fn supplies(self, cache: u32, jeep: bool) -> [u32; 3] {
        let scale = self.haul_scale(jeep);
        [cache * scale * 2, (cache + 3) * scale, (cache + 1) * scale]
    }

    pub fn supply_range(self, jeep: bool) -> [[u32; 3]; 2] {
        [
            self.supplies(MIN_CACHE, jeep),
            self.supplies(MAX_CACHE, jeep),
        ]
    }

    pub fn missing_chance(self, jeep: bool) -> f32 {
        self.spec().lost * if jeep { 0.38 } else { 1. }
    }

    pub fn casualty_chance(jeep: bool) -> f32 {
        if jeep { 0.11 } else { 0.29 }
    }

    pub fn bonus_chances() -> [f32; 2] {
        [TECH_CHANCE, RECRUIT_CHANCE]
    }

    pub fn fuel_cost(self, jeep: bool) -> u32 {
        self.spec().fuel + if jeep { 8 } else { 0 }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Departure {
    pub dawn: u32,
    pub crew: u32,
    pub jeep: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Debrief {
    pub route: Route,
    pub returning: u32,
    pub crew: u32,
    pub recruits: u32,
    pub resources: [u32; 4],
    pub missing: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Expeditions {
    pub routes: [Option<Departure>; 3],
    pub recent: Vec<Debrief>,
    pub technology: u32,
    pub jeeps: u32,
    pub prefer_jeep: bool,
}

impl Default for Expeditions {
    fn default() -> Self {
        Self {
            routes: [None, None, None],
            recent: Vec::new(),
            technology: 0,
            jeeps: 0,
            prefer_jeep: true,
        }
    }
}

impl Expeditions {
    pub fn available_jeeps(&self) -> u32 {
        self.jeeps
            - self
                .routes
                .iter()
                .flatten()
                .filter(|route| route.jeep)
                .count() as u32
    }

    pub fn jeep_cost(&self) -> (u32, u32) {
        (7 + self.jeeps * 3, 64 + self.jeeps * 14)
    }
}

impl Battle {
    pub fn quote_expedition(&self, route: Route) -> (bool, bool, u32) {
        let spec = route.spec();
        let jeep = self.expeditions.prefer_jeep
            && self.expeditions.available_jeeps() > 0
            && self.fuel >= route.fuel_cost(true);
        let fuel = route.fuel_cost(jeep);
        let allowed = self.phase == Phase::Day
            && self.expeditions.routes[route as usize].is_none()
            && self.expedition_crew() >= spec.crew
            && self.ammo >= spec.ammo
            && self.fuel >= fuel;
        (allowed, jeep, fuel)
    }

    pub fn launch_expedition(&mut self, route: Route) -> bool {
        let (allowed, jeep, fuel) = self.quote_expedition(route);
        if !allowed {
            return false;
        }
        let spec = route.spec();
        self.ammo -= spec.ammo;
        self.fuel -= fuel;
        self.send_expedition_crew(spec.crew);
        self.expeditions.routes[route as usize] = Some(Departure {
            dawn: self.night + spec.nights,
            crew: spec.crew,
            jeep,
        });
        true
    }

    pub fn repair_jeep(&mut self) {
        let (technology, scrap) = self.expeditions.jeep_cost();
        if self.phase != Phase::Day
            || self.expeditions.jeeps >= 3
            || self.expeditions.technology < technology
            || self.scrap < scrap
        {
            return;
        }
        self.expeditions.technology -= technology;
        self.scrap -= scrap;
        self.expeditions.jeeps += 1;
    }

    pub(crate) fn resolve_expeditions(&mut self) {
        for route in Route::ALL {
            let slot = &mut self.expeditions.routes[route as usize];
            if !slot
                .as_ref()
                .is_some_and(|departure| departure.dawn <= self.night)
            {
                continue;
            }
            let Some(departure) = slot.take() else {
                continue;
            };
            let missing = self.rand() < route.missing_chance(departure.jeep);
            if missing {
                if departure.jeep {
                    self.expeditions.jeeps = self.expeditions.jeeps.saturating_sub(1);
                }
                self.record_debrief(Debrief {
                    route,
                    returning: 0,
                    crew: departure.crew,
                    recruits: 0,
                    resources: [0; 4],
                    missing: true,
                });
                continue;
            }
            let loss = if self.rand() < Route::casualty_chance(departure.jeep) {
                1 + (departure.crew / 2 - 1).min((self.rand() * 3.) as u32)
            } else {
                0
            };
            let returning = departure.crew - loss;
            let scale = route.haul_scale(departure.jeep);
            let recruits = if self.rand() < RECRUIT_CHANCE {
                1 + (self.rand() * scale as f32 * 0.53) as u32
            } else {
                0
            };
            let cache =
                (MIN_CACHE as f32 + self.rand() * (MAX_CACHE - MIN_CACHE + 1) as f32) as u32;
            let tech = if self.rand() < TECH_CHANCE {
                1 + (self.rand() * scale as f32 * 0.8) as u32
            } else {
                0
            };
            let [ammo, fuel, scrap] = route.supplies(cache, departure.jeep);
            let supplies = [ammo, fuel, scrap, tech];
            self.population = self.population.saturating_add(returning + recruits);
            self.ammo += supplies[0];
            self.fuel += supplies[1];
            self.scrap += supplies[2];
            self.expeditions.technology += supplies[3];
            self.record_debrief(Debrief {
                route,
                returning,
                crew: departure.crew,
                recruits,
                resources: supplies,
                missing: false,
            });
        }
    }

    fn record_debrief(&mut self, debrief: Debrief) {
        self.expeditions.recent.insert(0, debrief);
        self.expeditions.recent.truncate(6);
    }
}
