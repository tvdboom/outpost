use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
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
const VERSION: u16 = 40;
const MAX_FRAME: usize = 2 * 1024 * 1024;
const SNAPSHOT_INTERVAL: Duration = Duration::from_millis(33);
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(1);
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(10);
const NOTICE_DURATION: Duration = Duration::from_secs(3);

#[derive(Serialize, Deserialize)]
enum Packet {
    Hello {
        version: u16,
        session: Option<u64>,
        token: u64,
        started: bool,
    },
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
    Heartbeat,
}

struct Link {
    stream: TcpStream,
    input: Vec<u8>,
    control: VecDeque<Vec<u8>>,
    snapshot: Option<Vec<u8>>,
    writing: Option<(Vec<u8>, usize)>,
    last_received: Instant,
    last_heartbeat: Instant,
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
            last_received: Instant::now(),
            last_heartbeat: Instant::now(),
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
        if self.last_heartbeat.elapsed() >= HEARTBEAT_INTERVAL {
            self.last_heartbeat = Instant::now();
            self.send(&Packet::Heartbeat)?;
        }
        self.flush()?;
        let mut packets = Vec::new();
        let mut buffer = [0; 16 * 1024];
        for _ in 0..32 {
            match self.stream.read(&mut buffer) {
                Ok(0) if packets.is_empty() => {
                    return Err(io::Error::other("The other player disconnected."));
                }
                Ok(0) => break,
                Ok(count) => {
                    self.last_received = Instant::now();
                    self.input.extend_from_slice(&buffer[..count]);
                }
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
        if self.last_received.elapsed() >= CONNECTION_TIMEOUT {
            return Err(io::Error::other("The LAN connection timed out."));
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConnectionNotice {
    Disconnected,
    Reconnected,
    JoinFailed,
}

#[derive(Default)]
pub(crate) struct Lobby {
    pub address: String,
    local_ip: Option<IpAddr>,
    pub is_host: bool,
    pub connected: bool,
    pub host_side: Option<Side>,
    pub guest_side: Option<Side>,
    pub error: Option<String>,
    listener: Option<TcpListener>,
    connecting: Option<Mutex<mpsc::Receiver<io::Result<TcpStream>>>>,
    link: Option<Link>,
    started: bool,
    session: Option<u64>,
    token: u64,
    peer: Option<u64>,
    retry_at: Option<Instant>,
    awaiting_snapshot: bool,
    saved: Option<Box<Battle>>,
    notice: Option<(ConnectionNotice, Option<Instant>)>,
    sent_at: Option<Duration>,
    sounds: Vec<Sound>,
}

impl Lobby {
    pub(crate) fn menu() -> Self {
        let local_ip = UdpSocket::bind("0.0.0.0:0")
            .ok()
            .and_then(|route| {
                route.connect("192.0.2.1:9").ok()?;
                route.local_addr().ok().map(|addr| addr.ip())
            })
            .unwrap_or(Ipv4Addr::LOCALHOST.into());
        Self {
            address: local_ip.to_string(),
            local_ip: Some(local_ip),
            ..default()
        }
    }

    pub(crate) fn reset_address(&mut self) {
        if let Some(ip) = self.local_ip {
            self.address = ip.to_string();
        }
    }

    fn endpoint(&self) -> Result<SocketAddr, std::net::AddrParseError> {
        let input = self.address.trim();
        input
            .parse()
            .or_else(|_| input.parse().map(|ip| SocketAddr::new(ip, PORT)))
    }

    pub(crate) fn can_host(&self) -> bool {
        !self.busy()
            && self
                .local_ip
                .is_some_and(|ip| self.endpoint() == Ok(SocketAddr::new(ip, PORT)))
    }

    pub(crate) fn can_join(&self) -> bool {
        !self.busy() && self.endpoint().is_ok()
    }

    pub(crate) fn host(&mut self) -> io::Result<()> {
        let listener = TcpListener::bind(("0.0.0.0", PORT))?;
        listener.set_nonblocking(true)?;
        self.reset_address();
        *self = Self {
            address: self.address.clone(),
            local_ip: self.local_ip,
            is_host: true,
            listener: Some(listener),
            session: Some(fastrand::u64(..)),
            token: fastrand::u64(..),
            ..default()
        };
        Ok(())
    }

    pub(crate) fn join(&mut self) -> io::Result<()> {
        let address = self.endpoint().map_err(|_| {
            io::Error::other("Enter the host's LAN IP address, with an optional port.")
        })?;
        let connecting = connect(address)?;
        *self = Self {
            address: if address.port() == PORT {
                address.ip().to_string()
            } else {
                address.to_string()
            },
            local_ip: self.local_ip,
            connecting: Some(connecting),
            token: fastrand::u64(..),
            ..default()
        };
        Ok(())
    }

    pub(crate) fn busy(&self) -> bool {
        self.listener.is_some() || self.connecting.is_some() || self.link.is_some()
    }

    pub(crate) fn host_saved(&mut self, battle: Battle) -> io::Result<()> {
        self.host()?;
        self.host_side = Some(battle.local_side);
        self.guest_side = Some(battle.local_side.other());
        self.saved = Some(Box::new(battle));
        Ok(())
    }

    pub(crate) fn take_saved(&mut self) -> Option<Battle> {
        self.saved.take().map(|battle| *battle)
    }

    pub(crate) fn resuming(&self) -> bool {
        self.saved.is_some()
    }

    pub(crate) fn match_disconnected(&self) -> bool {
        self.started && (!self.connected || self.awaiting_snapshot)
    }

    pub(crate) fn connection_notice(&mut self) -> Option<(ConnectionNotice, bool, Duration)> {
        let (notice, shown_at) = self.notice.as_mut()?;
        let first = shown_at.is_none();
        let elapsed = shown_at.get_or_insert_with(Instant::now).elapsed();
        if elapsed >= NOTICE_DURATION {
            self.notice = None;
            return None;
        }
        Some((*notice, first, NOTICE_DURATION - elapsed))
    }

    pub(crate) fn report_join_failure(&mut self, error: io::Error) {
        debug!("Could not join LAN game: {error}");
        self.error = None;
        self.notice = Some((ConnectionNotice::JoinFailed, None));
    }

    pub(crate) fn select(&mut self, side: Side) {
        if self.started || self.saved.is_some() {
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
        let was_connected = self.connected;
        if self.started && !self.match_disconnected() {
            self.notice = Some((ConnectionNotice::Disconnected, None));
        }
        self.link = None;
        self.connected = false;
        if self.started {
            self.retry_at = Some(Instant::now() + HEARTBEAT_INTERVAL);
            self.awaiting_snapshot = !self.is_host;
        } else if self.saved.is_none() {
            self.guest_side = None;
        }
        self.sent_at = None;
        self.sounds.clear();
        if !self.started && !self.is_host {
            if was_connected {
                self.notice = Some((ConnectionNotice::Disconnected, None));
                self.error = None;
            } else {
                self.report_join_failure(error);
            }
        } else {
            self.error = Some(error.to_string());
        }
    }

    fn handshake(&mut self, version: u16, session: Option<u64>, token: u64, started: bool) {
        let reconnecting = self.match_disconnected();
        let error = if version != VERSION {
            Some("The two games use different LAN protocol versions.")
        } else if self.started != started
            || (self.started && (session != self.session || self.peer != Some(token)))
            || (self.is_host && session.is_some() && session != self.session)
        {
            Some("This player belongs to a different LAN match.")
        } else {
            None
        };
        if let Some(error) = error {
            self.disconnect(io::Error::other(error));
            return;
        }
        if !self.is_host {
            self.session = session;
        }
        self.peer = Some(token);
        self.connected = true;
        self.error = None;
        self.retry_at = None;
        if reconnecting && self.is_host {
            self.notice = Some((ConnectionNotice::Reconnected, None));
        }
        self.send_lobby();
    }

    fn poll(&mut self) -> Vec<Packet> {
        if self.link.is_none() {
            if self.started
                && !self.is_host
                && self.connecting.is_none()
                && self.retry_at.is_none_or(|retry| Instant::now() >= retry)
            {
                match self.endpoint().map_err(io::Error::other).and_then(connect) {
                    Ok(connecting) => self.connecting = Some(connecting),
                    Err(error) => self.disconnect(error),
                }
            }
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
                        if self.is_host && self.session.is_none() {
                            self.session = Some(fastrand::u64(..));
                        }
                        self.send(&Packet::Hello {
                            version: VERSION,
                            session: self.session,
                            token: self.token,
                            started: self.started,
                        });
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

fn connect(address: SocketAddr) -> io::Result<Mutex<mpsc::Receiver<io::Result<TcpStream>>>> {
    let (sender, receiver) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("outpost-lan-connect".into())
        .spawn(move || {
            let _ = sender.send(TcpStream::connect_timeout(&address, Duration::from_secs(5)));
        })?;
    Ok(Mutex::new(receiver))
}

pub(crate) fn receive(
    mut commands: Commands,
    mut ui: ResMut<Interface>,
    mut next: ResMut<NextState<Screen>>,
    mut battle: Option<ResMut<Battle>>,
) {
    if let Some(battle) = battle.as_deref_mut().filter(|battle| battle.lan_guest) {
        let orders = std::mem::take(&mut battle.pending_actions);
        if ui.lobby.connected && !ui.lobby.awaiting_snapshot {
            for order in orders {
                ui.lobby.send(&Packet::Order {
                    day: battle.night,
                    phase: battle.phase,
                    order,
                });
            }
        }
    }
    for packet in ui.lobby.poll() {
        match packet {
            Packet::Hello {
                version,
                session,
                token,
                started,
            } => ui.lobby.handshake(version, session, token, started),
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
                    && let Some(battle) = battle.as_deref_mut().filter(|battle| {
                        battle.lan
                            && (matches!(order, PlayerOrder::Cheat(_))
                                || (battle.night == day && battle.phase == phase))
                    })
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
                    if ui.lobby.awaiting_snapshot {
                        ui.resync_lan(battle.phase);
                        ui.lobby.notice = Some((ConnectionNotice::Reconnected, None));
                    }
                    ui.lobby.awaiting_snapshot = false;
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
    if let Some(battle) = battle.as_deref_mut().filter(|battle| battle.lan) {
        let offline = ui.lobby.match_disconnected();
        if offline
            && !battle.lan_offline
            && battle.phase == Phase::Day
            && let Some(hive) = &mut battle.hive
        {
            hive.ready[battle.local_side.other().index()] = false;
        }
        battle.lan_offline = offline;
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
    fn multiplayer_menu_validates_the_editable_ip_and_restores_the_local_address() {
        use crate::ui::hive::{Front, lobby, open_lobby};
        use bevy_egui::egui::{self, Event, Key, Modifiers, PointerButton, RawInput};

        for size in [[1360., 850.], [300., 280.]] {
            let ctx = egui::Context::default();
            let vp = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
            let mut ui = Interface::default();
            open_lobby(&mut ui);
            let original = ui.lobby.address.clone();
            let frame = |ui: &mut Interface, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..default()
                    },
                    |view| {
                        lobby(view.ctx(), vp, ui);
                    },
                );
                output.textures_delta.clear();
                output
            };
            frame(&mut ui, vec![]);
            let output = frame(&mut ui, vec![]);
            assert!(ui.lobby.can_host());
            assert!(ui.lobby.can_join());
            let visible_label = |output: &egui::FullOutput, label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let bounds = text.visual_bounding_rect();
                            clipped
                                .clip_rect
                                .intersect(vp)
                                .contains_rect(bounds)
                                .then_some(bounds)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{label} is clipped at {size:?}"))
            };
            for label in ["Host Game", "Join Game", "Back"] {
                let bounds = visible_label(&output, label);
                assert!((bounds.center().x - vp.center().x).abs() < 3.);
            }
            let host_button_center = visible_label(&output, "Host Game").center();
            let standard_button = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.rect.contains(host_button_center) => {
                        Some(rect.rect.size())
                    }
                    _ => None,
                })
                .min_by(|a, b| (a.x * a.y).total_cmp(&(b.x * b.y)))
                .unwrap();
            let key = |key, modifiers| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            };
            let outside = vp.left_top() + egui::vec2(4., 4.);
            for pressed in [true, false] {
                frame(
                    &mut ui,
                    vec![
                        Event::PointerMoved(outside),
                        Event::PointerButton {
                            pos: outside,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            frame(
                &mut ui,
                vec![Event::Text("7".to_owned()), key(Key::Num7, Modifiers::NONE)],
            );
            assert_eq!(ui.lobby.address, format!("{original}7"));
            frame(&mut ui, vec![key(Key::Backspace, Modifiers::NONE)]);
            assert_eq!(ui.lobby.address, original);
            let replace = |value: &str| {
                vec![
                    key(Key::A, Modifiers::COMMAND),
                    Event::Paste(value.to_owned()),
                ]
            };
            frame(&mut ui, replace("192.0.2.123:12345"));
            assert_eq!(ui.lobby.address, "192.0.2.123:12345");
            assert!(!ui.lobby.can_host());
            assert!(ui.lobby.can_join());
            frame(&mut ui, replace("192.0.2."));
            assert!(!ui.lobby.can_host());
            assert!(!ui.lobby.can_join());
            frame(&mut ui, vec![key(Key::Escape, Modifiers::NONE)]);
            assert!(ui.front == Front::Menu);
            open_lobby(&mut ui);
            frame(&mut ui, vec![]);
            let output = frame(&mut ui, vec![]);
            assert_eq!(ui.lobby.address, original);
            assert!(ui.lobby.can_host());
            let back = visible_label(&output, "Back").center();
            let click = |pressed| Event::PointerButton {
                pos: back,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(&mut ui, vec![Event::PointerMoved(back), click(true)]);
            frame(&mut ui, vec![click(false)]);
            assert!(ui.front == Front::Menu);

            open_lobby(&mut ui);
            frame(&mut ui, vec![]);
            ui.lobby.is_host = true;
            ui.lobby.listener = Some(TcpListener::bind("127.0.0.1:0").unwrap());
            frame(&mut ui, vec![]);
            let output = frame(&mut ui, vec![]);
            visible_label(&output, "Start Game");
            visible_label(&output, "Back");
            if size[0] > 900. {
                visible_label(&output, "Waiting for opponent to connect...");
                for label in ["Start Game", "Back"] {
                    let center = visible_label(&output, label).center();
                    let button = output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Rect(rect) if rect.rect.contains(center) => {
                                Some(rect.rect.size())
                            }
                            _ => None,
                        })
                        .min_by(|a, b| (a.x * a.y).total_cmp(&(b.x * b.y)))
                        .unwrap();
                    assert!(
                        (button - standard_button).abs().max_elem() < 1.,
                        "{label}: {button:?}, menu button: {standard_button:?}"
                    );
                }
            }
            let outpost = visible_label(&output, "Outpost").center();
            visible_label(&output, "Hive");
            for pressed in [true, false] {
                frame(
                    &mut ui,
                    vec![
                        Event::PointerMoved(outpost),
                        Event::PointerButton {
                            pos: outpost,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            assert_eq!(ui.lobby.host_side, Some(Side::Outpost));
            ui.lobby.guest_side = Some(Side::Hive);
            ui.lobby.connected = true;
            frame(&mut ui, vec![]);
            let output = frame(&mut ui, vec![]);
            let heading = visible_label(&output, "Choose your side");
            let status = visible_label(&output, "Opponent connected");
            let back = visible_label(&output, "Back");
            let start = visible_label(&output, "Start Game");
            assert!(status.bottom() < heading.top());
            assert!(back.center().x < start.center().x);
            assert!((back.center().y - start.center().y).abs() < 3.);
            assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text().starts_with("Opponent:"))));
            frame(&mut ui, vec![key(Key::Escape, Modifiers::NONE)]);
            assert!(ui.front == Front::Lobby && !ui.lobby.busy());
            frame(&mut ui, vec![key(Key::Escape, Modifiers::NONE)]);
            assert!(ui.front == Front::Menu);
        }
    }

    #[test]
    fn pending_join_keeps_the_menu_and_cycles_waiting_dots_until_failure() {
        use crate::ui::hive::{Front, lobby, open_lobby};
        use bevy_egui::egui::{self, RawInput};

        let ctx = egui::Context::default();
        let vp = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1360., 850.));
        let mut ui = Interface::default();
        open_lobby(&mut ui);
        let address = ui.lobby.address.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        ui.lobby.connecting = Some(Mutex::new(receiver));
        let frame = |ui: &mut Interface, time| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    time: Some(time),
                    ..default()
                },
                |view| {
                    lobby(view.ctx(), vp, ui);
                },
            );
            output.textures_delta.clear();
            output
        };
        frame(&mut ui, 0.);
        let mut position = None;
        for (time, expected) in [(0.1, 1), (0.5, 2), (1., 3), (1.4, 1)] {
            let output = frame(&mut ui, time);
            assert!(!ui.lobby.can_host() && !ui.lobby.can_join());
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "Join Game")));
            assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "Choose your side")));
            let status = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == "Connecting to host..." => {
                        Some(text)
                    }
                    _ => None,
                })
                .unwrap();
            let job = &status.galley.job;
            let visible = job
                .sections
                .iter()
                .filter(|section| section.format.color != egui::Color32::TRANSPARENT)
                .map(|section| {
                    job.text[section.byte_range.start.0..section.byte_range.end.0]
                        .matches('.')
                        .count()
                })
                .sum::<usize>();
            assert_eq!(visible, expected);
            if let Some(position) = position {
                assert_eq!(status.pos, position);
            }
            position = Some(status.pos);
        }
        sender
            .send(Err(io::Error::from(io::ErrorKind::ConnectionRefused)))
            .unwrap();
        ui.lobby.poll();
        let output = frame(&mut ui, 1.5);
        assert!(ui.front == Front::Lobby);
        assert_eq!(ui.lobby.address, address);
        assert!(ui.lobby.can_host() && ui.lobby.can_join());
        assert!(ui.lobby.error.is_none());
        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "Connecting to host...")));
        let (notice, first, _) = ui.lobby.connection_notice().unwrap();
        assert_eq!(notice, ConnectionNotice::JoinFailed);
        assert!(first);
        assert!(!ui.lobby.connection_notice().unwrap().1);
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
            battle.hive = Some(Default::default());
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
            let before = host.world().resource::<Battle>();
            let (ammo, biomass, day) = (
                before.ammo,
                before.hive.as_ref().unwrap().resources[0],
                before.night,
            );
            for shift in [false, true] {
                host.world_mut().resource_mut::<Battle>().apply_cheat(shift);
                guest
                    .world_mut()
                    .resource_mut::<Battle>()
                    .apply_cheat(shift);
            }
            until(&mut host, &mut guest, |a, _| {
                let battle = a.resource::<Battle>();
                battle.ammo == ammo + 20_000
                    && battle.hive.as_ref().unwrap().resources[0] == biomass + 20_000
                    && battle.night == day + 3
            });
            send_snapshot(&mut host);
            until(&mut host, &mut guest, |a, b| {
                a.resource::<Battle>().night == b.resource::<Battle>().night
            });
            host.world_mut()
                .resource_mut::<Interface>()
                .lobby
                .disconnect(io::Error::other("Test interruption"));
            until(&mut host, &mut guest, |a, b| {
                a.resource::<Battle>().lan_offline && b.resource::<Battle>().lan_offline
            });
            assert_eq!(
                host.world_mut()
                    .resource_mut::<Interface>()
                    .lobby
                    .connection_notice()
                    .unwrap()
                    .0,
                ConnectionNotice::Disconnected
            );
            assert_eq!(
                guest
                    .world_mut()
                    .resource_mut::<Interface>()
                    .lobby
                    .connection_notice()
                    .unwrap()
                    .0,
                ConnectionNotice::Disconnected
            );
            guest
                .world_mut()
                .resource_mut::<Battle>()
                .apply_cheat(false);
            assert!(
                guest
                    .world()
                    .resource::<Battle>()
                    .pending_actions
                    .is_empty()
            );
            {
                let mut battle = guest.world_mut().resource_mut::<Battle>();
                assert!(battle.issue(PlayerOrder::Ready(true)));
                battle.start_if_ready();
                assert_eq!(battle.phase, Phase::Night);
                battle.tick(0.25);
                assert!(battle.time > 0.);
            }
            until(&mut host, &mut guest, |a, b| {
                a.resource::<Interface>().lobby.connected
                    && b.resource::<Interface>().lobby.connected
            });
            send_snapshot(&mut host);
            until(&mut host, &mut guest, |a, b| {
                let host = a.resource::<Battle>();
                let guest = b.resource::<Battle>();
                !host.lan_offline
                    && !guest.lan_offline
                    && host.phase == guest.phase
                    && host.night == guest.night
                    && host.ammo == guest.ammo
                    && host.hive.as_ref().unwrap().resources
                        == guest.hive.as_ref().unwrap().resources
            });
            for app in [&mut host, &mut guest] {
                let mut ui = app.world_mut().resource_mut::<Interface>();
                let (notice, first, _) = ui.lobby.connection_notice().unwrap();
                assert_eq!(notice, ConnectionNotice::Reconnected);
                assert!(first);
                assert!(!ui.lobby.connection_notice().unwrap().1);
            }
        }
    }
}
