//! The pen one writes with, picked in the pen's menu ([`crate::penmenu`], the owner, 2026-12-13:
//! "pen type, colour, eraser, lasso ... and stroke width"): its kind, its ink, its width, and
//! whether it draws, rubs out or lassoes. One pen for everything that can follow it: Folio's
//! Journal (told with the `pen_tool` event), the drawing on a screenshot ([`crate::annotate`]),
//! and of the other drawing apps what reaches any of them (the eraser: [`crate::tablet`] shows
//! them the pen's eraser end).
//!
//! Two pens are kept, as on a desk: the one for paper, and the one for screenshots (a screenshot
//! wants red where a page wants ink). Both are in `$XDG_CONFIG_HOME/duo-folio/pen.json`, which
//! Folio reads when it starts; what it does (draw, erase, lasso) is not kept: a pen taken up
//! again writes.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::look::Rgb;

/// What the pen is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// An even line that swells a little with the pressure.
    Pen,
    /// A lighter line that follows the pressure more.
    Pencil,
    /// A broad see-through band.
    Marker,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Pen, Kind::Pencil, Kind::Marker];

    /// Its name in the file, the event and a page's strokes.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pen => "pen",
            Kind::Pencil => "pencil",
            Kind::Marker => "marker",
        }
    }

    pub fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// What the menu calls it.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Pen => "Pen",
            Kind::Pencil => "Pencil",
            Kind::Marker => "Marker",
        }
    }

    /// How much wider than its width it draws.
    pub fn broad(self) -> f64 {
        match self {
            Kind::Pen => 1.0,
            Kind::Pencil => 0.8,
            Kind::Marker => 4.0,
        }
    }

    /// How much of what is under it it covers.
    pub fn covers(self) -> f32 {
        match self {
            Kind::Pen => 1.0,
            Kind::Pencil => 0.78,
            Kind::Marker => 0.38,
        }
    }

    /// A tap's disc: its radius, as a share of the width.
    pub fn tap(self) -> f64 {
        match self {
            Kind::Pen => 0.8,
            Kind::Pencil => 0.7,
            Kind::Marker => 0.5,
        }
    }

    /// Its line's width at `pressure` (0..1), as a share of its width. The same in Folio's
    /// `strokes.py` (its tests/test_pentool.py compares them).
    pub fn swells(self, pressure: f64) -> f64 {
        let p = pressure.clamp(0.0, 1.0);
        match self {
            Kind::Pen => 0.6 + 0.8 * p,
            Kind::Pencil => 0.35 + 1.3 * p,
            Kind::Marker => 1.0,
        }
    }
}

/// What the pen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tool {
    #[default]
    Draw,
    Eraser,
    Lasso,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Draw => "draw",
            Tool::Eraser => "eraser",
            Tool::Lasso => "lasso",
        }
    }

    pub fn named(name: &str) -> Option<Tool> {
        [Tool::Draw, Tool::Eraser, Tool::Lasso].into_iter().find(|t| t.name() == name)
    }
}

/// An ink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ink {
    pub name: &'static str,
    pub label: &'static str,
    pub hex: u32,
}

impl Ink {
    pub fn rgb(&self) -> Rgb {
        crate::look::rgb(self.hex)
    }
}

/// The inks, as they lie round the menu. The first three are the Journal's own, with the colours
/// its pages have had from the start (Folio's tokens.py).
pub const INKS: [Ink; 8] = [
    Ink { name: "ink", label: "Ink", hex: 0x1E2B4F },
    Ink { name: "amber", label: "Amber", hex: 0xE0A33A },
    Ink { name: "tide", label: "Tide", hex: 0x2E7D74 },
    Ink { name: "blue", label: "Blue", hex: 0x0F6CBD },
    Ink { name: "violet", label: "Violet", hex: 0x7A4FC2 },
    Ink { name: "red", label: "Red", hex: 0xD13438 },
    Ink { name: "green", label: "Green", hex: 0x2E8B3D },
    Ink { name: "white", label: "White", hex: 0xFFFFFF },
];

/// The widths: their names, and the line as a share of the page's (or the screen's) width. The
/// second is the Journal's line from before there was a choice.
pub const WIDTHS: [(&str, f64); 4] =
    [("Fine", 0.0028), ("Medium", 0.005), ("Bold", 0.0085), ("Broad", 0.014)];

/// A pen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pen {
    pub tool: Tool,
    pub kind: Kind,
    /// Which of [`INKS`].
    pub ink: usize,
    /// Which of [`WIDTHS`].
    pub width: usize,
}

impl Pen {
    /// For paper.
    pub const PAGE: Pen = Pen { tool: Tool::Draw, kind: Kind::Pen, ink: 0, width: 1 };
    /// For a screenshot: red, and bolder (it is read beside an interface).
    pub const SHOT: Pen = Pen { tool: Tool::Draw, kind: Kind::Pen, ink: 5, width: 2 };

    pub fn colour(&self) -> Ink {
        INKS[self.ink.min(INKS.len() - 1)]
    }

    /// The line's width as a share of the page's, before the pressure.
    pub fn line(&self) -> f64 {
        WIDTHS[self.width.min(WIDTHS.len() - 1)].1 * self.kind.broad()
    }

    /// For the event, `get_state` and the file (there without the tool).
    pub fn json(&self) -> serde_json::Value {
        let ink = self.colour();
        serde_json::json!({
            "tool": self.tool.name(),
            "kind": self.kind.name(),
            "ink": ink.name,
            "colour": format!("#{:06X}", ink.hex),
            "width": self.width,
            "line": self.line(),
        })
    }
}

/// Which pen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum For {
    /// The Journal, and the drawing apps.
    #[default]
    Page,
    /// A screenshot drawn on, and what one would draw on once it is one.
    Shot,
}

/// Both pens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pens {
    pub page: Pen,
    pub shot: Pen,
}

impl Default for Pens {
    fn default() -> Self {
        Pens { page: Pen::PAGE, shot: Pen::SHOT }
    }
}

/// A change asked for ([`Pens::change`]): what is not named stays.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Change {
    pub tool: Option<String>,
    pub kind: Option<String>,
    pub ink: Option<String>,
    pub width: Option<usize>,
}

impl Pens {
    pub fn of(&self, which: For) -> Pen {
        match which {
            For::Page => self.page,
            For::Shot => self.shot,
        }
    }

    pub fn of_mut(&mut self, which: For) -> &mut Pen {
        match which {
            For::Page => &mut self.page,
            For::Shot => &mut self.shot,
        }
    }

    /// `change` made to a pen; what it names and we do not know is refused, all of it.
    pub fn change(&mut self, which: For, change: &Change) -> Result<(), String> {
        let mut pen = self.of(which);
        if let Some(name) = &change.tool {
            pen.tool = Tool::named(name).ok_or_else(|| format!("no tool {name}"))?;
        }
        if let Some(name) = &change.kind {
            pen.kind = Kind::named(name).ok_or_else(|| format!("no pen {name}"))?;
        }
        if let Some(name) = &change.ink {
            pen.ink = INKS.iter().position(|i| i.name == name).ok_or_else(|| format!("no ink {name}"))?;
        }
        if let Some(width) = change.width {
            if width >= WIDTHS.len() {
                return Err(format!("widths are 0 to {}", WIDTHS.len() - 1));
            }
            pen.width = width;
        }
        *self.of_mut(which) = pen;
        Ok(())
    }

    /// From the file's text: what is missing or wrong is the default's.
    pub fn parse(text: &str) -> Pens {
        let mut pens = Pens::default();
        let Ok(all) = serde_json::from_str::<serde_json::Value>(text) else {
            return pens;
        };
        for (key, which) in [("page", For::Page), ("shot", For::Shot)] {
            let Some(saved) = all.get(key) else {
                continue;
            };
            let word = |k: &str| saved.get(k).and_then(|v| v.as_str()).map(str::to_owned);
            // one at a time: one bad word does not lose the others
            for change in [
                Change { kind: word("kind"), ..Change::default() },
                Change { ink: word("ink"), ..Change::default() },
                Change {
                    width: saved.get("width").and_then(|v| v.as_u64()).map(|w| w as usize),
                    ..Change::default()
                },
            ] {
                let _ = pens.change(which, &change);
            }
        }
        pens
    }

    /// The file's text.
    pub fn text(&self) -> String {
        let pen = |p: Pen| {
            let mut v = p.json();
            if let Some(o) = v.as_object_mut() {
                o.remove("tool");
            }
            v
        };
        let all = serde_json::json!({ "page": pen(self.page), "shot": pen(self.shot) });
        format!("{all:#}\n")
    }

    /// From the file; the defaults when there is none.
    pub fn load(path: &Path) -> Pens {
        std::fs::read_to_string(path).map(|t| Pens::parse(&t)).unwrap_or_default()
    }

    /// To the file, whole or not at all.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.text())?;
        std::fs::rename(&tmp, path)
    }
}

/// `$XDG_CONFIG_HOME/duo-folio/pen.json`.
pub fn path() -> PathBuf {
    crate::look::path().with_file_name("pen.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_and_screenshots_have_a_pen_each() {
        let mut pens = Pens::default();
        assert_eq!(pens.page.colour().name, "ink");
        assert_eq!(pens.shot.colour().name, "red");
        let green = Change { ink: Some("green".into()), width: Some(3), ..Change::default() };
        pens.change(For::Shot, &green).unwrap();
        assert_eq!((pens.shot.colour().name, pens.shot.width), ("green", 3));
        assert_eq!(pens.page, Pen::PAGE, "the other pen stays as it was");
    }

    #[test]
    fn a_change_is_made_whole_or_not_at_all() {
        let mut pens = Pens::default();
        let bad = Change { ink: Some("red".into()), kind: Some("crayon".into()), ..Change::default() };
        assert!(pens.change(For::Page, &bad).is_err());
        assert_eq!(pens, Pens::default());
        assert!(pens.change(For::Page, &Change { width: Some(9), ..Change::default() }).is_err());
        assert!(pens
            .change(For::Page, &Change { tool: Some("scissors".into()), ..Change::default() })
            .is_err());
    }

    #[test]
    fn the_file_keeps_the_pens_but_not_what_they_were_doing() {
        let mut pens = Pens::default();
        let change = Change {
            tool: Some("eraser".into()),
            kind: Some("marker".into()),
            ink: Some("violet".into()),
            width: Some(0),
        };
        pens.change(For::Page, &change).unwrap();
        let back = Pens::parse(&pens.text());
        assert_eq!((back.page.kind, back.page.colour().name, back.page.width), (Kind::Marker, "violet", 0));
        assert_eq!(back.page.tool, Tool::Draw, "a pen taken up again writes");
        assert_eq!(back.shot, Pen::SHOT);
    }

    #[test]
    fn a_damaged_file_loses_only_what_is_damaged() {
        assert_eq!(Pens::parse("{"), Pens::default());
        assert_eq!(Pens::parse("[]"), Pens::default());
        let p = Pens::parse(r#"{"page":{"kind":"crayon","ink":"blue","width":99},"shot":7}"#);
        assert_eq!((p.page.kind, p.page.colour().name, p.page.width), (Kind::Pen, "blue", 1));
        assert_eq!(p.shot, Pen::SHOT);
    }

    #[test]
    fn saved_and_read_again() {
        let dir = std::env::temp_dir().join(format!("duo-wc-pen-{}", std::process::id()));
        let file = dir.join("deep").join("pen.json");
        assert_eq!(Pens::load(&file), Pens::default());
        let mut pens = Pens::default();
        pens.change(For::Page, &Change { ink: Some("tide".into()), ..Change::default() }).unwrap();
        pens.save(&file).unwrap();
        assert_eq!(Pens::load(&file), pens);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_journals_first_inks_are_its_own() {
        // Folio's tokens.py: PEN_INK, INK_AMBER, INK_TIDE (tests/test_pentool.py reads this file)
        assert_eq!(INKS[0].hex, 0x1E2B4F);
        assert_eq!(INKS[1].hex, 0xE0A33A);
        assert_eq!(INKS[2].hex, 0x2E7D74);
        assert_eq!(WIDTHS[Pen::PAGE.width].1, 0.005, "the line pages have had");
        let json = Pen::PAGE.json();
        assert_eq!((json["colour"].as_str(), json["tool"].as_str()), (Some("#1E2B4F"), Some("draw")));
    }

    #[test]
    fn a_marker_is_broad_even_and_see_through() {
        assert!(Kind::Marker.broad() > 2.0 && Kind::Marker.covers() < 0.5);
        assert_eq!(Kind::Marker.swells(0.1), Kind::Marker.swells(0.9));
        assert!(Kind::Pencil.swells(0.0) < Kind::Pen.swells(0.0));
        assert!(Kind::Pencil.swells(1.0) > Kind::Pen.swells(1.0));
    }
}
