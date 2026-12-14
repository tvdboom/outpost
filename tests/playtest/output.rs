use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufWriter, Write},
};

use super::{Game, Options, Outcome};
use crate::combat::Gun;

pub(super) fn write(options: &Options, games: &[Game]) -> io::Result<()> {
    let open = |name| File::create(options.output.join(name)).map(BufWriter::new);
    let mut campaigns = open("games.csv")?;
    let mut nights = open("nights.csv")?;
    let mut research = open("research.csv")?;
    let mut enemies = open("enemies.csv")?;
    let mut weapons = open("weapons.csv")?;
    writeln!(
        campaigns,
        "strategy,seed,variant,nights_cleared,last_night,outcome,hz"
    )?;
    write!(
        nights,
        "strategy,seed,variant,night,outcome,seconds,first_ammo_below_12,ammo_purchases,fuel_purchases,ammo_start,ammo_end,fuel_start,fuel_end_net_dawn_broadcast,scrap_start,scrap_end,population_start,recruits,casualties,soldiers,patrollers,kills,breaches,hostiles_left,wall_fraction,expedition_away,expedition_crew_returned,expedition_recruits,expedition_scrap"
    )?;
    for gun in Gun::ALL {
        write!(nights, ",{}", quoted(gun.spec().name))?;
    }
    writeln!(nights)?;
    writeln!(research, "strategy,seed,variant,project,first_night")?;
    writeln!(
        enemies,
        "strategy,night,kind,games_present,killed,structure_damage,soldiers_killed"
    )?;
    writeln!(
        weapons,
        "strategy,night,weapon,games_present,weapon_count,damage"
    )?;

    let mut reports = Reports::default();
    for game in games {
        let last = game.nights.last().expect("at least one night is played");
        let strategy = game.strategy.name();
        let seed = game.seed;
        let variant = game
            .strategy
            .variant()
            .map_or_else(String::new, |index| index.to_string());
        let nights_cleared = last.number - u32::from(last.outcome != Outcome::Cleared);
        writeln!(
            campaigns,
            "{strategy},{seed},{variant},{},{},{},{:.0}",
            nights_cleared,
            last.number,
            last.outcome.name(),
            options.step.recip()
        )?;
        for night in &game.nights {
            let first_low = night
                .first_low_ammo
                .map_or(String::new(), |t| format!("{t:.3}"));
            writeln!(
                nights,
                "{strategy},{seed},{variant},{},{},{:.3},{first_low},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.4},{},{},{},{},{}",
                night.number,
                night.outcome.name(),
                night.seconds,
                night.ammo_purchases,
                night.fuel_purchases,
                night.ammo_start,
                night.ammo_end,
                night.fuel_start,
                night.fuel_end,
                night.scrap_start,
                night.scrap_end,
                night.population_start,
                night.recruits,
                night.casualties,
                night.soldiers,
                night.patrollers,
                night.kills,
                night.breaches,
                night.hostiles_left,
                night.wall_fraction,
                night.expedition_away,
                night.expedition_crew_returned,
                night.expedition_recruits,
                night.expedition_scrap,
                night.guns.map(|count| count.to_string()).join(",")
            )?;
        }
        for &(name, number) in &game.research {
            writeln!(
                research,
                "{strategy},{seed},{variant},{},{number}",
                quoted(name)
            )?;
        }
        reports.add(game);
    }
    for ((strategy, night, kind), row) in reports.enemies {
        writeln!(
            enemies,
            "{strategy},{night},{},{},{},{:.2},{}",
            quoted(kind),
            row.games,
            row.killed,
            row.damage,
            row.casualties
        )?;
    }
    for ((strategy, night, weapon), row) in reports.weapons {
        writeln!(
            weapons,
            "{strategy},{night},{},{},{},{:.2}",
            quoted(weapon),
            row.games,
            row.count,
            row.damage
        )?;
    }
    campaigns.flush()?;
    nights.flush()?;
    research.flush()?;
    enemies.flush()?;
    weapons.flush()?;
    Ok(())
}

fn quoted(label: &str) -> String {
    format!("\"{}\"", label.replace('"', "\"\""))
}

type ReportKey = (&'static str, u32, &'static str);

#[derive(Default)]
struct EnemyTotals {
    games: u64,
    killed: u64,
    damage: f64,
    casualties: u64,
}

#[derive(Default)]
struct WeaponTotals {
    games: u64,
    count: u64,
    damage: f64,
}

#[derive(Default)]
struct Reports {
    enemies: BTreeMap<ReportKey, EnemyTotals>,
    weapons: BTreeMap<ReportKey, WeaponTotals>,
}

impl Reports {
    fn add(&mut self, game: &Game) {
        let strategy = game.strategy.name();
        for report in &game.reports {
            for (kind, tally) in &report.enemies {
                let row = self
                    .enemies
                    .entry((strategy, report.night, kind.brood().name))
                    .or_default();
                row.games += 1;
                row.killed += u64::from(tally.killed);
                row.damage += f64::from(tally.structure_damage);
                row.casualties += u64::from(tally.soldiers_killed);
            }
            for weapon in &report.weapons {
                let row = self
                    .weapons
                    .entry((strategy, report.night, weapon.source.name()))
                    .or_default();
                row.games += 1;
                row.count += u64::from(weapon.count);
                row.damage += f64::from(weapon.damage);
            }
        }
    }
}
