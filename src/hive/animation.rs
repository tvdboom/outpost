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

pub(crate) const GROUND_FRAMES: u32 = BroodMotion::Emerge.frames();
pub(crate) const GROUND_COLUMNS: u32 = 12;
pub(crate) const GROUND_WIDTH: u32 = 160;
pub(crate) const GROUND_HEIGHT: u32 = 128;
pub(crate) const BROOD_BREAKS_SURFACE: f32 = 0.32;
pub(crate) const WORKER_WALK_FRAMES: usize = 16;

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
