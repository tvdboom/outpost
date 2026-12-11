use std::sync::OnceLock;

use bevy_egui::egui::{Pos2, pos2, vec2};

use super::{Path, Stage};

type Point = (f32, f32);

pub(super) struct Station {
    pub path: Path,
    pub source: Pos2,
    pub destination: Pos2,
}

fn route(points: &[Point]) -> Path {
    Path::new(points.iter().map(|&(x, y)| pos2(x, y)).collect())
}

fn station(source: Point, points: &[Point], destination: Point) -> Station {
    Station {
        path: route(points),
        source: pos2(source.0, source.1),
        destination: pos2(destination.0, destination.1),
    }
}

pub(super) fn fermentation() -> &'static [Station; 2] {
    static STATIONS: OnceLock<[Station; 2]> = OnceLock::new();
    STATIONS.get_or_init(|| {
        [
            station(
                (493., 678.),
                &[(509., 685.), (526., 680.), (544., 673.), (553., 670.)],
                (567., 658.),
            ),
            station(
                (699., 675.),
                &[(685., 686.), (663., 685.), (646., 678.), (632., 676.)],
                (617., 661.),
            ),
        ]
    })
}

pub(super) struct Routes {
    pub delivery: Path,
    pub emergence: Path,
    pub tray: Pos2,
    pub forage: [Station; 3],
    pub sample: Station,
    pub mixing: Station,
    pub grooming: Station,
    pub nurses: [Station; 2],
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
        let neck = floor.queen;
        let w = floor.queen_width;
        let queen_point = |x: f32, y: f32| (neck.x + w * x, neck.y + y);
        let grooming = station(
            queen_point(0.13, -11.),
            &[queen_point(0.10, 7.), queen_point(0.16, 15.), queen_point(0.22, 14.), queen_point(0.27, 4.)],
            queen_point(0.30, -0.06 * w),
        );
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
                forage: [
                    station((266., 79.), &[(266., 94.), (260., 109.), (237., 128.), (211., 143.), (192., 148.)], (173., 144.)),
                    station((266., 79.), &[(266., 94.), (253., 115.), (260., 140.), (270., 158.)], (284., 167.)),
                    station((266., 79.), &[(266., 94.), (281., 123.), (293., 146.), (311., 162.)], (321., 171.)),
                ],
                sample: station((166., 515.), &[(174., 531.), (191., 542.), (221., 545.)], (235., 553.)),
                mixing: station((256., 571.), &[(246., 569.), (237., 566.), (226., 563.)], (235., 553.)),
                grooming,
                nurses: [
                    station((971., 161.), &[(951., 165.), (959., 178.), (981., 173.)], (992., 149.)),
                    station((1004., 145.), &[(1016., 161.), (1014., 176.), (994., 179.)], (986., 159.)),
                ],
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
                forage: [
                    station((266., 79.), &[(266., 94.), (258., 116.), (217., 139.), (174., 153.), (132., 140.)], (113., 129.)),
                    station((266., 79.), &[(266., 94.), (250., 115.), (252., 137.), (239., 165.)], (222., 174.)),
                    station((266., 79.), &[(266., 94.), (283., 126.), (310., 141.), (322., 152.)], (338., 158.)),
                ],
                sample: station((231., 537.), &[(247., 551.), (270., 548.), (294., 563.)], (281., 579.)),
                mixing: station((228., 588.), &[(239., 591.), (258., 594.), (268., 585.)], (281., 579.)),
                grooming,
                nurses: [
                    station((905., 151.), &[(914., 168.), (940., 176.), (967., 173.)], (982., 149.)),
                    station((1055., 169.), &[(1045., 187.), (1074., 181.), (1103., 172.)], (1113., 151.)),
                ],
            },
            Stage::Expanded | Stage::Mature => {
                let mature = stage == Stage::Mature;
                let (tray, landing, nurses, sample, mixing) = if mature {
                    (
                        pos2(1100., 192.), [(1049., 200.), (1081., 197.)],
                        [
                            station((1045., 126.), &[(1037., 143.), (1053., 149.), (1067., 152.), (1082., 145.)], (1096., 133.)),
                            station((1164., 188.), &[(1146., 206.), (1123., 211.), (1105., 208.), (1097., 202.)], (1100., 192.)),
                        ],
                        station((279., 574.), &[(296., 583.), (324., 591.), (326., 608.), (320., 632.)], (307., 631.)),
                        station((350., 637.), &[(339., 650.), (319., 654.), (301., 645.)], (307., 631.)),
                    )
                } else {
                    (
                        pos2(1082., 163.), [(1039., 194.), (1063., 171.)],
                        [
                            station((1024., 93.), &[(1009., 113.), (1037., 116.), (1062., 118.)], (1071., 96.)),
                            station((1149., 151.), &[(1135., 171.), (1114., 176.), (1093., 174.)], (1082., 163.)),
                        ],
                        station((264., 558.), &[(278., 580.), (302., 593.), (305., 620.)], (293., 628.)),
                        station((337., 635.), &[(324., 641.), (304., 640.), (285., 641.)], (293., 628.)),
                    )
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
                    forage: [
                        station((272., 74.), &[(272., 91.), (271., 118.), (250., 137.), (213., 147.), (174., 151.), (141., 142.), (117., 135.)], (101., 128.)),
                        station((272., 74.), &[(272., 91.), (270., 129.), (256., 150.), (227., 156.), (204., 170.)], (178., 184.)),
                        station((272., 74.), &[(272., 91.), (285., 112.), (307., 128.), (335., 140.), (358., 158.)], (374., 163.)),
                    ],
                    sample,
                    mixing,
                    grooming,
                    nurses,
                }
            }
        }
    }
}
