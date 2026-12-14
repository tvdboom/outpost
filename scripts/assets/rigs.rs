pub struct Rig {
    pub name: &'static str,
    pub legs: &'static [[f32; 2]],
    pub hips: f32,
    pub palette: [f32; 3],
    pub stride: f32,
    pub jaw: f32,
    pub attack: Option<AttackRig>,
    pub wings: Option<WingRig>,
    pub joints: Option<LegRig>,
    pub fast: bool,
    pub accent: ([f32; 3], [f32; 2], [f32; 2]),
    pub eyes: Option<[f32; 2]>,
}

impl Rig {
    pub fn burrows(&self) -> bool {
        self.joints.as_ref().is_some_and(|rig| rig.gait.ripples())
    }
}

pub struct WingRig {
    pub flutter: [f32; 3],
    // Trace the wing blades in the source tile. x is measured outward from the centerline.
    pub outline: &'static [[f32; 2]],
}

pub struct LegRig {
    // Each path runs from hip to knee to toe. x is measured outward from the centerline.
    pub legs: &'static [&'static [[f32; 2]]],
    pub gait: Gait,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Gait {
    Alternating,
    Scorpion,
    Undermaw,
    Gravecoil,
}

impl Gait {
    pub fn ripples(self) -> bool {
        matches!(self, Self::Undermaw | Self::Gravecoil)
    }
}

#[derive(Clone, Copy)]
pub struct AttackRig {
    // Distances are fractions of the source tile along the body axis.
    pub draw_back: f32,
    pub thrust: f32,
    pub recoil: f32,
    pub gape: f32,
    pub clamp: f32,
    pub foreleg: f32,
    pub abdomen: f32,
    pub favor_side: f32,
    pub wing_tuck: f32,
    pub spit: bool,
}

const BITE: AttackRig = AttackRig {
    draw_back: 0.035,
    thrust: 0.084,
    recoil: 0.017,
    gape: 0.26,
    clamp: 0.14,
    foreleg: 0.034,
    abdomen: 0.024,
    favor_side: 0.,
    wing_tuck: 0.,
    spit: false,
};
const GRAPPLE: AttackRig = AttackRig {
    thrust: 0.092,
    foreleg: 0.123,
    ..BITE
};
const RAM: AttackRig = AttackRig {
    draw_back: 0.067,
    thrust: 0.125,
    recoil: 0.039,
    gape: 0.08,
    clamp: 0.05,
    foreleg: 0.058,
    abdomen: 0.048,
    ..BITE
};
const COIL: AttackRig = AttackRig {
    draw_back: 0.060,
    thrust: 0.110,
    foreleg: 0.052,
    abdomen: 0.073,
    ..BITE
};
const FLIGHT: AttackRig = AttackRig {
    draw_back: 0.018,
    thrust: 0.025,
    gape: 0.10,
    clamp: 0.05,
    foreleg: 0.025,
    abdomen: 0.010,
    wing_tuck: 0.70,
    ..BITE
};
const SPIT: AttackRig = AttackRig {
    draw_back: 0.037,
    thrust: 0.050,
    recoil: 0.055,
    gape: 0.075,
    clamp: -0.15,
    foreleg: 0.017,
    abdomen: 0.052,
    spit: true,
    ..BITE
};

// The rows follow Kind::HIVE in the game.
#[allow(clippy::approx_constant)] // The joint coordinates are traced from the source art.
pub const RIGS: [Rig; 20] = [
    Rig {
        name: "Bark ripper",
        legs: &[[0.45, 0.16], [0.56, 0.48], [0.69, 0.66], [0.8, 0.93]],
        hips: 0.13,
        palette: [1.08, 1.00, 0.91],
        stride: 1.1,
        jaw: 0.15,
        attack: None,
        wings: None,
        joints: None,
        fast: true,
        accent: ([147.0, 115.0, 91.0], [0.05, 0.77], [0.27, 0.29]),
        eyes: None,
    },
    Rig {
        name: "Silt widow",
        legs: &[[0.41, 0.07], [0.54, 0.12], [0.65, 0.49], [0.77, 0.87]],
        hips: 0.1,
        palette: [1.00, 1.01, 0.99],
        stride: 1.25,
        jaw: 0.15,
        attack: Some(AttackRig {
            favor_side: 0.40,
            ..GRAPPLE
        }),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.10, 0.48], [0.27, 0.36], [0.25, 0.21], [0.12, 0.06]],
                &[[0.11, 0.54], [0.26, 0.58], [0.41, 0.40], [0.39, 0.11]],
                &[[0.11, 0.60], [0.26, 0.71], [0.40, 0.64], [0.43, 0.48]],
                &[[0.12, 0.66], [0.17, 0.83], [0.26, 0.88], [0.34, 0.79]],
            ],
            gait: Gait::Alternating,
        }),
        fast: true,
        accent: ([146.0, 127.0, 108.0], [0.28, 0.34], [0.25, 0.39]),
        eyes: Some([0.031, 0.505]),
    },
    Rig {
        name: "Gallowhorn",
        legs: &[[0.46, 0.33], [0.58, 0.54], [0.73, 0.75]],
        hips: 0.14,
        palette: [1.02, 1.02, 0.95],
        stride: 0.81,
        jaw: 0.15,
        attack: Some(AttackRig {
            gape: 0.19,
            clamp: 0.17,
            ..RAM
        }),
        wings: None,
        joints: None,
        fast: false,
        accent: ([145.0, 128.0, 101.0], [0.16, 0.21], [0.25, 0.31]),
        eyes: None,
    },
    Rig {
        name: "Cinder lance",
        legs: &[[0.39, 0.13], [0.53, 0.34], [0.75, 0.91]],
        hips: 0.2,
        palette: [1.09, 0.99, 0.90],
        stride: 1.0,
        jaw: 0.15,
        attack: Some(AttackRig {
            wing_tuck: 0.46,
            ..FLIGHT
        }),
        wings: Some(WingRig {
            flutter: [0.53, 0.95, 0.09],
            outline: &[
                [0.062, 0.615],
                [0.19, 0.598],
                [0.38, 0.557],
                [0.50, 0.562],
                [0.50, 0.964],
                [0.21, 0.897],
                [0.113, 0.757],
                [0.062, 0.685],
            ],
        }),
        joints: None,
        fast: false,
        accent: ([156.0, 116.0, 82.0], [0.29, 0.72], [0.24, 0.33]),
        eyes: None,
    },
    Rig {
        name: "Bile drinker",
        legs: &[[0.38, 0.11], [0.49, 0.19], [0.55, 0.3], [0.72, 0.87]],
        hips: 0.14,
        palette: [1.02, 1.05, 0.96],
        stride: 0.83,
        jaw: 0.15,
        attack: Some(SPIT),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.08, 0.39], [0.17, 0.32], [0.19, 0.19], [0.12, 0.07]],
                &[[0.10, 0.43], [0.23, 0.41], [0.33, 0.28], [0.32, 0.14]],
                &[[0.12, 0.47], [0.26, 0.50], [0.38, 0.38], [0.37, 0.29]],
                &[[0.15, 0.53], [0.32, 0.57], [0.40, 0.55], [0.41, 0.45]],
            ],
            gait: Gait::Alternating,
        }),
        fast: true,
        accent: ([128.0, 135.0, 107.0], [0.12, 0.78], [0.29, 0.27]),
        eyes: Some([0.03, 0.404]),
    },
    Rig {
        name: "Undermaw",
        legs: &[
            [0.36, 0.24],
            [0.43, 0.33],
            [0.50, 0.44],
            [0.58, 0.53],
            [0.75, 0.77],
            [0.84, 0.86],
        ],
        hips: 0.11,
        palette: [1.04, 1.00, 0.92],
        stride: 0.72,
        jaw: 0.22,
        attack: Some(AttackRig {
            gape: 0.41,
            clamp: 0.20,
            ..COIL
        }),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.100, 0.355], [0.157, 0.380], [0.24, 0.24]],
                &[[0.112, 0.425], [0.181, 0.455], [0.32, 0.34]],
                &[[0.110, 0.500], [0.192, 0.530], [0.33, 0.45]],
                &[[0.103, 0.580], [0.180, 0.620], [0.32, 0.54]],
                &[[0.088, 0.665], [0.152, 0.693], [0.18, 0.74]],
                &[[0.075, 0.730], [0.114, 0.755], [0.12, 0.82]],
            ],
            gait: Gait::Undermaw,
        }),
        fast: false,
        accent: ([151.0, 120.0, 105.0], [0.02, 0.23], [0.3, 0.31]),
        eyes: None,
    },
    Rig {
        name: "Ditchvault",
        legs: &[[0.37, 0.13], [0.53, 0.32], [0.71, 0.91]],
        hips: 0.11,
        palette: [1.01, 1.03, 0.96],
        stride: 1.15,
        jaw: 0.15,
        attack: Some(AttackRig {
            draw_back: 0.072,
            thrust: 0.119,
            abdomen: 0.063,
            ..GRAPPLE
        }),
        wings: None,
        joints: None,
        fast: true,
        accent: ([139.0, 133.0, 103.0], [0.28, 0.74], [0.23, 0.36]),
        eyes: None,
    },
    Rig {
        name: "Hooktail",
        legs: &[[0.46, 0.35], [0.53, 0.49], [0.63, 0.57], [0.66, 0.72]],
        hips: 0.12,
        palette: [1.09, 0.96, 0.90],
        stride: 0.92,
        jaw: 0.15,
        attack: Some(AttackRig {
            gape: 0.32,
            clamp: 0.22,
            favor_side: 0.56,
            ..GRAPPLE
        }),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.10, 0.47], [0.23, 0.55], [0.36, 0.42]],
                &[[0.10, 0.53], [0.20, 0.64], [0.32, 0.55]],
                &[[0.09, 0.60], [0.17, 0.71], [0.33, 0.61]],
            ],
            gait: Gait::Scorpion,
        }),
        fast: true,
        accent: ([149.0, 106.0, 88.0], [0.34, 0.27], [0.24, 0.34]),
        eyes: None,
    },
    Rig {
        name: "Iron bastion",
        legs: &[[0.41, 0.35], [0.54, 0.52], [0.72, 0.76]],
        hips: 0.12,
        palette: [0.97, 1.01, 1.01],
        stride: 0.76,
        jaw: 0.15,
        attack: Some(AttackRig {
            draw_back: 0.079,
            thrust: 0.144,
            ..RAM
        }),
        wings: None,
        joints: None,
        fast: false,
        accent: ([136.0, 129.0, 117.0], [0.15, 0.78], [0.28, 0.32]),
        eyes: None,
    },
    Rig {
        name: "Hatchmother",
        legs: &[[0.45, 0.08], [0.54, 0.25], [0.65, 0.48], [0.82, 0.81]],
        hips: 0.13,
        palette: [1.08, 0.98, 0.96],
        stride: 1.15,
        jaw: 0.15,
        attack: Some(AttackRig {
            foreleg: 0.084,
            abdomen: 0.039,
            favor_side: -0.23,
            ..GRAPPLE
        }),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.10, 0.43], [0.24, 0.45], [0.30, 0.28], [0.18, 0.05]],
                &[[0.11, 0.49], [0.29, 0.60], [0.42, 0.48], [0.43, 0.23]],
                &[[0.12, 0.54], [0.22, 0.67], [0.30, 0.61]],
                &[[0.17, 0.64], [0.26, 0.86], [0.40, 0.75], [0.44, 0.57]],
            ],
            gait: Gait::Alternating,
        }),
        fast: true,
        accent: ([150.0, 116.0, 99.0], [0.1, 0.77], [0.26, 0.29]),
        eyes: Some([0.033, 0.399]),
    },
    Rig {
        name: "War chanter",
        legs: &[[0.35, 0.1], [0.56, 0.45], [0.79, 0.89]],
        hips: 0.13,
        palette: [1.00, 1.04, 0.98],
        stride: 0.86,
        jaw: 0.15,
        attack: Some(AttackRig {
            thrust: 0.067,
            gape: 0.12,
            abdomen: 0.061,
            ..BITE
        }),
        wings: None,
        joints: None,
        fast: true,
        accent: ([129.0, 137.0, 123.0], [0.28, 0.61], [0.24, 0.4]),
        eyes: None,
    },
    Rig {
        name: "Pike darter",
        legs: &[[0.2, 0.09], [0.32, 0.28], [0.48, 0.55]],
        hips: 0.1,
        palette: [0.96, 1.01, 1.04],
        stride: 1.0,
        jaw: 0.15,
        attack: Some(AttackRig {
            thrust: 0.041,
            wing_tuck: 0.96,
            ..FLIGHT
        }),
        wings: Some(WingRig {
            flutter: [0.13, 0.57, 0.06],
            outline: &[
                [0.062, 0.242],
                [0.20, 0.174],
                [0.36, 0.086],
                [0.50, 0.105],
                [0.50, 0.574],
                [0.28, 0.542],
                [0.145, 0.411],
                [0.055, 0.308],
            ],
        }),
        joints: None,
        fast: false,
        accent: ([126.0, 133.0, 131.0], [0.02, 0.59], [0.15, 0.54]),
        eyes: Some([0.048, 0.12]),
    },
    Rig {
        name: "Gravecoil",
        legs: &[
            [0.33, 0.1],
            [0.42, 0.25],
            [0.51, 0.42],
            [0.6, 0.51],
            [0.69, 0.63],
            [0.78, 0.76],
            [0.87, 0.87],
        ],
        hips: 0.12,
        palette: [0.96, 1.00, 1.04],
        stride: 0.93,
        jaw: 0.15,
        attack: Some(AttackRig {
            thrust: 0.129,
            favor_side: -0.40,
            ..COIL
        }),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.125, 0.414], [0.193, 0.480], [0.337, 0.290]],
                &[[0.134, 0.520], [0.191, 0.570], [0.307, 0.395]],
                &[[0.144, 0.625], [0.191, 0.661], [0.318, 0.506]],
                &[[0.144, 0.704], [0.181, 0.740], [0.303, 0.600]],
                &[[0.139, 0.778], [0.174, 0.823], [0.285, 0.702]],
                &[[0.112, 0.851], [0.153, 0.913], [0.263, 0.859]],
                &[[0.066, 0.902], [0.082, 0.946], [0.067, 0.967]],
            ],
            gait: Gait::Gravecoil,
        }),
        fast: true,
        accent: ([132.0, 128.0, 123.0], [0.31, 0.53], [0.2, 0.58]),
        eyes: None,
    },
    Rig {
        name: "Mortarback",
        legs: &[[0.36, 0.12], [0.46, 0.19], [0.58, 0.41], [0.7, 0.61]],
        hips: 0.15,
        palette: [1.02, 1.03, 0.94],
        stride: 0.86,
        jaw: 0.15,
        attack: Some(AttackRig {
            thrust: 0.027,
            recoil: 0.073,
            abdomen: 0.092,
            ..SPIT
        }),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.09, 0.36], [0.19, 0.31], [0.19, 0.16], [0.12, 0.06]],
                &[[0.11, 0.42], [0.26, 0.44], [0.36, 0.25], [0.34, 0.13]],
                &[[0.13, 0.50], [0.33, 0.55], [0.43, 0.45], [0.43, 0.30]],
                &[[0.18, 0.64], [0.27, 0.75], [0.35, 0.74]],
            ],
            gait: Gait::Alternating,
        }),
        fast: false,
        accent: ([144.0, 124.0, 94.0], [0.09, 0.76], [0.27, 0.28]),
        eyes: None,
    },
    Rig {
        name: "Ash shroud",
        legs: &[[0.41, 0.2], [0.57, 0.52], [0.82, 0.9]],
        hips: 0.15,
        palette: [1.03, 1.02, 0.96],
        stride: 1.0,
        jaw: 0.15,
        attack: Some(AttackRig {
            foreleg: 0.047,
            ..FLIGHT
        }),
        wings: Some(WingRig {
            flutter: [0.39, 0.86, 0.1],
            outline: &[
                [0.058, 0.594],
                [0.15, 0.532],
                [0.29, 0.459],
                [0.50, 0.429],
                [0.50, 0.912],
                [0.26, 0.881],
                [0.13, 0.790],
                [0.070, 0.717],
            ],
        }),
        joints: None,
        fast: false,
        accent: ([151.0, 137.0, 117.0], [0.3, 0.68], [0.22, 0.29]),
        eyes: None,
    },
    Rig {
        name: "Crown tarantula",
        legs: &[[0.42, 0.06], [0.5, 0.14], [0.57, 0.28], [0.71, 0.68]],
        hips: 0.16,
        palette: [0.99, 0.97, 1.04],
        stride: 1.12,
        jaw: 0.15,
        attack: Some(AttackRig {
            draw_back: 0.064,
            thrust: 0.123,
            recoil: 0.028,
            foreleg: 0.112,
            ..GRAPPLE
        }),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.10, 0.46], [0.22, 0.44], [0.26, 0.27], [0.20, 0.12]],
                &[[0.11, 0.50], [0.27, 0.53], [0.38, 0.30], [0.33, 0.06]],
                &[[0.12, 0.56], [0.25, 0.62], [0.44, 0.48], [0.44, 0.31]],
                &[[0.13, 0.61], [0.26, 0.70], [0.36, 0.76]],
            ],
            gait: Gait::Alternating,
        }),
        fast: false,
        accent: ([160.0, 114.0, 97.0], [0.19, 0.37], [0.26, 0.35]),
        eyes: Some([0.031, 0.43]),
    },
    Rig {
        name: "Grit gnawer",
        legs: &[[0.31, 0.22], [0.45, 0.36], [0.61, 0.65], [0.72, 0.92]],
        hips: 0.18,
        palette: [1.07, 0.99, 0.93],
        stride: 1.16,
        jaw: 0.19,
        attack: Some(AttackRig {
            draw_back: 0.020,
            thrust: 0.057,
            clamp: 0.22,
            ..BITE
        }),
        wings: None,
        joints: Some(LegRig {
            legs: &[
                &[[0.11, 0.28], [0.25, 0.24], [0.23, 0.15]],
                &[[0.20, 0.41], [0.32, 0.38], [0.42, 0.51]],
                &[[0.22, 0.57], [0.31, 0.61], [0.40, 0.79]],
                &[[0.19, 0.72], [0.23, 0.81], [0.15, 0.96]],
            ],
            gait: Gait::Alternating,
        }),
        fast: true,
        accent: ([124.0, 135.0, 121.0], [0.3, 0.57], [0.25, 0.49]),
        eyes: Some([0.094, 0.225]),
    },
    Rig {
        name: "Vein awl",
        legs: &[[0.31, 0.2], [0.41, 0.46], [0.56, 0.71]],
        hips: 0.1,
        palette: [1.05, 0.98, 0.99],
        stride: 1.27,
        jaw: 0.17,
        attack: Some(AttackRig {
            thrust: 0.124,
            gape: 0.08,
            ..BITE
        }),
        wings: None,
        joints: None,
        fast: true,
        accent: ([141.0, 124.0, 118.0], [0.0, 0.49], [0.15, 0.53]),
        eyes: Some([0.061, 0.197]),
    },
    Rig {
        name: "Mire husk",
        legs: &[[0.36, 0.2], [0.5, 0.59], [0.74, 0.91]],
        hips: 0.16,
        palette: [1.00, 1.05, 0.95],
        stride: 0.88,
        jaw: 0.21,
        attack: Some(AttackRig {
            draw_back: 0.049,
            thrust: 0.071,
            clamp: 0.22,
            ..BITE
        }),
        wings: None,
        joints: None,
        fast: true,
        accent: ([133.0, 129.0, 100.0], [0.08, 0.74], [0.25, 0.33]),
        eyes: Some([0.055, 0.234]),
    },
    Rig {
        name: "Flintwing",
        legs: &[[0.32, 0.24], [0.37, 0.28], [0.43, 0.34]],
        hips: 0.125,
        palette: [1.01, 0.98, 0.96],
        stride: 0.95,
        jaw: 0.25,
        attack: Some(AttackRig {
            thrust: 0.052,
            wing_tuck: 0.8,
            ..FLIGHT
        }),
        wings: Some(WingRig {
            flutter: [0.34, 0.67, 0.10],
            outline: &[
                [0.10, 0.43],
                [0.15, 0.45],
                [0.20, 0.51],
                [0.26, 0.57],
                [0.33, 0.61],
                [0.46, 0.59],
                [0.46, 0.53],
                [0.39, 0.46],
                [0.32, 0.40],
                [0.22, 0.37],
                [0.16, 0.40],
            ],
        }),
        joints: None,
        fast: false,
        accent: ([166., 125., 96.], [0.32, 0.48], [0.25, 0.17]),
        eyes: None,
    },
];
