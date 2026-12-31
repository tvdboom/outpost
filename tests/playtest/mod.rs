mod hive;
mod output;
mod strategy;

use std::{
    env::Args,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Instant,
};

use crate::{
    combat::{Battle, EnemyState, Gun, MAX_STEP, Phase, WallTile},
    hive::Side,
    outposts::{expeditions::ExpeditionMovement, research::Research},
    ui::{
        interface::Interface,
        scene::expedition::{self, ExpeditionAnimation},
    },
};
use strategy::Strategy;

const DAY_SECONDS: f64 = 5.;
const NIGHT_TIMEOUT: f64 = 240.;

const HELP: &str = "Outpost headless solo playtester
  --side SIDE           outpost (default) or hive
  --games N              games per strategy (default 512)
  --nights N             maximum nights per campaign (default 20)
  --seed N               first seed, increasing by one per game (default 1)
  --workers N            parallel workers (default up to 12)
  --strategy NAME        Outpost: stock, starter, perimeter, gunline, infantry, combined, fortress,
                         electric, logistics, salvage, all (default), variants, variant-N,
                         expeditions, combined-scout, combined-convoy, or combined-recon
                         Hive: stock, swarm, siege, air, pincer, economy, culture, royal,
                         scavenge, rush, air-rush, all (default), variants, or variant-N
  --hz N                 fixed combat frequency, at least 20 (default 20)
  --out DIRECTORY        CSV directory (default target/playtest or target/playtest-hive)
  --help                 print this help";

struct Options {
    games: usize,
    nights: u32,
    seed: u64,
    workers: usize,
    step: f64,
    side: Side,
    strategy: String,
    output: PathBuf,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            games: 512,
            nights: 20,
            seed: 1,
            workers: thread::available_parallelism().map_or(1, |n| n.get().min(12)),
            step: MAX_STEP,
            side: Side::Outpost,
            strategy: "all".into(),
            output: PathBuf::new(),
        };
        let mut args = args;
        while let Some(flag) = args.next() {
            let value = args
                .next()
                .ok_or_else(|| format!("{flag} requires a value"))?;
            match flag.as_str() {
                "--side" => {
                    options.side = match value.as_str() {
                        "outpost" => Side::Outpost,
                        "hive" => Side::Hive,
                        _ => return Err(format!("unknown side {value}")),
                    };
                }
                "--games" => options.games = number(&flag, &value)?,
                "--nights" => options.nights = number(&flag, &value)?,
                "--seed" => options.seed = number(&flag, &value)?,
                "--workers" => options.workers = number(&flag, &value)?,
                "--out" => options.output = value.into(),
                "--hz" => {
                    let hz: u32 = number(&flag, &value)?;
                    options.step = 1. / f64::from(hz);
                    if options.step > MAX_STEP {
                        return Err(format!("--hz must be at least {}", 1. / MAX_STEP));
                    }
                }
                "--strategy" => options.strategy = value,
                _ => return Err(format!("unknown option {flag}")),
            }
        }
        if options.games == 0 || options.nights == 0 || options.workers == 0 {
            return Err("--games, --nights and --workers must be positive".into());
        }
        if options.seed.checked_add(options.games as u64 - 1).is_none() {
            return Err("seed range is too large".into());
        }
        if options.output.as_os_str().is_empty() {
            options.output = match options.side {
                Side::Outpost => "target/playtest".into(),
                Side::Hive => "target/playtest-hive".into(),
            };
        }
        Ok(options)
    }
}

fn outpost_strategies(value: &str) -> Result<Vec<Strategy>, String> {
    match value {
        "all" => Ok(Strategy::ALL.to_vec()),
        "variants" => Ok((0..Strategy::VARIANT_COUNT)
            .map(Strategy::Variant)
            .collect()),
        "expeditions" => Ok(Strategy::EXPEDITIONS.to_vec()),
        _ => {
            let strategy = if let Some(value) = value.strip_prefix("variant-") {
                let index: u16 = number("--strategy", value)?;
                if index >= Strategy::VARIANT_COUNT {
                    return Err(format!(
                        "variant ID must be less than {}",
                        Strategy::VARIANT_COUNT
                    ));
                }
                Strategy::Variant(index)
            } else {
                Strategy::ALL
                    .into_iter()
                    .chain(Strategy::EXPEDITIONS)
                    .find(|strategy| strategy.name() == value)
                    .ok_or_else(|| format!("unknown strategy {value}"))?
            };
            Ok(vec![strategy])
        }
    }
}

fn number<T: std::str::FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("{flag} expects an integer, got {value}"))
}

pub(super) fn run(args: std::iter::Skip<Args>) -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = args.collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{HELP}");
        return Ok(());
    }
    let options = Options::parse(args.into_iter())?;
    match options.side {
        Side::Outpost => {
            let strategies = outpost_strategies(&options.strategy)?;
            let mut games = run_batch(&options, &strategies, play)?;
            games.sort_unstable_by_key(|game| (game.strategy, game.seed));
            fs::create_dir_all(&options.output)?;
            output::write(&options, &games)?;
        }
        Side::Hive => hive::run(&options)?,
    }
    println!("Wrote CSV results to {}.", options.output.display());
    Ok(())
}

fn run_batch<S: Copy + Sync, G: Send>(
    options: &Options,
    strategies: &[S],
    play: impl Fn(S, u64, &Options) -> G + Sync,
) -> Result<Vec<G>, String> {
    let total = options
        .games
        .checked_mul(strategies.len())
        .ok_or("game count is too large")?;
    let workers = options.workers.min(total);
    eprintln!(
        "Playing {total} games with {workers} workers (up to {} nights each).",
        options.nights
    );
    let start = Instant::now();
    let next = AtomicUsize::new(0);
    let completed = AtomicUsize::new(0);
    Ok(thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut games = Vec::new();
                    loop {
                        let job = next.fetch_add(1, Ordering::Relaxed);
                        if job >= total {
                            return games;
                        }
                        let strategy = strategies[job % strategies.len()];
                        let seed = options.seed + (job / strategies.len()) as u64;
                        games.push(play(strategy, seed, options));
                        let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
                        if done.is_multiple_of(250) || done == total {
                            eprintln!(
                                "Completed {done}/{total} games ({:.1}s).",
                                start.elapsed().as_secs_f64()
                            );
                        }
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("playtest worker failed"))
            .collect::<Vec<_>>()
    }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Cleared,
    Defeated,
    Timeout,
}

impl Outcome {
    fn name(self) -> &'static str {
        match self {
            Self::Cleared => "cleared",
            Self::Defeated => "defeated",
            Self::Timeout => "timeout",
        }
    }
}

struct Night {
    number: u32,
    outcome: Outcome,
    seconds: f64,
    first_low_ammo: Option<f64>,
    ammo_purchases: u32,
    fuel_purchases: u32,
    ammo_start: u32,
    ammo_end: u32,
    fuel_start: u32,
    fuel_end: i64,
    scrap_start: u32,
    scrap_end: u32,
    population_start: u32,
    recruits: u32,
    expedition_away: bool,
    expedition_crew_returned: u32,
    expedition_recruits: u32,
    expedition_scrap: u32,
    casualties: u32,
    soldiers: u32,
    patrollers: u32,
    kills: u32,
    breaches: usize,
    hostiles_left: usize,
    wall_fraction: f32,
    guns: [u32; Gun::ALL.len()],
}

struct Game {
    strategy: Strategy,
    seed: u64,
    nights: Vec<Night>,
    reports: Vec<crate::combat::NightReport>,
    research: Vec<(&'static str, u32)>,
}

fn play(strategy: Strategy, seed: u64, options: &Options) -> Game {
    let mut wave_rng = fastrand::Rng::with_seed(seed);
    let mut battle = Battle::siege(Side::Outpost);
    let mut interface = Interface::default();
    let mut nights = Vec::new();
    let mut research = Vec::new();
    let mut projects: Vec<_> = Research::ALL
        .iter()
        .copied()
        .filter(|project| project.available_in_workshop())
        .collect();
    for number in 1..=options.nights {
        strategy.prepare(&mut battle);
        projects.retain(|&project| {
            if battle.researched(project) {
                research.push((project.spec().name, number));
                false
            } else {
                true
            }
        });
        interface.expedition_animations.extend(
            battle
                .expeditions
                .returns
                .drain(..)
                .map(ExpeditionMovement::Return)
                .chain(battle.expeditions.movements.drain(..))
                .map(ExpeditionAnimation::new),
        );
        for _ in 0..(DAY_SECONDS / options.step).round() as u32 {
            tick(&mut battle, &mut interface, options.step);
        }
        // Begin Night in the UI completes return animations and lets departures continue.
        interface
            .expedition_animations
            .retain(|animation| !animation.movement.returning());
        let night = play_night(
            strategy,
            &mut battle,
            &mut interface,
            &mut wave_rng,
            options.step,
        );
        let finished = night.outcome != Outcome::Cleared;
        if night.outcome == Outcome::Timeout
            && options.games == 1
            && !matches!(
                options.strategy.as_str(),
                "all" | "variants" | "expeditions"
            )
        {
            for enemy in &battle.enemies {
                let state = match enemy.state {
                    EnemyState::Dead(_) if enemy.passenger_count() == 0 => continue,
                    EnemyState::Dead(_) => "carrying passengers after death",
                    EnemyState::Emerging(_) => "emerging",
                    EnemyState::Advance => "advancing",
                    EnemyState::Attack { .. } => "attacking",
                    EnemyState::Breach { .. } => "breaching",
                    EnemyState::Assault { .. } => "assaulting",
                    EnemyState::Leap(_) => "leaping",
                    EnemyState::Burrowing(_) => "burrowing",
                };
                eprintln!(
                    "Night {number}: {:?} {state} at {:?}, {:.1} HP",
                    enemy.kind, enemy.pos, enemy.life
                );
            }
        }
        nights.push(night);
        if finished {
            break;
        }
    }
    let reports = battle.take_playtest_reports();
    Game {
        strategy,
        seed,
        nights,
        reports,
        research,
    }
}

fn tick(battle: &mut Battle, interface: &mut Interface, step: f64) {
    battle.guard_jeep = Some((
        interface.show_parked_jeep(battle),
        interface
            .expedition_animations
            .front()
            .and_then(expedition::jeep_bounds),
    ));
    battle.tick(step);
    battle.sounds.clear();
    if let Some(animation) = interface.expedition_animations.front_mut() {
        animation.elapsed += step as f32;
        if expedition::finished(animation) {
            interface.expedition_animations.pop_front();
        }
    }
}

fn play_night(
    strategy: Strategy,
    battle: &mut Battle,
    interface: &mut Interface,
    wave_rng: &mut fastrand::Rng,
    step: f64,
) -> Night {
    let number = battle.night;
    let (ammo_start, fuel_start, scrap_start) = (battle.ammo, battle.fuel, battle.scrap);
    let population_start = battle.population;
    let expedition_away = battle.expeditions.has_active();
    let soldiers = battle.assigned(crate::combat::Job::Soldiers);
    let patrollers = battle.field_soldiers();
    let guns = Gun::ALL.map(|gun| {
        battle
            .mounts
            .iter()
            .filter(|mount| mount.gun == Some(gun) && battle.mount_supported(mount))
            .count() as u32
    });
    battle.start_night_with_rng(wave_rng);
    strategy.set_firing(battle);
    let mut elapsed = 0.;
    let mut next_check = 0.;
    let mut first_low_ammo = None;
    let (mut ammo_purchases, mut fuel_purchases) = (0, 0);
    while battle.phase == Phase::Night && elapsed < NIGHT_TIMEOUT {
        // A player can read stock and click the battle panel once per game second.
        if elapsed + 1e-8 >= next_check {
            let (ammo, fuel) = strategy.resupply(battle);
            ammo_purchases += ammo;
            fuel_purchases += fuel;
            next_check += 1.;
        }
        tick(battle, interface, step);
        elapsed += step;
        if battle.phase == Phase::Night && battle.ammo < 12 {
            first_low_ammo.get_or_insert(elapsed);
        }
    }
    let outcome = match battle.phase {
        Phase::Day => Outcome::Cleared,
        Phase::Lost => Outcome::Defeated,
        Phase::Night => Outcome::Timeout,
    };
    let cleared = outcome == Outcome::Cleared;
    let recruits = if cleared { battle.arrivals } else { 0 };
    let mut income = if cleared {
        battle.last_production
    } else {
        [0; 3]
    };
    let mut expedition_crew_returned = 0;
    let mut expedition_recruits = 0;
    let mut expedition_scrap = 0;
    for result in &battle.expeditions.returns {
        expedition_crew_returned += result.crew - result.lost;
        expedition_recruits += result.recruits;
        expedition_scrap += result.resources[2];
        for (total, amount) in income.iter_mut().zip(result.resources) {
            *total += amount;
        }
    }
    let [ammo_income, fuel_income, scrap_income] = income;
    // Fuel is net of dawn's antenna costs.
    let fuel_end = i64::from(battle.fuel) - i64::from(fuel_income);
    Night {
        number,
        outcome,
        seconds: elapsed,
        first_low_ammo,
        ammo_purchases,
        fuel_purchases,
        ammo_start,
        ammo_end: battle.ammo - ammo_income,
        fuel_start,
        fuel_end,
        scrap_start,
        scrap_end: battle.scrap - scrap_income,
        population_start,
        recruits,
        expedition_away,
        expedition_crew_returned,
        expedition_recruits,
        expedition_scrap,
        casualties: population_start + recruits + expedition_crew_returned + expedition_recruits
            - battle.population,
        soldiers,
        patrollers,
        kills: battle.night_kills,
        hostiles_left: battle.hostiles(),
        breaches: WallTile::all()
            .filter(|&tile| battle.wall_section(tile).integrity == 0.)
            .count(),
        wall_fraction: battle.wall / battle.wall_max,
        guns,
    }
}

#[test]
fn the_stock_outpost_can_finish_a_wave_from_the_woodland_corners() {
    let options = Options::parse(
        ["--games", "1", "--nights", "4"]
            .map(str::to_owned)
            .into_iter(),
    )
    .unwrap();
    let game = play(Strategy::Stock, 320123, &options);
    assert_eq!(game.nights.len(), 4);
    assert!(
        game.nights
            .iter()
            .all(|night| night.outcome != Outcome::Timeout)
    );
}
