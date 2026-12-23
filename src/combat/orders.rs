use super::*;
use crate::{hive::Side, outposts::expeditions::Route};

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) enum PlayerOrder {
    Ready(bool),
    Hive(crate::hive::Order),
    Outpost(FortOrder),
    Cheat(bool),
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) enum FortOrder {
    Repair,
    Reinforce,
    UpgradeMaterial,
    RepairFence,
    UpgradeFence,
    Electrify,
    BuildFence,
    DigMoat,
    RepairWallSection(WallTile),
    RepairFencePanel(FencePanel),
    PlaceTrap(TrapKind, Vec2),
    Install(usize, Gun),
    SellGun(usize),
    UpgradeGun(Gun),
    Research(Research),
    Assign(Job, u32),
    Launch(Route),
    Broadcast(BroadcastPower),
    WallEquipment(WallEquipment, WallTile),
    SellWatchtower(WallTile),
    Searchlight(Option<WallTile>, SearchlightPower),
    FencePower,
    TrapTrigger(TrapKind, TrapTrigger),
    Resupply(Resupply),
    Firing(Gun, FiringSetting),
    SellTrap(u64),
    PlaceBarrierLine(TrapKind, Vec2, Vec2),
    SellBarriers(u64, u64),
    SellSearchlight(WallTile),
    SellSpeaker(WallTile),
    Speaker(Option<WallTile>, DefensePower),
}

impl Battle {
    pub(crate) fn start_if_ready(&mut self) {
        if self.lan
            && (!self.lan_guest || self.lan_offline)
            && self.phase == Phase::Day
            && self.hive.as_ref().is_some_and(|hive| {
                if self.lan_offline {
                    hive.ready[self.local_side.index()]
                } else {
                    hive.ready == [true; 2]
                }
            })
        {
            self.start_night();
        }
    }

    pub(crate) fn issue_fort(&mut self, order: FortOrder) -> bool {
        self.issue(PlayerOrder::Outpost(order))
    }

    pub(crate) fn issue(&mut self, order: PlayerOrder) -> bool {
        if self.lan_guest && !self.lan_offline && matches!(order, PlayerOrder::Cheat(_)) {
            if self.phase == Phase::Lost {
                return false;
            }
            self.pending_actions.push(order);
            return true;
        }
        let sound_count = self.sounds.len();
        let changed = self.apply_order(self.local_side, order);
        if changed && self.lan_guest && !self.lan_offline {
            self.sounds.truncate(sound_count);
            self.pending_actions.push(order);
        }
        changed
    }

    pub(crate) fn apply_order(&mut self, side: Side, order: PlayerOrder) -> bool {
        if self.phase == Phase::Lost {
            return false;
        }
        match order {
            PlayerOrder::Cheat(shift) => {
                let day = self.night;
                self.apply_side_cheat(side, shift);
                if self.lan
                    && self.phase == Phase::Day
                    && let Some(hive) = &mut self.hive
                {
                    if self.night != day {
                        hive.ready = [false; 2];
                    } else {
                        hive.ready[side.index()] = false;
                    }
                }
                true
            }
            PlayerOrder::Ready(ready) if self.lan && self.phase == Phase::Day => {
                if ready && side == Side::Hive && self.hive_needs_brood() {
                    return false;
                }
                let ready_slot = &mut self.hive.as_mut().unwrap().ready[side.index()];
                let changed = *ready_slot != ready;
                *ready_slot = ready;
                changed
            }
            PlayerOrder::Hive(order)
                if side == Side::Hive && self.solo_opponent() != Some(Side::Hive) =>
            {
                if let crate::hive::Order::Scavenge(route, plan) = order {
                    return self.launch_scavenging(route, plan);
                }
                if let crate::hive::Order::ActivateCulture(culture) = order {
                    return self.activate_culture(culture);
                }
                let changed = self
                    .hive
                    .as_mut()
                    .is_some_and(|hive| hive.apply(order, self.phase == Phase::Night, self.time));
                if changed && matches!(order, crate::hive::Order::BarrierTactic(_)) {
                    for enemy in &mut self.enemies {
                        enemy.barrier_detour = None;
                        if matches!(
                            enemy.state,
                            EnemyState::Attack {
                                barrier: Barrier::Stakes(_),
                                ..
                            }
                        ) {
                            enemy.state = EnemyState::Advance;
                        }
                    }
                }
                changed
            }
            PlayerOrder::Outpost(order) if side == Side::Outpost => {
                let before = self
                    .hive
                    .as_ref()
                    .is_some_and(|hive| self.phase == Phase::Day && hive.ready[side.index()])
                    .then(|| Self::order_state(self));
                let accepted = self.apply_fort(order);
                if let Some(before) = before
                    && accepted
                    && before != Self::order_state(self)
                {
                    self.hive.as_mut().unwrap().ready[side.index()] = false;
                }
                accepted
            }
            _ => false,
        }
    }

    fn order_state(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        ciborium::into_writer(self, &mut bytes).expect("serializing battle to a vector");
        bytes
    }

    fn apply_fort(&mut self, order: FortOrder) -> bool {
        let day = self.phase == Phase::Day;
        let valid_tile = |tile: WallTile| tile.index() < WallTile::COUNT;
        match order {
            FortOrder::Repair if day => self.repair(),
            FortOrder::Reinforce if day => self.reinforce(),
            FortOrder::UpgradeMaterial if day => self.upgrade_material(),
            FortOrder::RepairFence if day => self.repair_fence(),
            FortOrder::UpgradeFence if day => self.upgrade_fence(),
            FortOrder::Electrify if day => self.electrify(),
            FortOrder::BuildFence if day => self.build_fence(),
            FortOrder::DigMoat if day => self.dig_moat(),
            FortOrder::RepairWallSection(tile) if day && valid_tile(tile) => {
                self.repair_wall_section(tile)
            }
            FortOrder::RepairFencePanel(panel) if day && panel.valid() => {
                self.repair_fence_panel(panel)
            }
            FortOrder::PlaceTrap(kind, pos) if day && pos.is_finite() => {
                return self.place_trap(kind, pos);
            }
            FortOrder::PlaceBarrierLine(kind, start, end) if day => {
                return self.place_barrier_line(kind, start, end);
            }
            FortOrder::SellTrap(id) => return self.sell_trap(id),
            FortOrder::SellBarriers(start, end) => return self.sell_barriers(start, end),
            FortOrder::Install(slot, gun) if day && slot < self.mounts.len() => {
                return self.install(slot, gun);
            }
            FortOrder::SellGun(slot) if day && slot < self.mounts.len() => self.sell_gun(slot),
            FortOrder::UpgradeGun(gun) if day => {
                self.upgrade_gun(gun);
            }
            FortOrder::Research(project) if day => self.complete_research(project),
            FortOrder::Assign(job, workers) if day && workers <= self.population => {
                self.assign(job, workers)
            }
            FortOrder::Launch(route) if day => return self.launch_expedition(route),
            FortOrder::Broadcast(power) if day => self.set_broadcast_power(power),
            FortOrder::WallEquipment(kind, tile) if day && valid_tile(tile) => {
                return self.place_wall_equipment(kind, tile);
            }
            FortOrder::SellWatchtower(tile) if day && valid_tile(tile) => {
                return self.sell_watchtower(tile);
            }
            FortOrder::SellSearchlight(tile) if day && valid_tile(tile) => {
                return self.sell_searchlight(tile);
            }
            FortOrder::Searchlight(tile, power) if tile.is_none_or(valid_tile) => {
                self.set_searchlight_power(tile, power)
            }
            FortOrder::SellSpeaker(tile) if day && valid_tile(tile) => {
                return self.sell_speaker(tile);
            }
            FortOrder::Speaker(tile, power) if tile.is_none_or(valid_tile) => {
                self.set_speaker_power(tile, power)
            }
            FortOrder::FencePower if !day => self.toggle_fence_power(),
            FortOrder::TrapTrigger(kind, trigger) => match kind {
                TrapKind::Mine => self.mine_trigger = trigger,
                TrapKind::Fire => self.fire_trap_trigger = trigger,
                TrapKind::Shock => self.shock_trap_trigger = trigger,
                _ => return false,
            },
            FortOrder::Resupply(supply) => return self.resupply(supply),
            FortOrder::Firing(gun, setting) if setting.supports(gun) => {
                let spec = self.gun_spec(gun);
                for mount in self
                    .mounts
                    .iter_mut()
                    .filter(|mount| mount.gun == Some(gun))
                {
                    setting.apply(mount, gun, &spec);
                }
            }
            _ => return false,
        }
        true
    }
}
