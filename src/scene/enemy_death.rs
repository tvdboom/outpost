use bevy::prelude::*;

use crate::battle::{BLOATER_RUPTURE_TIME, Kind};

const CORPSE_FADE_TIME: f32 = 1.15;

struct Motion {
    contact: f32,
    slide: f32,
    travel: Vec2,
    tilt: f32,
    footprint: Vec2,
}

impl Motion {
    fn for_kind(kind: Kind) -> Self {
        use Kind::*;

        // Ground contact and settle times, travel in sprite widths, and roll in radians.
        let (contact, slide, travel, tilt) = match kind {
            Walker | Screamer => (0.44, 0.19, (0.13, -0.18), 0.78),
            Runner | Feral => (0.30, 0.26, (0.14, 0.33), 0.74),
            Husk => (0.28, 0.12, (0.12, -0.10), 0.91),
            Crawler => (0.23, 0.13, (0.08, 0.10), 0.37),
            Burrower | Spitter => (0.34, 0.15, (0.11, -0.12), 0.72),
            Warden => (0.53, 0.16, (0.10, -0.17), 0.79),
            Mauler => (0.38, 0.20, (0.15, 0.19), 0.78),
            Ogre => (0.59, 0.24, (0.13, -0.13), 0.88),
            Hound => (0.24, 0.30, (0.10, 0.37), 0.82),
            Ravager => (0.31, 0.27, (0.17, 0.29), 0.87),
            Bear => (0.52, 0.24, (0.23, 0.14), 1.09),
            Bloater => (BLOATER_RUPTURE_TIME, 0.24, (0.06, -0.10), 0.57),
            Tinderwalker => (0.40, 0.20, (0.10, -0.22), 0.37),
            RiotHusk => (0.51, 0.19, (0.11, 0.15), 0.53),
            Blisterback => (0.47, 0.22, (0.12, 0.16), 0.59),
            Shardling => (0.28, 0.27, (0.12, 0.32), 0.48),
            Ironback => (0.44, 0.22, (0.12, 0.18), 0.66),
            Bonecrusher => (0.42, 0.18, (0.19, 0.24), 0.86),
            DreadHound => (0.23, 0.36, (0.12, 0.44), 0.97),
            ScrapKnight => (0.46, 0.13, (0.18, 0.08), 0.60),
            Razorback => (0.28, 0.35, (0.22, 0.38), 1.04),
            SiegeWarden => (0.64, 0.15, (0.11, 0.14), 0.68),
            GraveTitan => (0.68, 0.20, (0.07, 0.19), 0.17),
            DreadBear => (0.57, 0.29, (0.25, 0.17), 1.17),
            _ => (0.28, 0.18, (0.03, 0.10), 0.45),
        };
        let footprint = match kind {
            Crawler | Husk | Runner | Hound | DreadHound => Vec2::new(0.40, 0.64),
            Ogre | Bloater | Bear | Ravager | Ironback | Razorback | DreadBear => {
                Vec2::new(0.55, 0.69)
            }
            SiegeWarden | GraveTitan => Vec2::new(0.60, 0.73),
            _ => Vec2::new(0.49, 0.69),
        };
        Self {
            contact,
            slide,
            travel: Vec2::from(travel),
            tilt,
            footprint,
        }
    }
}

pub(super) struct Pose {
    pub(super) frame: usize,
    pub(super) offset: Vec2,
    pub(super) scale: Vec2,
    pub(super) shadow_scale: Vec2,
    pub(super) turn: f32,
    pub(super) flip: bool,
    pub(super) fall: f32,
    pub(super) source_mix: f32,
    pub(super) contact_offset: Vec2,
    pub(super) resting_offset: Vec2,
    pub(super) impact_age: f32,
}

pub(super) fn sample(kind: Kind, id: u64, time: f32, moving: bool) -> Pose {
    let motion = Motion::for_kind(kind);
    // The oversized fist and the shield must stay on the side they were carried on.
    let side = if matches!(kind, Kind::Bonecrusher | Kind::ScrapKnight) || id.is_multiple_of(2) {
        1.
    } else {
        -1.
    };
    let forward = if moving {
        motion.travel.y
    } else {
        -0.08 - motion.travel.y.abs() * 0.24
    };
    let travel = Vec2::new(side * motion.travel.x, forward);
    let progress = (time / motion.contact).clamp(0., 1.);
    let fall = ((progress - 0.19) / 0.81).max(0.).powi(2);
    let impact_age = time - motion.contact;
    let settle = (impact_age / motion.slide).clamp(0., 1.);
    let drag = 1. - (1. - settle).powi(3);
    let brace = (progress / 0.69).min(1.);
    let buckle = 4. * brace * (1. - brace);
    let impact = 6.75 * settle * (1. - settle).powi(2);
    let motion_progress = 0.23 * (1. - (1. - progress).powi(2)) + 0.60 * fall + 0.17 * drag;
    let offset = travel * motion_progress - Vec2::Y * (0.036 * buckle);
    let swell = if kind == Kind::Bloater {
        0.11 * smooth(progress) * (1. - drag)
    } else {
        0.
    };
    // The Titan's knees and shoulders already drop in the authored cels.
    let squash = if kind == Kind::GraveTitan { 0.18 } else { 1. };
    let scale = Vec2::ONE
        + Vec2::new(0.05, -0.17) * (buckle * squash)
        + Vec2::new(0.04, -0.05) * impact
        + Vec2::splat(swell);
    let turn =
        -side * (motion.tilt * (0.10 * progress + 0.78 * fall + 0.12 * drag) - 0.07 * buckle);
    let last = match kind {
        Kind::Husk => 24,
        Kind::Bonecrusher
        | Kind::DreadHound
        | Kind::ScrapKnight
        | Kind::Razorback
        | Kind::SiegeWarden
        | Kind::DreadBear => 25,
        Kind::GraveTitan => 35,
        _ => 29,
    };
    let frame = 18 + (progress * (last - 18) as f32) as usize;
    Pose {
        frame,
        offset,
        scale,
        shadow_scale: Vec2::new(0.61, 0.49).lerp(motion.footprint, fall),
        turn,
        flip: side < 0.,
        fall,
        source_mix: 1. - smooth(time / (motion.contact * 0.24).min(0.09)),
        contact_offset: travel * 0.83,
        resting_offset: travel,
        impact_age,
    }
}

pub(super) fn corpse_opacity(time: f32, lifetime: f32) -> f32 {
    smooth((lifetime - time) / CORPSE_FADE_TIME)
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
            assert!(first.impact_age < 0.);
            assert_eq!(first.offset, Vec2::ZERO);
            assert_eq!(first.scale, Vec2::ONE);

            let rest = sample(kind, 2, 1., true);
            let late = sample(kind, 2, 10., true);
            assert!(rest.offset.distance(rest.resting_offset) < 0.0001);
            assert_eq!(rest.offset, late.offset);
            assert_eq!(rest.frame, late.frame);
            assert_eq!(rest.scale, late.scale);
            assert_eq!(rest.turn, late.turn);
            assert_eq!(rest.source_mix, 0.);
            assert!(rest.impact_age >= 0. && late.impact_age >= 0.);
            assert!(sample(kind, 2, 1., false).offset.y <= 0.);
        }
    }

    #[test]
    fn corpse_fades_only_during_the_end_of_its_lifetime() {
        for lifetime in [5., 9.] {
            assert_eq!(corpse_opacity(lifetime - 1.2, lifetime), 1.);
            let fading = corpse_opacity(lifetime - 0.5, lifetime);
            assert!(fading > 0. && fading < 1.);
            assert_eq!(corpse_opacity(lifetime, lifetime), 0.);
        }
    }

    #[test]
    fn grave_titan_plays_its_full_collapse_and_holds_the_contact_cel() {
        let contact = Motion::for_kind(Kind::GraveTitan).contact;
        for i in 0..17 {
            let time = (i as f32 + 0.5) * contact / 17.;
            assert_eq!(sample(Kind::GraveTitan, 2, time, true).frame, 18 + i);
        }
        let grounded = sample(Kind::GraveTitan, 2, contact, true);
        assert_eq!(grounded.frame, 35);
        assert_eq!(grounded.fall, 1.);
        assert_eq!(grounded.impact_age, 0.);
        assert_eq!(sample(Kind::GraveTitan, 2, 1.2, true).frame, grounded.frame);
    }

    #[test]
    fn collapse_uses_the_authored_landing_cel_and_keeps_asymmetric_gear_on_its_side() {
        for (kind, frame) in [(Kind::Bear, 29), (Kind::Husk, 24), (Kind::ScrapKnight, 25)] {
            let contact = Motion::for_kind(kind).contact;
            let pre_contact = sample(kind, 3, contact - 0.015, true);
            assert!(pre_contact.frame < frame);
            assert!(pre_contact.impact_age < 0.);
            let landed = sample(kind, 3, contact, true);
            assert_eq!(landed.frame, frame);
            assert_eq!(landed.impact_age, 0.);
        }

        for kind in [Kind::Bonecrusher, Kind::ScrapKnight] {
            let odd = sample(kind, 3, 0.25, true);
            let even = sample(kind, 4, 0.25, true);
            assert!(!odd.flip && !even.flip);
            assert_eq!(odd.offset, even.offset);
        }
    }

    #[test]
    fn bloater_hits_the_ground_as_it_ruptures() {
        let before = sample(Kind::Bloater, 2, BLOATER_RUPTURE_TIME - 0.01, true);
        let rupture = sample(Kind::Bloater, 2, BLOATER_RUPTURE_TIME, true);
        assert!(before.fall < 1.);
        assert_eq!(rupture.fall, 1.);
        assert_eq!(rupture.frame, 29);
        assert_eq!(rupture.impact_age, 0.);
        assert!(rupture.offset.distance(rupture.contact_offset) < 0.0001);
    }
}
