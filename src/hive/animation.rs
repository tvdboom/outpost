#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BroodMotion {
    Walk,
    Run,
    Fly,
    Swim,
    Emerge,
    Die,
    Attack,
    Leap,
}

impl BroodMotion {
    pub(crate) const CELL: u32 = 128;
    pub(crate) const ALL: [Self; 8] = [
        Self::Walk,
        Self::Run,
        Self::Fly,
        Self::Swim,
        Self::Emerge,
        Self::Die,
        Self::Attack,
        Self::Leap,
    ];
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::Run => "run",
            Self::Fly => "fly",
            Self::Swim => "swim",
            Self::Emerge => "emerge",
            Self::Die => "die",
            Self::Attack => "attack",
            Self::Leap => "leap",
        }
    }

    pub(crate) const fn frames(self) -> u32 {
        match self {
            Self::Emerge => 48,
            _ => 24,
        }
    }

    pub(crate) const fn columns(self) -> u32 {
        // Wrap the long emergence sequences to keep both dimensions at or below 4096 px.
        match self {
            Self::Emerge => 32,
            _ => self.frames(),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum BroodDetailSheet {
    Travel,
    Action,
}

impl BroodDetailSheet {
    pub(crate) const ALL: [Self; 2] = [Self::Travel, Self::Action];
    pub(crate) const COLUMNS: u32 = 10;

    pub(crate) const fn cell(kind: usize) -> u32 {
        // Larger silhouettes in the source atlas can use more of the original detail.
        match kind {
            2 | 4 | 6..=14 => 256,
            15 => 384,
            _ => 192,
        }
    }

    pub(crate) fn name(self, kind: usize) -> String {
        let sequence = match self {
            Self::Travel => "travel",
            Self::Action => "action",
        };
        format!("brood-detail-{kind}-{sequence}.png")
    }

    pub(crate) fn motions(self, kind: usize, flying: bool) -> &'static [BroodMotion] {
        use BroodMotion::*;
        match self {
            Self::Travel if flying => &[Fly],
            // Ditchvault is the only brood that leaps.
            Self::Travel if kind == 6 => &[Walk, Run, Swim, Leap],
            Self::Travel => &[Walk, Run, Swim],
            Self::Action => &[Emerge, Die, Attack],
        }
    }

    pub(crate) fn offset(self, motion: BroodMotion, kind: usize, flying: bool) -> Option<usize> {
        let mut offset = 0;
        for &sequence in self.motions(kind, flying) {
            if sequence == motion {
                return Some(offset);
            }
            offset += sequence.frames() as usize;
        }
        None
    }
}

pub(crate) const GROUND_FRAMES: u32 = BroodMotion::Emerge.frames();
pub(crate) const GROUND_COLUMNS: u32 = 12;
pub(crate) const GROUND_VARIANTS: usize = 3;
pub(crate) const GROUND_WIDTH: u32 = 160;
pub(crate) const GROUND_HEIGHT: u32 = 128;
pub(crate) const BROOD_BREAKS_SURFACE: f32 = 0.32;
pub(crate) const FLIGHT_WINGS_OPEN: f32 = 0.66;
pub(crate) const FLIGHT_LIFTOFF: f32 = 0.83;
pub(crate) const WORKER_WALK_FRAMES: usize = 16;

pub(crate) fn worker_reach(phase: f32) -> f32 {
    (0.5 - 0.5 * (phase * std::f32::consts::TAU).cos()).powf(1.5)
}

// Keep cargo in step with the reach and bob baked into the worker atlas.
pub(crate) fn worker_pose(phase: f32, working: bool) -> (f32, f32) {
    if working {
        let reach = worker_reach(phase);
        (reach, 0.9 + 4.8 * reach)
    } else {
        (0., 1.35 * (phase * 2. * std::f32::consts::TAU).cos())
    }
}

// Twelve views around the ground plane, arranged in blocks of three per species.
pub(crate) const COLONY_BROOD_FACINGS: u32 = 12;
pub(crate) const COLONY_BROOD_FRAMES: u32 = 12;
pub(crate) const COLONY_BROOD_VIEWS_PER_ROW: u32 = 3;
pub(crate) const COLONY_BROOD_ROWS_PER_KIND: u32 =
    COLONY_BROOD_FACINGS / COLONY_BROOD_VIEWS_PER_ROW;
pub(crate) const COLONY_BROOD_WIDTH: u32 = 104;
pub(crate) const COLONY_BROOD_HEIGHT: u32 = 88;
pub(crate) const COLONY_BROOD_FOOT_Y: f32 = 57.;
pub(crate) const COLONY_BROOD_FLOOR_TILT: f32 = 0.56;

pub(crate) const fn colony_brood_cel(kind: u32, facing: u32, frame: u32) -> (u32, u32) {
    let column = (facing % COLONY_BROOD_VIEWS_PER_ROW) * COLONY_BROOD_FRAMES + frame;
    let row = kind * COLONY_BROOD_ROWS_PER_KIND + facing / COLONY_BROOD_VIEWS_PER_ROW;
    (column * COLONY_BROOD_WIDTH, row * COLONY_BROOD_HEIGHT)
}

pub(crate) fn flying_brood_rise(progress: f32) -> f32 {
    if progress <= BROOD_BREAKS_SURFACE {
        return progress;
    }
    let rise = (progress - BROOD_BREAKS_SURFACE) / (FLIGHT_WINGS_OPEN - BROOD_BREAKS_SURFACE);
    BROOD_BREAKS_SURFACE + (1. - BROOD_BREAKS_SURFACE) * rise.min(1.)
}

pub(crate) const ATTACK_IMPACT: f32 = 0.48;
pub(crate) const SPIT_RELEASE: f32 = 0.32;

pub(crate) struct AttackPhase {
    pub(crate) load: f32,
    pub(crate) strike: f32,
    pub(crate) recoil: f32,
}

impl AttackPhase {
    pub(crate) fn at(progress: f32, release: f32) -> Self {
        let ease = |start: f32, end: f32| {
            let t = ((progress - start) / (end - start)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let brace = release * 0.67;
        let recoil_peak = release + 0.205;
        // Hold the contact silhouette across the hit, including for the earlier spit release.
        let drive = ease(brace, release - 0.025);
        let withdraw = ease(release + 0.025, recoil_peak);
        let settle = ease(recoil_peak, 1.);
        Self {
            load: ease(0., brace) * (1. - drive),
            strike: drive * (1. - withdraw),
            recoil: withdraw * (1. - settle),
        }
    }
}
