use std::sync::OnceLock;

use bevy_egui::egui::{Pos2, Vec2, pos2, vec2};

use super::Stage;

// Coordinates in the 1200 x 800 reference view of each painted map.
pub(super) const ART_SIZE: Vec2 = vec2(1200., 800.);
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
    west_approach: &'static [Pos2],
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
        queen_anchor: pos2(567., 387.),
        nest: pos2(644., 403.),
        junction: pos2(602., 555.),
        west_approach: &[
            pos2(540., 570.), pos2(478., 564.), pos2(421., 542.), pos2(361., 498.),
            pos2(321., 450.), pos2(276., 416.), pos2(233., 374.), pos2(203., 337.),
            pos2(211., 301.), pos2(240., 261.), pos2(271., 233.), pos2(320., 204.),
            pos2(375., 175.),
        ],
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
            &[pos2(350., 150.), pos2(311., 140.), pos2(283., 123.), pos2(272., 106.), pos2(269., 91.)],
            &[pos2(419., 165.), pos2(467., 167.), pos2(526., 178.), pos2(574., 177.),
              pos2(604., 161.), pos2(614., 145.)],
        ],
    },
    Floor {
        queen_anchor: pos2(554., 411.),
        nest: pos2(648., 427.),
        junction: pos2(605., 550.),
        west_approach: &[
            pos2(548., 551.), pos2(492., 533.), pos2(431., 509.), pos2(371., 479.),
            pos2(308., 444.), pos2(260., 403.), pos2(229., 363.), pos2(218., 321.),
            pos2(233., 284.), pos2(273., 244.), pos2(326., 216.), pos2(381., 187.),
        ],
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
            &[pos2(340., 169.), pos2(306., 150.), pos2(283., 127.), pos2(275., 107.), pos2(273., 91.)],
            &[pos2(435., 168.), pos2(486., 171.), pos2(540., 179.), pos2(584., 176.),
              pos2(608., 162.), pos2(619., 145.)],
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
        pos2(549., 539.), pos2(485., 526.), pos2(420., 504.), pos2(361., 474.),
        pos2(305., 436.), pos2(252., 397.), pos2(209., 354.), pos2(169., 310.),
        pos2(153., 268.), pos2(173., 231.), pos2(211., 198.), pos2(260., 176.), pos2(314., 153.),
    ],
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
        &[pos2(294., 130.), pos2(275., 112.), pos2(265., 98.), pos2(263., 86.)],
        &[pos2(364., 144.), pos2(421., 148.), pos2(474., 158.), pos2(526., 173.),
          pos2(574., 171.), pos2(607., 160.), pos2(615., 146.)],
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
        let chord = self.position(distance + lead) - self.position(distance - lead);
        // Only normalize the facing. The shorter chord on tight bends lets the
        // lane narrow so turning doesn't swing the body around the centerline.
        let sideways = chord.rot90() * (offset / (2. * lead));
        (self.position(distance) + sideways, chord.normalized())
    }
}
