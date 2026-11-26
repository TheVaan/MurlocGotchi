//! Tap/swipe detection from a stream of touch samples.
use crate::cst9217::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Tap(Point),
    SwipeLeft,
    SwipeRight,
    SwipeUp,
    SwipeDown,
}

#[derive(Default)]
pub struct GestureDetector {
    start: Option<Point>,
    last: Option<Point>,
}

impl GestureDetector {
    pub const SWIPE_MIN_PX: i32 = 60;

    pub const fn new() -> Self {
        Self { start: None, last: None }
    }

    /// Feed `Some(point)` while touched and `None` once released.
    pub fn update(&mut self, p: Option<Point>) -> Option<Gesture> {
        match p {
            Some(p) => {
                if self.start.is_none() {
                    self.start = Some(p);
                }
                self.last = Some(p);
                None
            }
            None => {
                let (s, l) = (self.start.take()?, self.last.take()?);
                let (dx, dy) = (l.x as i32 - s.x as i32, l.y as i32 - s.y as i32);
                if dx.abs().max(dy.abs()) < Self::SWIPE_MIN_PX {
                    Some(Gesture::Tap(l))
                } else if dx.abs() >= dy.abs() {
                    Some(if dx > 0 { Gesture::SwipeRight } else { Gesture::SwipeLeft })
                } else {
                    Some(if dy > 0 { Gesture::SwipeDown } else { Gesture::SwipeUp })
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(x: u16, y: u16) -> Option<Point> {
        Some(Point { x, y })
    }

    #[test]
    fn tap() {
        let mut d = GestureDetector::new();
        d.update(p(100, 100));
        d.update(p(103, 101));
        assert_eq!(d.update(None), Some(Gesture::Tap(Point { x: 103, y: 101 })));
    }

    #[test]
    fn swipes() {
        let mut d = GestureDetector::new();
        d.update(p(300, 200));
        d.update(p(100, 210));
        assert_eq!(d.update(None), Some(Gesture::SwipeLeft));
        d.update(p(200, 100));
        d.update(p(210, 350));
        assert_eq!(d.update(None), Some(Gesture::SwipeDown));
    }
}
