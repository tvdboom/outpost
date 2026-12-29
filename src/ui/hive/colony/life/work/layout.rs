use std::sync::OnceLock;

use bevy_egui::egui::{Pos2, pos2, vec2};

use super::{CHAMBER_WORKER_LIMIT, Path, Queen, Stage, WorkerRole};

pub(super) struct Station {
    pub path: Path,
    pub source: Pos2,
    pub destination: Pos2,
    pub source_in_tunnel: bool,
}

pub(super) const CULTURE_CHAMBER: [(Pos2, Pos2); 2] = [
    (pos2(550., 669.), pos2(571., 665.)),
    (pos2(636., 671.), pos2(615., 666.)),
];

pub(super) fn biomass_source(stage: Stage) -> Pos2 {
    match stage {
        Stage::Starter => pos2(176., 158.),
        Stage::Growing => pos2(135., 160.),
        Stage::Expanded | Stage::Mature => pos2(82., 132.),
    }
}

pub(super) struct Routes {
    pub delivery: Path,
    pub emergence: Path,
    pub tray: Pos2,
    pub study: [Station; CHAMBER_WORKER_LIMIT],
}

#[rustfmt::skip]
pub(super) fn forage_station(stage: Stage, queen: &Queen, role: WorkerRole) -> Station {
    let floor = stage.floor();
    let source_in_tunnel = role != WorkerRole::Biomass;
    let mut points = match (source_in_tunnel, stage) {
        (true, _) => floor.scavenger_tunnel().iter().rev().copied()
            .chain(floor.west_approach.last().copied()).collect::<Vec<_>>(),
        (false, Stage::Starter) => vec![
            pos2(163., 161.), pos2(235., 179.), pos2(253., 209.), pos2(295., 232.),
        ],
        (false, Stage::Growing) => vec![
            pos2(121., 163.), pos2(202., 179.), pos2(259., 187.), pos2(303., 195.), pos2(341., 218.),
        ],
        (false, Stage::Expanded | Stage::Mature) => vec![
            pos2(66., 135.), pos2(151., 151.), pos2(203., 153.), pos2(250., 170.), pos2(261., 202.),
        ],
    };
    let source = if source_in_tunnel {
        points[0] + (points[0] - points[1]).normalized() * 12.
    } else {
        biomass_source(stage)
    };
    // Leave the ramp at the bend. As the queen grows, the crossing to her
    // front gets shorter. Idle head movement must not move the whole trail.
    let wide = matches!(stage, Stage::Expanded | Stage::Mature);
    let ramp_end = if wide { 366. } else { 340. };
    points.extend(floor.west_approach.iter().rev().skip(1).take_while(|p| p.y <= ramp_end));
    let bend = *points.last().unwrap();
    let destination = queen.landmark(Queen::MOUTH);
    let feet = destination + vec2(-29., 19.);
    // Keep both lanes on the sloping bank above the pool. On the wider
    // maps the bank extends farther right, almost to a grown queen's feet.
    let turn = if wide {
        let x = ((bend.x + feet.x) * 0.5 + 10.).min(feet.x - 20.);
        pos2(x, (feet.y + 24.).min(396. + (x - 212.) * 0.85))
    } else {
        let x = ((bend.x + feet.x) * 0.5 - 24.).max(212.);
        let turn = pos2(x, (feet.y + 27.).min(376. + (x - 212.) * 0.6));
        points.push(bend.lerp(turn, 0.55) - vec2(12., 0.));
        turn
    };
    let incline = pos2(feet.x - 19., (feet.y + 17.).min(turn.y));
    points.extend([turn, incline, feet]);
    Station {
        path: Path::new(points),
        source,
        destination,
        source_in_tunnel,
    }
}

#[rustfmt::skip]
fn study_stations(stage: Stage) -> [Station; CHAMBER_WORKER_LIMIT] {
    // Work spots follow the dry ledges around each painted pool.
    let (pool, ledges) = match stage {
        Stage::Starter => (pos2(182., 507.), [
            (231., 541.), (183., 537.), (262., 518.), (124., 534.), (274., 550.),
            (216., 569.), (151., 540.), (275., 487.), (203., 548.), (253., 570.),
        ]),
        Stage::Growing => (pos2(205., 507.), [
            (276., 546.), (322., 518.), (226., 571.), (345., 484.), (307., 567.),
            (264., 590.), (201., 601.), (329., 540.), (375., 514.), (353., 454.),
        ]),
        Stage::Expanded | Stage::Mature => (pos2(196., 540.), [
            (303., 593.), (350., 551.), (247., 616.), (369., 505.), (338., 610.),
            (200., 628.), (150., 633.), (387., 579.), (399., 538.), (370., 470.),
        ]),
    };
    ledges.map(|(x, y)| {
        let ledge = pos2(x, y);
        let inward = (pool - ledge).normalized();
        let along_rim = inward.rot90();
        Station {
            path: Path::new(vec![ledge - along_rim * 7., ledge + along_rim * 7.]),
            source: ledge - along_rim * 7. + inward * 12.,
            destination: ledge + along_rim * 7. + inward * 12.,
            source_in_tunnel: false,
        }
    })
}

impl Routes {
    pub fn get(stage: Stage) -> &'static Self {
        static ROUTES: [OnceLock<Routes>; Stage::ALL.len()] =
            [const { OnceLock::new() }; Stage::ALL.len()];
        ROUTES[stage as usize].get_or_init(|| Self::new(stage))
    }

    fn new(stage: Stage) -> Self {
        let floor = stage.floor();
        let (tray, turn, landing) = match stage {
            Stage::Starter => (pos2(974., 161.), pos2(617., 521.), pos2(955., 169.)),
            Stage::Growing => (pos2(1055., 170.), pos2(634., 501.), pos2(1035., 173.)),
            Stage::Expanded => (pos2(1082., 163.), pos2(635., 524.), pos2(1063., 171.)),
            Stage::Mature => (pos2(1100., 192.), pos2(635., 524.), pos2(1081., 197.)),
        };
        // Couriers wait below the clutch and join the east ramp at its foot.
        let mut delivery = vec![floor.nest + super::PICKUP_OFFSET, turn];
        delivery.extend_from_slice(floor.hatchery_approach);
        delivery.push(landing);
        let mut emergence = vec![landing];
        emergence.extend_from_slice(floor.hatchery_tunnel());
        Self {
            tray,
            delivery: Path::new(delivery),
            emergence: Path::new(emergence),
            study: study_stations(stage),
        }
    }
}
