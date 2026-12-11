use bevy::{
    input::touch::{TouchInput, TouchPhase},
    prelude::*,
};

#[derive(Default)]
pub(super) struct MapTouch {
    contacts: Vec<(u64, Vec2)>,
    owned: bool,
    moved: bool,
    start: Vec2,
}

pub(super) enum Gesture {
    None,
    Tap(Vec2),
    Move { from: Vec2, to: Vec2, factor: f32 },
}

impl MapTouch {
    pub(super) fn moving(&self) -> bool {
        self.owned && self.moved && !self.contacts.is_empty()
    }

    pub(super) fn update(&mut self, touch: &TouchInput, over_ui: bool) -> Gesture {
        let point = touch.position;
        if touch.phase == TouchPhase::Started {
            if self.contacts.is_empty() {
                self.owned = !over_ui;
                self.moved = false;
                self.start = point;
            } else {
                self.moved = true;
                self.owned &= !over_ui;
            }
            self.contacts.push((touch.id, point));
            return Gesture::None;
        }
        let Some(index) = self.contacts.iter().position(|&(id, _)| id == touch.id) else {
            return Gesture::None;
        };
        if touch.phase != TouchPhase::Moved {
            let tapped = self.owned
                && !self.moved
                && !over_ui
                && touch.phase == TouchPhase::Ended
                && point.distance(self.start) < 8.;
            self.contacts.remove(index);
            return if tapped {
                Gesture::Tap(point)
            } else {
                Gesture::None
            };
        }
        let from = self.contacts[index].1;
        self.contacts[index].1 = point;
        if !self.owned {
            return Gesture::None;
        }
        match self.contacts.as_slice() {
            [_, other] if index == 0 => Self::pinch(from, point, other.1),
            [other, _] => Self::pinch(from, point, other.1),
            [_] if self.moved => Gesture::Move {
                from,
                to: point,
                factor: 1.,
            },
            [_] if point.distance(self.start) >= 8. => {
                self.moved = true;
                Gesture::Move {
                    from: self.start,
                    to: point,
                    factor: 1.,
                }
            }
            _ => Gesture::None,
        }
    }

    fn pinch(from: Vec2, to: Vec2, other: Vec2) -> Gesture {
        Gesture::Move {
            from: from.midpoint(other),
            to: to.midpoint(other),
            factor: from.distance(other).max(10.) / to.distance(other).max(10.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinch_and_ui_touches_do_not_place_items_on_release() {
        let mut map = MapTouch::default();
        let touch = |id, x, phase| TouchInput {
            id,
            phase,
            position: Vec2::new(x, 100.),
            window: Entity::PLACEHOLDER,
            force: None,
        };
        map.update(&touch(0, 100., TouchPhase::Started), true);
        assert!(matches!(
            map.update(&touch(0, 100., TouchPhase::Ended), false),
            Gesture::None
        ));
        map.update(&touch(0, 100., TouchPhase::Started), false);
        map.update(&touch(1, 150., TouchPhase::Started), false);
        let Gesture::Move { from, to, factor } =
            map.update(&touch(1, 200., TouchPhase::Moved), false)
        else {
            panic!("expected pinch")
        };
        assert_eq!((from.x, to.x, factor), (125., 150., 0.5));
        for (id, x) in [(0, 100.), (1, 200.)] {
            assert!(matches!(
                map.update(&touch(id, x, TouchPhase::Ended), false),
                Gesture::None
            ));
        }
        map.update(&touch(1, 200., TouchPhase::Started), false);
        assert!(matches!(
            map.update(&touch(1, 200., TouchPhase::Ended), false),
            Gesture::Tap(_)
        ));
    }
}
