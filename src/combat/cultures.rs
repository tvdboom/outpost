use super::*;
use crate::hive::{BroodPath, Culture, Evolution};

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

#[derive(Clone, Copy)]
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
            && self.solo_opponent() != Some(crate::hive::Side::Hive)
            && self.hive.as_ref().is_some_and(|hive| {
                hive.researched(Evolution::FermentationChamber)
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
        hive.assault_schedule.get(hive.spawned)?;
        Some(hive.wave.get(hive.spawned)?.kind)
    }

    pub(crate) fn culture_seconds_left(&self, culture: Culture) -> Option<f32> {
        match culture {
            Culture::Pact => self
                .enemies
                .iter()
                .filter(|e| e.life > 0. && e.ability_state.pact_left > 0.)
                .map(|e| e.ability_state.pact_left)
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
        hive::{Order, Side},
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

    #[test]
    fn culture_slots_and_unlocks_persist_without_precharging_or_spending_orders() {
        let mut battle = Battle::siege(Side::Hive);
        let unlock = PlayerOrder::Hive(Order::UnlockCulture(Acid));
        let prepare = |slot| PlayerOrder::Hive(Order::PrepareCulture(slot, Acid));
        assert!(!battle.issue(unlock));
        let hive = battle.hive.as_mut().unwrap();
        hive.apply_cheat(false);
        for project in [
            Evolution::EggStudies,
            Evolution::EssenceForaging,
            Evolution::FermentationChamber,
        ] {
            assert!(hive.apply(Order::Research(project), false, 0.));
        }
        hive.resources = [0, 3, Culture::UNLOCK_COST - 1];
        assert!(!battle.issue(unlock));
        battle.hive.as_mut().unwrap().resources[2] += 3;
        assert!(!battle.issue(prepare(0)));
        assert!(!battle.apply_order(Side::Outpost, unlock));
        assert!(battle.issue(unlock));
        assert!(!battle.issue(unlock));
        assert!(!battle.issue(prepare(2)));
        assert!(battle.issue(prepare(0)));
        assert!(!battle.issue(prepare(1)));
        assert!(!cast(&mut battle, Acid));
        let bytes = save::encode_binary("Cultures", &battle).unwrap();
        let mut battle = save::load_bytes(&bytes).unwrap();
        assert_eq!(
            battle.hive.as_ref().unwrap().cultures.prepared,
            [Acid, Molt]
        );
        battle.start_night();
        assert!(!battle.issue(PlayerOrder::Hive(Order::PrepareCulture(0, Bloom))));
        assert!(!cast(&mut battle, Acid));
        remains(&mut battle, Kind::WoodAnt, Vec2::Y * (FORT + 20.), 0.5);
        assert!(!cast(&mut battle, Bloom));
        assert!(!battle.apply_order(
            Side::Outpost,
            PlayerOrder::Hive(Order::ActivateCulture(Acid))
        ));
        assert_eq!(battle.hive.as_ref().unwrap().resources, [0, 3, 2]);
        assert!(cast(&mut battle, Acid));
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.resources, [0; 3]);
        assert_eq!(hive.charges, 2);
        battle.tick(0.05);
        assert_eq!(battle.phase, Phase::Day);
        let hive = battle.hive.as_ref().unwrap();
        assert!(!hive.cultures.spent(Acid));
        assert_eq!(hive.cultures.prepared, [Acid, Molt]);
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
        battle.hive.as_mut().unwrap().resources = [0, 3, 2];
        assert!(!cast(&mut battle, Bloom));
        battle.hive.as_mut().unwrap().resources = [0, 4, 1];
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
        assert_eq!(battle.hive.as_ref().unwrap().resources, [0, 8, 7]);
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
    fn echo_follows_redirect_and_does_not_change_the_standing_army() {
        let mut battle = setup();
        let hive = battle.hive.as_mut().unwrap();
        hive.cultures.prepared = [Echo, Molt];
        let hatch = hive.hatch_for_purchase(Kind::WoodAnt);
        assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
        battle.start_night();
        assert!(cast(&mut battle, Echo));
        let side = crate::hive::Approach::West;
        assert!(battle.issue(PlayerOrder::Hive(Order::Redirect(side))));
        battle.time = 40.;
        battle.spawn_hive_wave();
        assert_eq!(battle.enemies.len(), 2);
        assert!(battle.enemies.iter().all(|e| e.pos.x < 0.));
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.spawned, 1);
        assert_eq!(hive.army_at(hatch), 1);
        assert!(!hive.cultures.echo);
        assert_eq!(battle.culture_preview(Echo), None);
    }

    #[test]
    fn last_casualty_can_bloom_but_never_stalls_dawn() {
        for use_bloom in [false, true] {
            let mut battle = setup();
            battle.start_night();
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
        battle.hive.as_mut().unwrap().resources = [0; 3];
        remains(&mut battle, Kind::WoodAnt, Vec2::Y * 670., 0.);
        battle.tick(0.05);
        assert_eq!(battle.phase, Phase::Day);
    }
}
