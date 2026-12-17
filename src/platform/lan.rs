use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{Mutex, mpsc},
    time::Duration,
};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    Screen,
    combat::{Battle, Phase, Sound, orders::PlayerOrder},
    hive::Side,
    ui::interface::Interface,
};

const PORT: u16 = 27471;
const VERSION: u16 = 37;
const MAX_FRAME: usize = 2 * 1024 * 1024;
const SNAPSHOT_INTERVAL: Duration = Duration::from_millis(33);

#[derive(Serialize, Deserialize)]
enum Packet {
    Hello(u16),
    Lobby {
        host: Option<Side>,
        guest: Option<Side>,
    },
    Select(Side),
    Start(Side),
    Order {
        day: u32,
        phase: Phase,
        order: PlayerOrder,
    },
    Snapshot(Box<Battle>),
    Sounds(Vec<Sound>),
}

struct Link {
    stream: TcpStream,
    input: Vec<u8>,
    control: VecDeque<Vec<u8>>,
    snapshot: Option<Vec<u8>>,
    writing: Option<(Vec<u8>, usize)>,
}

impl Link {
    fn new(stream: TcpStream) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        Ok(Self {
            stream,
            input: Vec::new(),
            control: VecDeque::new(),
            snapshot: None,
            writing: None,
        })
    }

    fn send(&mut self, packet: &Packet) -> io::Result<()> {
        let frame = encode(packet)?;
        if matches!(packet, Packet::Snapshot(_)) {
            self.snapshot = Some(frame);
        } else {
            if self.control.len() >= 256 {
                return Err(io::Error::other("LAN connection is falling behind."));
            }
            self.control.push_back(frame);
        }
        self.flush()
    }

    fn flush(&mut self) -> io::Result<()> {
        loop {
            if self.writing.is_none() {
                self.writing = self
                    .control
                    .pop_front()
                    .or_else(|| self.snapshot.take())
                    .map(|frame| (frame, 0));
            }
            let Some((frame, offset)) = &mut self.writing else {
                return Ok(());
            };
            match self.stream.write(&frame[*offset..]) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(count) => {
                    *offset += count;
                    if *offset == frame.len() {
                        self.writing = None;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
    }

    fn poll(&mut self) -> io::Result<Vec<Packet>> {
        self.flush()?;
        let mut packets = Vec::new();
        let mut buffer = [0; 16 * 1024];
        for _ in 0..32 {
            match self.stream.read(&mut buffer) {
                Ok(0) if packets.is_empty() => {
                    return Err(io::Error::other("The other player disconnected."));
                }
                Ok(0) => break,
                Ok(count) => self.input.extend_from_slice(&buffer[..count]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
            let mut used = 0;
            while self.input.len() >= used + 4 {
                let length =
                    u32::from_be_bytes(self.input[used..used + 4].try_into().unwrap()) as usize;
                let payload = used + 4;
                if length == 0 || length > MAX_FRAME {
                    return Err(io::Error::other("Invalid LAN message length."));
                }
                let Some(frame) = self.input.get(payload..payload + length) else {
                    break;
                };
                let packet = ciborium::from_reader(frame).map_err(io::Error::other)?;
                packets.push(packet);
                used = payload + length;
            }
            self.input.drain(..used);
        }
        Ok(packets)
    }
}

fn encode(packet: &Packet) -> io::Result<Vec<u8>> {
    let mut frame = vec![0; 4];
    ciborium::into_writer(packet, &mut frame).map_err(io::Error::other)?;
    let length = frame.len() - 4;
    if length > MAX_FRAME {
        return Err(io::Error::other("LAN battle update is too large."));
    }
    frame[..4].copy_from_slice(&(length as u32).to_be_bytes());
    Ok(frame)
}

#[derive(Default)]
pub(crate) struct Lobby {
    pub address: String,
    pub is_host: bool,
    pub connected: bool,
    pub host_side: Option<Side>,
    pub guest_side: Option<Side>,
    pub error: Option<String>,
    listener: Option<TcpListener>,
    connecting: Option<Mutex<mpsc::Receiver<io::Result<TcpStream>>>>,
    link: Option<Link>,
    started: bool,
    sent_at: Option<Duration>,
    sounds: Vec<Sound>,
}

impl Lobby {
    pub(crate) fn host(&mut self) -> io::Result<()> {
        let listener = TcpListener::bind(("0.0.0.0", PORT))?;
        listener.set_nonblocking(true)?;
        let address = UdpSocket::bind("0.0.0.0:0").ok().and_then(|route| {
            route.connect("192.0.2.1:9").ok()?;
            route
                .local_addr()
                .ok()
                .map(|addr| SocketAddr::new(addr.ip(), PORT))
        });
        *self = Self {
            address: address.map_or_else(|| format!("Port {PORT}"), |addr| addr.to_string()),
            is_host: true,
            listener: Some(listener),
            ..default()
        };
        Ok(())
    }

    pub(crate) fn join(&mut self) -> io::Result<()> {
        let input = self.address.trim();
        let address: SocketAddr = input
            .parse()
            .or_else(|_| input.parse().map(|ip| SocketAddr::new(ip, PORT)))
            .map_err(|_| {
                io::Error::other("Enter the host's LAN IP address, with an optional port.")
            })?;
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("outpost-lan-connect".into())
            .spawn(move || {
                let _ = sender.send(TcpStream::connect_timeout(&address, Duration::from_secs(5)));
            })?;
        *self = Self {
            address: address.to_string(),
            connecting: Some(Mutex::new(receiver)),
            ..default()
        };
        Ok(())
    }

    pub(crate) fn busy(&self) -> bool {
        self.listener.is_some() || self.connecting.is_some() || self.link.is_some()
    }

    pub(crate) fn select(&mut self, side: Side) {
        if self.started {
            return;
        }
        if self.is_host {
            if self.guest_side != Some(side) {
                self.host_side = Some(side);
                self.send_lobby();
            }
        } else if self.host_side != Some(side) && self.connected {
            self.send(&Packet::Select(side));
        }
    }

    pub(crate) fn can_start(&self) -> bool {
        self.is_host
            && self.connected
            && !self.started
            && self
                .host_side
                .zip(self.guest_side)
                .is_some_and(|(host, guest)| host != guest)
    }

    pub(crate) fn start(&mut self) -> Option<Side> {
        if !self.can_start() {
            return None;
        }
        self.send(&Packet::Start(self.guest_side?));
        self.started = self.connected;
        self.started.then_some(self.host_side?)
    }

    fn send_lobby(&mut self) {
        if self.connected {
            self.send(&Packet::Lobby {
                host: self.host_side,
                guest: self.guest_side,
            });
        }
    }

    fn send(&mut self, packet: &Packet) {
        let result = self.link.as_mut().map(|link| link.send(packet));
        if let Some(Err(error)) = result {
            self.disconnect(error);
        }
    }

    fn disconnect(&mut self, error: io::Error) {
        self.link = None;
        self.connected = false;
        self.guest_side = None;
        self.error = Some(error.to_string());
    }

    fn poll(&mut self) -> Vec<Packet> {
        if self.link.is_none() && !self.started {
            let stream = if let Some(listener) = &self.listener {
                match listener.accept() {
                    Ok((stream, _)) => Some(Ok(stream)),
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => None,
                    Err(error) => Some(Err(error)),
                }
            } else if let Some(connecting) = &mut self.connecting {
                connecting.get_mut().unwrap().try_recv().ok()
            } else {
                None
            };
            if let Some(stream) = stream {
                self.connecting = None;
                match stream.and_then(Link::new) {
                    Ok(link) => {
                        self.link = Some(link);
                        self.error = None;
                        self.send(&Packet::Hello(VERSION));
                    }
                    Err(error) => self.disconnect(error),
                }
            }
        }
        match self.link.as_mut().map(Link::poll) {
            Some(Ok(packets)) => packets,
            Some(Err(error)) => {
                self.disconnect(error);
                Vec::new()
            }
            None => Vec::new(),
        }
    }
}

pub(crate) fn receive(
    mut commands: Commands,
    mut ui: ResMut<Interface>,
    mut next: ResMut<NextState<Screen>>,
    mut battle: Option<ResMut<Battle>>,
) {
    if let Some(battle) = battle.as_deref_mut().filter(|battle| battle.lan_guest) {
        for order in std::mem::take(&mut battle.pending_actions) {
            ui.lobby.send(&Packet::Order {
                day: battle.night,
                phase: battle.phase,
                order,
            });
        }
    }
    for packet in ui.lobby.poll() {
        match packet {
            Packet::Hello(VERSION) => {
                ui.lobby.connected = true;
                ui.lobby.send_lobby();
            }
            Packet::Hello(_) => ui.lobby.disconnect(io::Error::other(
                "The two games use different LAN protocol versions.",
            )),
            _ if !ui.lobby.connected => {}
            Packet::Lobby { host, guest } if !ui.lobby.is_host && !ui.lobby.started => {
                ui.lobby.host_side = host;
                ui.lobby.guest_side = guest;
            }
            Packet::Select(side)
                if ui.lobby.is_host && !ui.lobby.started && ui.lobby.host_side != Some(side) =>
            {
                ui.lobby.guest_side = Some(side);
                ui.lobby.send_lobby();
            }
            Packet::Start(side)
                if !ui.lobby.is_host && !ui.lobby.started && ui.lobby.guest_side == Some(side) =>
            {
                ui.lobby.started = true;
                ui.start_lan(side, true, &mut commands, &mut next);
            }
            Packet::Order { day, phase, order } if ui.lobby.is_host && ui.lobby.started => {
                if let Some(side) = ui.lobby.guest_side
                    && let Some(battle) = battle
                        .as_deref_mut()
                        .filter(|battle| battle.lan && battle.night == day && battle.phase == phase)
                {
                    battle.apply_order(side, order);
                }
            }
            Packet::Snapshot(mut incoming) if !ui.lobby.is_host && ui.lobby.started => {
                if let Some(battle) = battle.as_deref_mut().filter(|battle| battle.lan_guest) {
                    let local_side = battle.local_side;
                    incoming.sounds = std::mem::take(&mut battle.sounds);
                    incoming.cue_remote_armory_door(battle);
                    *battle = *incoming;
                    battle.lan = true;
                    battle.lan_guest = true;
                    battle.local_side = local_side;
                }
            }
            Packet::Sounds(sounds) if !ui.lobby.is_host && ui.lobby.started => {
                if let Some(battle) = battle.as_deref_mut().filter(|battle| battle.lan_guest) {
                    battle.sounds.extend(sounds);
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn publish(
    time: Res<Time<Real>>,
    mut ui: ResMut<Interface>,
    battle: Option<Res<Battle>>,
) {
    let Some(battle) = battle.filter(|battle| battle.lan && !battle.lan_guest) else {
        return;
    };
    if !ui.lobby.started || !ui.lobby.connected {
        return;
    }
    // Doors are cued locally from their visible motion, including on the guest.
    ui.lobby.sounds.extend(
        battle
            .sounds
            .iter()
            .copied()
            .filter(|sound| !matches!(sound, Sound::Door { .. })),
    );
    let now = time.elapsed();
    if ui
        .lobby
        .sent_at
        .is_some_and(|sent| now.saturating_sub(sent) < SNAPSHOT_INTERVAL)
    {
        return;
    }
    ui.lobby.sent_at = Some(now);
    let frame = encode_snapshot(&battle);
    if let Some(link) = &mut ui.lobby.link {
        let sent = frame.and_then(|frame| {
            link.snapshot = Some(frame);
            link.flush()
        });
        if let Err(error) = sent {
            ui.lobby.disconnect(error);
        }
    }
    if !ui.lobby.sounds.is_empty() {
        let sounds = std::mem::take(&mut ui.lobby.sounds);
        ui.lobby.send(&Packet::Sounds(sounds));
    }
}

fn encode_snapshot(battle: &Battle) -> io::Result<Vec<u8>> {
    #[derive(Serialize)]
    enum BorrowedPacket<'a> {
        Snapshot(&'a Battle),
    }
    let mut frame = vec![0; 4];
    ciborium::into_writer(&BorrowedPacket::Snapshot(battle), &mut frame)
        .map_err(io::Error::other)?;
    let length = frame.len() - 4;
    if length > MAX_FRAME {
        return Err(io::Error::other("LAN battle update is too large."));
    }
    frame[..4].copy_from_slice(&(length as u32).to_be_bytes());
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        combat::Kind,
        hive::{Approach, AssaultPhase, Evolution, Hatch, Order, OrderCategory, WorkerRole},
    };
    use bevy::ecs::system::RunSystemOnce;

    fn client(lobby: Lobby) -> App {
        let mut app = App::new();
        let mut ui = Interface::default();
        ui.lobby = lobby;
        app.insert_resource(ui)
            .insert_resource(NextState::<Screen>::default())
            .init_resource::<Time<Real>>()
            .add_systems(Update, receive);
        app
    }

    fn until(host: &mut App, guest: &mut App, condition: impl Fn(&World, &World) -> bool) {
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        loop {
            host.update();
            guest.update();
            if condition(host.world(), guest.world()) {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "LAN state did not arrive"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn two_native_peers_choose_sides_send_turn_orders_and_share_the_battle() {
        for host_side in Side::ALL {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let mut host = client(Lobby {
                is_host: true,
                listener: Some(listener),
                ..default()
            });
            let mut guest_lobby = Lobby {
                address: addr,
                ..default()
            };
            guest_lobby.join().unwrap();
            let mut guest = client(guest_lobby);
            until(&mut host, &mut guest, |a, b| {
                a.resource::<Interface>().lobby.connected
                    && b.resource::<Interface>().lobby.connected
            });
            host.world_mut()
                .resource_mut::<Interface>()
                .lobby
                .select(host_side);
            until(&mut host, &mut guest, |_, b| {
                b.resource::<Interface>().lobby.host_side == Some(host_side)
            });
            guest
                .world_mut()
                .resource_mut::<Interface>()
                .lobby
                .select(host_side);
            assert!(!host.world().resource::<Interface>().lobby.can_start());
            guest
                .world_mut()
                .resource_mut::<Interface>()
                .lobby
                .select(host_side.other());
            until(&mut host, &mut guest, |a, b| {
                a.resource::<Interface>().lobby.can_start()
                    && b.resource::<Interface>().lobby.guest_side == Some(host_side.other())
            });
            assert_eq!(
                host.world_mut().resource_mut::<Interface>().lobby.start(),
                Some(host_side)
            );
            let mut battle = Battle::siege(host_side);
            battle.lan = true;
            let hive = battle.hive.as_mut().unwrap();
            hive.resources[2] = 22;
            host.world_mut().insert_resource(battle);
            until(&mut host, &mut guest, |_, b| {
                b.get_resource::<Battle>().is_some()
            });
            let send_snapshot = |host: &mut App| {
                let snapshot = encode_snapshot(host.world().resource::<Battle>()).unwrap();
                let mut ui = host.world_mut().resource_mut::<Interface>();
                let link = ui.lobby.link.as_mut().unwrap();
                link.snapshot = Some(snapshot);
                link.flush().unwrap();
            };
            send_snapshot(&mut host);
            until(&mut host, &mut guest, |_, b| {
                b.resource::<Battle>().hive.as_ref().unwrap().essence() == 22
            });
            let raid = PlayerOrder::Hive(Order::AddBrood(
                Hatch {
                    kind: Kind::StagBeetle,
                    approach: Approach::North,
                },
                1,
            ));
            let order_from = if host_side == Side::Hive {
                &mut host
            } else {
                &mut guest
            };
            let mut hive_player = order_from.world_mut().resource_mut::<Battle>();
            for (role, workers) in [(WorkerRole::Essence, 2), (WorkerRole::Evolution, 0)] {
                assert!(hive_player.issue(PlayerOrder::Hive(Order::Assign {
                    chamber: role as usize,
                    workers,
                })));
            }
            assert!(hive_player.issue(PlayerOrder::Hive(Order::Research(Evolution::ChitinBrood))));
            assert!(hive_player.issue(raid));
            let phase = AssaultPhase::Opening;
            let hive = hive_player.hive.as_ref().unwrap();
            let evolution_points = hive.evolution_points();
            let opening = hive.wave_settings(phase).toggle_approach(Approach::West);
            let category = OrderCategory::Tactic;
            assert!(hive_player.issue(PlayerOrder::Hive(Order::Discover(category))));
            let discovery = category
                .choices()
                .into_iter()
                .skip(1)
                .find(|&order| hive_player.hive.as_ref().unwrap().order_unlocked(order))
                .unwrap();
            assert!(hive_player.issue(PlayerOrder::Hive(Order::ChangeWave(phase, opening))));
            guest
                .world_mut()
                .resource_mut::<Battle>()
                .issue(PlayerOrder::Ready(true));
            host.world_mut()
                .resource_mut::<Battle>()
                .issue(PlayerOrder::Ready(true));
            until(&mut host, &mut guest, |a, _| {
                let hive = a.resource::<Battle>().hive.as_ref().unwrap();
                hive.ready == [true; 2]
                    && hive.researched(Evolution::ChitinBrood)
                    && hive.army_size() == 1
                    && hive.wave_settings(phase) == opening
            });
            {
                let mut battle = host.world_mut().resource_mut::<Battle>();
                battle.start_if_ready();
                battle.tick(0.8);
                battle.tick(0.05);
            }
            send_snapshot(&mut host);
            until(&mut host, &mut guest, |a, b| {
                let host = a.resource::<Battle>();
                let guest = b.resource::<Battle>();
                guest.phase == Phase::Night
                    && guest.local_side == host.local_side.other()
                    && guest.lan_guest
                    && guest.time == host.time
                    && guest.hive.as_ref().is_some_and(|hive| {
                        hive.researched(Evolution::ChitinBrood)
                            && hive.assigned(WorkerRole::Essence) == 2
                            && hive.assigned(WorkerRole::Queen) == 1
                            && hive.essence() == 13
                            && hive.order_unlocked(discovery)
                            && hive.evolution_points() == evolution_points
                            && hive.wave_settings(phase) == opening
                            && hive.assault_schedule[0].phase == phase
                    })
                    && guest.enemies.first().is_some_and(|enemy| {
                        enemy.kind == Kind::StagBeetle && enemy.pos == host.enemies[0].pos
                    })
            });
            assert!(matches!(
                guest.world().resource::<Battle>().sounds.as_slice(),
                [Sound::Door { opening: true }]
            ));
            let opening = host.world().resource::<Battle>().enemies[0].emergence_pos();
            host.world_mut().run_system_once(publish).unwrap();
            until(&mut host, &mut guest, |_, b| {
                b.resource::<Battle>()
                    .sounds
                    .iter()
                    .any(|sound| matches!(sound, Sound::BroodEmerge { pos, .. } if *pos == opening))
            });
            {
                let mut battle = host.world_mut().resource_mut::<Battle>();
                battle.enemies.clear();
                battle.time = battle.duration;
                battle.tick(crate::combat::MAX_STEP);
            }
            send_snapshot(&mut host);
            until(&mut host, &mut guest, |_, b| {
                let guest = b.resource::<Battle>();
                guest.phase == Phase::Day
                    && guest.hive.as_ref().is_some_and(|hive| {
                        hive.memory.direction_bonus(Approach::North) == 4
                            && hive.memory_bonus(phase, Approach::North) == 8
                    })
            });
        }
    }
}
