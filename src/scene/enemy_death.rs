use bevy::prelude::*;

use crate::battle::{BLOATER_RUPTURE_TIME, CORPSE_LIFETIME, Kind};

struct Motion {
    contact: f32,
    slide: f32,
    travel: Vec2,
    tilt: f32,
    prone_scale: Vec2,
    staged: bool,
}

impl Motion {
    fn for_kind(kind: Kind) -> Self {
        use Kind::*;

        // Time to ground contact, time to settle, lateral/forward travel (sprite widths),
        // turn in radians, and the final footprint relative to the source cel.
        let (contact, slide, travel, tilt, prone_scale) = match kind {
            Walker | Screamer => (0.44, 0.19, (0.14, 0.22), 0.62, (0.82, 1.48)),
            Runner | Feral => (0.30, 0.26, (0.14, 0.43), 0.46, (0.83, 1.43)),
            Husk => (0.28, 0.12, (0.11, 0.11), 0.78, (0.80, 1.40)),
            Crawler => (0.23, 0.13, (0.08, 0.13), 0.30, (0.89, 1.18)),
            Burrower | Spitter => (0.34, 0.15, (0.11, 0.19), 0.56, (0.81, 1.39)),
            Warden => (0.53, 0.16, (0.10, 0.16), 0.68, (0.88, 1.44)),
            Mauler => (0.38, 0.20, (0.15, 0.29), 0.56, (0.86, 1.45)),
            Ogre => (0.59, 0.24, (0.13, 0.20), 0.75, (0.86, 1.46)),
            Hound => (0.24, 0.30, (0.10, 0.48), 0.67, (0.92, 1.12)),
            Ravager => (0.31, 0.27, (0.17, 0.35), 0.74, (0.95, 1.10)),
            Bear => (0.46, 0.24, (0.19, 0.22), 1.02, (0.96, 1.12)),
            Bloater => (BLOATER_RUPTURE_TIME, 0.24, (0.06, 0.10), 0.46, (0.87, 1.20)),
            // These sheets already show the whole body extended on the ground.
            Tinderwalker => (0.40, 0.20, (0.10, -0.22), 0.30, (0.99, 1.03)),
            RiotHusk => (0.51, 0.19, (0.11, 0.20), 0.45, (0.98, 1.04)),
            Blisterback => (0.47, 0.22, (0.12, 0.16), 0.44, (0.96, 1.03)),
            Shardling => (0.28, 0.27, (0.12, 0.37), 0.30, (0.97, 1.02)),
            Ironback => (0.44, 0.22, (0.12, 0.22), 0.59, (0.98, 1.02)),
        };
        Self {
            contact,
            slide,
            travel: Vec2::from(travel),
            tilt,
            prone_scale: Vec2::from(prone_scale),
            staged: matches!(
                kind,
                Tinderwalker | RiotHusk | Blisterback | Shardling | Ironback
            ),
        }
    }
}

pub(super) struct Pose {
    pub(super) frame: usize,
    pub(super) offset: Vec2,
    pub(super) scale: Vec2,
    pub(super) shadow_offset: Vec2,
    pub(super) shadow_scale: Vec2,
    pub(super) turn: f32,
    pub(super) flip: bool,
    pub(super) fall: f32,
    pub(super) opacity: f32,
    pub(super) source_mix: f32,
    pub(super) contact_offset: Vec2,
    pub(super) resting_offset: Vec2,
    pub(super) impact_age: f32,
}

pub(super) fn sample(kind: Kind, id: u64, time: f32, moving: bool) -> Pose {
    let motion = Motion::for_kind(kind);
    let side = if id.is_multiple_of(2) { 1. } else { -1. };
    let forward = if moving {
        motion.travel.y
    } else {
        -0.22 * motion.travel.y.abs()
    };
    let travel = Vec2::new(side * motion.travel.x, forward);
    let progress = (time / motion.contact).clamp(0., 1.);
    let fall = ((progress - 0.19) / 0.81).max(0.).powi(2);
    let impact_age = time - motion.contact;
    let settle = (impact_age / motion.slide).clamp(0., 1.);
    let drag = 1. - (1. - settle).powi(3);
    let brace = (progress / 0.76).min(1.);
    let buckle = 4. * brace * (1. - brace);
    let impact = 6.75 * settle * (1. - settle).powi(2);
    let motion_progress = 0.23 * (1. - (1. - progress).powi(2)) + 0.60 * fall + 0.17 * drag;
    let offset = travel * motion_progress - Vec2::Y * (0.036 * buckle);
    let swell = if kind == Kind::Bloater {
        0.11 * smooth(progress) * (1. - drag)
    } else {
        0.
    };
    let scale = Vec2::ONE
        + Vec2::new(0.04, -0.14) * buckle
        + (motion.prone_scale - Vec2::ONE) * fall
        + Vec2::new(0.038, -0.085) * impact
        + Vec2::splat(swell);
    let turn =
        -side * (motion.tilt * (0.10 * progress + 0.78 * fall + 0.12 * drag) - 0.07 * buckle);
    // The body sits below and to one side of the cel center in the older atlases.
    let (shadow_offset, shadow_scale) = match kind {
        Kind::Crawler => (Vec2::new(0.058, -0.13), Vec2::new(0.49, 0.39)),
        Kind::Bear | Kind::Hound | Kind::Ravager => {
            (Vec2::new(0.034, -0.056), Vec2::new(0.43, 0.43))
        }
        _ if motion.staged => (Vec2::new(0.01, -0.04), Vec2::new(0.62, 0.65)),
        _ => (Vec2::new(0.052, -0.086), Vec2::new(0.47, 0.36)),
    };
    let shadow_offset = shadow_offset * Vec2::new(side, 1.);
    let resting_offset =
        travel + (shadow_offset * motion.prone_scale).rotate(Vec2::from_angle(-side * motion.tilt));

    // Let the recoil read, move quickly through the fall, then hold the contact pose.
    let frame = if motion.staged {
        // These sheets have four distinct cels. The fourth is the grounded pose.
        if progress < 0.26 {
            0
        } else if progress < 0.58 {
            2
        } else if progress < 1. {
            4
        } else {
            7
        }
    } else if progress < 1. {
        (progress * (6. + 2. * fall)) as usize
    } else {
        8 + (drag * 2.).round() as usize
    };
    Pose {
        frame: 18 + frame,
        offset,
        scale,
        shadow_offset: shadow_offset * scale * fall,
        shadow_scale: Vec2::new(0.61, 0.49).lerp(shadow_scale * scale, fall),
        turn,
        flip: side < 0.,
        fall,
        opacity: 1. - smooth((time - 2.05) / (CORPSE_LIFETIME - 2.05)),
        source_mix: 1. - smooth(time / (motion.contact * 0.22).min(0.075)),
        contact_offset: travel * 0.83,
        resting_offset,
        impact_age,
    }
}

pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_starts_at_its_live_pose_and_holds_its_resting_pose_through_fade() {
        for kind in Kind::ALL {
            let first = sample(kind, 2, 0., true);
            assert_eq!(first.source_mix, 1.);
            assert_eq!(first.offset, Vec2::ZERO);
            assert_eq!(first.scale, Vec2::ONE);

            let rest = sample(kind, 2, 1., true);
            let faded = sample(kind, 2, CORPSE_LIFETIME, true);
            assert_eq!(rest.frame, faded.frame);
            assert_eq!(rest.offset, faded.offset);
            assert_eq!(rest.scale, faded.scale);
            assert_eq!(rest.opacity, 1.);
            assert_eq!(faded.opacity, 0.);
            assert!((18..30).contains(&rest.frame));
            assert!(sample(kind, 2, 1., false).offset.y <= 0.);
        }
    }

    #[test]
    fn bloater_hits_the_ground_as_it_ruptures() {
        let before = sample(Kind::Bloater, 2, BLOATER_RUPTURE_TIME - 0.01, true);
        let rupture = sample(Kind::Bloater, 2, BLOATER_RUPTURE_TIME, true);
        assert!(before.fall < 1.);
        assert_eq!(rupture.fall, 1.);
        assert_eq!(rupture.impact_age, 0.);
        assert!(rupture.offset.distance(rupture.contact_offset) < 0.0001);
    }
}
