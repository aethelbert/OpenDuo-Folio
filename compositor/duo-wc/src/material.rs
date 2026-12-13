//! What a theme's things are made of (pure): a box the views describe by what it is ([`Skin`])
//! becomes the theme's slab, pill or tile: its corners, its edge, the light on it, what it throws
//! on the ground ([`make`]). The box shader ([`crate::fx`]) draws the result.
//!
//! The views know nothing of themes: they say "a button, this big, in this colour", and the one
//! painter ([`crate::paint`]) asks here. So a theme is whole: the taskbar, the notifications, the
//! app drawer, the keyboard and multitasking are always of one make.

use crate::fx::RoundedBox;
use crate::look::{mix, round, Palette, Rgb, Theme, BLACK, WHITE};
use crate::overview::Rect;

/// What a box is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Skin {
    /// A mark, a line, a wash: drawn as it is in every theme.
    #[default]
    Plain,
    /// The ground along an edge: the taskbar, a docked keyboard.
    Bar,
    /// Something that floats: the notifications, the drawer, a menu.
    Sheet,
    /// A place on a sheet that holds something (the brightness slider's).
    Card,
    /// Something to press.
    Button,
    /// A button that is on, or held.
    On,
    /// Something to write in, a slider's groove.
    Well,
    /// A slider's knob.
    Knob,
}

/// The light on a box: what the shader adds to its fill.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Finish {
    /// Lighter or darker at the top and at the bottom, blended between.
    pub shade: [f32; 2],
    /// A band of light over the upper half.
    pub gloss: f32,
    /// The rim the light comes from (top, or top and left): its colour, straight, and how much.
    pub hi: [f32; 4],
    /// The rim away from it.
    pub lo: [f32; 4],
    /// How wide the rims are (logical px; 0: none).
    pub rim: f64,
    /// The light comes from the top left, not from straight above.
    pub slanted: bool,
    /// The rims melt into the fill (pressed in) rather than end (cut).
    pub melts: bool,
    /// The rims have two steps, the inner half as strong (a slab of the nineties).
    pub steps: bool,
    /// A weave (above 0: linen) or a grain (below: paper) this strong.
    pub grain: f32,
}

/// A box as the theme makes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    /// What it throws on the ground, furthest back first.
    pub under: Vec<RoundedBox>,
    /// The box.
    pub face: RoundedBox,
}

/// A box as a view describes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Described {
    /// What it is.
    pub skin: Skin,
    /// Where.
    pub rect: Rect,
    /// Its corners as the design has them.
    pub radius: f64,
    /// Its colour.
    pub fill: Rgb,
    /// How opaque.
    pub alpha: f32,
    /// An edge of that width and colour.
    pub edge: Option<(f64, Rgb)>,
}

/// `b` as `theme` makes it, in the colours `p`.
pub fn make(theme: Theme, p: &Palette, b: Described) -> Made {
    let mut m = Made { under: Vec::new(), face: plain(theme, &b) };
    if b.skin == Skin::Plain {
        return m;
    }
    let light = p.is_light();
    match theme {
        Theme::Affluent => affluent(&mut m.face, b.skin, light),
        Theme::Skeuomorphic => skeuomorphic(&mut m, &b, light),
        Theme::Neumorphic => neumorphic(&mut m, &b, light),
        Theme::Currier => currier(&mut m, &b, light),
        Theme::Classic => classic(&mut m.face, &b, p),
        Theme::Metronome => m.face = plain(theme, &Described { edge: None, ..b }),
        Theme::Ink => {
            let edge = match b.skin {
                Skin::Sheet => Some((2.0, p.text)),
                Skin::Button | Skin::Well | Skin::Card => Some((1.4, p.text)),
                _ => None,
            };
            m.face = plain(theme, &Described { edge, ..b });
        }
    }
    // what is seen through throws as much less on the ground (and catches as much less light:
    // the shader goes by the fill's own opacity there)
    for u in &mut m.under {
        u.fill = u.fill.map(|c| c * b.alpha);
    }
    m
}

/// `colour` (straight) at `amount`.
fn light(colour: Rgb, amount: f32) -> [f32; 4] {
    crate::look::rgba(colour, amount)
}

/// Affluent's one light: the lower edge of what one presses a little darker, the upper one a little
/// lighter in the dark.
fn affluent(face: &mut RoundedBox, skin: Skin, is_light: bool) {
    if matches!(skin, Skin::Button | Skin::On) {
        face.finish = Finish {
            hi: light(WHITE, if is_light { 0.0 } else { 0.08 }),
            lo: light(BLACK, if is_light { 0.12 } else { 0.2 }),
            rim: 1.0,
            ..Finish::default()
        };
    }
}

/// Gloss, bevels, linen; everything casts a short hard shadow.
fn skeuomorphic(m: &mut Made, b: &Described, is_light: bool) {
    let face = &mut m.face;
    let sheen = |day: f32, night: f32| if is_light { day } else { night };
    if b.skin == Skin::Knob {
        // metal, whatever it is set in
        let metal = if is_light { [0.95, 0.95, 0.96] } else { [0.78, 0.79, 0.81] };
        face.fill = crate::fx::premul([metal[0], metal[1], metal[2], 1.0], b.alpha);
    }
    let base = if b.skin == Skin::Knob { [0.7; 3] } else { b.fill };
    if b.skin != Skin::Bar {
        face.border = 1.0;
        let edge = mix(base, BLACK, 0.42);
        face.edge = crate::fx::premul([edge[0], edge[1], edge[2], 1.0], b.alpha);
    }
    face.finish = match b.skin {
        Skin::Plain => Finish::default(),
        Skin::Bar | Skin::Sheet => Finish {
            shade: [sheen(0.05, 0.04), sheen(-0.07, -0.04)],
            hi: light(WHITE, sheen(0.7, 0.16)),
            lo: light(BLACK, sheen(0.06, 0.2)),
            rim: 1.0,
            grain: sheen(0.035, 0.03),
            ..Finish::default()
        },
        Skin::Card | Skin::Well => Finish {
            shade: [sheen(-0.06, -0.06), sheen(-0.01, -0.02)],
            hi: light(BLACK, sheen(0.28, 0.6)),
            lo: light(WHITE, sheen(0.5, 0.08)),
            rim: 2.5,
            melts: true,
            ..Finish::default()
        },
        Skin::Button | Skin::Knob => Finish {
            shade: [sheen(0.04, 0.08), sheen(-0.12, -0.07)],
            gloss: sheen(0.05, 0.05),
            hi: light(WHITE, sheen(0.95, 0.28)),
            lo: light(BLACK, 0.1),
            rim: 1.0,
            ..Finish::default()
        },
        Skin::On => Finish {
            shade: [0.14, -0.1],
            gloss: 0.14,
            hi: light(WHITE, 0.45),
            lo: light(BLACK, 0.15),
            rim: 1.0,
            ..Finish::default()
        },
    };
    if matches!(b.skin, Skin::Button | Skin::On | Skin::Knob) {
        m.under.push(thrown(
            m.face.rect,
            m.face.radius,
            (0.0, 1.5),
            2.5,
            BLACK,
            if is_light { 0.3 } else { 0.6 },
        ));
    }
}

/// Out of the ground, or into it: a shadow to the lower right, a light to the upper left.
fn neumorphic(m: &mut Made, b: &Described, is_light: bool) {
    m.face = plain(Theme::Neumorphic, &Described { edge: None, ..*b });
    let (shade, glow) = if is_light { (0.2, 0.95) } else { (0.5, 0.07) };
    match b.skin {
        Skin::Plain | Skin::Bar | Skin::Sheet => {}
        Skin::Well | Skin::Card => {
            m.face.finish = Finish {
                hi: light(BLACK, shade),
                lo: light(WHITE, glow),
                rim: 3.0,
                slanted: true,
                melts: true,
                ..Finish::default()
            };
        }
        Skin::Button | Skin::On | Skin::Knob => {
            // a small thing stands less high
            let k = (b.rect.w.min(b.rect.h) / 44.0).clamp(0.4, 1.0);
            let (r, by, soft) = (m.face.radius, 3.0 * k, 5.0 * k);
            m.under.push(thrown(b.rect, r, (by, by), soft, BLACK, shade));
            m.under.push(thrown(b.rect, r, (-by, -by), soft, WHITE, glow));
        }
    }
}

/// Paper: a grain, a thin edge, and what is pressed lies on it like a card.
fn currier(m: &mut Made, b: &Described, is_light: bool) {
    if matches!(b.skin, Skin::Bar | Skin::Sheet) {
        m.face.finish.grain = if is_light { -0.02 } else { -0.016 };
    }
    if matches!(b.skin, Skin::Button | Skin::On | Skin::Knob) {
        m.under.push(thrown(
            b.rect,
            m.face.radius,
            (0.0, 1.0),
            2.0,
            BLACK,
            if is_light { 0.14 } else { 0.4 },
        ));
    }
}

/// A slab lit from the top left; pushed in, from the other side.
fn classic(face: &mut RoundedBox, b: &Described, p: &Palette) {
    let is_light = p.is_light();
    let mut d = Described { edge: None, ..*b };
    match b.skin {
        Skin::Well => d.fill = if is_light { WHITE } else { mix(p.surface, BLACK, 0.5) },
        Skin::Knob => d.fill = p.raised,
        _ => {}
    }
    *face = plain(Theme::Classic, &d);
    let (lit, dark) = if is_light { (WHITE, [0.04; 3]) } else { ([0.62; 3], BLACK) };
    let slab = |hi: Rgb, lo: Rgb, rim: f64| Finish {
        hi: light(hi, 1.0),
        lo: light(lo, 1.0),
        rim,
        slanted: true,
        steps: true,
        ..Finish::default()
    };
    face.finish = match b.skin {
        Skin::Plain => Finish::default(),
        // its edge towards the page only
        Skin::Bar => Finish { hi: light(lit, 1.0), rim: 1.0, ..Finish::default() },
        Skin::Sheet | Skin::Button | Skin::Knob => slab(lit, dark, 2.0),
        Skin::On | Skin::Well | Skin::Card => slab(dark, lit, 2.0),
    };
}

/// What a box at `rect` throws on the ground: `by` px away, `soft` px wide.
fn thrown(rect: Rect, radius: f64, by: (f64, f64), soft: f64, colour: Rgb, amount: f32) -> RoundedBox {
    RoundedBox {
        rect: Rect::new(rect.x - soft + by.0, rect.y - soft + by.1, rect.w + 2.0 * soft, rect.h + 2.0 * soft),
        radius: radius + soft,
        fill: crate::fx::premul([colour[0], colour[1], colour[2], 1.0], amount),
        edge: [0.0; 4],
        border: 0.0,
        soft,
        invert: false,
        finish: Finish::default(),
    }
}

/// How much of a shadow the design has the theme shows.
pub fn shadow(theme: Theme) -> f32 {
    match theme {
        Theme::Affluent | Theme::Neumorphic => 1.0,
        Theme::Skeuomorphic => 1.7,
        Theme::Currier => 0.8,
        Theme::Classic | Theme::Metronome | Theme::Ink => 0.0,
    }
}

/// How text of `colour` is cut into what it is on: where the cut's light falls (px down), its
/// colour and strength.
pub fn engraved(theme: Theme, colour: Rgb) -> Option<(f64, Rgb, f32)> {
    if theme != Theme::Skeuomorphic {
        return None;
    }
    // dark text catches the light below it, light text has its shadow above
    let dark = colour[0] + colour[1] + colour[2] < 1.5;
    Some(if dark { (1.0, WHITE, 0.65) } else { (-1.0, BLACK, 0.5) })
}

/// A title's ground and its text.
pub fn title(theme: Theme, p: &Palette) -> (Rgb, Rgb) {
    match theme {
        Theme::Classic | Theme::Metronome => (p.accent, crate::look::on(p.accent)),
        _ => (p.surface, p.text),
    }
}

/// `b` with the theme's corners and nothing else of it.
fn plain(theme: Theme, b: &Described) -> RoundedBox {
    let (border, edge) = b.edge.unwrap_or((0.0, BLACK));
    RoundedBox {
        rect: b.rect,
        radius: round(theme, b.radius),
        fill: crate::fx::premul([b.fill[0], b.fill[1], b.fill[2], 1.0], b.alpha),
        edge: if border > 0.0 { crate::look::rgba(edge, 1.0) } else { [0.0; 4] },
        border,
        soft: 0.0,
        invert: false,
        finish: Finish::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{contrast, CORNER};

    fn boxed(skin: Skin, fill: Rgb) -> Described {
        Described {
            skin,
            rect: Rect::new(100.0, 50.0, 60.0, 44.0),
            radius: CORNER,
            fill,
            alpha: 1.0,
            edge: Some((1.0, [0.8; 3])),
        }
    }

    fn made(theme: Theme, skin: Skin) -> Made {
        let p = Palette::AFFLUENT;
        make(theme, &p, boxed(skin, if skin == Skin::On { p.accent } else { p.raised }))
    }

    #[test]
    fn affluent_is_what_the_views_describe() {
        let m = made(Theme::Affluent, Skin::Button);
        assert!(m.under.is_empty(), "flat");
        assert_eq!((m.face.radius, m.face.border), (8.0, 1.0));
        assert_eq!((m.face.finish.gloss, m.face.finish.grain, m.face.finish.shade), (0.0, 0.0, [0.0, 0.0]));
        // Affluent's one light: a button's lower edge is a little darker
        assert!(m.face.finish.lo[3] > 0.0 && m.face.finish.lo[3] < 0.25 && !m.face.finish.slanted);
    }

    #[test]
    fn a_mark_is_a_mark_in_every_theme() {
        for theme in Theme::ALL {
            let m = make(theme, &Palette::AFFLUENT, Described { edge: None, ..boxed(Skin::Plain, [0.5; 3]) });
            assert!(m.under.is_empty(), "{theme:?}");
            assert_eq!(m.face.finish, Finish::default(), "{theme:?}");
            assert_eq!(m.face.radius, round(theme, CORNER));
            assert_eq!(m.face.fill, [0.5, 0.5, 0.5, 1.0]);
        }
    }

    #[test]
    fn a_slab_of_the_nineties_stands_out_and_is_pushed_in() {
        let (up, down) = (made(Theme::Classic, Skin::Button).face, made(Theme::Classic, Skin::On).face);
        let luma = |c: [f32; 4]| c[0] + c[1] + c[2];
        assert!(luma(up.finish.hi) > luma(up.finish.lo), "lit from the top left");
        assert!(luma(down.finish.hi) < luma(down.finish.lo), "pushed in: the other way round");
        assert!(up.finish.slanted && up.finish.steps && !up.finish.melts && up.finish.rim >= 2.0);
        assert_eq!((up.radius, up.border), (0.0, 0.0), "square, no hairline");
        // one writes on white
        assert_eq!(made(Theme::Classic, Skin::Well).face.fill, [1.0; 4]);
    }

    #[test]
    fn soft_things_stand_between_a_light_and_a_shadow() {
        let m = made(Theme::Neumorphic, Skin::Button);
        assert_eq!(m.under.len(), 2);
        let (cx, cy) = m.face.rect.center();
        let lean = |b: &RoundedBox| (b.rect.center().0 - cx, b.rect.center().1 - cy);
        let light = |b: &RoundedBox| b.fill[0] > b.fill[3] * 0.9;
        let (shade, glow) = match light(&m.under[0]) {
            true => (&m.under[1], &m.under[0]),
            false => (&m.under[0], &m.under[1]),
        };
        assert!(lean(shade).0 > 0.0 && lean(shade).1 > 0.0, "the shadow to the lower right");
        assert!(lean(glow).0 < 0.0 && lean(glow).1 < 0.0, "the light to the upper left");
        assert!(light(glow) && !light(shade));
        assert_eq!(m.face.border, 0.0);
        // pressed in, the two are inside and nothing is thrown
        let well = made(Theme::Neumorphic, Skin::Well);
        assert!(well.under.is_empty() && well.face.finish.melts && well.face.finish.rim > 0.0);
        // a small thing throws less far than a large one
        let small = make(
            Theme::Neumorphic,
            &Palette::AFFLUENT,
            Described { rect: Rect::new(0.0, 0.0, 16.0, 16.0), ..boxed(Skin::Knob, [1.0; 3]) },
        );
        assert!(small.under[0].soft < m.under[0].soft);
    }

    #[test]
    fn made_of_something() {
        let button = made(Theme::Skeuomorphic, Skin::Button);
        assert!(button.face.finish.shade[0] > 0.0 && button.face.finish.shade[1] < 0.0, "lit from above");
        assert!(button.face.finish.gloss > 0.0);
        assert_eq!(button.under.len(), 1);
        assert!(made(Theme::Skeuomorphic, Skin::On).face.finish.gloss > button.face.finish.gloss);
        assert!(made(Theme::Skeuomorphic, Skin::Sheet).face.finish.grain > 0.0, "linen");
        assert!(made(Theme::Currier, Skin::Sheet).face.finish.grain < 0.0, "paper");
    }

    #[test]
    fn the_flat_ones_have_no_light_at_all() {
        for skin in [Skin::Bar, Skin::Sheet, Skin::Card, Skin::Button, Skin::On, Skin::Well, Skin::Knob] {
            let m = made(Theme::Metronome, skin);
            assert!(m.under.is_empty() && m.face.border == 0.0 && m.face.finish == Finish::default());
            let i = made(Theme::Ink, skin);
            assert!(i.under.is_empty() && i.face.finish == Finish::default());
            // the pen draws round what is not filled in
            let outlined = i.face.border >= 1.0 && i.face.edge[..3] == Palette::AFFLUENT.text;
            assert_eq!(outlined, !matches!(skin, Skin::On | Skin::Bar | Skin::Knob), "{skin:?}");
        }
        assert_eq!([Theme::Classic, Theme::Metronome, Theme::Ink].map(shadow), [0.0; 3]);
        assert_eq!(shadow(Theme::Affluent), 1.0);
    }

    #[test]
    fn a_see_through_box_throws_no_more_than_it_shows() {
        let d = Described { alpha: 0.3, ..boxed(Skin::Button, [1.0; 3]) };
        let full = make(Theme::Neumorphic, &Palette::AFFLUENT, boxed(Skin::Button, [1.0; 3]));
        let faint = make(Theme::Neumorphic, &Palette::AFFLUENT, d);
        assert_eq!(full.under.len(), 2);
        for (a, b) in full.under.iter().zip(&faint.under) {
            assert!((b.fill[3] - a.fill[3] * 0.3).abs() < 1e-5);
        }
    }

    #[test]
    fn engraved_text_is_lit_from_its_own_far_side() {
        // dark text catches the light on its lower edge, light text has its shadow above
        let (dy, c, a) = engraved(Theme::Skeuomorphic, [0.1; 3]).unwrap();
        assert!(dy > 0.0 && c == WHITE && a > 0.0);
        let (dy, c, _) = engraved(Theme::Skeuomorphic, [1.0; 3]).unwrap();
        assert!(dy < 0.0 && c == BLACK);
        assert!(Theme::ALL.iter().all(|t| *t == Theme::Skeuomorphic || engraved(*t, [0.1; 3]).is_none()));
    }

    #[test]
    fn a_title_reads_on_its_ground() {
        for theme in Theme::ALL {
            let (ground, text) = title(theme, &Palette::AFFLUENT);
            assert!(contrast(ground, text) >= 4.5, "{theme:?}");
        }
        // a title bar, as it was
        assert_eq!(title(Theme::Classic, &Palette::AFFLUENT).0, Palette::AFFLUENT.accent);
        assert_eq!(title(Theme::Affluent, &Palette::AFFLUENT).0, Palette::AFFLUENT.surface);
    }
}
