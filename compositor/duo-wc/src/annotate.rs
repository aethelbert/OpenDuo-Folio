//! A screenshot one draws on, in one go (the pen's menu, [`crate::penmenu`]; the owner,
//! 2026-12-13: "screenshot and annotate (this is a single action)"): the panel's picture is
//! taken and stays in place of what was there, and the pen writes on it at once, with the
//! pressure and no app in between. Done keeps the picture with its ink in
//! `~/Pictures/Screenshots` and puts it in the clipboard; the bin throws it away.
//!
//! - **The pen** is the screenshots' own ([`crate::pentool::For::Shot`]), and its menu works
//!   here too: kind, ink, width, the eraser, the lasso, undo. The pen's eraser end rubs out
//!   whatever is chosen. A finger presses the buttons; it draws only where there is no pen for it
//!   (opened without one), or where the owner lets fingers write.
//! - **The other panel** stays its apps': one can copy from there.
//! - **Nothing is lost by accident**: the screen going dark or being locked keeps what was drawn,
//!   as Done does (a picture nobody drew on is dropped).
//! - The picture of an app is the owner's own doing, as any screenshot: an app has no say here,
//!   and work apps' rules against it (docs/hardware/android.md) are theirs to keep.
//!
//! Told to trusted subscribers: `{"event":"screenshot_saved","path":...,"copied":true}` (the
//! shell says so in a notification), `{"event":"screenshot_failed","error":...}`. The strokes
//! are [`crate::sketch`].

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement};
use smithay::backend::renderer::element::Kind as ElementKind;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;
use smithay::reexports::calloop::channel;
use smithay::utils::{Buffer, Logical, Physical, Point, Rectangle, Size, Transform};
use tracing::{info, warn};

use crate::lineicons::Glyph;
use crate::look::{mix, Palette, Rgb};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::{Item, Painter};
use crate::pentool::Tool;
use crate::render::Element;
use crate::sketch::{self, Area, Sketch, Stroke};
use crate::state::DuoWc;

/// The eraser's reach (logical px), as the Journal's.
const ERASER: f64 = 14.0;
/// A point nearer to the last one than this (px) adds nothing to a line.
const STEP: f32 = 0.8;
/// The buttons along the lower edge.
const BUTTON: (f64, f64) = (92.0, 40.0);
const GAP: f64 = 8.0;
const BELOW: f64 = 20.0;
const ICON: f64 = 20.0;
/// The line round the panel.
const EDGE: f64 = 3.0;

/// What the clipboard holds when it is the compositor's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    /// An X11 app's copy ([`crate::xwayland`]).
    X11,
    /// The last screenshot drawn on.
    Picture,
}

/// The picture's kind, for the clipboard.
pub const PNG: &str = "image/png";

/// A button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Discard,
    Undo,
    Done,
}

/// The buttons on a panel of `size`, left to right.
pub fn buttons(size: (f64, f64)) -> Vec<(Do, Rect)> {
    let all = [Do::Discard, Do::Undo, Do::Done];
    let wide = all.len() as f64 * (BUTTON.0 + GAP) - GAP;
    let (x, y) = ((size.0 - wide) / 2.0, size.1 - BELOW - GAP - BUTTON.1);
    all.into_iter()
        .enumerate()
        .map(|(i, what)| (what, Rect::new(x + i as f64 * (BUTTON.0 + GAP), y, BUTTON.0, BUTTON.1)))
        .collect()
}

/// The bar they are on.
fn bar(buttons: &[(Do, Rect)]) -> Rect {
    let (first, last) = (buttons[0].1, buttons[buttons.len() - 1].1);
    Rect::new(first.x - GAP, first.y - GAP, last.x + last.w - first.x + 2.0 * GAP, first.h + 2.0 * GAP)
}

/// The bar, back to front.
pub fn view(
    size: (f64, f64),
    pressed: Option<Do>,
    can_undo: bool,
    p: &Palette,
    glyph: &dyn Fn(Glyph, Rgb) -> String,
) -> Vec<Item> {
    let buttons = buttons(size);
    let sheet = bar(&buttons);
    let mut v = vec![
        Item::Shadow { rect: sheet, radius: sheet.h / 2.0, soft: 22.0, alpha: 0.3 },
        Item::Box {
            rect: sheet,
            radius: sheet.h / 2.0,
            fill: p.surface,
            alpha: 1.0,
            edge: None,
            skin: Skin::Sheet,
        },
    ];
    for (what, rect) in buttons {
        let (g, text) = match what {
            Do::Discard => (Glyph::Bin, "Discard"),
            Do::Undo => (Glyph::Undo, "Undo"),
            Do::Done => (Glyph::Check, "Done"),
        };
        let main = what == Do::Done;
        let fill = if main { p.accent } else { p.raised };
        let fill = if pressed == Some(what) { mix(fill, p.text, 0.18) } else { fill };
        let colour = match what {
            Do::Done => crate::look::on(p.accent),
            Do::Undo if !can_undo => mix(p.raised, p.text, 0.35),
            _ => p.text,
        };
        v.push(Item::Box {
            rect,
            radius: rect.h / 2.0,
            fill,
            alpha: 1.0,
            edge: None,
            skin: if main { Skin::On } else { Skin::Button },
        });
        let (x, y) = (rect.x + 14.0, rect.y + (rect.h - ICON) / 2.0);
        v.push(Item::Image { rect: Rect::new(x, y, ICON, ICON), key: glyph(g, colour) });
        let left = Rect::new(x + ICON + 5.0, rect.y, rect.w - ICON - 24.0, rect.h);
        v.push(Item::Label { rect: left, text: text.to_owned(), size: 12.5, colour });
    }
    v
}

/// Where a picture of `size` (px) is on a panel of `panel` (logical px, `scale`): all of it where
/// it was taken; the panel turned since, whole and in the middle.
pub fn fit(size: (i32, i32), panel: (f64, f64), scale: f64) -> Rect {
    let (w, h) = (size.0 as f64 / scale, size.1 as f64 / scale);
    if (w - panel.0).abs() < 1.5 && (h - panel.1).abs() < 1.5 {
        return Rect::new(0.0, 0.0, panel.0, panel.1);
    }
    let k = (panel.0 / w).min(panel.1 / h);
    let (w, h) = (w * k, h * k);
    Rect::new((panel.0 - w) / 2.0, (panel.1 - h) / 2.0, w, h)
}

/// A new file in `dir` named as GNOME names screenshots, `stamp` the time; a number when there is
/// one of that second (as the shell's, duoshell/penmodel.py).
pub fn file_name(dir: &Path, stamp: &str, there: impl Fn(&Path) -> bool) -> PathBuf {
    let plain = dir.join(format!("Screenshot from {stamp}.png"));
    if !there(&plain) {
        return plain;
    }
    (2..).map(|n| dir.join(format!("Screenshot from {stamp} ({n}).png"))).find(|p| !there(p)).unwrap_or(plain)
}

/// What the pen is doing.
#[derive(Debug, Clone, Default)]
enum Doing {
    #[default]
    Nothing,
    /// The stroke so far, and how many of its pieces are drawn for good.
    Drawing(Stroke, usize),
    Erasing,
    Looping(Vec<(f32, f32)>),
    /// Moving what the lasso took: from where, how far.
    Moving((f32, f32), (f32, f32)),
}

/// The picture while it is there.
struct On {
    output: String,
    size: (i32, i32),
    rgba: Arc<Vec<u8>>,
    picture: MemoryRenderBuffer,
    /// The ink that stays, and what the pen is drawing (or moving) now.
    done: MemoryRenderBuffer,
    live: MemoryRenderBuffer,
    live_covers: f32,
    live_by: (f32, f32),
    live_area: Area,
    sketch: Sketch,
    doing: Doing,
    /// The pen brought it or drew on it: fingers (the hand it is held with) do not draw.
    by_pen: bool,
    /// A finger that went down on a button (none any more: it slid off).
    pressed: Option<(u32, Option<Do>)>,
    /// A finger drawing.
    finger: Option<u32>,
    items: Vec<Item>,
}

/// The state.
#[derive(Default)]
pub struct Annotate {
    painter: Painter,
    on: Option<On>,
    /// The last picture done, as PNG: what the clipboard gives out.
    copied: Option<Arc<Vec<u8>>>,
}

/// An empty picture of `size`, to draw ink in.
fn ink_buffer(size: (i32, i32)) -> MemoryRenderBuffer {
    // premultiplied RGBA in memory, as tiny-skia has it
    MemoryRenderBuffer::new(Fourcc::Abgr8888, size, 1, Transform::Normal, None)
}

/// Change `buffer`'s pixels with `how`, which says where.
fn ink(buffer: &mut MemoryRenderBuffer, how: impl FnOnce(&mut [u8]) -> Area) -> Area {
    let mut changed = Area::default();
    let _ = buffer.render().draw(|pixels| {
        changed = how(pixels);
        let damage = (!changed.is_empty()).then(|| {
            Rectangle::<i32, Buffer>::new((changed.x0, changed.y0).into(), (changed.w(), changed.h()).into())
        });
        Ok::<_, std::convert::Infallible>(damage.into_iter().collect())
    });
    changed
}

impl Annotate {
    /// For `get_state`.
    pub fn summary(&self) -> serde_json::Value {
        match &self.on {
            None => serde_json::Value::Null,
            Some(on) => serde_json::json!({ "output": on.output, "strokes": on.sketch.strokes.len() }),
        }
    }

    /// The picture and its ink on `output`, put in front of `elements`.
    pub fn put_in_front(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        panel: Option<(f64, f64)>,
        elements: &mut Vec<Element>,
    ) {
        let name = output.name();
        let (Some(on), Some(panel)) = (self.on.as_ref().filter(|on| on.output == name), panel) else {
            return;
        };
        let scale = output.current_scale().fractional_scale();
        let at = fit(on.size, panel, scale);
        let mut front = Vec::new();
        if matches!(on.doing, Doing::Nothing) {
            let key = format!("annotate/{name}");
            front.extend(self.painter.elements(renderer, &key, &on.items, scale, None));
        }
        let layers = [
            (&on.live, on.live_covers, on.live_by),
            (&on.done, 1.0, (0.0, 0.0)),
            (&on.picture, 1.0, (0.0, 0.0)),
        ];
        for (buffer, alpha, by) in layers {
            front.extend(layer(renderer, buffer, on.size, at, scale, alpha, by));
        }
        if at.w + 1.0 < panel.0 || at.h + 1.0 < panel.1 {
            let all = Rect::new(0.0, 0.0, panel.0, panel.1);
            let dark = Item::Box {
                rect: all,
                radius: 0.0,
                fill: [0.07; 3],
                alpha: 1.0,
                edge: None,
                skin: Skin::Plain,
            };
            front.extend(self.painter.elements(
                renderer,
                &format!("annotate/{name}/round"),
                &[dark],
                scale,
                None,
            ));
        }
        elements.splice(0..0, front);
    }
}

/// One layer of the picture (`size` px) in `at`, moved `by` px of it.
fn layer(
    renderer: &mut GlesRenderer,
    buffer: &MemoryRenderBuffer,
    size: (i32, i32),
    at: Rect,
    scale: f64,
    alpha: f32,
    by: (f32, f32),
) -> Option<Element> {
    let k = at.w * scale / size.0 as f64;
    let location: Point<f64, Physical> =
        ((at.x * scale + by.0 as f64 * k).round(), (at.y * scale + by.1 as f64 * k).round()).into();
    let logical: Size<i32, Logical> = (at.w.round() as i32, at.h.round() as i32).into();
    // Where it was taken it is drawn pixel for pixel: the panel's logical size is a whole number
    // and comes back a pixel too wide (538 x 2.5 = 1345 of 1344), so as much is asked of it (its
    // edge again), or every letter would be a little soft.
    let whole = (at.x == 0.0 && at.y == 0.0).then(|| {
        let px = |v: i32| (v as f64 * scale).round();
        Size::<f64, Logical>::from((px(logical.w), px(logical.h)))
    });
    let src = whole.unwrap_or_else(|| (size.0 as f64, size.1 as f64).into());
    MemoryRenderBufferRenderElement::from_buffer(
        renderer,
        location,
        buffer,
        (alpha < 1.0).then_some(alpha),
        Some(Rectangle::from_size(src)),
        Some(logical),
        ElementKind::Unspecified,
    )
    .map_err(|err| warn!(?err, "a screenshot's layer could not be drawn"))
    .ok()
    .map(Element::Icon)
}

impl On {
    /// The ink of what is being drawn taken away.
    fn live_clear(&mut self) {
        let (size, area) = (self.size, std::mem::take(&mut self.live_area));
        ink(&mut self.live, |px| sketch::wipe(px, size, area));
        self.live_by = (0.0, 0.0);
        self.live_covers = 1.0;
    }

    /// `area` of the ink that stays drawn anew, without the strokes `but`.
    fn redraw(&mut self, area: Area, but: &[usize]) {
        let (size, strokes) = (self.size, &self.sketch.strokes);
        ink(&mut self.done, |px| {
            let those = strokes.iter().enumerate().filter(|(i, _)| !but.contains(i)).map(|(_, s)| s);
            sketch::redraw(px, size, area, those)
        });
    }

    /// The pen came down at (`x`, `y`) with `tool`.
    fn down(&mut self, tool: Tool, stroke: Stroke, (x, y, p): sketch::Spot, reach: f32) {
        self.up();
        match tool {
            Tool::Draw => {
                self.sketch.chosen.clear();
                self.live_covers = stroke.kind.covers();
                self.doing = Doing::Drawing(Stroke { points: vec![(x, y, p)], ..stroke }, 0);
            }
            Tool::Eraser => {
                self.doing = Doing::Erasing;
                self.rub(x, y, reach);
            }
            Tool::Lasso if self.sketch.chosen_area().has(x, y) => {
                // what it took, lifted off the rest
                let (area, chosen, size) = (self.sketch.chosen_area(), self.sketch.chosen.clone(), self.size);
                self.redraw(area, &chosen);
                let lifted: Vec<&Stroke> =
                    chosen.iter().filter_map(|&i| self.sketch.strokes.get(i)).collect();
                self.live_area = ink(&mut self.live, |px| sketch::redraw(px, size, area, lifted.into_iter()));
                self.doing = Doing::Moving((x, y), (0.0, 0.0));
            }
            Tool::Lasso => {
                self.sketch.chosen.clear();
                self.doing = Doing::Looping(vec![(x, y)]);
            }
        }
    }

    fn rub(&mut self, x: f32, y: f32, reach: f32) {
        let gone = self.sketch.erase_at(x, y, reach);
        if !gone.is_empty() {
            self.redraw(gone, &[]);
        }
    }

    /// It moved there. `loop_ink`: the lasso's line.
    fn moved(&mut self, (x, y, p): sketch::Spot, reach: f32, loop_ink: &Stroke) {
        let size = self.size;
        match &mut self.doing {
            Doing::Nothing => {}
            Doing::Drawing(stroke, drawn) => {
                let last = stroke.points[stroke.points.len() - 1];
                if (x - last.0).hypot(y - last.1) < STEP {
                    return;
                }
                stroke.points.push((x, y, p));
                // all but the last piece are as they will stay
                let to = stroke.pieces() - 1;
                let (from, stroke) = (std::mem::replace(drawn, to), &*stroke);
                let new = ink(&mut self.live, |px| stroke.draw_into(px, size, from, to));
                self.live_area = self.live_area.and(new);
            }
            Doing::Erasing => self.rub(x, y, reach),
            Doing::Looping(points) => {
                let last = points[points.len() - 1];
                if (x - last.0).hypot(y - last.1) < 3.0 {
                    return;
                }
                points.push((x, y));
                let piece = Stroke { points: vec![(last.0, last.1, 0.5), (x, y, 0.5)], ..loop_ink.clone() };
                let new = ink(&mut self.live, |px| piece.draw_into(px, size, 0, piece.pieces()));
                self.live_area = self.live_area.and(new);
            }
            Doing::Moving(from, by) => {
                *by = (x - from.0, y - from.1);
                self.live_by = *by;
            }
        }
    }

    /// It lifted.
    fn up(&mut self) {
        match std::mem::take(&mut self.doing) {
            Doing::Nothing => return,
            Doing::Drawing(stroke, _) => {
                let (size, area) = (self.size, stroke.area());
                ink(&mut self.done, |px| sketch::lay(px, size, area, &stroke));
                self.sketch.add(stroke);
            }
            Doing::Erasing => self.sketch.erase_end(),
            Doing::Looping(points) => self.sketch.choose(&points),
            Doing::Moving(_, (dx, dy)) => {
                let was = self.sketch.chosen_area();
                let changed = self.sketch.shift(dx, dy);
                self.redraw(changed.and(was), &[]);
            }
        }
        self.live_clear();
    }
}

impl DuoWc {
    /// Whether a screenshot is being drawn on on `output` (every touch there is its).
    pub fn annotate_on(&self, output: &str) -> bool {
        self.annotate.on.as_ref().is_some_and(|on| on.output == output)
    }

    /// Take `output`'s picture and draw on it.
    pub fn annotate_start(&mut self, output: &str, by_pen: bool) {
        if self.annotate_on(output) {
            return;
        }
        if self.annotate.on.is_some() {
            self.annotate_end(true, "another screenshot");
        }
        if self.lock.locked || self.ambient.is_some() || !self.panel_shows(output) {
            return;
        }
        self.pen_menu_gone("a screenshot");
        let started = std::time::Instant::now();
        let (w, h, rgba) = match self.screenshot(output) {
            Ok(picture) => picture,
            Err(err) => {
                warn!(output, %err, "no screenshot to draw on");
                let event = serde_json::json!({ "event": "screenshot_failed", "error": err.to_string() });
                crate::ipc::broadcast_trusted(self, &event);
                return;
            }
        };
        let size = (w, h);
        let opaque = Some(vec![Rectangle::<i32, Buffer>::from_size((w, h).into())]);
        let picture =
            MemoryRenderBuffer::from_slice(&rgba, Fourcc::Abgr8888, size, 1, Transform::Normal, opaque);
        info!(output, w, h, ms = started.elapsed().as_millis() as u64, "a screenshot to draw on");
        // a pen taken up for a new picture writes
        self.pens.shot.tool = Tool::Draw;
        self.annotate.on = Some(On {
            output: output.to_owned(),
            size,
            rgba: Arc::new(rgba),
            picture,
            done: ink_buffer(size),
            live: ink_buffer(size),
            live_covers: 1.0,
            live_by: (0.0, 0.0),
            live_area: Area::default(),
            sketch: Sketch::default(),
            doing: Doing::Nothing,
            by_pen,
            pressed: None,
            finger: None,
            items: Vec::new(),
        });
        self.events_dirty = true;
        self.queue_redraw_all();
    }

    /// Put the picture away; `keep`: into its file and the clipboard, with its ink.
    pub fn annotate_end(&mut self, keep: bool, why: &str) {
        let Some(mut on) = self.annotate.on.take() else {
            return;
        };
        on.up();
        info!(why, keep, strokes = on.sketch.strokes.len(), "the screenshot drawn on is done");
        if let Some((slot, _)) = on.pressed {
            self.touch_slots.remove(&slot);
        }
        if let Some(slot) = on.finger {
            self.touch_slots.remove(&slot);
        }
        self.events_dirty = true;
        self.queue_redraw_all();
        if keep {
            self.annotate_keep(on.rgba, on.size, on.sketch.strokes);
        }
    }

    /// Write the picture with its ink to a file, in a thread; then say so.
    fn annotate_keep(&mut self, rgba: Arc<Vec<u8>>, size: (i32, i32), strokes: Vec<Stroke>) {
        let (tell, told) = channel::channel::<Result<(PathBuf, Vec<u8>), String>>();
        let inserted = self.loop_handle.insert_source(told, |event, _, state: &mut DuoWc| {
            let channel::Event::Msg(written) = event else {
                return;
            };
            let event = match written {
                Ok((path, png)) => {
                    info!(path = %path.display(), "screenshot written");
                    state.annotate.copied = Some(Arc::new(png));
                    smithay::wayland::selection::data_device::set_data_device_selection(
                        &state.display_handle,
                        &state.seat,
                        vec![PNG.to_owned()],
                        Copied::Picture,
                    );
                    serde_json::json!({ "event": "screenshot_saved", "path": path, "copied": true })
                }
                Err(err) => {
                    warn!(err, "the screenshot could not be written");
                    serde_json::json!({ "event": "screenshot_failed", "error": err })
                }
            };
            crate::ipc::broadcast_trusted(state, &event);
        });
        if let Err(err) = inserted {
            warn!(%err, "the screenshot cannot be followed");
            return;
        }
        let spawned = std::thread::Builder::new().name("duo-wc-sketch".into()).spawn(move || {
            let _ = tell.send(write(&rgba, size, &strokes).map_err(|e| format!("{e:#}")));
        });
        if let Err(err) = spawned {
            warn!(%err, "no thread for the screenshot");
        }
    }

    /// The clipboard's picture, into `to`.
    pub fn annotate_paste(&self, to: std::os::fd::OwnedFd) {
        let Some(png) = self.annotate.copied.clone() else {
            return;
        };
        // a thread: the app reads as slowly as it likes
        let _ = std::thread::Builder::new().name("duo-wc-paste".into()).spawn(move || {
            let _ = std::fs::File::from(to).write_all(&png);
        });
    }

    pub fn annotate_undo(&mut self) {
        let Some(on) = self.annotate.on.as_mut() else {
            return;
        };
        on.up();
        if let Some(area) = on.sketch.undo() {
            on.redraw(area, &[]);
        }
        self.queue_redraw_all();
    }

    /// `at` (global) in the picture's pixels, and how many of them a logical px is.
    fn annotate_point(&self, at: Point<f64, Logical>) -> Option<((f32, f32), f64)> {
        let on = self.annotate.on.as_ref()?;
        let output = self.output_by_name(&on.output)?;
        let g = self.space.output_geometry(&output)?;
        let scale = output.current_scale().fractional_scale();
        let panel = (g.size.w as f64, g.size.h as f64);
        let place = fit(on.size, panel, scale);
        // where it was taken a logical px is `scale` of its own, whatever the sizes round to
        let k = if place.x == 0.0 && place.y == 0.0 { scale } else { on.size.0 as f64 / place.w };
        let x = (at.x - g.loc.x as f64 - place.x) * k;
        let y = (at.y - g.loc.y as f64 - place.y) * k;
        Some(((x as f32, y as f32), k))
    }

    /// The button at `at` (global).
    fn annotate_button(&self, output: &str, at: Point<f64, Logical>) -> Option<Do> {
        let g = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o))?;
        let (x, y) = (at.x - g.loc.x as f64, at.y - g.loc.y as f64);
        buttons((g.size.w as f64, g.size.h as f64))
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(what, _)| what)
    }

    /// The pen's tip came down at `at` on `output`. -> false: not the picture's (a button, the
    /// menu: the tip is a finger there).
    pub fn annotate_pen_down(
        &mut self,
        output: &str,
        at: Point<f64, Logical>,
        pressure: f64,
        rubber: bool,
    ) -> bool {
        if !self.annotate_on(output) || self.pen_menu_on(output) || self.annotate_button(output, at).is_some()
        {
            return false;
        }
        if let Some(on) = self.annotate.on.as_mut() {
            on.by_pen = true;
        }
        self.annotate_down(at, pressure, rubber)
    }

    fn annotate_down(&mut self, at: Point<f64, Logical>, pressure: f64, rubber: bool) -> bool {
        let Some(((x, y), k)) = self.annotate_point(at) else {
            return false;
        };
        let pen = self.pens.shot;
        let tool = if rubber { Tool::Eraser } else { pen.tool };
        let Some(on) = self.annotate.on.as_mut() else {
            return false;
        };
        let stroke = Stroke {
            kind: pen.kind,
            rgb: pen.colour().rgb().map(|c| (c * 255.0).round() as u8),
            width: (pen.line() * on.size.0.min(on.size.1) as f64) as f32,
            points: Vec::new(),
        };
        on.down(tool, stroke, (x, y, pressure as f32), (ERASER * k) as f32);
        self.queue_redraw_all();
        true
    }

    pub fn annotate_pen_motion(&mut self, at: Point<f64, Logical>, pressure: f64) {
        let Some(((x, y), k)) = self.annotate_point(at) else {
            return;
        };
        let accent = crate::look::palette().accent.map(|c| (c * 255.0).round() as u8);
        let Some(on) = self.annotate.on.as_mut() else {
            return;
        };
        let line = Stroke {
            kind: crate::pentool::Kind::Marker,
            rgb: accent,
            width: (1.5 * k) as f32,
            points: Vec::new(),
        };
        on.moved((x, y, pressure as f32), (ERASER * k) as f32, &line);
        let output = on.output.clone();
        if let Some(o) = self.output_by_name(&output) {
            self.queue_redraw_output(&o);
        }
    }

    pub fn annotate_pen_up(&mut self) {
        if let Some(on) = self.annotate.on.as_mut() {
            on.up();
            self.queue_redraw_all();
        }
    }

    // -- fingers -----------------------------------------------------------------------------------

    /// A finger (or the tip on a button) down on the picture's panel.
    pub fn annotate_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) -> bool {
        if !self.annotate_on(output) {
            return false;
        }
        self.touch_slots.insert(slot, crate::state::TouchSlot::held(output, at, 0));
        let button = self.annotate_button(output, at);
        let fingers_write = self.shade.finger_writes();
        let Some(on) = self.annotate.on.as_mut() else {
            return true;
        };
        if let Some(what) = button {
            on.pressed = Some((slot, Some(what)));
        } else if (fingers_write || !on.by_pen)
            && slot != crate::tablet::PEN_TOUCH_SLOT
            && on.finger.is_none()
            && matches!(on.doing, Doing::Nothing)
        {
            on.finger = Some(slot);
            self.annotate_down(at, 0.5, false);
        }
        self.queue_redraw_all();
        true
    }

    /// Whether this finger is the picture's.
    pub fn annotate_touching(&self, slot: u32) -> bool {
        self.annotate
            .on
            .as_ref()
            .is_some_and(|on| on.finger == Some(slot) || on.pressed.is_some_and(|(s, _)| s == slot))
    }

    pub fn annotate_touch_motion(&mut self, slot: u32, at: Point<f64, Logical>) {
        let Some(on) = self.annotate.on.as_ref() else {
            return;
        };
        if on.finger == Some(slot) {
            self.annotate_pen_motion(at, 0.5);
        } else if let Some((s, Some(what))) = on.pressed {
            // slid off its button, it presses nothing
            if s == slot && self.annotate_button(&on.output, at) != Some(what) {
                if let Some(on) = self.annotate.on.as_mut() {
                    on.pressed = Some((slot, None));
                }
                self.queue_redraw_all();
            }
        }
    }

    pub fn annotate_touch_up(&mut self, slot: u32) -> bool {
        if !self.annotate_touching(slot) {
            return false;
        }
        self.touch_slots.remove(&slot);
        let Some(on) = self.annotate.on.as_mut() else {
            return true;
        };
        if on.finger.take_if(|s| *s == slot).is_some() {
            self.annotate_pen_up();
            return true;
        }
        match on.pressed.take().and_then(|(_, what)| what) {
            Some(Do::Discard) => self.annotate_end(false, "thrown away"),
            Some(Do::Undo) => self.annotate_undo(),
            Some(Do::Done) => self.annotate_end(true, "done"),
            None => {}
        }
        true
    }

    pub fn annotate_touch_cancel(&mut self) {
        let Some(on) = self.annotate.on.as_mut() else {
            return;
        };
        let slots: Vec<u32> = on.finger.take().into_iter().chain(on.pressed.take().map(|p| p.0)).collect();
        for slot in slots {
            self.touch_slots.remove(&slot);
        }
        self.annotate_pen_up();
    }

    // -- frames ------------------------------------------------------------------------------------

    /// Bring what is drawn up to date (each turn of the loop).
    pub fn annotate_update(&mut self) {
        let Some(on) = self.annotate.on.as_ref() else {
            return;
        };
        let name = on.output.clone();
        let drawn = !on.sketch.strokes.is_empty() || matches!(on.doing, Doing::Drawing(..));
        if self.lock.locked || self.ambient.is_some() || !self.is_lit(&name) {
            self.annotate_end(drawn, "the screen went");
            return;
        }
        let place = self.output_by_name(&name).and_then(|o| {
            let g = self.space.output_geometry(&o)?;
            Some((o.current_scale().fractional_scale(), (g.size.w as f64, g.size.h as f64)))
        });
        let Some((scale, panel)) = place else {
            self.annotate_end(drawn, "its panel went");
            return;
        };
        let p = crate::look::palette();
        let px = (ICON * scale).round().max(1.0) as u32;
        let wanted: std::cell::RefCell<Vec<(String, Glyph, [u8; 3])>> = Default::default();
        let glyph = |g: Glyph, colour: Rgb| {
            let rgb = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
            let key = crate::lineicons::key(g, px, rgb);
            wanted.borrow_mut().push((key.clone(), g, rgb));
            key
        };
        let Some(on) = self.annotate.on.as_mut() else {
            return;
        };
        // round the edge: a picture is in front of the apps
        let (w, h) = panel;
        let edges =
            [(0.0, 0.0, w, EDGE), (0.0, h - EDGE, w, EDGE), (0.0, 0.0, EDGE, h), (w - EDGE, 0.0, EDGE, h)];
        let mut items: Vec<Item> = edges
            .into_iter()
            .map(|(x, y, w, h)| Item::Box {
                rect: Rect::new(x, y, w, h),
                radius: 0.0,
                fill: p.accent,
                alpha: 1.0,
                edge: None,
                skin: Skin::Plain,
            })
            .collect();
        let chosen = on.sketch.chosen_area();
        if !chosen.is_empty() {
            // what the lasso took
            let at = fit(on.size, panel, scale);
            let k = at.w / on.size.0 as f64;
            let rect = Rect::new(
                at.x + chosen.x0 as f64 * k - 4.0,
                at.y + chosen.y0 as f64 * k - 4.0,
                chosen.w() as f64 * k + 8.0,
                chosen.h() as f64 * k + 8.0,
            );
            items.push(Item::Box {
                rect,
                radius: 6.0,
                fill: p.accent,
                alpha: 0.1,
                edge: Some((1.5, p.accent)),
                skin: Skin::Plain,
            });
        }
        items.extend(view(panel, on.pressed.and_then(|(_, what)| what), on.sketch.can_undo(), &p, &glyph));
        let changed = items != on.items;
        on.items = items;
        for (key, g, rgb) in wanted.into_inner() {
            if !self.annotate.painter.has_image(&key) {
                if let Some(pixels) = crate::lineicons::render(g, px, rgb) {
                    self.annotate.painter.set_image(&key, &pixels, (px as i32, px as i32));
                }
            }
        }
        if changed {
            self.queue_redraw_all();
        }
    }

    /// The interface's colours changed.
    pub fn annotate_restyle(&mut self) {
        self.annotate.painter.forget_images();
    }
}

/// The picture with its ink, as a PNG file; -> where, and its bytes.
fn write(rgba: &[u8], size: (i32, i32), strokes: &[Stroke]) -> anyhow::Result<(PathBuf, Vec<u8>)> {
    use anyhow::Context as _;
    let mut picture = rgba.to_vec();
    if !strokes.is_empty() {
        let mut ink = vec![0u8; rgba.len()];
        sketch::redraw(&mut ink, size, Area::of_size(size), strokes.iter());
        sketch::flatten(&mut picture, &ink);
    }
    // a screen is opaque, whatever its picture's alpha says
    picture.chunks_exact_mut(4).for_each(|px| px[3] = 255);
    let png = crate::screenshot::png_bytes(size.0, size.1, &picture)?;
    let home = std::env::var_os("HOME").map(PathBuf::from).context("no HOME")?;
    let dir = home.join("Pictures").join("Screenshots");
    std::fs::create_dir_all(&dir).with_context(|| format!("failed to make {}", dir.display()))?;
    let path = file_name(&dir, &crate::shadestate::now_as("%Y-%m-%d %H-%M-%S"), |p| p.exists());
    std::fs::write(&path, &png).with_context(|| format!("failed to write {}", path.display()))?;
    Ok((path, png))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_are_on_the_panel_side_by_side() {
        for size in [(538.0, 757.0), (757.0, 538.0)] {
            let all = buttons(size);
            assert_eq!(all.iter().map(|b| b.0).collect::<Vec<_>>(), [Do::Discard, Do::Undo, Do::Done]);
            let panel = Rect::new(0.0, 0.0, size.0, size.1);
            assert!(panel.contains_rect(bar(&all)));
            for w in all.windows(2) {
                assert!(w[0].1.x + w[0].1.w < w[1].1.x, "apart");
            }
            assert!((bar(&all).center().0 - size.0 / 2.0).abs() < 0.01);
        }
    }

    #[test]
    fn a_picture_is_whole_where_it_was_taken_and_after_a_turn() {
        // the phone's panel: 1344 x 1892 px, 538 x 757 at 2.5
        let same = fit((1344, 1892), (538.0, 757.0), 2.5);
        assert_eq!(same, Rect::new(0.0, 0.0, 538.0, 757.0));
        let turned = fit((1344, 1892), (757.0, 538.0), 2.5);
        assert!(turned.h <= 538.01 && turned.w < 400.0, "{turned:?}");
        assert!((turned.center().0 - 378.5).abs() < 0.01);
        assert!((turned.w / turned.h - 1344.0 / 1892.0).abs() < 0.001, "its shape stays");
    }

    #[test]
    fn a_second_one_in_the_same_second_gets_a_number() {
        let dir = Path::new("/x");
        let one = file_name(dir, "2026-12-13 10-00-00", |_| false);
        assert_eq!(one, Path::new("/x/Screenshot from 2026-12-13 10-00-00.png"));
        let there = [one.clone(), dir.join("Screenshot from 2026-12-13 10-00-00 (2).png")];
        let three = file_name(dir, "2026-12-13 10-00-00", |p| there.iter().any(|t| t == p));
        assert_eq!(three, Path::new("/x/Screenshot from 2026-12-13 10-00-00 (3).png"));
    }

    #[test]
    fn everything_on_the_bar_is_in_it() {
        let name = |g: Glyph, _: Rgb| g.name();
        let size = (538.0, 757.0);
        let sheet = bar(&buttons(size));
        for p in [Palette::AFFLUENT, Palette::AFFLUENT_DARK] {
            for undo in [false, true] {
                let mut items = view(size, Some(Do::Undo), undo, &p, &name);
                for i in items.iter_mut().skip(1) {
                    let r = *i.rect_mut();
                    assert!(sheet.contains_rect(r), "{i:?}");
                }
            }
        }
    }
}
