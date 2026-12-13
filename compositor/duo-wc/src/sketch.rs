//! Ink on a picture (pure): the strokes of a screenshot being drawn on ([`crate::annotate`]), what
//! the eraser and the lasso do to them, undo, and their pixels.
//!
//! A line is drawn as Folio's Journal draws it (duofolio/strokes.py and inkdraw.py): a smooth
//! curve from midpoint to midpoint, as wide as the pressure says. Everything is in the picture's
//! pixels; the ink is premultiplied RGBA, drawn piece by piece as the pen goes, so a frame
//! changes only what the pen just passed.

use resvg::tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Stroke as Line,
    Transform,
};

use crate::pentool::Kind;

/// A line is never thinner than this (px).
const THINNEST: f32 = 1.2;
/// A stroke is the lasso's with this share of its points inside the loop (as the Journal's).
const LASSO_SHARE: f32 = 0.6;
/// A loop smaller than this means nothing (px squared).
const SMALLEST_LOOP: f32 = 400.0;

/// A point: x, y (px), the pressure (0..1).
pub type Spot = (f32, f32, f32);

/// One stroke.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub kind: Kind,
    pub rgb: [u8; 3],
    /// How wide (px), before the pressure.
    pub width: f32,
    pub points: Vec<Spot>,
}

/// A part of the picture: whole pixels, the right and lower ends not in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Area {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Area {
    pub fn of_size((w, h): (i32, i32)) -> Area {
        Area { x0: 0, y0: 0, x1: w, y1: h }
    }

    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub fn w(&self) -> i32 {
        (self.x1 - self.x0).max(0)
    }

    pub fn h(&self) -> i32 {
        (self.y1 - self.y0).max(0)
    }

    /// Both (an empty one adds nothing).
    pub fn and(self, o: Area) -> Area {
        match (self.is_empty(), o.is_empty()) {
            (true, _) => o,
            (_, true) => self,
            _ => Area {
                x0: self.x0.min(o.x0),
                y0: self.y0.min(o.y0),
                x1: self.x1.max(o.x1),
                y1: self.y1.max(o.y1),
            },
        }
    }

    /// What of it is in a picture of `size`.
    pub fn within(self, (w, h): (i32, i32)) -> Area {
        Area { x0: self.x0.max(0), y0: self.y0.max(0), x1: self.x1.min(w), y1: self.y1.min(h) }
    }

    pub fn touches(&self, o: &Area) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }

    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x0 as f32 && x < self.x1 as f32 && y >= self.y0 as f32 && y < self.y1 as f32
    }

    /// Round `points`, `by` px on every side.
    fn round(points: impl Iterator<Item = (f32, f32)>, by: f32) -> Area {
        let mut out: Option<(f32, f32, f32, f32)> = None;
        for (x, y) in points {
            out = Some(match out {
                None => (x, y, x, y),
                Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
            });
        }
        out.map_or(Area::default(), |(a, b, c, d)| Area {
            x0: (a - by).floor() as i32,
            y0: (b - by).floor() as i32,
            x1: (c + by).ceil() as i32,
            y1: (d + by).ceil() as i32,
        })
    }
}

impl Stroke {
    /// How wide its line is at `pressure`.
    fn at(&self, pressure: f32) -> f32 {
        (self.width * self.kind.swells(pressure as f64) as f32).max(THINNEST)
    }

    /// Where it is, all its width.
    pub fn area(&self) -> Area {
        let widest = self.points.iter().map(|p| self.at(p.2)).fold(self.at(0.5), f32::max);
        Area::round(self.points.iter().map(|p| (p.0, p.1)), widest / 2.0 + 2.0)
    }

    /// How many pieces its line has ([`Stroke::piece`]).
    pub fn pieces(&self) -> usize {
        if self.points.len() < 2 {
            0
        } else {
            self.points.len()
        }
    }

    /// Piece `i`: from, the point that pulls it, to, the pressure. The last one ends at the last
    /// point and changes with the next; the others stay as they are.
    fn piece(&self, i: usize) -> Option<[f32; 7]> {
        let p = &self.points;
        let n = self.pieces();
        if i >= n {
            return None;
        }
        let mid = |a: Spot, b: Spot| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        Some(if i == 0 {
            let to = mid(p[0], p[1]);
            [p[0].0, p[0].1, p[0].0, p[0].1, to.0, to.1, (p[0].2 + p[1].2) / 2.0]
        } else if i == n - 1 {
            let (a, b) = (p[n - 2], p[n - 1]);
            let from = mid(a, b);
            [from.0, from.1, from.0, from.1, b.0, b.1, (a.2 + b.2) / 2.0]
        } else {
            let (a, b, c) = (p[i - 1], p[i], p[i + 1]);
            let (from, to) = (mid(a, b), mid(b, c));
            [from.0, from.1, b.0, b.1, to.0, to.1, (a.2 + 2.0 * b.2 + c.2) / 4.0]
        })
    }

    fn paint(&self) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color_rgba8(self.rgb[0], self.rgb[1], self.rgb[2], 255);
        paint.anti_alias = true;
        paint
    }

    /// Draw pieces `from`..`to` into `on`, whose top left is at `origin`; -> where that was (in
    /// the picture's pixels). Solid: how much it covers is for who lays it on the rest ([`lay`]).
    fn draw(&self, on: &mut PixmapMut, origin: (i32, i32), from: usize, to: usize) -> Area {
        let shift = Transform::from_translate(-origin.0 as f32, -origin.1 as f32);
        let paint = self.paint();
        if let [(x, y, _)] = self.points[..] {
            // a tap: a disc
            let r = (self.width.max(THINNEST) * self.kind.tap() as f32).max(1.0);
            if let Some(dot) = PathBuilder::from_circle(x, y, r) {
                on.fill_path(&dot, &paint, FillRule::Winding, shift, None);
            }
            return Area::round([(x, y)].into_iter(), r + 2.0);
        }
        let mut where_ = Area::default();
        for i in from..to {
            let Some([ax, ay, cx, cy, bx, by, p]) = self.piece(i) else {
                break;
            };
            let width = self.at(p);
            let mut path = PathBuilder::new();
            path.move_to(ax, ay);
            path.quad_to(cx, cy, bx, by);
            let line =
                Line { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Line::default() };
            if let Some(path) = path.finish() {
                on.stroke_path(&path, &paint, &line, shift, None);
            }
            let ends = [(ax, ay), (cx, cy), (bx, by)];
            where_ = where_.and(Area::round(ends.into_iter(), width / 2.0 + 2.0));
        }
        where_
    }

    /// Draw pieces `from`..`to` straight into a picture's ink; -> what changed.
    pub fn draw_into(&self, ink: &mut [u8], size: (i32, i32), from: usize, to: usize) -> Area {
        let Some(mut on) = PixmapMut::from_bytes(ink, size.0.max(0) as u32, size.1.max(0) as u32) else {
            return Area::default();
        };
        self.draw(&mut on, (0, 0), from, to).within(size)
    }

    /// Whether it passes within `reach` of (`x`, `y`).
    pub fn near(&self, x: f32, y: f32, reach: f32) -> bool {
        let reach = reach + self.width / 2.0;
        if let [(a, b, _)] = self.points[..] {
            return (x - a).hypot(y - b) <= reach;
        }
        self.points.windows(2).any(|w| {
            let ((ax, ay, _), (bx, by, _)) = (w[0], w[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 { (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            (x - ax - t * dx).hypot(y - ay - t * dy) <= reach
        })
    }
}

/// Make `area` of a picture's ink empty.
pub fn wipe(ink: &mut [u8], size: (i32, i32), area: Area) -> Area {
    let a = area.within(size);
    if a.is_empty() {
        return Area::default();
    }
    for y in a.y0..a.y1 {
        let row = (y * size.0 + a.x0) as usize * 4;
        ink[row..row + a.w() as usize * 4].fill(0);
    }
    a
}

/// Lay `stroke` on what is in `area` of a picture's ink, as much as its kind covers.
pub fn lay(ink: &mut [u8], size: (i32, i32), area: Area, stroke: &Stroke) -> Area {
    let (a, s) = (area.within(size), stroke.area().within(size));
    if a.is_empty() || !a.touches(&s) {
        return Area::default();
    }
    let a = Area { x0: a.x0.max(s.x0), y0: a.y0.max(s.y0), x1: a.x1.min(s.x1), y1: a.y1.min(s.y1) };
    let Some(mut solid) = Pixmap::new(a.w() as u32, a.h() as u32) else {
        return Area::default();
    };
    stroke.draw(&mut solid.as_mut(), (a.x0, a.y0), 0, stroke.pieces());
    let Some(mut on) = PixmapMut::from_bytes(ink, size.0 as u32, size.1 as u32) else {
        return Area::default();
    };
    let how = PixmapPaint { opacity: stroke.kind.covers(), ..PixmapPaint::default() };
    on.draw_pixmap(a.x0, a.y0, solid.as_ref(), &how, Transform::identity(), None);
    a
}

/// Draw `area` of a picture's ink anew from `strokes`.
pub fn redraw<'a>(
    ink: &mut [u8],
    size: (i32, i32),
    area: Area,
    strokes: impl Iterator<Item = &'a Stroke>,
) -> Area {
    let a = wipe(ink, size, area);
    for s in strokes {
        lay(ink, size, a, s);
    }
    a
}

/// `ink` (premultiplied RGBA) on `picture` (RGBA, opaque), into it.
pub fn flatten(picture: &mut [u8], ink: &[u8]) {
    for (under, over) in picture.chunks_exact_mut(4).zip(ink.chunks_exact(4)) {
        if over[3] == 0 {
            continue;
        }
        let left = 255 - over[3] as u32;
        for c in 0..3 {
            under[c] = (over[c] as u32 + (under[c] as u32 * left + 127) / 255).min(255) as u8;
        }
        under[3] = 255;
    }
}

fn inside(x: f32, y: f32, polygon: &[(f32, f32)]) -> bool {
    let mut odd = false;
    for (i, &(ax, ay)) in polygon.iter().enumerate() {
        let (bx, by) = polygon[(i + 1) % polygon.len()];
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
            odd = !odd;
        }
    }
    odd
}

/// What was done, for undo.
#[derive(Debug, Clone)]
enum Did {
    Drew,
    /// Rubbed out, in the order they went, each with the place it had then.
    Erased(Vec<(usize, Stroke)>),
    Moved(Vec<usize>, (f32, f32)),
}

/// The strokes on a picture.
#[derive(Debug, Clone, Default)]
pub struct Sketch {
    pub strokes: Vec<Stroke>,
    did: Vec<Did>,
    /// The eraser's work since it came down.
    rubbed: Vec<(usize, Stroke)>,
    /// The lasso's.
    pub chosen: Vec<usize>,
}

impl Sketch {
    pub fn add(&mut self, stroke: Stroke) {
        self.chosen.clear();
        self.strokes.push(stroke);
        self.did.push(Did::Drew);
    }

    /// Rub out what is within `reach` of (`x`, `y`); -> where something went.
    pub fn erase_at(&mut self, x: f32, y: f32, reach: f32) -> Area {
        let mut gone = Area::default();
        for i in (0..self.strokes.len()).rev() {
            if self.strokes[i].near(x, y, reach) {
                let stroke = self.strokes.remove(i);
                gone = gone.and(stroke.area());
                self.rubbed.push((i, stroke));
            }
        }
        if !gone.is_empty() {
            self.chosen.clear();
        }
        gone
    }

    /// The eraser lifted: what it did since it came down is one thing to undo.
    pub fn erase_end(&mut self) {
        if !self.rubbed.is_empty() {
            self.did.push(Did::Erased(std::mem::take(&mut self.rubbed)));
        }
    }

    /// Take the strokes inside the loop.
    pub fn choose(&mut self, polygon: &[(f32, f32)]) {
        self.chosen.clear();
        let turn = |i: usize| {
            let ((ax, ay), (bx, by)) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            ax * by - bx * ay
        };
        if polygon.len() < 3 || (0..polygon.len()).map(turn).sum::<f32>().abs() / 2.0 < SMALLEST_LOOP {
            return;
        }
        for (i, s) in self.strokes.iter().enumerate() {
            let within = s.points.iter().filter(|p| inside(p.0, p.1, polygon)).count();
            if within as f32 >= LASSO_SHARE * s.points.len() as f32 {
                self.chosen.push(i);
            }
        }
    }

    /// Where the chosen strokes are.
    pub fn chosen_area(&self) -> Area {
        self.chosen.iter().filter_map(|&i| self.strokes.get(i)).fold(Area::default(), |a, s| a.and(s.area()))
    }

    /// Move the chosen strokes; -> everything that changed.
    pub fn shift(&mut self, dx: f32, dy: f32) -> Area {
        if self.chosen.is_empty() || (dx == 0.0 && dy == 0.0) {
            return Area::default();
        }
        let before = self.chosen_area();
        let which = self.chosen.clone();
        self.push_by(&which, dx, dy);
        self.did.push(Did::Moved(which, (dx, dy)));
        before.and(self.chosen_area())
    }

    fn push_by(&mut self, which: &[usize], dx: f32, dy: f32) {
        for &i in which {
            if let Some(s) = self.strokes.get_mut(i) {
                for p in &mut s.points {
                    p.0 += dx;
                    p.1 += dy;
                }
            }
        }
    }

    /// Whether there is something to undo.
    pub fn can_undo(&self) -> bool {
        !self.did.is_empty()
    }

    /// Undo the last thing; -> where the ink changed.
    pub fn undo(&mut self) -> Option<Area> {
        self.chosen.clear();
        Some(match self.did.pop()? {
            Did::Drew => self.strokes.pop().map_or(Area::default(), |s| s.area()),
            Did::Erased(gone) => {
                let mut back = Area::default();
                for (i, s) in gone.into_iter().rev() {
                    back = back.and(s.area());
                    self.strokes.insert(i.min(self.strokes.len()), s);
                }
                back
            }
            Did::Moved(which, (dx, dy)) => {
                let area = |s: &Sketch| {
                    which
                        .iter()
                        .filter_map(|&i| s.strokes.get(i))
                        .fold(Area::default(), |a, s| a.and(s.area()))
                };
                let before = area(self);
                self.push_by(&which, -dx, -dy);
                before.and(area(self))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (120, 90);

    fn line(kind: Kind, rgb: [u8; 3], from: (f32, f32), to: (f32, f32)) -> Stroke {
        let points = (0..=10)
            .map(|i| {
                let t = i as f32 / 10.0;
                (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t, 0.5)
            })
            .collect();
        Stroke { kind, rgb, width: 6.0, points }
    }

    fn blank() -> Vec<u8> {
        vec![0; (SIZE.0 * SIZE.1 * 4) as usize]
    }

    fn px(ink: &[u8], x: i32, y: i32) -> [u8; 4] {
        let i = ((y * SIZE.0 + x) * 4) as usize;
        [ink[i], ink[i + 1], ink[i + 2], ink[i + 3]]
    }

    fn all(sketch: &Sketch) -> Vec<u8> {
        let mut ink = blank();
        redraw(&mut ink, SIZE, Area::of_size(SIZE), sketch.strokes.iter());
        ink
    }

    #[test]
    fn a_line_is_where_the_pen_went_in_its_colour() {
        let s = line(Kind::Pen, [200, 30, 40], (20.0, 40.0), (100.0, 40.0));
        let mut ink = blank();
        let a = s.draw_into(&mut ink, SIZE, 0, s.pieces());
        assert_eq!(px(&ink, 60, 40), [200, 30, 40, 255]);
        assert_eq!(px(&ink, 60, 60), [0; 4]);
        assert!(a.has(60.0, 40.0) && a.has(21.0, 40.0) && !a.has(60.0, 70.0));
        // nothing is drawn outside the part said to have changed
        for y in 0..SIZE.1 {
            for x in 0..SIZE.0 {
                assert!(px(&ink, x, y)[3] == 0 || a.has(x as f32, y as f32), "{x} {y}");
            }
        }
    }

    #[test]
    fn piece_by_piece_is_the_same_line() {
        let s = line(Kind::Pencil, [0, 0, 0], (10.0, 10.0), (100.0, 80.0));
        let (mut whole, mut parts) = (blank(), blank());
        s.draw_into(&mut whole, SIZE, 0, s.pieces());
        // as the pen goes: every piece but the last is final once the next point is there
        let mut drawn = 0;
        for n in 2..=s.points.len() {
            let so_far = Stroke { points: s.points[..n].to_vec(), ..s.clone() };
            so_far.draw_into(&mut parts, SIZE, drawn, so_far.pieces() - 1);
            drawn = so_far.pieces() - 1;
        }
        s.draw_into(&mut parts, SIZE, drawn, s.pieces());
        assert_eq!(whole, parts);
    }

    #[test]
    fn a_tap_is_a_dot() {
        let s =
            Stroke { points: vec![(50.0, 50.0, 0.4)], ..line(Kind::Pen, [9, 9, 9], (0.0, 0.0), (1.0, 1.0)) };
        let mut ink = blank();
        lay(&mut ink, SIZE, s.area(), &s);
        assert_eq!(px(&ink, 50, 50), [9, 9, 9, 255]);
        assert_eq!(px(&ink, 60, 50)[3], 0);
    }

    #[test]
    fn a_marker_lets_what_is_under_it_through_evenly() {
        let s = line(Kind::Marker, [255, 220, 0], (20.0, 40.0), (100.0, 40.0));
        let mut ink = blank();
        lay(&mut ink, SIZE, s.area(), &s);
        let a = px(&ink, 60, 40)[3];
        assert!((90..110).contains(&a), "{a}");
        for x in 30..90 {
            assert_eq!(px(&ink, x, 40)[3], a, "no darker where two pieces meet");
        }
        let mut page = vec![255u8; ink.len()];
        flatten(&mut page, &ink);
        let [r, g, b, alpha] = px(&page, 60, 40);
        assert!(r == 255 && g > 220 && b > 120 && b < 190 && alpha == 255, "{r} {g} {b}");
    }

    #[test]
    fn undo_takes_back_one_thing_at_a_time() {
        let mut s = Sketch::default();
        assert!(!s.can_undo() && s.undo().is_none());
        s.add(line(Kind::Pen, [1, 2, 3], (10.0, 10.0), (110.0, 10.0)));
        let one = all(&s);
        s.add(line(Kind::Pen, [1, 2, 3], (10.0, 40.0), (110.0, 40.0)));
        let two = all(&s);
        s.add(line(Kind::Pen, [1, 2, 3], (10.0, 70.0), (110.0, 70.0)));
        let three = all(&s);
        // the eraser across all of them, one touch
        let mut gone = Area::default();
        for y in 0..90 {
            gone = gone.and(s.erase_at(60.0, y as f32, 3.0));
        }
        s.erase_end();
        assert!(s.strokes.is_empty() && gone.has(60.0, 40.0));
        s.undo();
        assert_eq!(all(&s), three, "all that touch rubbed out comes back, in its order");
        s.undo();
        assert_eq!(all(&s), two);
        s.undo();
        assert_eq!(all(&s), one);
        s.undo();
        assert!(s.strokes.is_empty() && !s.can_undo());
    }

    #[test]
    fn the_eraser_touching_nothing_is_nothing_to_undo() {
        let mut s = Sketch::default();
        s.add(line(Kind::Pen, [1, 2, 3], (10.0, 10.0), (110.0, 10.0)));
        assert!(s.erase_at(60.0, 60.0, 5.0).is_empty());
        s.erase_end();
        s.undo();
        assert!(s.strokes.is_empty(), "undo went to the stroke");
    }

    #[test]
    fn the_lasso_takes_what_it_goes_round_and_moves_it() {
        let mut s = Sketch::default();
        s.add(line(Kind::Pen, [1, 2, 3], (20.0, 20.0), (50.0, 20.0)));
        s.add(line(Kind::Pen, [9, 9, 9], (20.0, 70.0), (100.0, 70.0)));
        let before = all(&s);
        s.choose(&[(10.0, 10.0), (60.0, 10.0), (60.0, 30.0), (10.0, 30.0)]);
        assert_eq!(s.chosen, vec![0]);
        let changed = s.shift(30.0, 25.0);
        assert!(changed.has(21.0, 20.0) && changed.has(79.0, 45.0));
        let after = all(&s);
        assert_eq!(px(&after, 60, 45), [1, 2, 3, 255]);
        assert_eq!(px(&after, 25, 20)[3], 0);
        assert_eq!(px(&after, 60, 70), [9, 9, 9, 255], "the other stayed");
        s.undo();
        assert_eq!(all(&s), before);
        s.choose(&[(10.0, 10.0), (11.0, 10.0), (11.0, 11.0)]);
        assert!(s.chosen.is_empty(), "a twitch is no loop");
    }

    #[test]
    fn a_part_drawn_anew_is_as_the_whole() {
        let mut s = Sketch::default();
        s.add(line(Kind::Marker, [255, 0, 0], (10.0, 10.0), (110.0, 80.0)));
        s.add(line(Kind::Pen, [0, 0, 255], (110.0, 10.0), (10.0, 80.0)));
        let whole = all(&s);
        let mut ink = whole.clone();
        let part = Area { x0: 40, y0: 30, x1: 80, y1: 60 };
        wipe(&mut ink, SIZE, part);
        redraw(&mut ink, SIZE, part, s.strokes.iter());
        // but for the rounding of its soft edges (the part is drawn from another corner)
        let off = whole.iter().zip(&ink).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(off <= 8, "{off}");
    }

    #[test]
    fn strokes_past_the_edge_are_cut_not_a_crash() {
        let s = line(Kind::Marker, [5, 5, 5], (-40.0, -20.0), (300.0, 200.0));
        let mut ink = blank();
        lay(&mut ink, SIZE, s.area(), &s);
        s.draw_into(&mut ink, SIZE, 0, s.pieces());
        let gone = line(Kind::Pen, [5, 5, 5], (500.0, 500.0), (600.0, 600.0));
        assert!(lay(&mut ink, SIZE, gone.area(), &gone).is_empty());
        assert!(wipe(&mut ink, SIZE, gone.area()).is_empty());
    }
}
