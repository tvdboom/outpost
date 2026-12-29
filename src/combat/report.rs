use serde::{Deserialize, Serialize};

use super::{Battle, Enemy, GuardWeapon, Gun, Kind, TrapKind, hit_enemy};
use crate::hive::Culture;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum WeaponSource {
    Mount(Gun),
    Guard(GuardWeapon),
    Trap(TrapKind),
    ElectricFence,
    Marine(GuardWeapon),
    #[serde(alias = "Kick")]
    Knife,
}

impl WeaponSource {
    pub(crate) fn infantry(weapon: GuardWeapon, marine: bool) -> Self {
        if marine {
            Self::Marine(weapon)
        } else {
            Self::Guard(weapon)
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Mount(gun) => gun.spec().name,
            Self::Guard(GuardWeapon::Rifle) => "Soldier rifle",
            Self::Guard(GuardWeapon::Bazooka) => "Soldier bazooka",
            Self::Marine(GuardWeapon::Rifle) => "Marine rifle",
            Self::Marine(GuardWeapon::Bazooka) => "Marine bazooka",
            Self::Knife => "Knife",
            Self::Trap(trap) => trap.name(),
            Self::ElectricFence => "Electric fence",
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct WeaponDamage {
    pub(crate) source: WeaponSource,
    pub(crate) count: u32,
    pub(crate) damage: f32,
}

impl WeaponDamage {
    pub(crate) fn damage_per_weapon(&self) -> f32 {
        self.damage / self.count.max(1) as f32
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct EnemyTally {
    #[serde(default)]
    pub(crate) spawned: u32,
    pub(crate) killed: u32,
    pub(crate) structure_damage: f32,
    #[serde(default)]
    pub(crate) soldier_damage: f32,
    pub(crate) soldiers_killed: u32,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct NightReport {
    pub(crate) night: u32,
    pub(crate) weapons: Vec<WeaponDamage>,
    pub(crate) enemies: Vec<(Kind, EnemyTally)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) automated_cultures: Vec<Culture>,
    // Older reports did not track deployments or damage to soldiers.
    #[serde(default)]
    pub(crate) has_brood_stats: bool,
}

impl NightReport {
    pub(super) fn new(battle: &Battle) -> Self {
        let mut report = Self {
            night: battle.night,
            weapons: Vec::new(),
            enemies: Vec::new(),
            automated_cultures: Vec::new(),
            has_brood_stats: true,
        };
        let mounts = battle
            .mounts
            .iter()
            .filter(|mount| battle.mount_supported(mount))
            .filter_map(|mount| mount.gun.map(WeaponSource::Mount));
        let soldiers = battle
            .guards
            .iter()
            .map(|guard| WeaponSource::infantry(guard.weapon, guard.marine));
        let traps = battle
            .traps
            .iter()
            .filter(|trap| trap.kind.barrier_max_health().is_none())
            .map(|trap| WeaponSource::Trap(trap.kind));
        let fence = (battle.fence.electric && battle.fence.has_standing_panels())
            .then_some(WeaponSource::ElectricFence);
        for source in mounts.chain(soldiers).chain(traps).chain(fence) {
            report.weapon(source).count += 1;
        }
        report
    }

    fn weapon(&mut self, source: WeaponSource) -> &mut WeaponDamage {
        if let Some(index) = self.weapons.iter().position(|row| row.source == source) {
            return &mut self.weapons[index];
        }
        // Only show knives in reports where the infantry actually used them.
        let count = if source == WeaponSource::Knife {
            self.weapons
                .iter()
                .filter(|row| {
                    matches!(row.source, WeaponSource::Guard(_) | WeaponSource::Marine(_))
                })
                .map(|row| row.count)
                .sum()
        } else {
            0
        };
        self.weapons.push(WeaponDamage {
            source,
            count,
            damage: 0.,
        });
        self.weapons.last_mut().unwrap()
    }

    fn enemy(&mut self, kind: Kind) -> &mut EnemyTally {
        if let Some(index) = self.enemies.iter().position(|(enemy, _)| *enemy == kind) {
            return &mut self.enemies[index].1;
        }
        self.enemies.push((kind, EnemyTally::default()));
        &mut self.enemies.last_mut().unwrap().1
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct NightHistory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) current: Option<NightReport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) completed: Vec<NightReport>,
}

impl NightHistory {
    pub(super) fn merge_brood_tallies(&mut self) {
        for report in self.current.iter_mut().chain(&mut self.completed) {
            for (kind, tally) in std::mem::take(&mut report.enemies) {
                let row = report.enemy(kind);
                row.spawned = row.spawned.saturating_add(tally.spawned);
                row.killed = row.killed.saturating_add(tally.killed);
                row.structure_damage += tally.structure_damage;
                row.soldier_damage += tally.soldier_damage;
                row.soldiers_killed = row.soldiers_killed.saturating_add(tally.soldiers_killed);
            }
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.current.is_none() && self.completed.is_empty()
    }

    pub(super) fn finish(&mut self) {
        if let Some(report) = self.current.take() {
            self.completed.push(report);
        }
    }

    pub(super) fn enemy_spawned(&mut self, kind: Kind) {
        if let Some(report) = &mut self.current {
            report.enemy(kind).spawned += 1;
        }
    }

    pub(super) fn hit_enemy(
        &mut self,
        enemy: &mut Enemy,
        damage: f32,
        source: WeaponSource,
    ) -> bool {
        let before = enemy.life;
        let killed = hit_enemy(enemy, damage);
        if let Some(report) = &mut self.current {
            let weapon = report.weapon(source);
            weapon.damage += before - enemy.life;
            if killed {
                report.enemy(enemy.kind).killed += 1;
            }
        }
        killed
    }

    pub(super) fn structure_damage(&mut self, night: u32, kind: Kind, damage: f32) {
        if damage > 0.
            && let Some(report) = self.report(night)
        {
            report.enemy(kind).structure_damage += damage;
        }
    }

    pub(super) fn soldier_kills(&mut self, night: u32, kind: Kind, kills: u32) {
        if kills > 0
            && let Some(report) = self.report(night)
        {
            report.enemy(kind).soldiers_killed += kills;
        }
    }

    pub(super) fn soldier_hit(&mut self, night: u32, kind: Kind, before: f32, after: f32) {
        if before > after
            && let Some(report) = self.report(night)
        {
            let tally = report.enemy(kind);
            tally.soldier_damage += before - after;
            tally.soldiers_killed += u32::from(after == 0.);
        }
    }

    fn report(&mut self, night: u32) -> Option<&mut NightReport> {
        self.current
            .as_mut()
            .filter(|report| report.night == night)
            // Record late damage in the report for the night it happened.
            .or_else(|| {
                self.completed
                    .iter_mut()
                    .rev()
                    .find(|report| report.night == night)
            })
    }
}
