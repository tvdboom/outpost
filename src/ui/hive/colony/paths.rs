use std::sync::OnceLock;

use bevy_egui::egui::{Pos2, Vec2, pos2, vec2};

use super::Stage;

// Coordinates in the 1200 x 800 reference view of each painted map.
pub(super) const ART_SIZE: Vec2 = vec2(1200., 800.);
#[derive(Clone, Copy)]
pub(super) enum Passage {
    Queen,
    Hatchery,
    LowerAssault,
    UpperAssault,
}

const PASSAGES: usize = 4;

#[derive(Clone, Copy)]
pub(super) struct Floor {
    pub queen: Pos2,
    pub queen_width: f32,
    pub nest: Pos2,
    junction: Pos2,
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

#[rustfmt::skip]
const FLOORS: [Floor; Stage::ALL.len()] = [
    Floor {
        queen: pos2(520., 387.),
        queen_width: 212.,
        nest: pos2(644., 403.),
        junction: pos2(602., 555.),
        arms: [
            &[pos2(612., 520.), pos2(623., 477.), pos2(632., 437.), pos2(635., 391.),
              pos2(614., 351.), pos2(604., 319.), pos2(610., 292.), pos2(615., 272.)],
            &[pos2(670., 552.), pos2(726., 530.), pos2(774., 494.), pos2(827., 461.), pos2(876., 427.),
              pos2(918., 394.), pos2(928., 367.), pos2(906., 338.), pos2(875., 314.), pos2(849., 291.),
              pos2(867., 269.), pos2(905., 246.), pos2(940., 214.), pos2(941., 185.), pos2(912., 161.),
              pos2(887., 142.), pos2(873., 115.), pos2(871., 94.)],
            &[pos2(670., 578.), pos2(741., 596.), pos2(799., 609.), pos2(852., 614.), pos2(906., 606.),
              pos2(958., 590.), pos2(1002., 561.), pos2(1045., 533.), pos2(1082., 496.), pos2(1104., 463.),
              pos2(1122., 446.), pos2(1138., 436.)],
            &[],
        ],
    },
    Floor {
        queen: pos2(484., 411.),
        queen_width: 320.,
        nest: pos2(648., 427.),
        junction: pos2(605., 550.),
        arms: [
            &[pos2(628., 520.), pos2(661., 467.), pos2(673., 423.), pos2(674., 386.),
              pos2(647., 343.), pos2(623., 314.), pos2(610., 288.), pos2(614., 265.)],
            &[pos2(674., 548.), pos2(736., 524.), pos2(790., 492.), pos2(846., 462.), pos2(893., 427.),
              pos2(930., 391.), pos2(943., 356.), pos2(907., 327.), pos2(869., 304.), pos2(849., 280.),
              pos2(883., 254.), pos2(917., 231.), pos2(938., 209.), pos2(900., 190.), pos2(855., 163.),
              pos2(850., 140.), pos2(863., 114.), pos2(868., 92.)],
            &[pos2(667., 570.), pos2(727., 596.), pos2(804., 604.), pos2(872., 590.), pos2(928., 569.),
              pos2(984., 541.), pos2(1039., 505.), pos2(1087., 468.), pos2(1119., 443.),
              pos2(1140., 428.), pos2(1156., 418.)],
            &[],
        ],
    },
    Floor {
        queen: pos2(475., 419.),
        queen_width: 344.,
        nest: pos2(651., 437.),
        ..MATURE_FLOOR
    },
    MATURE_FLOOR,
];

#[rustfmt::skip]
const MATURE_FLOOR: Floor = Floor {
    queen: pos2(467., 426.),
    queen_width: 370.,
    nest: pos2(655., 445.),
    junction: pos2(602., 540.),
    arms: [
        &[pos2(623., 511.), pos2(661., 469.), pos2(688., 430.), pos2(704., 389.),
          pos2(679., 344.), pos2(647., 315.), pos2(617., 286.), pos2(606., 245.)],
        &[pos2(671., 532.), pos2(727., 507.), pos2(776., 473.), pos2(828., 432.), pos2(872., 396.),
          pos2(919., 364.), pos2(963., 329.), pos2(994., 296.), pos2(1007., 267.), pos2(993., 239.),
          pos2(965., 211.), pos2(929., 189.), pos2(881., 173.), pos2(848., 157.), pos2(848., 131.),
          pos2(862., 105.), pos2(874., 87.)],
        &[pos2(667., 560.), pos2(729., 583.), pos2(801., 596.), pos2(877., 588.), pos2(947., 568.),
          pos2(1003., 545.), pos2(1057., 514.), pos2(1109., 497.), pos2(1140., 485.),
          pos2(1164., 474.), pos2(1183., 461.)],
        &[pos2(667., 560.), pos2(729., 583.), pos2(801., 596.), pos2(877., 588.), pos2(947., 568.),
          pos2(973., 522.), pos2(1011., 476.), pos2(1049., 436.), pos2(1080., 413.),
          pos2(1113., 397.), pos2(1142., 383.), pos2(1161., 373.)],
    ],
};

pub(super) struct Routes {
    traffic: [[Path; PASSAGES]; PASSAGES],
}

impl Routes {
    fn new(floor: &Floor) -> Self {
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
                std::array::from_fn(|to| join(floor.arms[from], floor.arms[to]))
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

    pub fn heading(&self, distance: f32) -> Vec2 {
        (self.position(distance + 8.) - self.position(distance - 8.)).normalized()
    }
}
