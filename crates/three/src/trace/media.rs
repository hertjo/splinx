//! Nested see-through bodies (Schmidt and Budge, "Simple Nested Dielectrics in Ray Traced Images", 2002): water in a
//! glass, ice in water. Each see-through material has a priority (glass over jelly over water). A path keeps the
//! bodies it is inside; where bodies overlap, the one of highest priority fills the overlap, so a lower one's
//! surface inside it is no surface at all (the ray passes on, noting it went in or out). A real surface bends light
//! by the ratio of the indices on its two sides: water meeting glass is a 1.5 → 1.333 interface, with no air
//! between. Modellers let the water overlap the glass wall a little, and the glass wins there.

use crate::{Material, MaterialKind};

/// At most this many bodies inside one another.
const DEPTH: usize = 8;

/// A see-through material's priority where bodies overlap (higher wins), or 0 for an opaque one.
pub(crate) fn priority(m: &Material) -> u8 {
    match m.kind {
        MaterialKind::Glass => 3,
        MaterialKind::Jelly => 2,
        MaterialKind::Water => 1,
        _ => 0,
    }
}

/// The bodies a path is inside: (solid, priority), in the order it went in.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Media {
    inside: [(u32, u8); DEPTH],
    len: usize,
}

impl Media {
    /// The body that fills where the path is now: the highest priority (the latest of equals), if any.
    pub fn top(&self) -> Option<usize> {
        self.inside[..self.len].iter().enumerate().max_by_key(|(i, (_, p))| (*p, *i)).map(|(_, (s, _))| *s as usize)
    }

    fn top_priority(&self) -> u8 {
        self.inside[..self.len].iter().map(|(_, p)| *p).max().unwrap_or(0)
    }

    pub fn contains(&self, solid: usize) -> bool {
        self.inside[..self.len].iter().any(|(s, _)| *s as usize == solid)
    }

    pub fn enter(&mut self, solid: usize, priority: u8) {
        if self.len < DEPTH && !self.contains(solid) {
            self.inside[self.len] = (solid as u32, priority);
            self.len += 1;
        }
    }

    pub fn leave(&mut self, solid: usize) {
        if let Some(i) = self.inside[..self.len].iter().position(|(s, _)| *s as usize == solid) {
            self.inside.copy_within(i + 1..self.len, i);
            self.len -= 1;
        }
    }

    /// Is a surface of `solid` (priority `p`), met going in (`entering`) or out, a real interface? Not when a body
    /// of higher priority fills that place.
    pub fn is_interface(&self, solid: usize, p: u8, entering: bool) -> bool {
        if entering {
            return self.top_priority() <= p;
        }
        // leaving: real unless another body we are in outranks this one
        !self.inside[..self.len].iter().any(|(s, q)| *s as usize != solid && *q > p)
    }

    /// The body on the far side of a surface of `solid` crossed going in or out: what fills that side.
    pub fn beyond(&self, solid: usize, priority: u8, entering: bool) -> Option<usize> {
        let mut m = *self;
        if entering {
            m.enter(solid, priority);
        } else {
            m.leave(solid);
        }
        m.top()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_inside_glass_meets_the_glass_not_air() {
        let (glass, water) = (0, 1);
        let mut m = Media::default();
        // into the glass wall from the air: a real surface
        assert!(m.is_interface(glass, 3, true));
        m.enter(glass, 3);
        // the water's surface, overlapping the wall: inside the glass, no surface
        assert!(!m.is_interface(water, 1, true));
        m.enter(water, 1);
        assert_eq!(m.top(), Some(glass));
        // out of the glass's inner wall: a real surface, into the water
        assert!(m.is_interface(glass, 3, false));
        assert_eq!(m.beyond(glass, 3, false), Some(water));
        m.leave(glass);
        assert_eq!(m.top(), Some(water));
    }
}
