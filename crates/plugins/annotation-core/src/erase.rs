//! The ink eraser's cut: which part of an ink path an eraser sweep removes.
//!
//! The cut works on a path's stored points, not on the cubics drawn through
//! them: the curves stay within `INK_CURVE_TOLERANCE` of the points
//! (`ink_curves.rs`), and what is left is written back as points. A point is
//! erased when it lies within `reach` of the eraser's swept segment, the
//! capsule around it; a path's segment that crosses the capsule's edge is
//! cut at the crossing, so the piece left ends exactly at the edge.

use crate::rect::{rect_center, union_rect};
use crate::shapes::points::{drawn_point_of, upright_point_of};
use crate::types::{InkShape, Point, Shape};

/// A piece shorter than this, in points, is dropped, so a cut never leaves a stray dot.
pub const ERASE_MIN_PIECE: f64 = 0.5;

/// The pieces of `path` left after an eraser sweeps from `from` to `to`,
/// erasing everything within `reach` of that segment. `None` when nothing
/// of the path is within reach, so the caller keeps the path as it is; the
/// pieces may be none. A `reach` that is not a positive finite number erases nothing.
pub fn erase_path(path: &[Point], from: Point, to: Point, reach: f64) -> Option<Vec<Vec<Point>>> {
    if !(reach.is_finite() && reach > 0.0) || path.is_empty() {
        return None;
    }
    if path.len() == 1 {
        let inside = capsule_interval(path[0], path[0], from, to, reach).is_some();
        return inside.then(Vec::new);
    }
    let mut hit = false;
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    let mut current: Vec<Point> = Vec::new();
    let mut open = false;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        match capsule_interval(a, b, from, to, reach) {
            None => {
                if !open {
                    current = vec![a];
                    open = true;
                }
                current.push(b);
            }
            Some((t0, t1)) => {
                hit = true;
                if t0 > 0.0 {
                    if !open {
                        current = vec![a];
                    }
                    current.push(lerp(a, b, t0));
                    pieces.push(std::mem::take(&mut current));
                } else if open {
                    pieces.push(std::mem::take(&mut current));
                }
                open = t1 < 1.0;
                if open {
                    current = vec![lerp(a, b, t1), b];
                }
            }
        }
    }
    if !hit {
        return None;
    }
    if open {
        pieces.push(current);
    }
    pieces.retain(|piece| piece_length(piece) >= ERASE_MIN_PIECE);
    Some(pieces)
}

/// The ink shape whose paths draw at `drawn`, its `rotation` kept.
pub fn ink_with_drawn_paths(shape: &InkShape, drawn: Vec<Vec<Point>>) -> InkShape {
    let rotation = shape.rotation;
    if rotation == 0.0 || rotation.is_nan() || drawn.iter().all(Vec::is_empty) {
        return InkShape { ink_list: drawn, ..shape.clone() };
    }
    let old = Shape::Ink(shape.clone());
    let upright: Vec<Vec<Point>> = drawn
        .into_iter()
        .map(|path| path.into_iter().map(|p| upright_point_of(&old, p)).collect())
        .collect();
    // The turn pivots on the middle of the upright points, which moves from
    // `c` to `c'` when points go; shifting by `(R - I)(c' - c)`, which is
    // `R_c(c') - c'`, puts every point back where the old turn drew it.
    let middle = rect_center(union_rect(&upright.concat()));
    let turned = drawn_point_of(&old, middle);
    let (dx, dy) = (turned.x - middle.x, turned.y - middle.y);
    let ink_list = upright
        .into_iter()
        .map(|path| path.into_iter().map(|p| Point { x: p.x + dx, y: p.y + dy }).collect())
        .collect();
    InkShape { ink_list, ..shape.clone() }
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    Point { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }
}

fn piece_length(piece: &[Point]) -> f64 {
    piece.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum()
}

/// The part `[t0, t1]` of the segment `a`-`b` (at `a + t (b - a)`, `t` in
/// `[0, 1]`) within `reach` of the segment `from`-`to`, or `None` when no
/// part is. The capsule is convex, so the part is one interval: the union
/// of the parts inside the two end discs and inside the band between them.
fn capsule_interval(a: Point, b: Point, from: Point, to: Point, reach: f64) -> Option<(f64, f64)> {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut take = |part: Option<(f64, f64)>| {
        if let Some((t0, t1)) = part {
            let (t0, t1) = (t0.max(0.0), t1.min(1.0));
            if t0 <= t1 {
                lo = lo.min(t0);
                hi = hi.max(t1);
            }
        }
    };
    take(disc_interval(a, b, from, reach));
    if to != from {
        take(disc_interval(a, b, to, reach));
        take(band_interval(a, b, from, to, reach));
    }
    (lo <= hi).then_some((lo, hi))
}

/// The `t` where `a + t (b - a)` is within `reach` of `center`.
fn disc_interval(a: Point, b: Point, center: Point, reach: f64) -> Option<(f64, f64)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (fx, fy) = (a.x - center.x, a.y - center.y);
    let qa = dx * dx + dy * dy;
    let qb = 2.0 * (dx * fx + dy * fy);
    let qc = fx * fx + fy * fy - reach * reach;
    if qa == 0.0 {
        return (qc <= 0.0).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let disc = qb * qb - 4.0 * qa * qc;
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    Some(((-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)))
}

/// The `t` where `a + t (b - a)` lies in the band of half-width `reach`
/// about the segment `from`-`to`, between the lines square to it at its ends.
fn band_interval(a: Point, b: Point, from: Point, to: Point, reach: f64) -> Option<(f64, f64)> {
    let length = (to.x - from.x).hypot(to.y - from.y);
    let (ux, uy) = ((to.x - from.x) / length, (to.y - from.y) / length);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (fx, fy) = (a.x - from.x, a.y - from.y);
    let mut lo = f64::NEG_INFINITY;
    let mut hi = f64::INFINITY;
    // Along the sweep, `0 <= f·u + t d·u <= length`; across it, `|f×u + t d×u| <= reach`.
    for (start, rate, min, max) in [
        (fx * ux + fy * uy, dx * ux + dy * uy, 0.0, length),
        (fx * uy - fy * ux, dx * uy - dy * ux, -reach, reach),
    ] {
        if rate == 0.0 {
            if start < min || start > max {
                return None;
            }
            continue;
        }
        let (t0, t1) = ((min - start) / rate, (max - start) / rate);
        let (t0, t1) = if t0 <= t1 { (t0, t1) } else { (t1, t0) };
        lo = lo.max(t0);
        hi = hi.min(t1);
    }
    (lo <= hi).then_some((lo, hi))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::points::drawn_strokes_of;
    use crate::types::{InkShape, Point, Shape};

    fn p(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    /// The pieces equal `expected` point by point, within rounding.
    fn assert_pieces(actual: &[Vec<Point>], expected: &[Vec<Point>]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
        for (a, e) in actual.iter().zip(expected) {
            assert_eq!(a.len(), e.len(), "{actual:?} vs {expected:?}");
            for (a, e) in a.iter().zip(e) {
                assert!(
                    (a.x - e.x).abs() < 1e-9 && (a.y - e.y).abs() < 1e-9,
                    "{actual:?} vs {expected:?}"
                );
            }
        }
    }

    fn line() -> Vec<Point> {
        vec![p(0.0, 0.0), p(100.0, 0.0)]
    }

    #[test]
    fn the_eraser_missing_a_path_leaves_it() {
        assert_eq!(erase_path(&line(), p(50.0, 30.0), p(60.0, 30.0), 10.0), None);
    }

    #[test]
    fn crossing_the_middle_splits_a_path_in_two() {
        let pieces = erase_path(&line(), p(50.0, -20.0), p(50.0, 20.0), 5.0).unwrap();
        assert_pieces(
            &pieces,
            &[vec![p(0.0, 0.0), p(45.0, 0.0)], vec![p(55.0, 0.0), p(100.0, 0.0)]],
        );
    }

    #[test]
    fn a_cut_keeps_every_point_outside_it() {
        let path = vec![p(0.0, 0.0), p(20.0, 0.0), p(40.0, 0.0), p(60.0, 0.0), p(80.0, 0.0)];
        let pieces = erase_path(&path, p(40.0, -20.0), p(40.0, 20.0), 5.0).unwrap();
        assert_pieces(
            &pieces,
            &[
                vec![p(0.0, 0.0), p(20.0, 0.0), p(35.0, 0.0)],
                vec![p(45.0, 0.0), p(60.0, 0.0), p(80.0, 0.0)],
            ],
        );
    }

    #[test]
    fn erasing_an_end_shortens_the_path() {
        let pieces = erase_path(&line(), p(0.0, -20.0), p(0.0, 20.0), 5.0).unwrap();
        assert_pieces(&pieces, &[vec![p(5.0, 0.0), p(100.0, 0.0)]]);
    }

    #[test]
    fn sweeping_along_a_path_removes_the_length_swept() {
        let pieces = erase_path(&line(), p(30.0, 0.0), p(70.0, 0.0), 5.0).unwrap();
        assert_pieces(
            &pieces,
            &[vec![p(0.0, 0.0), p(25.0, 0.0)], vec![p(75.0, 0.0), p(100.0, 0.0)]],
        );
    }

    #[test]
    fn a_tap_erases_a_disc() {
        let pieces = erase_path(&line(), p(50.0, 0.0), p(50.0, 0.0), 5.0).unwrap();
        assert_pieces(
            &pieces,
            &[vec![p(0.0, 0.0), p(45.0, 0.0)], vec![p(55.0, 0.0), p(100.0, 0.0)]],
        );
    }

    #[test]
    fn a_path_inside_the_eraser_is_gone() {
        let path = vec![p(0.0, 0.0), p(4.0, 0.0)];
        assert_eq!(erase_path(&path, p(2.0, 0.0), p(2.0, 0.0), 5.0), Some(Vec::new()));
    }

    #[test]
    fn a_sliver_left_by_a_cut_is_dropped() {
        let path = vec![p(0.0, 0.0), p(10.0, 0.0)];
        assert_eq!(erase_path(&path, p(5.0, 0.0), p(5.0, 0.0), 4.8), Some(Vec::new()));
    }

    #[test]
    fn a_dot_under_the_eraser_goes_and_one_beside_it_stays() {
        let dot = vec![p(10.0, 10.0)];
        assert_eq!(erase_path(&dot, p(12.0, 10.0), p(12.0, 10.0), 3.0), Some(Vec::new()));
        assert_eq!(erase_path(&dot, p(20.0, 10.0), p(20.0, 10.0), 3.0), None);
    }

    #[test]
    fn a_bad_reach_erases_nothing() {
        for reach in [0.0, -1.0, f64::NAN] {
            assert_eq!(erase_path(&line(), p(50.0, -20.0), p(50.0, 20.0), reach), None);
        }
    }

    #[test]
    fn a_turned_ink_keeps_its_pieces_where_they_are_drawn() {
        let shape = InkShape {
            ink_list: vec![vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 50.0)]],
            rotation: 30.0,
            drawing: None,
            order: Default::default(),
        };
        let drawn = drawn_strokes_of(&Shape::Ink(shape.clone()));
        let at = drawn[0][0];
        let pieces = erase_path(&drawn[0], at, at, 20.0).unwrap();
        assert_eq!(pieces.len(), 1);
        let next = ink_with_drawn_paths(&shape, pieces.clone());
        assert_eq!(next.rotation, 30.0);
        assert_pieces(&drawn_strokes_of(&Shape::Ink(next)), &pieces);
    }
}
