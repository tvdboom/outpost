#[path = "hive_strategy.rs"]
mod strategy;

use std::{
    fs::{self, File},
    io::{BufWriter, Write},
};

use crate::{
    combat::{Battle, Phase, WallTile},
    hive::Side,
};

use super::{DAY_SECONDS, NIGHT_TIMEOUT, Options, run_batch};
use strategy::Strategy;

struct Game {
    strategy: Strategy,
    seed: u64,
    nights: Vec<Night>,
}

struct Night {
    number: u32,
    phase: Phase,
    seconds: f64,
    brood: usize,
    army_capacity: usize,
    workers: u32,
    breaches: usize,
    population: u32,
    ammo: u32,
    wall_fraction: f32,
    night_orders: u32,
    culture_casts: u32,
}

fn play(strategy: Strategy, seed: u64, options: &Options) -> Game {
    let mut battle = Battle::siege(Side::Hive);
    battle.seed_hive_playtest(seed);
    let mut wave_rng = fastrand::Rng::with_seed(seed);
    let mut nights = Vec::new();
    for number in 1..=options.nights {
        strategy.prepare(&mut battle, seed);
        let hive = battle.hive.as_ref().unwrap();
        let army = hive.army_capacity();
        let workers = hive.population();
        for _ in 0..(DAY_SECONDS / options.step).round() as u32 {
            battle.tick(options.step);
            battle.sounds.clear();
        }
        battle.start_night_with_rng(&mut wave_rng);
        assert_ne!(
            battle.phase,
            Phase::Day,
            "Hive must bring brood to the assault"
        );
        let mut elapsed = 0.;
        let mut next_check = 0.;
        let (mut night_orders, mut culture_casts) = (0, 0);
        while battle.phase == Phase::Night && elapsed < NIGHT_TIMEOUT {
            if elapsed + 1e-8 >= next_check {
                let (orders, casts) = strategy.command(&mut battle);
                night_orders += orders;
                culture_casts += casts;
                next_check += 0.5;
            }
            battle.tick(options.step);
            battle.sounds.clear();
            elapsed += options.step;
        }
        nights.push(Night {
            number,
            phase: battle.phase,
            seconds: elapsed,
            brood: army.brood,
            army_capacity: army.total,
            workers,
            breaches: WallTile::all()
                .filter(|&tile| battle.wall_section(tile).integrity == 0.)
                .count(),
            population: battle.population
                - if battle.phase == Phase::Day {
                    battle.arrivals
                } else {
                    0
                },
            ammo: battle.ammo,
            wall_fraction: battle.wall / battle.wall_max,
            night_orders,
            culture_casts,
        });
        if battle.phase != Phase::Day {
            break;
        }
    }
    Game {
        strategy,
        seed,
        nights,
    }
}

pub(super) fn run(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    let strategies = Strategy::select(&options.strategy)?;
    let mut games = run_batch(options, &strategies, play)?;
    games.sort_unstable_by_key(|game| (game.strategy, game.seed));
    fs::create_dir_all(&options.output)?;
    let mut campaigns = BufWriter::new(File::create(options.output.join("games.csv"))?);
    let mut nights = BufWriter::new(File::create(options.output.join("nights.csv"))?);
    writeln!(campaigns, "strategy,seed,variant,last_night,outcome,hz")?;
    writeln!(
        nights,
        "strategy,seed,variant,night,outcome,seconds,brood,army_capacity,workers,breaches,outpost_population,outpost_ammo,wall_fraction,night_orders,culture_casts"
    )?;
    for game in games {
        let name = game.strategy.name();
        let seed = game.seed;
        let variant = game
            .strategy
            .variant()
            .map_or_else(String::new, |index| index.to_string());
        let last = game.nights.last().expect("at least one night is played");
        let outcome = match last.phase {
            Phase::Lost => "won",
            Phase::Day => "capped",
            Phase::Night => "timeout",
        };
        writeln!(
            campaigns,
            "{name},{seed},{variant},{},{outcome},{:.0}",
            last.number,
            options.step.recip()
        )?;
        for night in game.nights {
            let outcome = match night.phase {
                Phase::Lost => "won",
                Phase::Day => "repelled",
                Phase::Night => "timeout",
            };
            writeln!(
                nights,
                "{name},{seed},{variant},{},{outcome},{:.3},{},{},{},{},{},{},{:.4},{},{}",
                night.number,
                night.seconds,
                night.brood,
                night.army_capacity,
                night.workers,
                night.breaches,
                night.population,
                night.ammo,
                night.wall_fraction,
                night.night_orders,
                night.culture_casts,
            )?;
        }
    }
    campaigns.flush()?;
    nights.flush()?;
    Ok(())
}

#[test]
fn solo_defender_repels_first_night_ground_rushes() {
    // These rushes defeated the old opening from each of the four tunnels.
    for hz in ["20", "60"] {
        let options = Options::parse(
            ["--side", "hive", "--nights", "1", "--hz", hz]
                .map(str::to_owned)
                .into_iter(),
        )
        .unwrap();
        for seed in [610_024, 610_009, 610_054, 610_163] {
            let game = play(Strategy::Rush, seed, &options);
            assert_eq!(game.nights[0].phase, Phase::Day, "{seed} at {hz} Hz");
        }
    }
}
