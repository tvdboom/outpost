use crate::{
    combat::{Battle, EnemyState, Kind, orders::PlayerOrder},
    hive::{
        Approach, AssaultPhase, Culture, Evolution, Formation, Order, OrderCategory, ScavengePlan,
        ScavengeRoute, Tactic, WaveOrder, WaveSettings, WorkerRole,
    },
};

use super::super::number;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Strategy {
    Stock,
    Swarm,
    Siege,
    Air,
    Pincer,
    Economy,
    Culture,
    Royal,
    Scavenge,
    Rush,
    AirRush,
    Variant(u16),
}

#[derive(Clone, Copy)]
enum Routes {
    Spread,
    Repeat,
    Pincer,
    Adapt,
}

#[derive(Clone, Copy)]
enum Commands {
    Rally,
    Release,
}

impl Strategy {
    const BUILDS: [Self; 8] = [
        Self::Swarm,
        Self::Siege,
        Self::Air,
        Self::Pincer,
        Self::Economy,
        Self::Culture,
        Self::Royal,
        Self::Scavenge,
    ];
    const ROUTES: [Routes; 4] = [
        Routes::Spread,
        Routes::Repeat,
        Routes::Pincer,
        Routes::Adapt,
    ];
    const VARIANTS: u16 = Self::BUILDS.len() as u16 * Self::ROUTES.len() as u16 * 4;

    pub(super) fn select(name: &str) -> Result<Vec<Self>, String> {
        let mut named = [Self::Stock, Self::Rush, Self::AirRush]
            .into_iter()
            .chain(Self::BUILDS);
        match name {
            "all" => Ok(named.collect()),
            "variants" => Ok((0..Self::VARIANTS).map(Self::Variant).collect()),
            _ if name.starts_with("variant-") => {
                let index = number("--strategy", &name["variant-".len()..])?;
                if index >= Self::VARIANTS {
                    return Err(format!("variant ID must be less than {}", Self::VARIANTS));
                }
                Ok(vec![Self::Variant(index)])
            }
            _ => named
                .find(|strategy| strategy.name() == name)
                .map(|strategy| vec![strategy])
                .ok_or_else(|| format!("unknown Hive strategy {name}")),
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Stock => "stock",
            Self::Swarm => "swarm",
            Self::Siege => "siege",
            Self::Air => "air",
            Self::Pincer => "pincer",
            Self::Economy => "economy",
            Self::Culture => "culture",
            Self::Royal => "royal",
            Self::Scavenge => "scavenge",
            Self::Rush => "rush",
            Self::AirRush => "air-rush",
            Self::Variant(_) => "variant",
        }
    }

    pub(super) fn variant(self) -> Option<u16> {
        match self {
            Self::Variant(index) => Some(index),
            _ => None,
        }
    }

    fn plan(self) -> (Self, Routes, Commands, bool) {
        if let Self::Variant(index) = self {
            return (
                Self::BUILDS[usize::from(index % 8)],
                Self::ROUTES[usize::from(index / 8 % 4)],
                if index & 32 == 0 {
                    Commands::Rally
                } else {
                    Commands::Release
                },
                index & 64 != 0,
            );
        }
        let (routes, commands, fast_growth) = match self {
            Self::Swarm | Self::Rush | Self::AirRush => (Routes::Repeat, Commands::Release, false),
            Self::Siege => (Routes::Adapt, Commands::Release, false),
            Self::Air => (Routes::Spread, Commands::Release, false),
            Self::Pincer => (Routes::Pincer, Commands::Release, false),
            Self::Economy | Self::Royal => (Routes::Adapt, Commands::Release, true),
            Self::Culture | Self::Scavenge => (Routes::Pincer, Commands::Rally, true),
            _ => (Routes::Spread, Commands::Rally, false),
        };
        (self, routes, commands, fast_growth)
    }

    pub(super) fn prepare(self, battle: &mut Battle, seed: u64) {
        if self == Self::Stock {
            return;
        }
        let (build, routes, _, fast_growth) = self.plan();
        build.assign(battle, fast_growth);
        build.research(battle);
        build.buy_brood(battle);
        build.deploy(battle, routes, seed);
    }

    fn assign(self, battle: &mut Battle, fast_growth: bool) {
        use WorkerRole::{Biomass, Essence, Evolution as Scholars, Resin};
        let hive = battle.hive.as_ref().unwrap();
        let population = hive.population();
        let study = if self == Self::Swarm { 1 } else { 2 };
        let workforce = [
            (Scholars, (population / 7).clamp(study, 15)),
            (Essence, (population / 5).clamp(2, 20)),
            (
                Biomass,
                (population / 5).clamp(1, if hive.resources[0] > 170 { 4 } else { 28 }),
            ),
            (
                Resin,
                (population / 8).clamp(1, if hive.resources[1] > 45 { 2 } else { 10 }),
            ),
        ];
        let mut remaining = population.saturating_sub(if fast_growth {
            population.div_ceil(2)
        } else {
            population / 4
        });
        let desired = workforce.map(|(role, count)| {
            let workers = count.min(remaining);
            remaining -= workers;
            (role, workers)
        });
        for (role, workers) in desired {
            if workers < battle.hive.as_ref().unwrap().assigned(role) {
                issue(
                    battle,
                    Order::Assign {
                        chamber: role as usize,
                        workers,
                    },
                );
            }
        }
        for (role, workers) in desired {
            issue(
                battle,
                Order::Assign {
                    chamber: role as usize,
                    workers,
                },
            );
        }
    }

    fn research(self, battle: &mut Battle) {
        use Evolution::*;
        if battle.night == 1 {
            match self {
                Self::Rush => {
                    issue(battle, Order::Evolve(Kind::SandSpider));
                    return;
                }
                Self::AirRush => {
                    issue(battle, Order::Research(WingedBrood));
                    issue(battle, Order::Evolve(Kind::FireWasp));
                    return;
                }
                _ => {}
            }
        }
        let projects: &[Evolution] = match self {
            Self::Swarm | Self::Rush => &[
                DeepBrood,
                HuskBrood,
                IncubationBeds,
                SpringTendons,
                NurseryExpansion,
                AdrenalGlands,
                DeepNurseries,
                VenomBrood,
                LeapingBrood,
                NestingBrood,
                RelentlessSwarm,
            ],
            Self::Siege => &[
                ChitinBrood,
                BurrowingBrood,
                SiegeBrood,
                IncubationBeds,
                LayeredCarapace,
                GravecoilBrood,
                ReinforcedCarapace,
                BastionBrood,
                MortarBrood,
            ],
            Self::Air | Self::AirRush => &[
                WingedBrood,
                SkyBrood,
                IncubationBeds,
                ShroudedBrood,
                Slipstream,
                FlintwingBrood,
                NurseryExpansion,
                DeepNurseries,
            ],
            Self::Pincer => &[
                WingedBrood,
                ChitinBrood,
                IncubationBeds,
                BurrowingBrood,
                DeepBrood,
                HuskBrood,
                SpringTendons,
                SkyBrood,
                NurseryExpansion,
                SiegeBrood,
                GravecoilBrood,
            ],
            Self::Economy => &[
                ScavengerCastes,
                IncubationBeds,
                NurseryExpansion,
                DeepNurseries,
                ResinForaging,
                WingedBrood,
                ChitinBrood,
                BurrowingBrood,
                SiegeBrood,
                GravecoilBrood,
            ],
            Self::Culture => &[
                CultureChamber,
                ChitinBrood,
                IncubationBeds,
                BurrowingBrood,
                SiegeBrood,
                GravecoilBrood,
                DeepBrood,
                HuskBrood,
                NurseryExpansion,
            ],
            Self::Royal => &[
                ChitinBrood,
                BurrowingBrood,
                SiegeBrood,
                GravecoilBrood,
                RoyalBrood,
                IncubationBeds,
                NurseryExpansion,
                SiegePlates,
                CrushingMandibles,
            ],
            Self::Scavenge => &[
                ScentTrails,
                SafePassage,
                GuidedSearch,
                WingedBrood,
                ChitinBrood,
                BurrowingBrood,
                SiegeBrood,
                GravecoilBrood,
                RoyalBrood,
                IncubationBeds,
            ],
            _ => unreachable!(),
        };
        let mut opening = vec![EggStudies];
        if self != Self::Swarm {
            opening.push(EssenceForaging);
        }
        for &project in opening.iter().chain(projects) {
            if !battle.hive.as_ref().unwrap().researched(project)
                && !issue(battle, Order::Research(project))
            {
                break;
            }
        }
        match self {
            Self::Culture if battle.hive.as_ref().unwrap().researched(CultureChamber) => {
                for culture in [Culture::Acid, Culture::Rebirth] {
                    issue(battle, Order::UnlockCulture(culture));
                }
                for culture in [Culture::Acid, Culture::Rebirth] {
                    if battle.hive.as_ref().unwrap().cultures.knows(culture) {
                        issue(
                            battle,
                            Order::SetCultureSelection {
                                culture,
                                selected: true,
                            },
                        );
                    }
                }
            }
            Self::Scavenge => {
                let hive = battle.hive.as_ref().unwrap();
                let plan = ScavengePlan {
                    safe_passage: hive.researched(SafePassage),
                    target: hive
                        .researched(GuidedSearch)
                        .then(|| {
                            hive.discoverable_evolutions()
                                .find(|project| projects.contains(project))
                        })
                        .flatten(),
                };
                for route in ScavengeRoute::ALL.into_iter().rev() {
                    if issue(battle, Order::Scavenge(route, plan)) {
                        break;
                    }
                }
            }
            _ => {}
        }
        // Keep enough Essence for the next project before buying assault orders or mutations.
        let hive = battle.hive.as_ref().unwrap();
        let budget = hive.essence().saturating_sub(
            projects
                .iter()
                .find(|&&project| !hive.researched(project))
                .map_or(0, |p| p.spec().essence),
        );
        if budget >= 12 {
            let category = if battle.night.is_multiple_of(2) {
                OrderCategory::Formation
            } else {
                OrderCategory::Tactic
            };
            issue(battle, Order::Discover(category));
            let kind = self
                .roster()
                .iter()
                .copied()
                .max_by_key(|&kind| battle.hive.as_ref().unwrap().army_kind(kind))
                .unwrap();
            if battle.hive.as_ref().unwrap().mutation_price(kind) <= budget - 6 {
                issue(battle, Order::Evolve(kind));
            }
        }
    }

    fn roster(self) -> &'static [Kind] {
        use Kind::*;
        match self {
            Self::Swarm | Self::Rush => &[BroodSpider, SpringCricket, MossWeevil, SandSpider],
            Self::Siege => &[
                Bombardier,
                RhinoBeetle,
                SlateCentipede,
                RedScorpion,
                RootGrub,
                StagBeetle,
                SandSpider,
            ],
            Self::Air | Self::AirRush => {
                &[LanternMoth, Flintwing, DiveDragonfly, FireWasp, SandSpider]
            }
            Self::Royal => &[
                CrownTarantula,
                SlateCentipede,
                RedScorpion,
                RootGrub,
                StagBeetle,
                SandSpider,
            ],
            _ => &[
                CrownTarantula,
                SlateCentipede,
                RedScorpion,
                RootGrub,
                FireWasp,
                StagBeetle,
                SandSpider,
            ],
        }
    }

    fn buy_brood(self, battle: &mut Battle) {
        for &kind in self.roster() {
            let hive = battle.hive.as_ref().unwrap();
            let mut count = hive.affordable_brood(kind);
            if self == Self::Culture && kind.brood().resin != 0 {
                count = count.min(hive.resources[1].saturating_sub(14) / kind.brood().resin);
            }
            let hatch = hive.hatch_for_purchase(kind);
            issue(battle, Order::AddBrood(hatch, count));
        }
    }

    fn deploy(self, battle: &mut Battle, routes: Routes, seed: u64) {
        let base = (seed % Approach::ALL.len() as u64) as usize;
        let focus = battle.defender_focus().map(|(side, _)| side);
        for phase in AssaultPhase::ALL {
            let hive = battle.hive.as_ref().unwrap();
            let formations: &[Formation] = match self {
                Self::Siege | Self::Royal => &[
                    Formation::Vanguard,
                    Formation::Concentrated,
                    Formation::Phalanx,
                ],
                Self::Air | Self::AirRush => &[Formation::Spearhead, Formation::Encirclement],
                _ => &[
                    Formation::Pincer,
                    Formation::Concentrated,
                    Formation::Phalanx,
                ],
            };
            let tactics: &[Tactic] = match self {
                Self::Siege | Self::Royal => &[Tactic::Stampede, Tactic::Harden, Tactic::Ambush],
                Self::Air | Self::AirRush => &[Tactic::Slipstream, Tactic::Veil],
                _ => &[Tactic::Frenzy, Tactic::Harden],
            };
            let formation = formations
                .iter()
                .copied()
                .find(|&f| hive.order_unlocked(WaveOrder::Formation(f)))
                .unwrap_or_default();
            let tactic = tactics
                .iter()
                .copied()
                .find(|&t| hive.order_unlocked(WaveOrder::Tactic(t)))
                .unwrap_or_default();
            let adapt = Approach::ALL[(base + battle.night as usize / 2) % 4];
            let approach = match routes {
                Routes::Adapt if focus == Some(adapt) => Approach::ALL[(adapt as usize + 1) % 4],
                Routes::Adapt => adapt,
                _ => Approach::ALL[base],
            };
            let mut settings = WaveSettings::default()
                .with_formation(formation)
                .with_tactic(tactic);
            for side in Approach::ALL {
                let keep = match routes {
                    Routes::Spread => true,
                    Routes::Pincer => side == approach || side == Approach::ALL[(base + 2) % 4],
                    Routes::Repeat | Routes::Adapt => side == approach,
                };
                if !keep {
                    settings = settings.toggle_approach(side);
                }
            }
            issue(battle, Order::ChangeWave(phase, settings));
        }
        if self == Self::Rush {
            let hive = battle.hive.as_ref().unwrap();
            let wave = if battle.night.is_multiple_of(2) {
                AssaultPhase::Opening
            } else {
                AssaultPhase::Main
            };
            let count = hive.army_kind(Kind::SandSpider);
            issue(
                battle,
                Order::SetWaveBrood {
                    kind: Kind::SandSpider,
                    phase: wave,
                    count,
                },
            );
        }
    }

    pub(super) fn command(self, battle: &mut Battle) -> (u32, u32) {
        if self == Self::Stock {
            return (0, 0);
        }
        let (_, _, command, _) = self.plan();
        let hive = battle.hive.as_ref().unwrap();
        let phase = hive.current_wave(battle.time);
        let live = battle.hostiles();
        let action = match command {
            Commands::Release if phase != AssaultPhase::Reserve => Some(Order::ReleaseWave(phase)),
            Commands::Release if live >= 3 => Some(Order::Rally),
            Commands::Rally if live >= 3 => Some(Order::Rally),
            _ => None,
        };
        let ordered = action.is_some_and(|action| issue(battle, action));
        let prepared = battle.hive.as_ref().unwrap().cultures.prepared;
        let mut casts = 0;
        if battle
            .hive
            .as_ref()
            .unwrap()
            .researched(Evolution::CultureChamber)
        {
            for culture in prepared {
                let enough_targets = match culture {
                    Culture::Bloom => {
                        battle.last_culture_chance().is_some() || battle.night_kills >= 6
                    }
                    Culture::Molt => {
                        battle
                            .enemies
                            .iter()
                            .filter(|enemy| {
                                enemy.life < enemy.max_life * 0.75
                                    && !matches!(
                                        enemy.state,
                                        EnemyState::Dead(_) | EnemyState::Emerging(_)
                                    )
                            })
                            .count()
                            >= 3
                    }
                    Culture::Echo => battle
                        .hive
                        .as_ref()
                        .unwrap()
                        .pending_wave(phase)
                        .first()
                        .is_some_and(|hatch| hatch.kind.breeding_cost() >= 5),
                    Culture::Pact | Culture::Rush => live >= 5,
                    Culture::Acid | Culture::Rebirth => true,
                };
                if enough_targets && issue(battle, Order::ActivateCulture(culture)) {
                    casts += 1;
                }
            }
        }
        (u32::from(ordered), casts)
    }
}

fn issue(battle: &mut Battle, order: Order) -> bool {
    battle.issue(PlayerOrder::Hive(order))
}
