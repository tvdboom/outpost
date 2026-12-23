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

// Rounded spans trace the solid rock faces in the same coordinates as the
// footpaths. Leave the narrow strip of dirt below the divider walkable.
struct Rock(Pos2, Pos2, f32);

impl Rock {
    fn boundary(&self, feet: Pos2) -> (Vec2, f32) {
        let edge = self.1 - self.0;
        let t = ((feet - self.0).dot(edge) / edge.length_sq()).clamp(0., 1.);
        let outward = feet - (self.0 + edge * t);
        (outward.normalized(), outward.length() - self.2)
    }
}

const EARLY_ROCKS: &[Rock] = &[
    Rock(pos2(98., 583.), pos2(170., 572.), 24.),
    Rock(pos2(129., 655.), pos2(202., 694.), 16.),
    Rock(pos2(214., 639.), pos2(249., 628.), 13.),
    Rock(pos2(252., 635.), pos2(332., 618.), 25.),
    Rock(pos2(331., 621.), pos2(356., 623.), 20.),
    Rock(pos2(345., 707.), pos2(369., 719.), 14.),
];

const LATE_ROCKS: &[Rock] = &[
    Rock(pos2(54., 603.), pos2(168., 603.), 17.),
    Rock(pos2(57., 671.), pos2(135., 700.), 16.),
    Rock(pos2(311., 667.), pos2(383., 649.), 14.),
    Rock(pos2(364., 664.), pos2(401., 652.), 14.),
    Rock(pos2(334., 717.), pos2(380., 725.), 18.),
    Rock(pos2(378., 613.), pos2(428., 596.), 13.),
    Rock(pos2(431., 591.), pos2(482., 562.), 11.),
    Rock(pos2(282., 487.), pos2(349., 516.), 15.),
    Rock(pos2(313., 418.), pos2(424., 472.), 11.),
    Rock(pos2(426., 476.), pos2(505., 488.), 12.),
];

#[derive(Clone, Copy)]
pub(super) struct Floor {
    pub queen_anchor: Pos2,
    pub nest: Pos2,
    junction: Pos2,
    rocks: &'static [Rock],
    ridge: &'static [Rock],
    pub west_approach: &'static [Pos2],
    // Wide bodies use the high side of the ramp above the evolution pools.
    siege_approach: &'static [Pos2],
    // Both directions go around the low end of the rock divider, then
    // through the gap between the divider and the foreground wall.
    lower_walk: &'static [Pos2],
    queen_walk: &'static [Pos2],
    east_walk: &'static [Pos2],
    pub hatchery_approach: &'static [Pos2],
    // Trace the floor into each entrance, ending where the painted ground
    // disappears into shadow.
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
    pub(super) fn rock_boundaries(&self, feet: Pos2) -> impl Iterator<Item = (Vec2, f32)> {
        self.rocks
            .iter()
            .chain(self.ridge)
            .map(move |rock| rock.boundary(feet))
    }

    pub(super) fn rock_clearance(&self, feet: Pos2) -> f32 {
        self.rock_boundaries(feet)
            .map(|(_, distance)| distance)
            .fold(f32::INFINITY, f32::min)
    }

    pub(super) fn hatchery_tunnel(&self) -> &[Pos2] {
        self.arms[Passage::Hatchery as usize]
    }

    pub(super) fn scavenger_tunnel(&self) -> &[Pos2] {
        self.arms[Passage::Scavenger as usize]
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
        rocks: EARLY_ROCKS,
        ridge: &[
            Rock(pos2(304., 562.), pos2(388., 544.), 16.),
            Rock(pos2(385., 544.), pos2(440., 527.), 21.),
            Rock(pos2(466., 510.), pos2(500., 499.), 17.),
            Rock(pos2(391., 454.), pos2(481., 433.), 16.),
            Rock(pos2(480., 430.), pos2(544., 450.), 12.),
            // Stone on the inside of the hatchery's switchback.
            Rock(pos2(725., 269.), pos2(811., 304.), 13.),
            Rock(pos2(824., 326.), pos2(874., 363.), 13.),
            Rock(pos2(820., 408.), pos2(881., 381.), 13.),
            Rock(pos2(825., 267.), pos2(859., 239.), 14.),
            Rock(pos2(956., 261.), pos2(1007., 238.), 15.),
        ],
        siege_approach: &[
            pos2(558., 531.), pos2(535., 489.), pos2(510., 467.), pos2(481., 464.),
            pos2(435., 475.), pos2(392., 485.), pos2(354., 469.), pos2(317., 424.),
            pos2(267., 382.), pos2(242., 336.), pos2(265., 296.),
            pos2(302., 264.), pos2(336., 241.),
        ],
        lower_walk: &[
            pos2(558., 535.), pos2(598., 556.), pos2(658., 560.), pos2(712., 580.),
            pos2(749., 625.), pos2(739., 680.), pos2(666., 716.), pos2(579., 727.),
            pos2(501., 713.), pos2(424., 683.), pos2(354., 673.), pos2(286., 679.),
            pos2(239., 673.), pos2(208., 662.), pos2(182., 642.), pos2(146., 631.),
            pos2(136., 621.), pos2(152., 610.), pos2(196., 600.), pos2(226., 571.),
            pos2(272., 542.), pos2(324., 517.), pos2(370., 495.), pos2(412., 485.),
            pos2(458., 473.), pos2(490., 465.), pos2(513., 469.), pos2(537., 493.),
            pos2(558., 535.),
        ],
        queen_walk: &[
            pos2(645., 350.), pos2(669., 345.), pos2(690., 354.), pos2(694., 371.),
            pos2(677., 386.), pos2(656., 377.), pos2(645., 350.),
        ],
        east_walk: &[
            pos2(828., 627.), pos2(855., 630.), pos2(884., 625.), pos2(914., 609.),
            pos2(948., 584.), pos2(984., 564.), pos2(1007., 569.), pos2(997., 592.),
            pos2(966., 618.), pos2(932., 645.), pos2(895., 665.), pos2(857., 661.),
            pos2(828., 650.), pos2(828., 627.),
        ],
        west_approach: &[
            pos2(563., 531.), pos2(535., 482.), pos2(509., 467.), pos2(481., 465.),
            pos2(428., 480.), pos2(382., 489.), pos2(349., 473.),
            pos2(320., 450.), pos2(274., 411.), pos2(234., 367.), pos2(215., 340.),
            pos2(229., 310.), pos2(261., 280.), pos2(300., 260.), pos2(336., 241.),
        ],
        hatchery_approach: &[
            pos2(666., 542.), pos2(726., 515.), pos2(778., 480.), pos2(833., 451.),
            pos2(881., 420.), pos2(922., 391.), pos2(931., 369.), pos2(912., 344.),
            pos2(879., 318.), pos2(860., 296.), pos2(882., 273.), pos2(916., 247.),
            pos2(939., 217.), pos2(943., 189.),
        ],
        arms: [
            &[pos2(601., 508.), pos2(584., 460.), pos2(573., 423.), pos2(574., 386.),
              pos2(590., 354.), pos2(606., 328.), pos2(621., 305.)],
            &[pos2(925., 174.), pos2(903., 159.), pos2(892., 145.), pos2(891., 132.)],
            &[pos2(667., 573.), pos2(739., 599.), pos2(808., 611.), pos2(861., 601.), pos2(906., 576.),
              pos2(957., 550.), pos2(1008., 529.), pos2(1054., 502.), pos2(1082., 481.),
              pos2(1104., 464.), pos2(1129., 449.)],
            &[],
            &[pos2(292., 229.), pos2(254., 210.), pos2(243., 181.), pos2(254., 157.),
              pos2(263., 137.), pos2(267., 116.)],
            &[pos2(378., 221.), pos2(419., 207.), pos2(461., 204.), pos2(507., 206.),
              pos2(551., 207.), pos2(584., 193.), pos2(603., 176.), pos2(613., 158.)],
        ],
    },
    Floor {
        queen_anchor: pos2(554., 411.),
        nest: pos2(648., 427.),
        junction: pos2(605., 521.),
        rocks: EARLY_ROCKS,
        ridge: &[
            Rock(pos2(342., 568.), pos2(392., 548.), 15.),
            Rock(pos2(391., 557.), pos2(434., 545.), 21.),
            Rock(pos2(438., 544.), pos2(487., 526.), 15.),
            Rock(pos2(374., 411.), pos2(457., 451.), 13.),
            Rock(pos2(461., 454.), pos2(542., 471.), 11.),
            Rock(pos2(727., 224.), pos2(827., 265.), 14.),
            Rock(pos2(842., 331.), pos2(892., 368.), 13.),
            Rock(pos2(844., 401.), pos2(891., 376.), 12.),
            Rock(pos2(914., 284.), pos2(971., 256.), 15.),
        ],
        siege_approach: &[
            pos2(542., 514.), pos2(483., 496.), pos2(429., 473.), pos2(384., 446.),
            pos2(333., 411.), pos2(278., 357.), pos2(253., 318.), pos2(284., 284.),
            pos2(333., 251.), pos2(376., 236.),
        ],
        lower_walk: &[
            pos2(530., 527.), pos2(586., 541.), pos2(651., 549.), pos2(702., 574.),
            pos2(746., 629.), pos2(734., 679.), pos2(660., 714.), pos2(583., 723.),
            pos2(501., 713.), pos2(424., 683.), pos2(354., 673.), pos2(286., 679.),
            pos2(239., 673.), pos2(208., 662.), pos2(182., 642.), pos2(146., 631.),
            pos2(136., 621.), pos2(151., 615.), pos2(201., 610.), pos2(253., 590.),
            pos2(299., 566.), pos2(337., 540.), pos2(375., 506.), pos2(412., 491.),
            pos2(471., 488.), pos2(530., 527.),
        ],
        queen_walk: &[
            pos2(682., 335.), pos2(725., 330.), pos2(745., 347.), pos2(746., 371.),
            pos2(720., 397.), pos2(682., 393.), pos2(676., 368.), pos2(682., 335.),
        ],
        east_walk: &[
            pos2(853., 550.), pos2(883., 540.), pos2(945., 528.), pos2(1008., 504.),
            pos2(1063., 492.), pos2(1092., 501.), pos2(1068., 535.), pos2(1047., 566.),
            pos2(1010., 590.), pos2(968., 620.), pos2(928., 648.), pos2(890., 620.),
            pos2(867., 585.), pos2(853., 550.),
        ],
        west_approach: &[
            pos2(543., 505.), pos2(489., 489.), pos2(427., 478.), pos2(373., 463.),
            pos2(324., 423.), pos2(278., 384.), pos2(247., 352.), pos2(237., 326.),
            pos2(267., 296.), pos2(303., 275.), pos2(343., 254.), pos2(376., 236.),
        ],
        hatchery_approach: &[
            pos2(673., 508.), pos2(733., 488.), pos2(790., 462.), pos2(844., 436.),
            pos2(900., 407.), pos2(934., 381.), pos2(944., 356.), pos2(911., 329.),
            pos2(868., 309.), pos2(855., 285.), pos2(875., 263.), pos2(907., 241.),
            pos2(943., 217.),
        ],
        arms: [
            &[pos2(591., 488.), pos2(575., 451.), pos2(571., 415.), pos2(582., 376.),
              pos2(604., 342.), pos2(620., 309.), pos2(630., 287.)],
            &[pos2(901., 196.), pos2(866., 179.), pos2(846., 159.), pos2(850., 145.), pos2(870., 130.)],
            &[pos2(666., 550.), pos2(731., 586.), pos2(799., 599.), pos2(862., 578.), pos2(931., 548.),
              pos2(993., 517.), pos2(1042., 494.), pos2(1081., 472.), pos2(1119., 451.), pos2(1155., 434.)],
            &[],
            &[pos2(338., 209.), pos2(302., 190.), pos2(285., 168.), pos2(273., 143.), pos2(268., 112.)],
            &[pos2(414., 217.), pos2(456., 205.), pos2(500., 198.), pos2(545., 194.),
              pos2(581., 184.), pos2(601., 167.), pos2(612., 155.)],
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
    rocks: LATE_ROCKS,
    ridge: &[
        Rock(pos2(730., 185.), pos2(843., 205.), 15.),
        Rock(pos2(843., 205.), pos2(970., 246.), 15.),
        Rock(pos2(904., 281.), pos2(936., 303.), 17.),
        Rock(pos2(868., 377.), pos2(912., 346.), 12.),
        Rock(pos2(1045., 340.), pos2(1100., 291.), 17.),
    ],
    siege_approach: &[
        pos2(544., 551.), pos2(480., 535.), pos2(427., 508.), pos2(381., 479.),
        pos2(337., 455.), pos2(279., 417.), pos2(216., 359.), pos2(164., 314.),
        pos2(146., 277.), pos2(171., 248.), pos2(214., 220.), pos2(265., 206.),
    ],
    lower_walk: &[
        pos2(510., 533.), pos2(580., 548.), pos2(651., 551.), pos2(699., 579.),
        pos2(746., 638.), pos2(722., 685.), pos2(655., 714.), pos2(593., 732.),
        pos2(513., 717.), pos2(446., 691.), pos2(391., 685.), pos2(332., 692.),
        pos2(302., 689.), pos2(266., 677.), pos2(210., 676.), pos2(145., 669.), pos2(92., 652.),
        pos2(69., 638.), pos2(101., 632.), pos2(157., 640.), pos2(218., 625.),
        pos2(287., 607.), pos2(346., 584.), pos2(390., 543.), pos2(426., 521.),
        pos2(467., 524.), pos2(510., 533.),
    ],
    queen_walk: &[
        pos2(710., 326.), pos2(765., 322.), pos2(801., 338.), pos2(806., 365.),
        pos2(784., 397.), pos2(748., 414.), pos2(709., 397.), pos2(708., 364.),
        pos2(710., 326.),
    ],
    east_walk: &[
        pos2(823., 554.), pos2(871., 546.), pos2(925., 543.), pos2(978., 533.),
        pos2(1030., 515.), pos2(1070., 513.), pos2(1080., 535.), pos2(1045., 561.),
        pos2(1036., 588.), pos2(1007., 619.), pos2(966., 650.), pos2(923., 661.),
        pos2(887., 632.), pos2(851., 619.), pos2(834., 585.), pos2(823., 554.),
    ],
    west_approach: &[
        pos2(543., 537.), pos2(486., 525.), pos2(421., 508.), pos2(353., 478.),
        pos2(288., 447.), pos2(239., 406.), pos2(192., 366.), pos2(151., 326.),
        pos2(123., 282.), pos2(160., 253.), pos2(204., 229.), pos2(265., 206.),
    ],
    hatchery_approach: &[
        pos2(668., 534.), pos2(737., 508.), pos2(803., 470.), pos2(860., 436.),
        pos2(918., 400.), pos2(966., 359.), pos2(1002., 316.), pos2(1029., 273.),
        pos2(1044., 240.),
    ],
    arms: [
        &[pos2(580., 504.), pos2(565., 454.), pos2(562., 413.), pos2(572., 364.),
          pos2(591., 320.), pos2(604., 286.), pos2(613., 263.)],
        &[pos2(997., 213.), pos2(954., 193.), pos2(924., 170.), pos2(909., 147.),
          pos2(909., 129.), pos2(923., 116.)],
        &[pos2(668., 534.), pos2(737., 508.), pos2(779., 526.), pos2(830., 541.),
          pos2(893., 550.), pos2(958., 545.), pos2(1021., 531.), pos2(1072., 510.),
          pos2(1105., 500.), pos2(1138., 480.), pos2(1170., 465.)],
        &[pos2(668., 534.), pos2(737., 508.), pos2(779., 526.), pos2(830., 541.),
          pos2(884., 513.), pos2(938., 489.), pos2(995., 462.), pos2(1050., 436.),
          pos2(1095., 417.), pos2(1112., 398.), pos2(1132., 381.)],
        &[pos2(281., 181.), pos2(286., 157.), pos2(276., 136.), pos2(268., 109.)],
        &[pos2(318., 193.), pos2(372., 181.), pos2(425., 174.), pos2(467., 169.),
          pos2(511., 176.), pos2(551., 181.), pos2(581., 176.), pos2(601., 163.), pos2(614., 151.)],
    ],
};

pub(super) struct Routes {
    traffic: [[Path; PASSAGES]; PASSAGES],
    siege_out: Path,
    siege_in: Path,
    lower_walk: Path,
    queen_walk: Path,
    east_walk: Path,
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
        let west: Vec<_> = floor
            .siege_approach
            .iter()
            .chain(floor.arms[Passage::Scavenger as usize])
            .copied()
            .collect();
        Self {
            siege_out: join(&west, &arms[Passage::LowerAssault as usize]),
            siege_in: join(&arms[Passage::Hatchery as usize], &west),
            lower_walk: Path::new(floor.lower_walk.to_vec()),
            queen_walk: Path::new(floor.queen_walk.to_vec()),
            east_walk: Path::new(floor.east_walk.to_vec()),
            traffic: std::array::from_fn(|from| {
                std::array::from_fn(|to| join(&arms[from], &arms[to]))
            }),
        }
    }

    pub(super) fn roaming(&self, slot: usize) -> &Path {
        // The longer western loop can accommodate more travelers than the
        // east chamber, while the queen's flank needs only a handful.
        match slot % 6 {
            1 | 5 => &self.east_walk,
            3 => &self.queen_walk,
            _ => &self.lower_walk,
        }
    }

    pub(super) fn between(&self, from: Passage, to: Passage) -> &Path {
        &self.traffic[from as usize][to as usize]
    }

    pub(super) fn siege(&self, from: Passage, to: Passage) -> &Path {
        match (from, to) {
            (Passage::Scavenger, Passage::LowerAssault) => &self.siege_out,
            (Passage::Hatchery, Passage::Scavenger) => &self.siege_in,
            _ => self.between(from, to),
        }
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
