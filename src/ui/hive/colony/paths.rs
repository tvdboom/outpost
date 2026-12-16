use std::sync::OnceLock;

use bevy_egui::egui::{Pos2, Vec2, pos2, vec2};

use super::Stage;
use crate::utils::math::smoothstep;

// Coordinates in the 1200 x 800 reference view of each painted map.
pub(super) const ART_SIZE: Vec2 = vec2(1200., 800.);

// The rear shelf narrows between the rock outcrop and the drop.
pub(super) fn rear_shelf(point: Pos2) -> f32 {
    smoothstep((point.x - 270.) / 80.)
        * smoothstep((640. - point.x) / 65.)
        * smoothstep((250. - point.y) / 40.)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Passage {
    Queen,
    Hatchery,
    LowerAssault,
    UpperAssault,
    Scavenger,
    Rear,
}

const PASSAGES: usize = 6;

#[derive(Clone, Copy)]
pub(super) struct Floor {
    pub queen_anchor: Pos2,
    pub nest: Pos2,
    junction: Pos2,
    pub west_approach: &'static [Pos2],
    pub hatchery_approach: &'static [Pos2],
    // Passage centerlines continue into the shadows behind each entrance.
    arms: [&'static [Pos2]; PASSAGES],
}

impl Stage {
    pub(super) fn floor(self) -> &'static Floor {
        &FLOORS[self as usize]
    }

    pub(super) fn routes(self) -> &'static Routes {
        static ROUTES: [OnceLock<Routes>; Stage::ALL.len()] =
            [const { OnceLock::new() }; Stage::ALL.len()];
        ROUTES[self as usize].get_or_init(|| Routes::new(self.floor()))
    }
}

impl Floor {
    pub(super) fn hatchery_tunnel(&self) -> &[Pos2] {
        self.arms[Passage::Hatchery as usize]
    }

    pub(super) fn scavenger_departure(&self, start: Pos2) -> Path {
        // Leave the queen's platform through the front gap, then use the
        // same ramp and fork as the residents coming up from the junction.
        let mut points = vec![
            start,
            pos2(start.x.min(self.nest.x - 65.), start.y + 23.),
            pos2(self.junction.x - 28., self.junction.y - 46.),
        ];
        points.extend_from_slice(self.west_approach);
        points.extend_from_slice(self.arms[Passage::Scavenger as usize]);
        Path::new(points)
    }
}

#[rustfmt::skip]
const FLOORS: [Floor; Stage::ALL.len()] = [
    Floor {
        queen_anchor: pos2(567., 387.),
        nest: pos2(644., 403.),
        junction: pos2(602., 555.),
        west_approach: &[
            pos2(541., 559.), pos2(478., 553.), pos2(419., 529.), pos2(370., 489.),
            pos2(320., 450.), pos2(274., 411.), pos2(234., 367.), pos2(215., 340.),
            pos2(229., 310.), pos2(261., 280.), pos2(300., 260.), pos2(336., 241.),
        ],
        hatchery_approach: &[
            pos2(666., 542.), pos2(726., 515.), pos2(778., 480.), pos2(833., 451.),
            pos2(881., 420.), pos2(922., 391.), pos2(931., 369.), pos2(912., 344.),
            pos2(879., 318.), pos2(850., 295.), pos2(876., 273.), pos2(913., 250.),
            pos2(939., 217.), pos2(947., 186.),
        ],
        arms: [
            &[pos2(601., 508.), pos2(584., 460.), pos2(573., 423.), pos2(574., 386.),
              pos2(591., 354.), pos2(609., 321.), pos2(619., 287.)],
            &[pos2(919., 168.), pos2(888., 146.), pos2(875., 121.), pos2(873., 91.)],
            &[pos2(667., 573.), pos2(739., 599.), pos2(808., 611.), pos2(861., 601.), pos2(906., 576.),
              pos2(957., 550.), pos2(1008., 529.), pos2(1054., 498.), pos2(1084., 473.),
              pos2(1109., 456.), pos2(1141., 439.)],
            &[],
            &[pos2(292., 229.), pos2(254., 210.), pos2(243., 181.), pos2(258., 151.),
              pos2(270., 122.), pos2(267., 95.)],
            &[pos2(378., 221.), pos2(419., 207.), pos2(461., 204.), pos2(507., 206.),
              pos2(551., 207.), pos2(584., 193.), pos2(602., 168.), pos2(611., 142.)],
        ],
    },
    Floor {
        queen_anchor: pos2(554., 411.),
        nest: pos2(648., 427.),
        junction: pos2(605., 521.),
        west_approach: &[
            pos2(543., 510.), pos2(489., 498.), pos2(427., 487.), pos2(373., 463.),
            pos2(324., 423.), pos2(278., 384.), pos2(247., 352.), pos2(237., 326.),
            pos2(267., 296.), pos2(303., 275.), pos2(343., 254.), pos2(376., 236.),
        ],
        hatchery_approach: &[
            pos2(673., 508.), pos2(733., 488.), pos2(790., 462.), pos2(844., 436.),
            pos2(900., 407.), pos2(934., 381.), pos2(944., 356.), pos2(911., 329.),
            pos2(868., 309.), pos2(832., 284.), pos2(864., 264.), pos2(903., 241.),
            pos2(943., 217.),
        ],
        arms: [
            &[pos2(591., 488.), pos2(575., 451.), pos2(571., 415.), pos2(582., 376.),
              pos2(604., 342.), pos2(620., 305.), pos2(628., 270.)],
            &[pos2(901., 196.), pos2(854., 174.), pos2(836., 150.), pos2(853., 124.), pos2(875., 93.)],
            &[pos2(666., 550.), pos2(731., 586.), pos2(799., 599.), pos2(862., 578.), pos2(931., 548.),
              pos2(993., 517.), pos2(1042., 490.), pos2(1085., 464.), pos2(1121., 442.), pos2(1160., 420.)],
            &[],
            &[pos2(338., 209.), pos2(302., 190.), pos2(285., 164.), pos2(275., 134.), pos2(268., 97.)],
            &[pos2(414., 217.), pos2(456., 205.), pos2(500., 198.), pos2(545., 194.),
              pos2(581., 184.), pos2(601., 162.), pos2(611., 139.)],
        ],
    },
    Floor {
        queen_anchor: pos2(551., 419.),
        nest: pos2(651., 437.),
        ..MATURE_FLOOR
    },
    MATURE_FLOOR,
];

#[rustfmt::skip]
const MATURE_FLOOR: Floor = Floor {
    queen_anchor: pos2(548., 426.),
    nest: pos2(655., 445.),
    junction: pos2(602., 540.),
    west_approach: &[
        pos2(543., 537.), pos2(486., 525.), pos2(421., 508.), pos2(353., 478.),
        pos2(288., 447.), pos2(239., 406.), pos2(192., 366.), pos2(151., 326.),
        pos2(123., 282.), pos2(160., 253.), pos2(204., 229.), pos2(265., 206.),
    ],
    hatchery_approach: &[
        pos2(668., 534.), pos2(737., 508.), pos2(803., 470.), pos2(860., 436.),
        pos2(918., 400.), pos2(966., 359.), pos2(1002., 316.), pos2(1027., 269.),
        pos2(1038., 236.),
    ],
    arms: [
        &[pos2(580., 504.), pos2(565., 454.), pos2(562., 413.), pos2(572., 364.),
          pos2(591., 320.), pos2(606., 281.), pos2(612., 248.)],
        &[pos2(993., 210.), pos2(946., 188.), pos2(900., 166.), pos2(873., 145.),
          pos2(866., 118.), pos2(881., 83.)],
        &[pos2(668., 534.), pos2(737., 508.), pos2(779., 526.), pos2(830., 541.),
          pos2(893., 550.), pos2(958., 545.), pos2(1021., 531.), pos2(1072., 510.),
          pos2(1110., 492.), pos2(1140., 475.), pos2(1178., 454.)],
        &[pos2(668., 534.), pos2(737., 508.), pos2(779., 526.), pos2(830., 541.),
          pos2(884., 513.), pos2(938., 489.), pos2(995., 462.), pos2(1050., 436.),
          pos2(1096., 410.), pos2(1124., 389.), pos2(1149., 363.)],
        &[pos2(281., 181.), pos2(286., 152.), pos2(275., 124.), pos2(265., 93.)],
        &[pos2(318., 193.), pos2(372., 181.), pos2(425., 174.), pos2(467., 169.),
          pos2(511., 176.), pos2(551., 181.), pos2(581., 176.), pos2(601., 158.), pos2(614., 134.)],
    ],
};

pub(super) struct Routes {
    traffic: [[Path; PASSAGES]; PASSAGES],
}

impl Routes {
    fn new(floor: &Floor) -> Self {
        let arms = std::array::from_fn::<_, PASSAGES, _>(|index| {
            let approach =
                if index == Passage::Scavenger as usize || index == Passage::Rear as usize {
                    floor.west_approach
                } else if index == Passage::Hatchery as usize {
                    floor.hatchery_approach
                } else {
                    &[]
                };
            approach
                .iter()
                .chain(floor.arms[index])
                .copied()
                .collect::<Vec<_>>()
        });
        let join = |from: &[Pos2], to: &[Pos2]| {
            // Adjacent entrances can share the same approach until the first fork.
            let shared = from.iter().zip(to).take_while(|(a, b)| a == b).count();
            let fork = shared.checked_sub(1).map_or(floor.junction, |i| from[i]);
            Path::new(
                from[shared..]
                    .iter()
                    .rev()
                    .copied()
                    .chain(std::iter::once(fork))
                    .chain(to[shared..].iter().copied())
                    .collect(),
            )
        };
        Self {
            traffic: std::array::from_fn(|from| {
                std::array::from_fn(|to| join(&arms[from], &arms[to]))
            }),
        }
    }

    pub(super) fn between(&self, from: Passage, to: Passage) -> &Path {
        &self.traffic[from as usize][to as usize]
    }
}

pub(super) struct Path {
    // Rounded centerline, measured in reference pixels for constant travel speed.
    points: Vec<(Pos2, f32)>,
    pub length: f32,
}

impl Path {
    pub(super) fn new(waypoints: Vec<Pos2>) -> Self {
        let mut path = Self {
            points: vec![(waypoints[0], 0.)],
            length: 0.,
        };
        for points in waypoints.windows(3) {
            let [from, corner, to] = [points[0], points[1], points[2]];
            let radius = 9_f32.min(0.25 * from.distance(corner).min(corner.distance(to)));
            let start = corner + (from - corner).normalized() * radius;
            let end = corner + (to - corner).normalized() * radius;
            for step in 0..=4 {
                let t = step as f32 * 0.25;
                path.push(start.lerp(corner, t).lerp(corner.lerp(end, t), t));
            }
        }
        path.push(*waypoints.last().unwrap());
        path
    }

    fn push(&mut self, pos: Pos2) {
        let previous = self.points.last().unwrap().0;
        if pos != previous {
            self.length += pos.distance(previous);
            self.points.push((pos, self.length));
        }
    }

    pub fn position(&self, distance: f32) -> Pos2 {
        let step = self.points.partition_point(|&(_, end)| end < distance);
        match step {
            0 => self.points[0].0,
            step if step == self.points.len() => self.points[step - 1].0,
            step => {
                let (from, start) = self.points[step - 1];
                let (to, end) = self.points[step];
                from.lerp(to, (distance - start) / (end - start))
            }
        }
    }

    pub fn lane(&self, distance: f32, offset: f32, lead: f32) -> (Pos2, Vec2) {
        let center = self.position(distance);
        let chord = self.position(distance + lead) - self.position(distance - lead);
        // Only normalize the facing. The shorter chord on tight bends lets the
        // lane narrow so turning doesn't swing the body around the centerline.
        let sideways = chord.rot90() * (offset / (2. * lead));
        (
            center + sideways * (1. - 0.7 * rear_shelf(center)),
            chord.normalized(),
        )
    }
}
