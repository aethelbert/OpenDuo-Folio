//! The apps' icons for Folio's dock and app drawer, found in the icon theme and drawn by
//! duo-wc itself: SVG through resvg, PNG through the png crate, scaled with tiny-skia.
//!
//! **Finding one** follows the XDG icon theme rules closely enough for app icons: the session's
//! theme, the themes it inherits, then hicolor, then `/usr/share/pixmaps`; in each theme the
//! directory of exactly the size asked first, then scalable ones, then the nearest larger,
//! then the nearest smaller; SVG before PNG. An absolute `Icon=` path is used as it is.
//!
//! **Shapes**: "as drawn" leaves the icon alone; a rounded square (the default since the owner's
//! "Fix the icons so they're theme appropriate", 2026-12-12) or a circle puts the icon, scaled
//! to [`PLATE_SHARE`] of the side, on a plate of that shape in the interface's card colour with
//! a hairline round it ([`plate_colours`]), the way Android puts icons not made for masking on a
//! plate: desktop icons have outlines of their own that a cut would clip. Every app then has the
//! same shape and ground, whoever drew its icon (GNOME, Mozilla, an Android app).
//!
//! **Never on the compositor's thread**: [`IconWorker`] rasterises on a thread of its own (and
//! keeps a disk cache under `$XDG_CACHE_HOME/duo-wc/icons`); finished icons come back to the
//! event loop through a calloop channel. Pixels are premultiplied BGRA (`Argb8888`), square.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use resvg::tiny_skia;

use crate::dockprefs::Shape;

/// The icon's share of the side on a plate.
pub const PLATE_SHARE: f64 = 0.70;
/// The plate's corner as a share of its side (the design's 8 px at a 36 px icon).
pub const PLATE_CORNER: f32 = 0.22;

/// The plate's colour and its hairline's in the interface's colours now: its cards' colour, the
/// line a little towards its text.
pub fn plate_colours() -> ([u8; 3], [u8; 3]) {
    let p = crate::look::palette();
    let bytes = |c: crate::look::Rgb| c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    (bytes(p.raised), bytes(crate::look::mix(p.raised, p.text, 0.14)))
}

/// The plate's corner as a share of its side in `theme`: none on a theme of square corners.
fn plate_corner(theme: crate::look::Theme) -> f32 {
    if theme.corner() > 0.0 {
        PLATE_CORNER
    } else {
        0.0
    }
}

/// How a theme directory's icons fit a size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirKind {
    /// One size.
    Fixed,
    /// Any size from `min` to `max`.
    Scalable,
    /// `size` give or take `threshold`.
    Threshold,
}

/// A directory of a theme (`index.theme`).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeDir {
    /// Relative to the theme's folder (`48x48/apps`).
    pub path: String,
    /// Its icons' size (times its scale: in pixels).
    pub size: u32,
    /// How it fits.
    pub kind: DirKind,
    /// Scalable: from (pixels).
    pub min: u32,
    /// Scalable: to (pixels).
    pub max: u32,
    /// Threshold (pixels).
    pub threshold: u32,
}

/// An icon theme.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// Its name.
    pub name: String,
    /// Its folders (a theme may be in several data dirs: the user's, the system's).
    pub roots: Vec<PathBuf>,
    /// Its directories.
    pub dirs: Vec<ThemeDir>,
    /// The themes it inherits.
    pub inherits: Vec<String>,
}

/// The theme `name` in the data dirs' `icons` folders.
pub fn load_theme(name: &str, data_dirs: &[PathBuf]) -> Option<Theme> {
    let roots: Vec<PathBuf> =
        data_dirs.iter().map(|d| d.join("icons").join(name)).filter(|r| r.is_dir()).collect();
    let text = roots.iter().find_map(|r| std::fs::read_to_string(r.join("index.theme")).ok())?;
    // the groups of index.theme: [name] -> key=value
    let mut groups: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(group) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            groups.push((group.to_owned(), Vec::new()));
        } else if let (Some((key, value)), Some(last)) = (line.split_once('='), groups.last_mut()) {
            last.1.push((key.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let group = |name: &str| groups.iter().find(|(g, _)| g == name).map(|(_, keys)| keys);
    let head = group("Icon Theme")?;
    let get =
        |keys: &Vec<(String, String)>, key: &str| keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let split = |v: Option<String>| -> Vec<String> {
        v.unwrap_or_default().split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
    };
    let mut names = split(get(head, "Directories"));
    names.extend(split(get(head, "ScaledDirectories")));
    let dirs = names
        .into_iter()
        .filter_map(|path| {
            let keys = group(&path)?;
            let num = |key: &str| get(keys, key).and_then(|v| v.parse::<u32>().ok());
            let size = num("Size")?;
            let scale = num("Scale").unwrap_or(1).max(1);
            let kind = match get(keys, "Type").as_deref() {
                Some("Fixed") => DirKind::Fixed,
                Some("Scalable") => DirKind::Scalable,
                _ => DirKind::Threshold,
            };
            Some(ThemeDir {
                size: size * scale,
                kind,
                min: num("MinSize").unwrap_or(size) * scale,
                max: num("MaxSize").unwrap_or(size) * scale,
                threshold: num("Threshold").unwrap_or(2) * scale,
                path,
            })
        })
        .collect();
    Some(Theme { name: name.to_owned(), roots, dirs, inherits: split(get(head, "Inherits")) })
}

/// The theme `name`, the themes it inherits (each once), then hicolor.
pub fn theme_chain(name: &str, data_dirs: &[PathBuf]) -> Vec<Theme> {
    let mut out: Vec<Theme> = Vec::new();
    let mut todo = vec![name.to_owned()];
    while let Some(next) = todo.pop() {
        if next == "hicolor" || out.iter().any(|t| t.name == next) {
            continue;
        }
        if let Some(theme) = load_theme(&next, data_dirs) {
            // depth first, in the order the theme names them
            todo.extend(theme.inherits.iter().rev().cloned());
            out.push(theme);
        }
    }
    out.extend(load_theme("hicolor", data_dirs));
    out
}

/// The places to look for icon `name` at `size_px`, best first (nothing is read).
pub fn candidates(name: &str, size_px: u32, themes: &[Theme], pixmaps: &Path) -> Vec<PathBuf> {
    if name.starts_with('/') {
        return vec![PathBuf::from(name)];
    }
    // A name is one word of the themes: with a slash in it, it would be a path, out of them too,
    // and pass for a theme's own file (a notification's is an app's: rasterise_outside).
    if name.contains('/') {
        return Vec::new();
    }
    let mut out = Vec::new();
    for theme in themes {
        let exact = |d: &ThemeDir| match d.kind {
            DirKind::Fixed => d.size == size_px,
            DirKind::Threshold => d.size.abs_diff(size_px) <= d.threshold,
            DirKind::Scalable => false,
        };
        let mut order: Vec<&ThemeDir> = theme.dirs.iter().filter(|d| exact(d)).collect();
        let mut scalable: Vec<&ThemeDir> =
            theme.dirs.iter().filter(|d| d.kind == DirKind::Scalable).collect();
        // a scalable directory whose range holds the size before one that does not
        scalable.sort_by_key(|d| !(d.min <= size_px && size_px <= d.max));
        order.extend(scalable);
        let mut larger: Vec<&ThemeDir> = theme
            .dirs
            .iter()
            .filter(|d| d.kind != DirKind::Scalable && !exact(d) && d.size > size_px)
            .collect();
        larger.sort_by_key(|d| d.size);
        let mut smaller: Vec<&ThemeDir> = theme
            .dirs
            .iter()
            .filter(|d| d.kind != DirKind::Scalable && !exact(d) && d.size < size_px)
            .collect();
        smaller.sort_by_key(|d| std::cmp::Reverse(d.size));
        order.extend(larger);
        order.extend(smaller);
        for dir in order {
            for root in &theme.roots {
                for ext in ["svg", "png"] {
                    out.push(root.join(&dir.path).join(format!("{name}.{ext}")));
                }
            }
        }
    }
    for ext in ["svg", "png"] {
        out.push(pixmaps.join(format!("{name}.{ext}")));
    }
    out
}

/// The first of [`candidates`] that exists.
pub fn find(name: &str, size_px: u32, themes: &[Theme], pixmaps: &Path) -> Option<PathBuf> {
    candidates(name, size_px, themes, pixmaps).into_iter().find(|p| p.is_file())
}

/// Where icon `name` is, and whether it is its symbolic one: Adwaita keeps only the symbolic
/// versions of many names (`mail-unread`: `mail-unread-symbolic`), which a notification asks for.
pub fn locate(name: &str, size_px: u32, themes: &[Theme], pixmaps: &Path) -> Option<(PathBuf, bool)> {
    if let Some(path) = find(name, size_px, themes, pixmaps) {
        return Some((path, name.ends_with("-symbolic")));
    }
    locate_symbolic(name, size_px, themes, pixmaps).map(|p| (p, true))
}

/// The symbolic version of icon `name` (one line drawing, to be tinted), where a theme has it.
pub fn locate_symbolic(name: &str, size_px: u32, themes: &[Theme], pixmaps: &Path) -> Option<PathBuf> {
    if name.starts_with('/') {
        return None;
    }
    find(&format!("{}-symbolic", name.trim_end_matches("-symbolic")), size_px, themes, pixmaps)
}

/// An icon file larger than this is not read (a notification may name any file: the phone has
/// no swap).
const MAX_ICON_BYTES: u64 = 4 << 20;

/// Nor is a picture of more pixels than this unpacked: a few bytes can claim any size, and
/// memory that is not there ends duo-wc.
const MAX_ICON_PIXELS: u64 = 2048 * 2048;

/// Whether a `w` x `h` picture is more than [`MAX_ICON_PIXELS`].
fn too_big(w: u32, h: u32) -> bool {
    w as u64 * h as u64 > MAX_ICON_PIXELS
}

/// A file's bytes when it is at most `cap` long, and whether the file is root's (installed
/// with the system, not an app's).
fn read_capped(path: &Path, cap: u64) -> Option<(Vec<u8>, bool)> {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if meta.len() > cap {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(cap + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= cap).then_some((bytes, meta.uid() == 0))
}

/// The icon in `path` at `size_px` square in `shape`: premultiplied BGRA, or None when the
/// file cannot be read or drawn.
pub fn rasterise(path: &Path, size_px: u32, shape: Shape) -> Option<Vec<u8>> {
    rasterise_from(path, size_px, shape, false)
}

/// [`rasterise`] for a file that a notification names. Any app may send one, a sandboxed one
/// too, and an SVG can ask for as much memory as it likes (a pattern of any size): only
/// root's are drawn.
pub fn rasterise_outside(path: &Path, size_px: u32, shape: Shape) -> Option<Vec<u8>> {
    rasterise_from(path, size_px, shape, true)
}

fn rasterise_from(path: &Path, size_px: u32, shape: Shape, outside: bool) -> Option<Vec<u8>> {
    let (bytes, roots) = read_capped(path, MAX_ICON_BYTES)?;
    let side = size_px.max(1);
    let mut canvas = tiny_skia::Pixmap::new(side, side)?;
    let inner = if shape == Shape::App { side as f32 } else { side as f32 * PLATE_SHARE as f32 };
    let is_svg = path.extension().and_then(|e| e.to_str()) == Some("svg") || bytes.first() == Some(&b'<');
    if is_svg && outside && !roots {
        return None;
    }
    // the icon, drawn first so it can be put on the plate whole
    let mut icon = tiny_skia::Pixmap::new(side, side)?;
    if is_svg {
        let tree = resvg::usvg::Tree::from_data(&bytes, &resvg::usvg::Options::default()).ok()?;
        let (w, h) = (tree.size().width(), tree.size().height());
        let (scale, ox, oy) = fit(w, h, inner, side as f32);
        resvg::render(
            &tree,
            tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, ox, oy),
            &mut icon.as_mut(),
        );
    } else {
        let src = decode_png(&bytes)?;
        let (scale, ox, oy) = fit(src.width() as f32, src.height() as f32, inner, side as f32);
        let paint =
            tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
        icon.draw_pixmap(
            0,
            0,
            src.as_ref(),
            &paint,
            tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, ox, oy),
            None,
        );
    }
    if icon.data().chunks_exact(4).all(|p| p[3] == 0) {
        return None; // nothing drawn: not an icon after all
    }
    if let Some(plate) = plate_path(shape, side as f32) {
        let (ground, line) = plate_colours();
        fill(&mut canvas, &plate, ground);
        outline(&mut canvas, &plate, line, side as f32 / 48.0);
    }
    canvas.draw_pixmap(
        0,
        0,
        icon.as_ref(),
        &tiny_skia::PixmapPaint::default(),
        tiny_skia::Transform::identity(),
        None,
    );
    Some(bgra(canvas))
}

/// The scale and the offset that fit a `w` x `h` picture into `inner` px, centred in `side`.
fn fit(w: f32, h: f32, inner: f32, side: f32) -> (f32, f32, f32) {
    let scale = inner / w.max(h).max(1.0);
    (scale, (side - w * scale) / 2.0, (side - h * scale) / 2.0)
}

/// A PNG as a premultiplied RGBA pixmap.
fn decode_png(bytes: &[u8]) -> Option<tiny_skia::Pixmap> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    if too_big(reader.info().width, reader.info().height) {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let px = (w as usize).checked_mul(h as usize)?;
    let mut rgba = Vec::with_capacity(px * 4);
    let data = &buf[..info.buffer_size()];
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(data),
        png::ColorType::Rgb => {
            data.chunks_exact(3).for_each(|c| rgba.extend_from_slice(&[c[0], c[1], c[2], 255]))
        }
        png::ColorType::GrayscaleAlpha => {
            data.chunks_exact(2).for_each(|c| rgba.extend_from_slice(&[c[0], c[0], c[0], c[1]]))
        }
        png::ColorType::Grayscale => data.iter().for_each(|g| rgba.extend_from_slice(&[*g, *g, *g, 255])),
        png::ColorType::Indexed => return None, // expanded by normalize_to_color8
    }
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u16;
        for c in &mut p[..3] {
            *c = ((*c as u16 * a + 127) / 255) as u8;
        }
    }
    tiny_skia::Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(w, h)?)
}

/// The plate's outline for a shape (none for "as drawn").
fn plate_path(shape: Shape, side: f32) -> Option<tiny_skia::Path> {
    match shape {
        Shape::App => None,
        Shape::Circle => tiny_skia::PathBuilder::from_circle(side / 2.0, side / 2.0, side / 2.0),
        Shape::Squircle => {
            let inset = (side / 96.0).max(0.5); // the hairline inside the picture
            rounded(
                inset,
                inset,
                side - 2.0 * inset,
                side - 2.0 * inset,
                side * plate_corner(crate::look::theme()),
            )
        }
    }
}

/// A rounded rectangle.
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.552_284_8; // a quarter circle as a cubic
    let mut b = tiny_skia::PathBuilder::new();
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    b.close();
    b.finish()
}

/// A hairline `width` px round `path`.
fn outline(canvas: &mut tiny_skia::Pixmap, path: &tiny_skia::Path, rgb: [u8; 3], width: f32) {
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
    paint.anti_alias = true;
    let stroke = tiny_skia::Stroke { width: width.max(1.0), ..Default::default() };
    canvas.stroke_path(path, &paint, &stroke, tiny_skia::Transform::identity(), None);
}

fn fill(canvas: &mut tiny_skia::Pixmap, path: &tiny_skia::Path, rgb: [u8; 3]) {
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
    paint.anti_alias = true;
    canvas.fill_path(path, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
}

/// tiny-skia's premultiplied RGBA as premultiplied BGRA (Argb8888 in memory).
fn bgra(canvas: tiny_skia::Pixmap) -> Vec<u8> {
    let mut data = canvas.take();
    for p in data.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    data
}

/// An app without a usable icon: a drawn one (a rounded square in the interface's surface with
/// a window in its muted colour), in `shape`.
pub fn generic(size_px: u32, shape: Shape) -> Vec<u8> {
    let side = size_px.max(1);
    let s = side as f32;
    let Some(mut canvas) = tiny_skia::Pixmap::new(side, side) else {
        return Vec::new();
    };
    let outline = plate_path(shape, s).or_else(|| rounded(s * 0.08, s * 0.08, s * 0.84, s * 0.84, s * 0.22));
    if let Some(path) = outline {
        let p = crate::look::palette();
        let bytes = |c: crate::look::Rgb| c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        fill(&mut canvas, &path, bytes(crate::look::mix(p.surface, p.text, 0.08)));
    }
    if let Some(window) = rounded(s * 0.32, s * 0.34, s * 0.36, s * 0.30, s * 0.05) {
        let p = crate::look::palette();
        fill(&mut canvas, &window, p.muted.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
    }
    bgra(canvas)
}

/// An icon wanted: the app, its size in pixels, its shape.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconKey {
    /// The app's desktop ID (or a window's app_id without one; or the shade's own key).
    pub app: String,
    /// Pixels square.
    pub size_px: u32,
    /// The shape.
    pub shape: Shape,
    /// The icon's symbolic version in this colour where its theme has one, else as it is (the
    /// icons beside the taskbar's clock).
    pub tint: Option<[u8; 3]>,
}

/// Colour every pixel `rgb`, keeping its alpha (a symbolic icon's grey made the theme's
/// colour); premultiplied BGRA.
pub fn tint(pixels: &mut [u8], rgb: [u8; 3]) {
    for p in pixels.chunks_exact_mut(4) {
        let a = p[3] as u16;
        p[0] = ((rgb[2] as u16 * a + 127) / 255) as u8;
        p[1] = ((rgb[1] as u16 * a + 127) / 255) as u8;
        p[2] = ((rgb[0] as u16 * a + 127) / 255) as u8;
    }
}

/// The disk cache's file name for an icon file at a size and shape (the file's time in it:
/// an updated icon is drawn again).
pub fn cache_name(path: &Path, mtime: Option<std::time::SystemTime>, size_px: u32, shape: Shape) -> String {
    let mut h = DefaultHasher::new();
    // the plate too: other interface colours or a theme of square corners, other plates
    let plate = if shape == Shape::App {
        None
    } else {
        Some((plate_colours(), plate_corner(crate::look::theme()).to_bits()))
    };
    (path, mtime, size_px, shape, plate).hash(&mut h);
    format!("{:016x}-{size_px}.bgra", h.finish())
}

/// A request to the icon thread.
struct Job {
    key: IconKey,
    icon: Option<String>,
    /// From a notification: a file it names is an app's choice ([`rasterise_outside`]).
    outside: bool,
}

/// The icon thread: icons asked for with [`IconWorker::request`] come back to the event loop,
/// drawn (or the generic icon), through the callback given to [`IconWorker::new`].
pub struct IconWorker {
    jobs: std::sync::mpsc::Sender<Job>,
}

impl IconWorker {
    /// Start the thread; `on_ready` runs in the event loop for every finished icon.
    pub fn new<S: 'static>(
        handle: &calloop::LoopHandle<'static, S>,
        theme: &str,
        mut on_ready: impl FnMut(&mut S, IconKey, Vec<u8>) + 'static,
    ) -> Self {
        let (jobs, inbox) = std::sync::mpsc::channel::<Job>();
        let (done, results) = calloop::channel::channel::<(IconKey, Vec<u8>)>();
        let inserted = handle.insert_source(results, move |event, _, state| {
            if let calloop::channel::Event::Msg((key, pixels)) = event {
                on_ready(state, key, pixels);
            }
        });
        if let Err(err) = inserted {
            tracing::warn!(%err, "app icons: no channel back to the event loop");
        }
        let theme = theme.to_owned();
        let spawned = std::thread::Builder::new().name("duo-wc-icons".into()).spawn(move || {
            let data_dirs = crate::apps::data_dirs();
            let themes = theme_chain(&theme, &data_dirs);
            let pixmaps = PathBuf::from("/usr/share/pixmaps");
            let cache = cache_dir();
            while let Ok(job) = inbox.recv() {
                let pixels = draw(&job, &themes, &pixmaps, cache.as_deref());
                if done.send((job.key, pixels)).is_err() {
                    break;
                }
            }
        });
        if let Err(err) = spawned {
            tracing::warn!(%err, "app icons: no thread");
        }
        IconWorker { jobs }
    }

    /// Ask for an icon: the app's `Icon=` value (None: the generic one).
    pub fn request(&self, key: IconKey, icon: Option<String>) {
        let _ = self.jobs.send(Job { key, icon, outside: false });
    }

    /// Ask for a notification's icon: a name, or a file the app chose.
    pub fn request_outside(&self, key: IconKey, icon: String) {
        let outside = icon.starts_with('/');
        let _ = self.jobs.send(Job { key, icon: Some(icon), outside });
    }
}

/// `$XDG_CACHE_HOME/duo-wc/icons`, made when missing.
fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"));
    let dir = base.join("duo-wc").join("icons");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// One job, on the icon thread: from the disk cache, else drawn (and kept there).
fn draw(job: &Job, themes: &[Theme], pixmaps: &Path, cache: Option<&Path>) -> Vec<u8> {
    let found = job.icon.as_deref().and_then(|name| {
        let drawn = job.key.tint.and_then(|_| locate_symbolic(name, job.key.size_px, themes, pixmaps));
        drawn.map(|p| (p, true)).or_else(|| locate(name, job.key.size_px, themes, pixmaps))
    });
    let symbolic = found.as_ref().is_some_and(|(_, s)| *s);
    let mut pixels = draw_plain(job, found.map(|(p, _)| p), cache);
    // a symbolic icon used for a full-colour one: in the text colour, or the one asked for
    if symbolic {
        tint(&mut pixels, job.key.tint.unwrap_or_else(|| crate::look::palette().tint()));
    }
    pixels
}

fn draw_plain(job: &Job, path: Option<PathBuf>, cache: Option<&Path>) -> Vec<u8> {
    let (size, shape) = (job.key.size_px, job.key.shape);
    let want = size as usize * size as usize * 4;
    let Some(path) = path else {
        return generic(size, shape);
    };
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let cached = cache.map(|dir| dir.join(cache_name(&path, mtime, size, shape)));
    if let Some(bytes) = cached.as_ref().and_then(|file| std::fs::read(file).ok()).filter(|b| b.len() == want)
    {
        return bytes;
    }
    let drawn =
        if job.outside { rasterise_outside(&path, size, shape) } else { rasterise(&path, size, shape) };
    match drawn {
        Some(pixels) => {
            if let Some(file) = cached {
                let _ = std::fs::write(file, &pixels);
            }
            pixels
        }
        None => generic(size, shape),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("duo-wc-appicons-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    const RED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#ff0000"/></svg>"##;

    fn tree(base: &Path) {
        put(
            &base.join("icons/Test/index.theme"),
            "[Icon Theme]\nName=Test\nInherits=hicolor\nDirectories=48x48/apps,scalable/apps\n\n\
             [48x48/apps]\nSize=48\nType=Fixed\n\n[scalable/apps]\nSize=48\nType=Scalable\nMinSize=8\nMaxSize=512\n",
        );
        put(
            &base.join("icons/hicolor/index.theme"),
            "[Icon Theme]\nName=Hicolor\nDirectories=scalable/apps,256x256/apps\n\n\
             [scalable/apps]\nSize=128\nType=Scalable\nMinSize=8\nMaxSize=512\n\n[256x256/apps]\nSize=256\nType=Fixed\n",
        );
        put(&base.join("icons/Test/48x48/apps/a.png"), "png");
        put(&base.join("icons/Test/scalable/apps/a.svg"), RED);
        put(&base.join("icons/hicolor/scalable/apps/b.svg"), RED);
        put(&base.join("icons/hicolor/256x256/apps/c.png"), "png");
    }

    #[test]
    fn exact_size_then_scalable_then_hicolor() {
        let base = temp("theme");
        tree(&base);
        let themes = theme_chain("Test", std::slice::from_ref(&base));
        assert_eq!(themes.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["Test", "hicolor"]);
        let pix = base.join("pixmaps");
        assert_eq!(find("a", 48, &themes, &pix), Some(base.join("icons/Test/48x48/apps/a.png")));
        assert_eq!(find("a", 96, &themes, &pix), Some(base.join("icons/Test/scalable/apps/a.svg")));
        assert_eq!(find("b", 48, &themes, &pix), Some(base.join("icons/hicolor/scalable/apps/b.svg")));
        // only a larger fixed size: that one
        assert_eq!(find("c", 48, &themes, &pix), Some(base.join("icons/hicolor/256x256/apps/c.png")));
        put(&pix.join("d.png"), "png");
        assert_eq!(find("d", 48, &themes, &pix), Some(pix.join("d.png")));
        assert_eq!(find("e", 48, &themes, &pix), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_missing_icon_falls_back_to_its_symbolic_one() {
        let base = temp("symbolic");
        tree(&base);
        put(&base.join("icons/Test/scalable/apps/mail-unread-symbolic.svg"), RED);
        let themes = theme_chain("Test", std::slice::from_ref(&base));
        let pix = base.join("pixmaps");
        assert_eq!(
            locate("mail-unread", 48, &themes, &pix),
            Some((base.join("icons/Test/scalable/apps/mail-unread-symbolic.svg"), true))
        );
        assert_eq!(
            locate("a", 96, &themes, &pix),
            Some((base.join("icons/Test/scalable/apps/a.svg"), false))
        );
        assert_eq!(locate("e", 48, &themes, &pix), None);
        assert_eq!(locate("/nowhere/e.svg", 48, &themes, &pix), None, "a path has no symbolic one");
        // asked for in a colour (beside the taskbar's clock): the line version where there is one
        put(&base.join("icons/Test/scalable/apps/a-symbolic.svg"), RED);
        let line = base.join("icons/Test/scalable/apps/a-symbolic.svg");
        assert_eq!(locate_symbolic("a", 96, &themes, &pix), Some(line.clone()));
        assert_eq!(locate_symbolic("a-symbolic", 96, &themes, &pix), Some(line.clone()));
        assert_eq!(locate_symbolic("b", 96, &themes, &pix), None);
        assert_eq!(locate("a-symbolic", 96, &themes, &pix), Some((line, true)), "tinted by its own name too");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_colour_tints_only_a_line_icon() {
        // beside the clock: a symbolic icon takes the taskbar's colour, an app's own picture stays
        let base = temp("tinted");
        tree(&base);
        put(&base.join("icons/Test/scalable/apps/a-symbolic.svg"), RED);
        let themes = theme_chain("Test", std::slice::from_ref(&base));
        let pix = base.join("pixmaps");
        let pixel = |name: &str| {
            let key = IconKey { app: name.into(), size_px: 16, shape: Shape::App, tint: Some([1, 2, 3]) };
            let drawn = draw(&Job { key, icon: Some(name.into()), outside: false }, &themes, &pix, None);
            let mid = (8 * 16 + 8) * 4;
            [drawn[mid], drawn[mid + 1], drawn[mid + 2], drawn[mid + 3]]
        };
        assert_eq!(pixel("a"), [3, 2, 1, 255], "the line icon, in the colour (BGRA)");
        assert_eq!(pixel("b"), [0, 0, 255, 255], "no line version: its own red");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_icon_file_past_the_cap_is_not_read() {
        let base = temp("cap");
        let file = base.join("big.svg");
        put(&file, RED);
        assert!(read_capped(&file, 10).is_none(), "a notification may name any file");
        assert_eq!(read_capped(&file, 1 << 20).map(|(b, _)| b.len()), Some(RED.len()));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn absolute_path_is_used_as_is() {
        let p = candidates("/opt/app/icon.svg", 48, &[], Path::new("/usr/share/pixmaps"));
        assert_eq!(p, vec![PathBuf::from("/opt/app/icon.svg")]);
    }

    #[test]
    fn svg_is_rasterised_to_the_size() {
        let base = temp("svg");
        let file = base.join("red.svg");
        put(&file, RED);
        let px = rasterise(&file, 48, Shape::App).unwrap();
        assert_eq!(px.len(), 48 * 48 * 4);
        let centre = (24 * 48 + 24) * 4;
        // BGRA: blue 0, green 0, red 255, alpha 255
        assert_eq!(&px[centre..centre + 4], &[0, 0, 255, 255]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn circle_plate_leaves_corners_clear() {
        let base = temp("plate");
        let file = base.join("red.svg");
        put(&file, RED);
        let px = rasterise(&file, 64, Shape::Circle).unwrap();
        let at = |x: usize, y: usize| &px[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4];
        assert_eq!(at(1, 1)[3], 0, "the corner is outside the circle");
        assert_eq!(at(32, 32), &[0, 0, 255, 255], "the icon in the middle");
        // between the icon (70 %) and the plate's edge: the plate (the interface's cards' colour),
        // not the icon cut
        let plate = at(32, 6);
        let (ground, _) = plate_colours();
        assert_eq!((plate[2], plate[1], plate[0], plate[3]), (ground[0], ground[1], ground[2], 255));
        // the icon is whole: its own corner (a square's) is red, inside the plate
        let corner = (32.0 - 64.0 * PLATE_SHARE / 2.0 + 2.0) as usize;
        assert_eq!(at(corner, corner)[2], 255);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_square_theme_has_square_plates() {
        use crate::look::Theme;
        assert_eq!(plate_corner(Theme::Affluent), PLATE_CORNER);
        assert_eq!((plate_corner(Theme::Classic), plate_corner(Theme::Metronome)), (0.0, 0.0));
        assert!(rounded(1.0, 1.0, 30.0, 30.0, 0.0).is_some(), "a square is a path too");
    }

    #[test]
    fn a_missing_or_broken_icon_falls_back() {
        let base = temp("broken");
        assert_eq!(rasterise(&base.join("missing.svg"), 48, Shape::App), None);
        let bad = base.join("bad.svg");
        put(&bad, "<svg");
        assert_eq!(rasterise(&bad, 48, Shape::Squircle), None);
        let png = base.join("bad.png");
        put(&png, "not a png");
        assert_eq!(rasterise(&png, 48, Shape::App), None);
        for shape in [Shape::App, Shape::Squircle, Shape::Circle] {
            let g = generic(48, shape);
            assert_eq!(g.len(), 48 * 48 * 4);
            assert_eq!(g[(24 * 48 + 24) * 4 + 3], 255, "opaque in the middle");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A PNG that is only its header: `w` x `h`, and no picture data.
    fn png_header(w: u32, h: u32) -> Vec<u8> {
        let mut crc = !0u32;
        let mut ihdr = b"IHDR".to_vec();
        ihdr.extend([w.to_be_bytes(), h.to_be_bytes()].concat());
        ihdr.extend([8, 6, 0, 0, 0]);
        for b in &ihdr {
            crc ^= *b as u32;
            (0..8).for_each(|_| crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg()));
        }
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0d".to_vec();
        out.extend(ihdr);
        out.extend((!crc).to_be_bytes());
        out.extend(b"\0\0\0\0IDAT\x35\xaf\x06\x1e");
        out
    }

    #[test]
    fn a_picture_that_claims_a_huge_size_is_not_drawn() {
        // The room for it would be asked for first, and duo-wc would end there.
        assert!(decode_png(&png_header(300_000, 300_000)).is_none());
        assert!(too_big(2049, 2048) && too_big(u32::MAX, u32::MAX));
        assert!(!too_big(2048, 2048) && !too_big(1344, 1892), "a screenshot's preview is drawn");
    }

    #[test]
    fn a_notification_s_own_svg_is_not_drawn() {
        let base = temp("outside");
        // Whatever it is called: what it holds counts.
        for name in ["own.svg", "own.png"] {
            let file = base.join(name);
            put(&file, RED);
            assert!(rasterise(&file, 48, Shape::App).is_some(), "an app's own icon: {name}");
            if std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&file).unwrap()) != 0 {
                assert_eq!(rasterise_outside(&file, 48, Shape::App), None, "{name}");
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_name_does_not_lead_out_of_the_themes() {
        // "../../x" would be a file of an app's choice without looking like one.
        let base = temp("climb");
        tree(&base);
        put(&base.join("own.svg"), RED);
        let themes = theme_chain("Test", std::slice::from_ref(&base));
        let climb = "../../../../own";
        assert!(base.join("icons/Test/scalable/apps").join(format!("{climb}.svg")).is_file());
        assert_eq!(locate(climb, 48, &themes, &base.join("pixmaps")), None);
        assert_eq!(locate_symbolic(climb, 48, &themes, &base.join("pixmaps")), None);
        assert_eq!(locate("../own", 48, &themes, &base.join("pixmaps")), None, "nor of the pixmaps");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_worker_answers_through_the_loop() {
        let mut event_loop: calloop::EventLoop<Vec<(IconKey, usize)>> =
            calloop::EventLoop::try_new().unwrap();
        let worker =
            IconWorker::new(&event_loop.handle(), "NoSuchTheme", |got: &mut Vec<(IconKey, usize)>, k, px| {
                got.push((k, px.len()))
            });
        let key = IconKey { app: "x.desktop".into(), size_px: 32, shape: Shape::Circle, tint: None };
        worker.request(key.clone(), Some("no-such-icon-anywhere".into()));
        let mut got = Vec::new();
        for _ in 0..50 {
            event_loop.dispatch(Some(std::time::Duration::from_millis(20)), &mut got).unwrap();
            if !got.is_empty() {
                break;
            }
        }
        // no such icon: the generic one, at the size asked
        assert_eq!(got, vec![(key, 32 * 32 * 4)]);
    }

    #[test]
    fn tint_keeps_alpha_and_colours_it() {
        // premultiplied BGRA: an opaque black pixel and a half-transparent one
        let mut px = vec![0, 0, 0, 255, 10, 10, 10, 128];
        tint(&mut px, [255, 0, 100]);
        assert_eq!(&px[0..4], &[100, 0, 255, 255]);
        assert_eq!(px[7], 128);
        assert_eq!(px[6], 128, "red at half alpha, premultiplied");
        assert_eq!(px[5], 0);
    }

    #[test]
    fn cache_names_change_with_the_file_time() {
        let p = Path::new("/x.svg");
        let t1 = std::time::UNIX_EPOCH;
        let t2 = t1 + std::time::Duration::from_secs(1);
        assert_ne!(cache_name(p, Some(t1), 48, Shape::App), cache_name(p, Some(t2), 48, Shape::App));
        assert_ne!(cache_name(p, Some(t1), 48, Shape::App), cache_name(p, Some(t1), 48, Shape::Circle));
        assert!(cache_name(p, None, 120, Shape::App).ends_with("-120.bgra"));
    }
}
