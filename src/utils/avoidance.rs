//! Short-range steering for sprites following timed routes. Keep route progress
//! independent of the detour so a pass can't change a delivery or combat event.
use std::{collections::HashMap, hash::Hash};

use bevy::math::Vec2;

use super::math::smoothstep;

#[derive(Clone, Copy, Default)]
struct Track {
    anchor: Vec2,
    offset: Vec2,
    steering: Vec2,
    direction: Option<Vec2>,
    moving: bool,
}

#[derive(Clone)]
pub(crate) struct Crowd<K> {
    time: Option<f32>,
    tracks: HashMap<K, Track>,
}

impl<K> Default for Crowd<K> {
    fn default() -> Self {
        Self {
            time: None,
            tracks: HashMap::new(),
        }
    }
}

pub(crate) struct Walker<K> {
    pub id: K,
    anchor: Vec2,
    radius: f32,
    track: Track,
    travel: Vec2,
    approach: Vec2,
    speed: f32,
    delay: f32,
    preferred: Vec2,
    velocity: Vec2,
}

impl<K> Walker<K> {
    pub fn new(id: K, anchor: Vec2, radius: f32) -> Self {
        Self {
            id,
            anchor,
            radius,
            track: Track {
                anchor,
                ..Track::default()
            },
            travel: Vec2::ZERO,
            approach: Vec2::ZERO,
            speed: 0.,
            delay: 0.,
            preferred: Vec2::ZERO,
            velocity: Vec2::ZERO,
        }
    }

    pub fn offset(&self) -> Vec2 {
        self.track.offset
    }

    pub fn direction(&self) -> Option<Vec2> {
        self.track.direction
    }

    fn position(&self) -> Vec2 {
        self.track.anchor + self.track.offset
    }

    fn plan(&mut self) {
        let pace = self.travel.length();
        let recovery = -self.track.offset * 2.;
        self.preferred = if pace < 1. {
            recovery.clamp_length_max(self.radius * 6.)
        } else {
            self.travel + recovery.clamp_length_max((pace * 0.5).max(self.radius))
        };
        self.velocity = self.preferred;

        // A group can reach a stop a few strides late. Finish those strides
        // before treating this walker as a stationary neighbor.
        self.approach = if pace < 1. && self.track.offset.length() > self.radius {
            self.preferred
        } else {
            self.travel
        };
        self.speed = self.approach.length();
        let lag = -self.track.offset.dot(self.approach.normalize_or_zero());
        self.delay = smoothstep((lag / self.radius.max(0.1) - 1.) / 2.);
    }

    fn speed_limit(&self) -> f32 {
        // A little extra pace lets the walker regain distance after a turn.
        (self.speed * 1.08).max(self.radius)
    }

    fn keep_pace(&self, weight: f32) -> Vec2 {
        // Regain forward progress without canceling the sidestep that's
        // needed to get past a queue, especially along a wall.
        let forward = self.approach.normalize_or_zero();
        let lost = (self.preferred - self.velocity).dot(forward).max(0.);
        (self.velocity + forward * (lost * weight)).clamp_length_max(self.speed_limit())
    }

    fn steer(&mut self, dt: f32) {
        let limit = self.speed_limit();
        let wanted = self.keep_pace(self.delay) - self.travel;
        let response = 1. - (-dt * 14.).exp();
        let steering = if self.track.moving || self.travel.length_squared() < 1. {
            self.track.steering.lerp(wanted, response)
        } else {
            wanted
        };
        self.velocity = (self.travel + steering).clamp_length_max(limit);
    }

    fn step(&mut self, dt: f32, clip: &mut impl FnMut(Vec2, Vec2) -> Vec2) {
        let limit = self.speed_limit();
        // A scripted route can cross an impassable crowd. Prevent an
        // indefinitely stalled sprite when there is no clear passing side.
        let strain = smoothstep((self.track.offset.length() / self.radius.max(0.1) - 4.) / 1.8);
        let velocity = self.keep_pace(strain);
        let anchor = self.track.anchor + self.travel * dt;
        let offset = self.track.offset + (velocity - self.travel) * dt;
        let offset = if offset.length_squared() < 0.0001
            && velocity.distance_squared(self.travel) < 0.01
        {
            Vec2::ZERO
        } else {
            let goal = clip(anchor, offset);
            let step = (goal - self.track.offset + self.travel * dt).clamp_length_max(limit * dt);
            self.track.offset + step - self.travel * dt
        };
        let steering = if offset == Vec2::ZERO {
            Vec2::ZERO
        } else {
            (offset - self.track.offset) / dt
        };
        let moving = self.travel.length_squared() >= 1.;
        let direction = if moving && steering.length_squared() > 0.25 {
            let forward = self.travel.normalize();
            let turn = forward.angle_to((self.travel + steering).normalize_or(forward));
            Some(forward.rotate(Vec2::from_angle(turn.clamp(-0.75, 0.75))))
        } else {
            None
        };
        self.track = Track {
            anchor,
            offset,
            steering,
            direction,
            moving,
        };
    }
}

// Each pair contributes a limit on relative velocity. Repeated projections
// reconcile several neighbors without adding up a separate shove for each one.
struct Encounter {
    first: usize,
    second: usize,
    normal: Vec2,
    contact: Option<(Vec2, f32)>,
    share: f32,
}

impl Encounter {
    // Prefer the side that needs less steering (keep right in a tie).
    // A wall can rule out that side, or require one walker to do more
    // of the turning. A stationary neighbor doesn't need to sidestep.
    fn passing_side<K>(
        a: &Walker<K>,
        b: &Walker<K>,
        left: Vec2,
        miss: f32,
        share: &mut f32,
        clip: &mut impl FnMut(Vec2, Vec2) -> Vec2,
    ) -> f32 {
        let width = a.radius + b.radius;
        let mut side = if miss < 0. { -1. } else { 1. };
        if miss.abs() >= width {
            return side;
        }
        let mut free = |p: &Walker<K>, dir: Vec2| {
            if p.speed < 1. {
                return 0.;
            }
            clip(p.position(), dir * width).dot(dir).max(0.)
        };
        let mut room = |sign: f32| (free(a, -left * sign), free(b, left * sign));
        let (mut first, mut second) = room(side);
        if first + second + miss.abs() < width - 0.1 {
            let (other_a, other_b) = room(-side);
            if other_a + other_b - miss.abs() > first + second + miss.abs() {
                side = -side;
                (first, second) = (other_a, other_b);
            }
        }
        let needed = (width - side * miss).max(0.01);
        if first + second >= needed {
            *share = share.min(first / needed).max(1. - second / needed);
        }
        side
    }

    fn predict<K>(
        first: usize,
        second: usize,
        a: &Walker<K>,
        b: &Walker<K>,
        clip: &mut impl FnMut(Vec2, Vec2) -> Vec2,
    ) -> Option<Self> {
        let delta = b.position() - a.position();
        let width = a.radius + b.radius;
        let travel = a.approach - b.approach;
        let reach = width + travel.length() * 1.15;
        if delta.length_squared() > reach.max(width * 1.3).powi(2) {
            return None;
        }
        let distance = delta.length();
        let axis = delta.normalize_or(Vec2::Y);
        let speed = a.speed + b.speed;
        let mut share = if speed > 1. { a.speed / speed } else { 0.5 };
        let delay = a.delay.max(b.delay);
        // The extra clearance used for normal passes can collapse in a
        // queue. Keep enough room for the center of the sprite.
        let core = width * (0.88 - 0.17 * delay);
        let normal = if axis.dot(travel) > 0. {
            // A tangent to the other body's swept circle gives the smallest
            // turn that can pass it. Ease into the turn over the lookahead.
            let lead = smoothstep((reach - distance) / (reach - width).max(0.01) * 2.);
            // Leave a sideways component even when starting shoulder to shoulder.
            let sine = (width / distance.max(0.01) * lead).min(0.9);
            let left = travel.normalize().perp();
            let side = Self::passing_side(a, b, left, delta.dot(left), &mut share, clip);
            axis * sine + axis.perp() * (side * (1. - sine * sine).sqrt())
        } else {
            Vec2::ZERO
        };
        // At rest only the bodies need room. A close stop or a newly
        // visible sprite can settle gradually, without orbiting a neighbor.
        let contact = (distance <= width * 1.3).then_some((axis, (distance - core) * 8.));
        let yield_room = 0.14 * delay;
        let share = share.clamp(yield_room, 1. - yield_room);
        Some(Self {
            first,
            second,
            normal,
            contact,
            share,
        })
    }

    fn constrain<K>(&self, walkers: &mut [Walker<K>], normal: Vec2, max_closing: f32) {
        let relative = walkers[self.first].velocity - walkers[self.second].velocity;
        let correction = normal * (relative.dot(normal) - max_closing).max(0.);
        walkers[self.first].velocity -= correction * self.share;
        walkers[self.second].velocity += correction * (1. - self.share);
    }
}

impl<K: Copy + Eq + Hash> Crowd<K> {
    pub fn advance(
        &mut self,
        time: f32,
        walkers: &mut [Walker<K>],
        clip: impl FnMut(Vec2, Vec2) -> Vec2,
    ) {
        self.advance_with_filter(time, walkers, |_, _| true, clip);
    }

    pub fn advance_with_filter(
        &mut self,
        time: f32,
        walkers: &mut [Walker<K>],
        mut collides: impl FnMut(usize, usize) -> bool,
        mut clip: impl FnMut(Vec2, Vec2) -> Vec2,
    ) {
        let dt = time - self.time.replace(time).unwrap_or(time);
        if !(0. ..=0.25).contains(&dt) {
            self.tracks.clear();
        }
        for walker in walkers.iter_mut() {
            if let Some(&track) = self.tracks.get(&walker.id) {
                let movement = walker.anchor - track.anchor;
                // Discard history after a teleport or replacement in a roster slot.
                if movement.length() <= walker.radius + 240. * dt {
                    walker.track = track;
                    if dt > 0. {
                        walker.travel = movement / dt;
                    }
                }
            }
        }
        if dt > 0. && dt <= 0.25 {
            let steps = (dt * 30.).ceil() as usize;
            let mut encounters = Vec::new();
            for _ in 0..steps {
                encounters.clear();
                for walker in walkers.iter_mut() {
                    walker.plan();
                }
                for (i, a) in walkers.iter().enumerate() {
                    for (j, b) in walkers.iter().enumerate().skip(i + 1) {
                        if collides(i, j)
                            && let Some(pair) = Encounter::predict(i, j, a, b, &mut clip)
                        {
                            encounters.push(pair);
                        }
                    }
                }
                for _ in 0..4 {
                    for pair in &encounters {
                        pair.constrain(walkers, pair.normal, 0.);
                    }
                }
                for walker in walkers.iter_mut() {
                    walker.steer(dt / steps as f32);
                }
                for _ in 0..3 {
                    for pair in &encounters {
                        if let Some((axis, limit)) = pair.contact {
                            pair.constrain(walkers, axis, limit);
                        }
                    }
                }
                for walker in walkers.iter_mut() {
                    walker.step(dt / steps as f32, &mut clip);
                }
            }
        }
        self.tracks.clear();
        for walker in walkers {
            walker.track.anchor = walker.anchor;
            self.tracks.insert(walker.id, walker.track);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample<const N: usize>(crowd: &mut Crowd<usize>, time: f32, path: [Vec2; N]) -> [Vec2; N] {
        let mut walkers: [_; N] = std::array::from_fn(|i| Walker::new(i, path[i], 10.));
        crowd.advance(time, &mut walkers, |_, offset| offset);
        walkers.map(|walker| walker.position())
    }

    #[test]
    fn passing_starts_early_and_holds_a_single_side_at_walking_pace() {
        for hz in [20, 30, 60, 120] {
            for idle in [false, true] {
                let mut crowd = Crowd::default();
                let mut previous = None;
                for tick in -2 * hz..=4 * hz {
                    let t = tick as f32 / hz as f32;
                    let start = Vec2::Y * (52. * t);
                    let other = if idle { Vec2::ZERO } else { -start };
                    let [a, b] = sample(&mut crowd, t, [start, other]);
                    if idle {
                        assert_eq!(b, Vec2::ZERO);
                    }
                    if tick == -hz / 2 {
                        assert!(a.x > 2.);
                        assert_eq!(sample(&mut crowd, t, [start, other]), [a, b]);
                    }
                    if let Some(last) = previous {
                        let pace = a.distance(last) * hz as f32;
                        assert!((46. ..=56.2).contains(&pace), "{pace} at {t}s, {hz} Hz");
                    }
                    assert!(
                        a.distance(b) >= 17.5 && a.x >= -0.01,
                        "{a} vs {b} at {t}s, {hz} Hz"
                    );
                    if tick == 4 * hz {
                        assert!(a.distance(start) < 0.1);
                    }
                    previous = Some(a);
                }
            }
        }
    }

    #[test]
    fn several_simultaneous_passes_do_not_stack_into_a_burst_of_speed() {
        let mut crowd = Crowd::default();
        let mut previous: Option<[Vec2; 4]> = None;
        for tick in -90..=90 {
            let t = tick as f32 / 60.;
            let d = t * 52.;
            let positions = sample(
                &mut crowd,
                t,
                [
                    Vec2::Y * d,
                    -Vec2::Y * d,
                    Vec2::new(d, -6.),
                    Vec2::new(-d, 6.),
                ],
            );
            for (i, &point) in positions.iter().enumerate() {
                if let Some(last) = previous {
                    assert!(point.distance(last[i]) * 60. <= 56.2);
                }
                for &other in &positions[i + 1..] {
                    assert!(point.distance(other) >= 17.5);
                }
            }
            previous = Some(positions);
        }
    }

    #[test]
    fn close_neighbors_can_stand_still_then_pass_along_a_wall() {
        let mut crowd = Crowd::default();
        for tick in -30..=120 {
            let t = tick as f32 / 30.;
            let from = Vec2::Y * (t.max(0.) * 52. - 18.);
            let mut walkers = [Walker::new(0, from, 10.), Walker::new(1, Vec2::ZERO, 10.)];
            crowd.advance(t, &mut walkers, |pos, mut offset| {
                offset.x = offset.x.min(1. - pos.x);
                offset
            });
            let [a, b] = walkers.map(|walker| walker.position());
            if tick <= 0 {
                assert_eq!([a, b], [from, Vec2::ZERO]);
            }
            assert!(a.x <= 1. && a.distance(b) > 15.);
            if tick == 120 {
                assert!(a.y > 160.);
            }
        }
    }
}
