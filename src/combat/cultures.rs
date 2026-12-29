use super::*;
use crate::hive::{BroodPath, Culture, Evolution, Side};

const RIPE: f32 = 3.;
const CAUSTIC: f32 = 7.;
const EXPIRED: f32 = 12.;
const ACID_RANGE: f32 = meters_to_world(10.);
const ACID_DAMAGE: f32 = 45.;
const CLOUD_RADIUS: f32 = meters_to_world(12.);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BloomStage {
    Spores,
    Hatch(usize),
    Acid,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CulturePreview {
    Bloom {
        clouds: usize,
        young: usize,
        acid: usize,
    },
    Count(usize),
    Brood(Kind),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AcidTarget {
    Wall(WallTile),
    Fence(FencePanel),
}

enum Reaction {
    Cloud,
    Hatch(usize),
    Acid(AcidTarget),
    Revive,
    Heal,
    Pact,
    Rush,
}

impl Enemy {
    pub(super) fn remains_age(&self) -> Option<f32> {
        match self.state {
            EnemyState::Dead(age) if !self.ability_state.consumed && age < EXPIRED => Some(age),
            _ => None,
        }
    }
}

impl Battle {
    pub(crate) fn fermenting(&self) -> bool {
        self.phase == Phase::Night
            && self.hive.as_ref().is_some_and(|hive| {
                hive.researched(Evolution::CultureChamber)
                    && hive
                        .cultures
                        .prepared
                        .iter()
                        .any(|&culture| culture.uses_remains() && !hive.cultures.spent(culture))
            })
    }

    // Let the last casualties ripen before dawn. Dead brood never count as hostiles.
    pub(crate) fn last_culture_chance(&self) -> Option<f32> {
        if !self.fermenting() {
            return None;
        }
        let hive = self.hive.as_ref()?;
        let youngest = self
            .enemies
            .iter()
            .filter_map(Enemy::remains_age)
            .reduce(f32::min)?;
        let remaining = RIPE + 1.5 - youngest;
        if remaining <= 0. {
            return None;
        }
        hive.cultures
            .prepared
            .iter()
            .any(|&culture| {
                culture.uses_remains()
                    && !hive.cultures.spent(culture)
                    && hive.can_pay_culture(culture)
                    && (culture != Culture::Acid || self.culture_preview(culture).is_some())
            })
            .then_some(remaining)
    }

    fn acid_target(&self, pos: Vec2) -> Option<AcidTarget> {
        let tile = WallTile::at_position(pos);
        let wall = tile.contact(pos).distance_squared(pos);
        let panel = FencePanel::at_contact(pos);
        let fence = (pos.abs().max_element() - FENCE).powi(2);
        let hits_wall = wall <= ACID_RANGE.powi(2) && self.wall_section(tile).integrity > 0.;
        let hits_fence = self.fence.built
            && fence <= ACID_RANGE.powi(2)
            && self.fence.panel_integrity(panel) > 0.;
        if hits_fence && (!hits_wall || fence < wall) {
            Some(AcidTarget::Fence(panel))
        } else if hits_wall {
            Some(AcidTarget::Wall(tile))
        } else {
            None
        }
    }

    fn bloom_reaction(&self, enemy: &Enemy) -> Option<Reaction> {
        let age = enemy.remains_age()?;
        if age < RIPE {
            return Some(Reaction::Cloud);
        }
        if age >= CAUSTIC
            && let Some(target) = self.acid_target(enemy.pos)
        {
            return Some(Reaction::Acid(target));
        }
        Some(Reaction::Hatch(
            1 + usize::from(enemy.kind.brood_path() == BroodPath::Armor),
        ))
    }

    pub(crate) fn bloom_stage(&self, enemy: &Enemy) -> Option<BloomStage> {
        match self.bloom_reaction(enemy)? {
            Reaction::Cloud => Some(BloomStage::Spores),
            Reaction::Hatch(count) => Some(BloomStage::Hatch(count)),
            Reaction::Acid(_) => Some(BloomStage::Acid),
            _ => unreachable!(),
        }
    }

    // Resolve every target against the same field. New gnawers and broken wall
    // sections must not change later reactions in this cast.
    fn reactions(&self, culture: Culture) -> Vec<(usize, Reaction)> {
        let enemies = self.enemies.iter().enumerate();
        if culture == Culture::Rebirth {
            return enemies
                .filter(|(_, e)| e.remains_age().is_some())
                .max_by_key(|(_, e)| (e.kind.breeding_cost(), e.id))
                .map(|(i, _)| (i, Reaction::Revive))
                .into_iter()
                .collect();
        }
        let reactions: Vec<_> = enemies
            .filter_map(|(i, e)| {
                let reaction = match culture {
                    Culture::Bloom => self.bloom_reaction(e)?,
                    Culture::Acid if e.remains_age().is_some() => {
                        Reaction::Acid(self.acid_target(e.pos)?)
                    }
                    Culture::Molt
                        if e.available() && (e.life < e.max_life || e.burn > 0. || e.slow > 0.) =>
                    {
                        Reaction::Heal
                    }
                    Culture::Pact if e.available() => Reaction::Pact,
                    Culture::Rush if e.inspectable() => Reaction::Rush,
                    _ => return None,
                };
                Some((i, reaction))
            })
            .collect();
        // With no further attackers a cloud alone would spend the last cast for nothing.
        if culture == Culture::Bloom
            && !reactions.is_empty()
            && reactions.iter().all(|(_, r)| matches!(r, Reaction::Cloud))
            && self
                .hive
                .as_ref()
                .is_some_and(|hive| hive.spawned == hive.wave.len())
            && self.hostiles() == 0
        {
            return Vec::new();
        }
        reactions
    }

    fn next_echo(&self) -> Option<Kind> {
        let hive = self.hive.as_ref()?;
        let kind = hive.wave.get(hive.spawned)?.kind;
        if self.solo_opponent() == Some(Side::Hive) {
            // Solo waves also contain group hatches. Echo duplicates one individual.
            (hive.hatch_size(kind) == 1).then_some(kind)
        } else {
            hive.assault_schedule.get(hive.spawned)?;
            Some(kind)
        }
    }

    pub(super) fn automated_echo(&mut self) {
        if self.solo_opponent() != Some(Side::Hive) {
            return;
        }
        let hive = self.hive.as_ref().unwrap();
        if !hive.researched(Evolution::CultureChamber)
            || !hive.cultures.prepared.contains(&Culture::Echo)
            || hive.cultures.spent(Culture::Echo)
            || !hive.can_pay_culture(Culture::Echo)
            || self.time < hive.next_hatch
        {
            return;
        }
        let Some(kind) = self.next_echo() else {
            return;
        };
        // Wait for the strongest remaining individual instead of copying a scout.
        let strongest = hive.wave[hive.spawned..]
            .iter()
            .filter(|hatch| hive.hatch_size(hatch.kind) == 1)
            .map(|hatch| hatch.kind.difficulty_level())
            .max();
        if strongest == Some(kind.difficulty_level()) {
            self.activate_culture(Culture::Echo);
        }
    }

    pub(super) fn tick_automated_cultures(&mut self, step: f64) {
        if self.phase != Phase::Night || self.solo_opponent() != Some(Side::Hive) {
            return;
        }
        let hive = self.hive.as_ref().unwrap();
        if !hive.researched(Evolution::CultureChamber) {
            return;
        }
        let all_hatched = hive.spawned == hive.wave.len();
        let last_stand = all_hatched && self.hostiles() == 0;
        let now = f64::from(self.total_time);
        // Reassess the battlefield four times per second, and once before dawn.
        if (now * 4.).floor() == ((now - step) * 4.).floor() && !last_stand {
            return;
        }
        let candidate = hive
            .cultures
            .prepared
            .iter()
            .copied()
            .filter(|&culture| {
                culture != Culture::Echo
                    && !hive.cultures.spent(culture)
                    && hive.can_pay_culture(culture)
            })
            .filter_map(|culture| {
                self.automated_culture_score(culture, all_hatched, last_stand)
                    .map(|score| (culture, score))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((culture, _)) = candidate {
            self.activate_culture(culture);
        }
    }

    fn automated_culture_score(
        &self,
        culture: Culture,
        all_hatched: bool,
        last_stand: bool,
    ) -> Option<f32> {
        let reactions = self.reactions(culture);
        let &(first, _) = reactions.first()?;
        match culture {
            Culture::Bloom => {
                let mut score = 0.;
                let mut clouds = Vec::new();
                let mut expiring = false;
                for (i, reaction) in &reactions {
                    match reaction {
                        Reaction::Hatch(count) => score += *count as f32,
                        Reaction::Acid(_) => score += 2.,
                        Reaction::Cloud => clouds.push(self.enemies[*i].pos),
                        _ => unreachable!(),
                    }
                    expiring |= self.enemies[*i]
                        .remains_age()
                        .is_some_and(|age| age >= EXPIRED - 1.);
                }
                let sheltered = self
                    .enemies
                    .iter()
                    .filter(|enemy| {
                        enemy.inspectable()
                            && (enemy.life < enemy.max_life
                                || matches!(enemy.state, EnemyState::Attack { .. }))
                            && clouds
                                .iter()
                                .any(|pos| enemy.pos.distance_squared(*pos) <= CLOUD_RADIUS.powi(2))
                    })
                    .count();
                let total = score + sheltered as f32 * 0.6;
                (total >= 3. || ((all_hatched || expiring) && score >= 1.)).then_some(total)
            }
            Culture::Acid => self.automated_acid_score(&reactions, last_stand),
            Culture::Rebirth => {
                let fallen = &self.enemies[first];
                let cost = fallen.kind.breeding_cost();
                let hive = self.hive.as_ref().unwrap();
                let future = hive.wave[hive.spawned..]
                    .iter()
                    .map(|hatch| hatch.kind.breeding_cost());
                let active = self
                    .enemies
                    .iter()
                    .filter(|enemy| enemy.life > 0.)
                    .map(|enemy| enemy.kind.breeding_cost());
                let strongest = future.chain(active).max().unwrap_or(0);
                (fallen.boss
                    || cost >= 4 && cost >= strongest.saturating_sub(1)
                    || (all_hatched && strongest == 0))
                    .then_some(cost as f32 + if fallen.boss { 3. } else { 0. })
            }
            Culture::Molt => {
                let mut score = 0.;
                let mut valuable = false;
                for (i, _) in &reactions {
                    let enemy = &self.enemies[*i];
                    let missing = 1. - enemy.life / enemy.max_life;
                    let afflicted = enemy.burn > 0. || enemy.slow > 0.;
                    score += missing.clamp(0., 0.25) + if afflicted { 0.1 } else { 0. };
                    valuable |= (enemy.boss || enemy.kind.breeding_cost() >= 5) && missing >= 0.25;
                }
                (score >= 0.6 || valuable || (all_hatched && score >= 0.25))
                    .then_some(score * 5. + f32::from(valuable as u8))
            }
            Culture::Pact => {
                let engaged = reactions.iter().filter(|(i, _)| {
                    let enemy = &self.enemies[*i];
                    enemy.life >= enemy.max_life * 0.4
                        && enemy.confusion.is_none()
                        && matches!(
                            enemy.state,
                            EnemyState::Attack { .. }
                                | EnemyState::Assault {
                                    attack: Some(_),
                                    ..
                                }
                        )
                });
                let (count, elite) = engaged.fold((0, false), |(count, elite), (i, _)| {
                    let enemy = &self.enemies[*i];
                    (
                        count + 1,
                        elite || enemy.boss || enemy.kind.breeding_cost() >= 6,
                    )
                });
                // The health sacrifice applies to all active brood, even those out of reach.
                (elite
                    || (count * 2 >= reactions.len() && count >= if all_hatched { 2 } else { 3 }))
                .then_some(count as f32 + if elite { 2. } else { 0. })
            }
            Culture::Rush => {
                let mut advancing = [0; WALL_SIDES.len()];
                let mut elite_under_fire = false;
                for (i, _) in &reactions {
                    let enemy = &self.enemies[*i];
                    if enemy.confusion.is_some() {
                        continue;
                    }
                    let flank = match enemy.state {
                        EnemyState::Advance => {
                            let distance = enemy.pos.abs().max_element() - FORT;
                            let speed = enemy.movement_speed(self.moat);
                            // Look for brood closing on the wall with room to use the buff.
                            if distance < speed * 0.6 || distance > speed * 4. {
                                continue;
                            }
                            WallTile::at_position(enemy.pos).side()
                        }
                        EnemyState::Breach { tile, .. } => tile.side(),
                        _ => continue,
                    };
                    advancing[flank] += 1;
                    elite_under_fire |= (enemy.boss || enemy.kind.breeding_cost() >= 6)
                        && (enemy.damage_flash > 0. || enemy.burn > 0.);
                }
                let largest_push = advancing.into_iter().max().unwrap_or(0);
                (elite_under_fire || largest_push >= if all_hatched { 2 } else { 4 })
                    .then_some(largest_push as f32 + if elite_under_fire { 2. } else { 0. })
            }
            Culture::Echo => None,
        }
    }

    fn automated_acid_score(
        &self,
        reactions: &[(usize, Reaction)],
        last_stand: bool,
    ) -> Option<f32> {
        let mut hits_by_target = Vec::new();
        for (_, reaction) in reactions {
            let Reaction::Acid(target) = reaction else {
                unreachable!();
            };
            if let Some((_, hits)) = hits_by_target.iter_mut().find(|(t, _)| t == target) {
                *hits += 1;
            } else {
                hits_by_target.push((*target, 1));
            }
        }

        let mut damage = 0.;
        let mut exploitable_breach = false;
        for (target, hits) in hits_by_target {
            let (remaining, per_hit, center) = match target {
                AcidTarget::Wall(tile) => (
                    self.wall_section(tile).integrity,
                    ACID_DAMAGE * self.material.protection() / self.section_capacity(),
                    tile.center(),
                ),
                AcidTarget::Fence(panel) => (
                    self.fence.panel_integrity(panel),
                    ACID_DAMAGE / self.fence.panel_capacity(),
                    panel.center(),
                ),
            };
            let potential = per_hit * hits as f32;
            // Stacked corpses cannot do more damage than the section has health.
            damage += potential.min(remaining);
            exploitable_breach |= potential >= remaining
                && self.enemies.iter().any(|enemy| {
                    enemy.inspectable()
                        && !enemy.kind.flies()
                        && enemy.pos.distance_squared(center) <= meters_to_world(18.).powi(2)
                });
        }
        (exploitable_breach || damage >= 1.25 || last_stand)
            .then_some(damage * 2. + if exploitable_breach { 2. } else { 0. })
    }

    pub(crate) fn culture_seconds_left(&self, culture: Culture) -> Option<f32> {
        match culture {
            Culture::Pact => self
                .enemies
                .iter()
                .filter(|e| e.life > 0. && e.ability_state.pact_left > 0.)
                .map(|e| e.ability_state.pact_left)
                .reduce(f32::max),
            Culture::Rush => self
                .enemies
                .iter()
                .filter(|e| e.life > 0. && e.ability_state.rush_left > 0.)
                .map(|e| e.ability_state.rush_left)
                .reduce(f32::max),
            Culture::Bloom => self
                .effects
                .iter()
                .filter(|fx| matches!(fx.kind, FxKind::SporeCloud))
                .map(|fx| fx.life - fx.age)
                .reduce(f32::max),
            _ => None,
        }
    }

    pub(crate) fn culture_preview(&self, culture: Culture) -> Option<CulturePreview> {
        if culture == Culture::Echo {
            return self.next_echo().map(CulturePreview::Brood);
        }
        let reactions = self.reactions(culture);
        let &(first, _) = reactions.first()?;
        Some(match culture {
            Culture::Rebirth => CulturePreview::Brood(self.enemies[first].kind),
            Culture::Bloom => {
                let (mut clouds, mut young, mut acid) = (0, 0, 0);
                for (_, reaction) in reactions {
                    match reaction {
                        Reaction::Cloud => clouds += 1,
                        Reaction::Hatch(n) => young += n,
                        Reaction::Acid(_) => acid += 1,
                        _ => unreachable!(),
                    }
                }
                CulturePreview::Bloom {
                    clouds,
                    young,
                    acid,
                }
            }
            _ => CulturePreview::Count(reactions.len()),
        })
    }

    pub(super) fn activate_culture(&mut self, culture: Culture) -> bool {
        if self.phase != Phase::Night {
            return false;
        }
        let reactions = if culture == Culture::Echo {
            if self.next_echo().is_none() {
                return false;
            }
            Vec::new()
        } else {
            let targets = self.reactions(culture);
            if targets.is_empty() {
                return false;
            }
            targets
        };
        let Some(hive) = &mut self.hive else {
            return false;
        };
        if !hive.spend_culture(culture) {
            return false;
        }
        if culture == Culture::Echo {
            hive.cultures.echo = true;
        }
        if self.solo_opponent() == Some(Side::Hive)
            && let Some(report) = &mut self.night_history.current
        {
            report.automated_cultures.push(culture);
        }
        for (i, reaction) in reactions {
            let enemy = &mut self.enemies[i];
            let (pos, kind, facing, size) = (enemy.pos, enemy.kind, enemy.facing, enemy.size());
            enemy.ability_state.consumed = culture.uses_remains();
            match reaction {
                Reaction::Heal => {
                    enemy.life = (enemy.life + enemy.max_life * 0.25).min(enemy.max_life);
                    enemy.burn = 0.;
                    enemy.slow = 0.;
                }
                Reaction::Pact => {
                    enemy.life *= 0.85;
                    enemy.ability_state.pact_left = 5.;
                }
                Reaction::Rush => enemy.ability_state.rush_left = 5.,
                Reaction::Cloud => {
                    self.effect(FxKind::SporeCloud, pos, facing, 5., CLOUD_RADIUS);
                    continue;
                }
                Reaction::Acid(target) => {
                    self.acid_strike(target, pos, kind);
                    continue;
                }
                Reaction::Hatch(count) => self.hatch_from_remains(i, Kind::DustMite, count, false),
                Reaction::Revive => self.hatch_from_remains(i, kind, 1, true),
            }
            self.effect(
                FxKind::CulturePulse(culture),
                pos,
                facing,
                0.8,
                size.max(36.),
            );
        }
        true
    }

    fn hatch_from_remains(&mut self, index: usize, kind: Kind, count: usize, revive: bool) {
        let e = &self.enemies[index];
        let (pos, tangent, group) = (e.pos, e.facing.perp(), e.ability_state.group);
        let (bonus, boss) = (e.assault_bonus, revive && e.boss);
        let inside = pos.abs().max_element() < FORT;
        let state = if inside && !kind.flies() {
            EnemyState::Assault {
                tile: WallTile::at_position(pos),
                attack: None,
            }
        } else {
            EnemyState::Advance
        };
        for j in 0..count {
            let mut start = pos + tangent * (j as f32 - (count - 1) as f32 * 0.5) * 14.;
            if (start.abs().max_element() < FORT) != inside {
                start = pos;
            }
            self.spawn_enemy(kind, boss, start, state);
            let new = self.enemies.last_mut().unwrap();
            new.ability_state.group = group;
            if revive {
                new.life *= 0.5;
                new.assault_bonus = bonus;
            }
        }
    }

    fn acid_strike(&mut self, target: AcidTarget, pos: Vec2, kind: Kind) {
        let (contact, normal, damage) = match target {
            AcidTarget::Wall(tile) => {
                let damage = self.hit_wall(tile, pos, ACID_DAMAGE);
                (tile.contact(pos), tile.outward(), damage)
            }
            AcidTarget::Fence(panel) => {
                let (_, damage) = self.fence.hit_panel(panel, ACID_DAMAGE);
                (panel.center(), panel.outward(), damage)
            }
        };
        self.night_history
            .structure_damage(self.night, kind, damage);
        self.effect(FxKind::Corrosion, contact, normal, 1.6, 62.);
        self.sounds.push(Sound::WallImpact {
            pos: contact,
            material: self.material,
            acid: true,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        combat::orders::PlayerOrder,
        hive::{AssaultPhase, Order, Side},
        platform::save,
    };
    use Culture::*;

    fn setup() -> Battle {
        let mut battle = Battle::siege(Side::Hive);
        battle.hive.as_mut().unwrap().apply_cheat(true);
        battle
    }

    fn cast(battle: &mut Battle, culture: Culture) -> bool {
        battle.issue(PlayerOrder::Hive(Order::ActivateCulture(culture)))
    }

    fn remains(battle: &mut Battle, kind: Kind, pos: Vec2, age: f32) {
        battle.spawn_enemy(kind, false, pos, EnemyState::Dead(age));
        battle.enemies.last_mut().unwrap().life = 0.;
    }

    fn automated_setup(culture: Culture) -> Battle {
        let mut battle = Battle::siege(Side::Outpost);
        battle.night = 8;
        battle.start_night_with_rng(&mut fastrand::Rng::with_seed(1));
        let hive = battle.hive.as_mut().unwrap();
        hive.apply_cheat(true);
        hive.cultures.prepared = [culture, if culture == Molt { Pact } else { Molt }];
        hive.next_hatch = 1000.;
        battle.time = 1.;
        battle
    }

    #[test]
    fn automated_culture_progression_prepares_and_funds_tactical_loadouts() {
        let mut selected = [false; Culture::ALL.len()];
        for night in [1, 4, 6, 8, 12] {
            for seed in 0..16 {
                for (fence, powered, moat) in [
                    (false, false, false),
                    (true, false, false),
                    (true, true, false),
                    (false, false, true),
                ] {
                    let mut hive = crate::hive::Hive::default();
                    hive.begin_automated_night(night, &mut fastrand::Rng::with_seed(seed));
                    hive.prepare_automated_cultures(night, fence, powered, moat);
                    assert_eq!(hive.researched(Evolution::CultureChamber), night >= 4);
                    if night < 4 {
                        continue;
                    }
                    assert_eq!(hive.cultures.knows(Acid), night >= 6);
                    assert_eq!(hive.cultures.knows(Rebirth), night >= 8);
                    assert_eq!(hive.cultures.knows(Rush), night >= 8);
                    let [first, second] = hive.cultures.prepared;
                    assert_ne!(first, second);
                    if powered || moat {
                        assert_eq!(second, Molt);
                    }
                    for culture in [first, second] {
                        assert!(hive.cultures.knows(culture));
                        assert!(hive.spend_culture(culture));
                        assert!(!hive.spend_culture(culture));
                        selected[culture as usize] = true;
                    }
                }
            }
        }
        assert!(selected.into_iter().all(|chosen| chosen));
    }

    #[test]
    fn automated_cultures_wait_for_useful_combat_moments() {
        let pos = Vec2::Y * (FORT + 20.);
        let spent =
            |battle: &Battle, culture| battle.hive.as_ref().unwrap().cultures.spent(culture);

        let mut battle = automated_setup(Bloom);
        remains(&mut battle, Kind::WoodAnt, pos, 0.);
        remains(&mut battle, Kind::StagBeetle, pos, 0.);
        battle.tick(0.25);
        assert!(!spent(&battle, Bloom));
        for enemy in &mut battle.enemies {
            enemy.state = EnemyState::Dead(3.);
        }
        battle.tick(0.25);
        assert!(spent(&battle, Bloom));
        assert_eq!(battle.hostiles(), 3);

        let mut battle = automated_setup(Acid);
        remains(&mut battle, Kind::WoodAnt, pos, 0.);
        battle.tick_automated_cultures(0.25);
        assert!(!spent(&battle, Acid));
        remains(&mut battle, Kind::WoodAnt, pos, 0.);
        battle.tick_automated_cultures(0.25);
        assert!(!spent(&battle, Acid));
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        let wall = battle.wall;
        battle.tick_automated_cultures(0.25);
        assert!(spent(&battle, Acid));
        assert!(battle.wall < wall);

        let mut battle = automated_setup(Rebirth);
        remains(&mut battle, Kind::WoodAnt, pos, 0.);
        battle.tick_automated_cultures(0.25);
        assert!(!spent(&battle, Rebirth));
        remains(&mut battle, Kind::CrownTarantula, pos, 0.);
        battle.tick_automated_cultures(0.25);
        assert!(spent(&battle, Rebirth));
        let revived = battle.enemies.last().unwrap();
        assert_eq!(revived.kind, Kind::CrownTarantula);
        assert_eq!(revived.life, revived.max_life * 0.5);

        let mut battle = automated_setup(Molt);
        for _ in 0..3 {
            battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        }
        battle.enemies[0].life *= 0.95;
        battle.tick_automated_cultures(0.25);
        assert!(!spent(&battle, Molt));
        for enemy in &mut battle.enemies {
            enemy.life = enemy.max_life * 0.6;
        }
        battle.tick_automated_cultures(0.25);
        assert!(spent(&battle, Molt));
        assert!(
            battle
                .enemies
                .iter()
                .all(|enemy| enemy.life >= enemy.max_life * 0.84)
        );

        let mut battle = automated_setup(Pact);
        for _ in 0..3 {
            battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        }
        battle.tick_automated_cultures(0.25);
        assert!(!spent(&battle, Pact));
        for enemy in &mut battle.enemies {
            enemy.state = EnemyState::Breach {
                tile: WallTile::at_position(pos),
                crossing: true,
            };
        }
        battle.tick_automated_cultures(0.25);
        assert!(!spent(&battle, Pact));
        for enemy in &mut battle.enemies {
            enemy.state = EnemyState::Attack {
                time: 0.,
                landed: false,
                barrier: Barrier::Wall,
            };
        }
        battle.tick_automated_cultures(0.25);
        assert!(spent(&battle, Pact));
        assert!(
            battle
                .enemies
                .iter()
                .all(|enemy| enemy.ability_state.pact_left == 5.)
        );

        let mut battle = automated_setup(Rush);
        let distance = FORT + meters_to_world(15.);
        for direction in WALL_SIDES {
            battle.spawn_enemy(
                Kind::WoodAnt,
                false,
                direction * distance,
                EnemyState::Advance,
            );
        }
        battle.tick_automated_cultures(0.25);
        assert!(!spent(&battle, Rush));
        for (i, enemy) in battle.enemies.iter_mut().enumerate() {
            enemy.pos = Vec2::new(i as f32 * 25., distance);
        }
        battle.tick_automated_cultures(0.25);
        assert!(spent(&battle, Rush));
        assert!(
            battle
                .enemies
                .iter()
                .all(|enemy| enemy.ability_state.rush_left == 5.)
        );
    }

    #[test]
    fn solo_outpost_reports_cultures_used_during_a_normal_night() {
        let mut battle = Battle::siege(Side::Outpost);
        let mut rng = fastrand::Rng::with_seed(1);
        battle.night = 4;
        battle.start_night_with_rng(&mut rng);
        for _ in 0..2000 {
            battle.tick(MAX_STEP);
            if battle.phase != Phase::Night {
                break;
            }
        }
        let report = battle.night_reports().last().unwrap();
        assert_eq!(report.night, 4);
        assert_eq!(report.automated_cultures.len(), 2);
        assert!(report.automated_cultures.contains(&Bloom));
        assert!(report.automated_cultures.contains(&Molt));
        let bytes = save::encode_binary("Solo Outpost", &battle).unwrap();
        let restored = save::load_bytes(&bytes).unwrap();
        assert_eq!(
            restored.night_reports().last().unwrap().automated_cultures,
            report.automated_cultures
        );
    }

    #[test]
    fn automated_echo_waits_for_a_strong_individual_hatch_and_duplicates_it() {
        use crate::hive::{Approach, Hatch};

        let mut battle = automated_setup(Echo);
        let hive = battle.hive.as_mut().unwrap();
        hive.wave = [Kind::WoodAnt, Kind::StagBeetle]
            .map(|kind| Hatch {
                kind,
                approach: Approach::West,
            })
            .into();
        hive.spawned = 0;
        hive.next_hatch = battle.time;
        battle.automated_echo();
        assert!(!battle.hive.as_ref().unwrap().cultures.spent(Echo));
        battle.spawn_hive_wave();
        battle.time = battle.hive.as_ref().unwrap().next_hatch;
        battle.automated_echo();
        assert!(battle.hive.as_ref().unwrap().cultures.echo);
        battle.spawn_hive_wave();
        let beetles: Vec<_> = battle
            .enemies
            .iter()
            .filter(|enemy| enemy.kind == Kind::StagBeetle)
            .collect();
        assert_eq!(beetles.len(), 2);
        assert!(beetles.iter().all(|enemy| enemy.pos.x < 0.));
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.spawned, 2);
        assert!(!hive.cultures.echo);
        assert!(hive.cultures.spent(Echo));
    }

    #[test]
    fn culture_selections_and_unlocks_persist_without_precharging_or_spending_orders() {
        let mut battle = Battle::siege(Side::Hive);
        let unlock = PlayerOrder::Hive(Order::UnlockCulture(Acid));
        let selection =
            |culture, selected| PlayerOrder::Hive(Order::SetCultureSelection { culture, selected });
        assert!(!battle.issue(unlock));
        assert!(!battle.issue(selection(Bloom, false)));
        let hive = battle.hive.as_mut().unwrap();
        hive.apply_cheat(false);
        for project in [
            Evolution::EggStudies,
            Evolution::EssenceForaging,
            Evolution::CultureChamber,
        ] {
            assert!(hive.apply(Order::Research(project), false, 0.));
        }
        let [resin, essence] = Acid.cost();
        hive.resources = [0, resin, Culture::UNLOCK_COST - 1];
        assert!(!battle.issue(unlock));
        battle.hive.as_mut().unwrap().resources[2] = Culture::UNLOCK_COST + essence;
        assert!(!battle.issue(selection(Acid, true)));
        assert!(!battle.apply_order(Side::Outpost, unlock));
        assert!(battle.issue(unlock));
        assert!(!battle.issue(unlock));
        assert!(battle.issue(selection(Acid, true)));
        assert!(!battle.issue(selection(Acid, true)));
        assert_eq!(
            battle.hive.as_ref().unwrap().cultures.prepared,
            [Molt, Acid]
        );
        assert!(battle.issue(selection(Bloom, true)));
        assert_eq!(
            battle.hive.as_ref().unwrap().cultures.prepared,
            [Acid, Bloom]
        );
        assert!(!battle.issue(selection(Bloom, false)));
        assert_eq!(
            battle.hive.as_ref().unwrap().cultures.prepared,
            [Acid, Bloom]
        );
        assert!(!cast(&mut battle, Acid));
        let bytes = save::encode_binary("Cultures", &battle).unwrap();
        let mut battle = save::load_bytes(&bytes).unwrap();
        assert_eq!(
            battle.hive.as_ref().unwrap().cultures.prepared,
            [Acid, Bloom]
        );
        battle.start_night();
        assert!(!battle.issue(selection(Bloom, true)));
        assert!(!battle.issue(selection(Acid, false)));
        assert!(!cast(&mut battle, Acid));
        remains(&mut battle, Kind::WoodAnt, Vec2::Y * (FORT + 20.), 0.5);
        assert!(!cast(&mut battle, Molt));
        assert!(!battle.apply_order(
            Side::Outpost,
            PlayerOrder::Hive(Order::ActivateCulture(Acid))
        ));
        assert_eq!(battle.hive.as_ref().unwrap().resources, [0, resin, essence]);
        assert!(cast(&mut battle, Acid));
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.resources, [0; 3]);
        assert_eq!(hive.charges, 2);
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
        battle.tick(0.05);
        assert_eq!(battle.phase, Phase::Day);
        let hive = battle.hive.as_ref().unwrap();
        assert!(!hive.cultures.spent(Acid));
        assert_eq!(hive.cultures.prepared, [Acid, Bloom]);
    }

    #[test]
    fn mixed_bloom_uses_age_position_and_armor_once_across_a_snapshot() {
        let mut battle = setup();
        battle.start_night();
        let north = Vec2::Y * (FORT + 20.);
        let south = -north;
        let west = Vec2::NEG_X * (FENCE + 180.);
        remains(&mut battle, Kind::WoodAnt, north, 2.9);
        remains(&mut battle, Kind::StagBeetle, south, 3.);
        remains(&mut battle, Kind::FireWasp, north, 7.);
        remains(&mut battle, Kind::WoodAnt, west, 9.);
        remains(&mut battle, Kind::WoodAnt, north, 12.);
        battle.spawn_enemy(Kind::WoodAnt, false, north, EnemyState::Advance);
        assert_eq!(
            battle.culture_preview(Bloom),
            Some(CulturePreview::Bloom {
                clouds: 1,
                young: 3,
                acid: 1,
            })
        );
        let [resin, essence] = Bloom.cost();
        battle.hive.as_mut().unwrap().resources = [0, resin - 1, essence];
        assert!(!cast(&mut battle, Bloom));
        battle.hive.as_mut().unwrap().resources = [0, resin, essence - 1];
        assert!(!cast(&mut battle, Bloom));
        battle.hive.as_mut().unwrap().resources = [0, 12, 9];
        let before = battle.wall;
        assert!(cast(&mut battle, Bloom));
        assert!(battle.wall < before);
        assert_eq!(battle.enemies.len(), 9);
        assert_eq!(battle.enemies[8].pos, west);
        assert!(battle.enemies[6..].iter().all(|e| e.kind == Kind::DustMite));
        assert_eq!(battle.culture_preview(Bloom), None);
        let mut bytes = vec![];
        ciborium::into_writer(&battle, &mut bytes).unwrap();
        let mut battle: Battle = ciborium::from_reader(bytes.as_slice()).unwrap();
        remains(&mut battle, Kind::WoodAnt, north, 4.);
        assert!(!cast(&mut battle, Bloom));
        assert_eq!(
            battle.hive.as_ref().unwrap().resources,
            [0, 12 - resin, 9 - essence]
        );
        battle.tick(0.05);
        let living: Vec<_> = battle.enemies.iter().filter(|e| e.life > 0.).collect();
        assert!(living[0].shielded);
        assert!(living[1..].iter().all(|e| !e.shielded));
        assert!(battle.culture_seconds_left(Bloom).unwrap() > 4.9);
        for fx in &mut battle.effects {
            fx.age = fx.life;
        }
        battle.tick(0.05);
        assert_eq!(battle.culture_seconds_left(Bloom), None);
        assert!(battle.enemies.iter().all(|e| !e.shielded));
    }

    #[test]
    fn acid_leaves_distant_casualties_for_rebirth() {
        let mut battle = setup();
        battle.build_fence();
        battle.hive.as_mut().unwrap().cultures.prepared = [Acid, Rebirth];
        battle.start_night();
        let pos = Vec2::X * (FENCE + 24.);
        let inside = Vec2::new(54., 70.);
        remains(&mut battle, Kind::WoodAnt, inside, 4.);
        remains(&mut battle, Kind::StagBeetle, inside, 5.);
        remains(&mut battle, Kind::RhinoBeetle, pos, 0.1);
        let before = battle.fence.health;
        assert_eq!(battle.culture_preview(Acid), Some(CulturePreview::Count(1)));
        assert!(cast(&mut battle, Acid));
        assert!(battle.fence.health < before);
        assert_eq!(
            battle.culture_preview(Rebirth),
            Some(CulturePreview::Brood(Kind::StagBeetle))
        );
        assert!(cast(&mut battle, Rebirth));
        let revived = battle.enemies.last().unwrap();
        assert_eq!(revived.kind, Kind::StagBeetle);
        assert_eq!(revived.pos, inside);
        assert!(matches!(revived.state, EnemyState::Assault { .. }));
        assert_eq!(revived.life, revived.max_life * 0.5);
    }

    #[test]
    fn pact_and_molt_affect_only_active_brood_and_pact_expires() {
        let mut battle = setup();
        battle.hive.as_mut().unwrap().cultures.prepared = [Pact, Molt];
        battle.start_night();
        let pos = Vec2::Y * 900.;
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Emerging(0.));
        let max = battle.enemies[0].max_life;
        let hit = battle.enemies[0].strike_damage();
        assert!(!cast(&mut battle, Molt));
        assert!(cast(&mut battle, Pact));
        assert_eq!(battle.enemies[0].life, max * 0.85);
        assert_eq!(battle.enemies[1].life, max);
        assert_eq!(battle.enemies[0].strike_damage(), hit * 1.5);
        battle.enemies[0].burn = 2.;
        battle.enemies[0].slow = 4.;
        assert!(cast(&mut battle, Molt));
        let e = &battle.enemies[0];
        assert_eq!((e.life, e.burn, e.slow), (max, 0., 0.));
        for _ in 0..101 {
            battle.move_enemies(0.05);
        }
        assert_eq!(battle.enemies[0].strike_damage(), hit);
    }

    #[test]
    fn spore_rush_speeds_up_active_brood_and_expires() {
        let mut battle = setup();
        battle.hive.as_mut().unwrap().cultures.prepared = [Rush, Molt];
        battle.start_night();
        assert!(!cast(&mut battle, Rush));
        let pos = Vec2::Y * 900.;
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
        battle.spawn_enemy(Kind::FireWasp, false, pos, EnemyState::Advance);
        battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Emerging(0.));
        remains(&mut battle, Kind::WoodAnt, pos, 0.);
        let speeds = [
            battle.enemies[0].movement_speed(false),
            battle.enemies[1].movement_speed(false),
        ];
        let resources = battle.hive.as_ref().unwrap().resources;
        assert_eq!(battle.culture_preview(Rush), Some(CulturePreview::Count(2)));
        assert!(cast(&mut battle, Rush));
        assert!(!cast(&mut battle, Rush));
        let hive = battle.hive.as_ref().unwrap();
        let [resin, essence] = Rush.cost();
        assert_eq!(
            hive.resources,
            [resources[0], resources[1] - resin, resources[2] - essence]
        );
        assert_eq!(hive.charges, 2);
        assert_eq!(battle.culture_seconds_left(Rush), Some(5.));
        for (i, speed) in speeds.into_iter().enumerate() {
            assert!((battle.enemies[i].movement_speed(false) - speed * 1.4).abs() < 1e-4);
        }
        assert!(
            battle.enemies[2..]
                .iter()
                .all(|enemy| enemy.ability_state.rush_left == 0.)
        );

        battle.lan = true;
        let bytes = save::encode_binary("Spore rush", &battle).unwrap();
        let mut battle = save::load_bytes(&bytes).unwrap();
        assert_eq!(battle.culture_seconds_left(Rush), Some(5.));
        for _ in 0..101 {
            battle.move_enemies(0.05);
        }
        assert_eq!(battle.culture_seconds_left(Rush), None);
        for (i, speed) in speeds.into_iter().enumerate() {
            assert!((battle.enemies[i].movement_speed(false) - speed).abs() < 1e-4);
        }
    }

    #[test]
    fn echo_follows_redirect_and_does_not_change_the_standing_army() {
        for kind in [Kind::WoodAnt, Kind::DustMite, Kind::NeedleThrips] {
            let mut battle = setup();
            battle.hive = Some(Default::default());
            let hive = battle.hive.as_mut().unwrap();
            hive.apply_cheat(true);
            hive.cultures.prepared = [Echo, Molt];
            let hatch = hive.hatch_for_purchase(kind);
            assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
            battle.start_night();
            assert!(cast(&mut battle, Echo));
            let side = crate::hive::Approach::West;
            assert!(battle.issue(PlayerOrder::Hive(Order::RedirectWave(
                AssaultPhase::Opening,
                side
            ))));
            battle.time = 40.;
            battle.spawn_hive_wave();
            assert_eq!(battle.enemies.len(), 2 * kind.purchase_hatch_count());
            assert!(battle.enemies.iter().all(|e| e.pos.x < 0.));
            let hive = battle.hive.as_ref().unwrap();
            assert_eq!(hive.spawned, 1);
            assert_eq!(hive.army_at(hatch), 1);
            assert!(!hive.cultures.echo);
            assert_eq!(battle.culture_preview(Echo), None);
        }
    }

    #[test]
    fn last_casualty_can_bloom_but_never_stalls_dawn() {
        for use_bloom in [false, true] {
            let mut battle = setup();
            battle.start_night();
            let hive = battle.hive.as_mut().unwrap();
            hive.spawned = hive.wave.len();
            remains(&mut battle, Kind::WoodAnt, Vec2::Y * 670., 0.);
            assert!(!cast(&mut battle, Bloom));
            assert_eq!(battle.last_culture_chance(), Some(4.5));
            for _ in 0..63 {
                battle.tick(0.05);
            }
            assert_eq!(battle.phase, Phase::Night);
            if use_bloom {
                assert!(cast(&mut battle, Bloom));
                assert_eq!(battle.hostiles(), 1);
                hit_enemy(battle.enemies.last_mut().unwrap(), 9999.);
            }
            for _ in 0..30 {
                battle.tick(0.05);
            }
            assert_eq!(battle.phase, Phase::Day);
        }
        let mut battle = setup();
        battle.start_night();
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
        hive.resources = [0; 3];
        remains(&mut battle, Kind::WoodAnt, Vec2::Y * 670., 0.);
        battle.tick(0.05);
        assert_eq!(battle.phase, Phase::Day);
    }
}
