use std::sync::OnceLock;

use bevy_egui::egui::{Pos2, pos2, vec2};

use super::{CHAMBER_WORKER_LIMIT, Path, Stage};

type Point = (f32, f32);

pub(super) struct Station {
    pub path: Path,
    pub source: Pos2,
    pub destination: Pos2,
}

fn route(points: &[Point]) -> Path {
    Path::new(points.iter().map(|&(x, y)| pos2(x, y)).collect())
}

pub(super) const FERMENTATION: [(Pos2, Pos2); 2] = [
    (pos2(550., 669.), pos2(571., 665.)),
    (pos2(636., 671.), pos2(615., 666.)),
];

pub(super) struct Routes {
    pub delivery: Path,
    pub emergence: Path,
    pub tray: Pos2,
    pub study: [Station; CHAMBER_WORKER_LIMIT],
}

#[rustfmt::skip]
fn study_stations(stage: Stage) -> [Station; CHAMBER_WORKER_LIMIT] {
    // Work spots follow the dry ledges around each painted pool.
    let (pool, ledges) = match stage {
        Stage::Starter => (pos2(182., 507.), [
            (231., 541.), (183., 537.), (262., 518.), (124., 534.), (274., 550.),
            (216., 569.), (151., 552.), (275., 487.), (181., 568.), (253., 570.),
        ]),
        Stage::Growing => (pos2(205., 507.), [
            (276., 546.), (322., 518.), (226., 571.), (345., 484.), (307., 567.),
            (264., 590.), (197., 597.), (340., 550.), (375., 514.), (353., 454.),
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
        }
    })
}

impl Routes {
    pub fn get(stage: Stage) -> &'static Self {
        static ROUTES: [OnceLock<Routes>; Stage::ALL.len()] =
            [const { OnceLock::new() }; Stage::ALL.len()];
        ROUTES[stage as usize].get_or_init(|| Self::new(stage))
    }

    #[rustfmt::skip]
    fn new(stage: Stage) -> Self {
        let floor = stage.floor();
        let study = study_stations(stage);
        let pickup = floor.nest + vec2(25., 8.);
        let pick = (pickup.x, pickup.y);
        match stage {
            Stage::Starter => Self {
                tray: pos2(974., 161.),
                delivery: route(&[
                    pick, (671., 437.), (678., 467.), (698., 501.), (726., 530.), (774., 494.),
                    (827., 461.), (876., 427.), (918., 394.), (928., 367.), (906., 338.),
                    (875., 314.), (849., 291.), (867., 269.), (905., 246.), (940., 214.),
                    (941., 185.), (955., 169.),
                ]),
                emergence: route(&[(952., 168.), (924., 158.), (894., 147.), (874., 127.), (870., 106.)]),
                study,
            },
            Stage::Growing => Self {
                tray: pos2(1055., 170.),
                delivery: route(&[
                    pick, (683., 465.), (718., 500.), (752., 511.), (790., 492.), (846., 462.),
                    (893., 427.), (930., 391.), (943., 356.), (907., 327.), (869., 304.),
                    (849., 280.), (883., 254.), (917., 231.), (938., 209.), (977., 184.),
                    (1010., 175.), (1035., 173.),
                ]),
                emergence: route(&[(1037., 169.), (997., 175.), (949., 176.), (902., 164.), (869., 136.), (864., 110.)]),
                study,
            },
            Stage::Expanded | Stage::Mature => {
                let mature = stage == Stage::Mature;
                let (tray, landing) = if mature {
                    (pos2(1100., 192.), [(1049., 200.), (1081., 197.)])
                } else {
                    (pos2(1082., 163.), [(1039., 194.), (1063., 171.)])
                };
                Self {
                    tray,
                    delivery: route(&[
                        pick, (707., 465.), (765., 474.), (799., 455.), (848., 418.),
                        (903., 377.), (951., 340.), (986., 305.), (1007., 269.), (994., 238.),
                        (1013., 210.), landing[0], landing[1],
                    ]),
                    emergence: route(&[
                        landing[1], (1038., 181.), (1014., 172.), (973., 161.), (932., 154.),
                        (898., 136.), (880., 112.), (877., 94.),
                    ]),
                    study,
                }
            }
        }
    }
}
