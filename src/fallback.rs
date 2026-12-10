//! On-demand OS font fallback with a bounded SDF atlas budget.
//!
//! The pre-baked `SFD3` atlas covers Latin UI text only. This module discovers
//! real OS fonts once at startup, picks the first face that covers a requested
//! Unicode scalar, and rasterizes that scalar into a signed-distance bitmap the
//! shared `R8` glyph atlas can absorb.
//!
//! Design constraints from the security/reliability specs:
//!
//! * Every candidate file is size-checked before it is read, and parse
//!   failures are skipped rather than aborting text layout.
//! * Rasterization is bounded: a glyph larger than [`MAX_GLYPH_PX`] is scaled
//!   down, a zero/NaN metric is rejected, and the atlas refuses to grow past
//!   [`crate::text::DYNAMIC_ATLAS_MAX_BYTES`].
//! * A missing scalar degrades to `U+FFFD` locally; it never panics and never
//!   replaces the whole string.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use fontdue::{Font, FontSettings};

/// Largest bitmap we will rasterize for one fallback glyph.
pub const MAX_GLYPH_PX: f32 = 96.0;
/// Largest candidate font file we will read (bytes).
pub const MAX_FONT_FILE_BYTES: u64 = 48 * 1024 * 1024;
/// SDF spread in destination pixels.
pub const SDF_PX_RANGE: f32 = 4.0;
/// Square cell size (pixels) for a rasterized colour-emoji glyph.
pub const EMOJI_RASTER_PX: u32 = 64;
/// Largest colour bitmap we will decode before downscaling (pixels per side).
pub const MAX_COLOR_GLYPH_PX: u32 = 512;

/// Backing bytes for a discovered font: a small owned read, or a read-only
/// demand-paged mapping for very large colour fonts (Apple Color Emoji is
/// ~188 MB on disk, but only the cmap and one strike are ever touched).
#[derive(Clone)]
pub enum FontSource {
    Owned(Arc<Vec<u8>>),
    #[cfg(unix)]
    Mapped(Arc<MappedFile>),
}

impl FontSource {
    #[inline]
    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Owned(v) => v.as_slice(),
            #[cfg(unix)]
            Self::Mapped(m) => m.bytes(),
        }
    }
}

impl std::fmt::Debug for FontSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontSource")
            .field("bytes", &self.bytes().len())
            .finish()
    }
}

/// Read-only `mmap` of a font file, unmapped on drop.
#[cfg(unix)]
pub struct MappedFile {
    ptr: *mut libc::c_void,
    len: usize,
}

#[cfg(unix)]
impl MappedFile {
    fn open(path: &Path, max_bytes: u64) -> Option<Self> {
        use std::os::unix::io::AsRawFd;
        let file = std::fs::File::open(path).ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > max_bytes {
            return None;
        }
        let len = meta.len() as usize;
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ,
                libc::MAP_PRIVATE,
                file.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return None;
        }
        Some(Self { ptr, len })
    }

    #[inline]
    fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr as *const u8, self.len) }
    }
}

#[cfg(unix)]
impl Drop for MappedFile {
    fn drop(&mut self) {
        if !self.ptr.is_null() && self.len > 0 {
            unsafe {
                libc::munmap(self.ptr, self.len);
            }
        }
    }
}

#[cfg(unix)]
unsafe impl Send for MappedFile {}
#[cfg(unix)]
unsafe impl Sync for MappedFile {}

/// One loaded fallback face.
pub struct FallbackFace {
    pub path: PathBuf,
    pub data: FontSource,
    pub index: u32,
    /// `None` for colour-only faces: they have no outlines to rasterize, and
    /// skipping `fontdue` avoids hashing the whole multi-hundred-MB file.
    font: Option<Font>,
    /// Font ascender in em units.
    pub ascender_em: f32,
    /// Font units per em.
    pub upem: f32,
    /// `true` when the face carries a colour bitmap table (`sbix`, CBDT/EBLC).
    pub color: bool,
}

impl std::fmt::Debug for FallbackFace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FallbackFace")
            .field("path", &self.path)
            .field("index", &self.index)
            .field("ascender_em", &self.ascender_em)
            .field("upem", &self.upem)
            .finish()
    }
}

impl FallbackFace {
    fn lookup(&self, ch: char) -> u16 {
        if let Some(font) = &self.font {
            return font.lookup_glyph_index(ch);
        }
        ttf_parser::Face::parse(self.data.bytes(), self.index)
            .ok()
            .and_then(|f| f.glyph_index(ch))
            .map(|g| g.0)
            .unwrap_or(0)
    }

    #[inline]
    pub fn covers(&self, ch: char) -> bool {
        self.lookup(ch) != 0
    }

    #[inline]
    pub fn glyph_index(&self, ch: char) -> Option<u16> {
        let idx = self.lookup(ch);
        (idx != 0).then_some(idx)
    }

    /// `true` when this face stores colour bitmaps for at least some glyphs.
    #[inline]
    pub fn is_color(&self) -> bool {
        self.color
    }

    /// Rasterize a colour glyph into premultiplied RGBA pixels.
    ///
    /// Bitmap strikes (`sbix`, CBDT/EBLC) carry PNG payloads. The image is
    /// box-downscaled to [`EMOJI_RASTER_PX`] and metrics are normalized by the
    /// strike's own pixels-per-em, so one rasterization serves every UI size.
    /// Faces without a colour bitmap table (or with an unsupported payload)
    /// return `None`; callers fall back to the monochrome SDF path.
    pub fn rasterize_color(&self, glyph_id: u16, px_size: f32) -> Option<ColorGlyph> {
        let px = px_size.clamp(8.0, 128.0);
        if !px.is_finite() {
            return None;
        }
        let face = ttf_parser::Face::parse(self.data.bytes(), self.index).ok()?;
        let image = face.glyph_raster_image(ttf_parser::GlyphId(glyph_id), px as u16)?;
        if image.format != ttf_parser::RasterImageFormat::PNG
            || image.width == 0
            || image.height == 0
            || image.width as u32 > MAX_COLOR_GLYPH_PX
            || image.height as u32 > MAX_COLOR_GLYPH_PX
            || image.pixels_per_em == 0
        {
            return None;
        }
        let decoded = crate::images::decode(image.data).ok()?;
        let (w, h) = (decoded.width, decoded.height);
        let (dw, dh) = fit_square(w, h, EMOJI_RASTER_PX);
        let rgba = if (dw, dh) == (w, h) {
            decoded.rgba
        } else {
            downscale_rgba(&decoded.rgba, w, h, dw, dh)
        };
        let rgba = premultiply(&rgba);
        let ppem = image.pixels_per_em as f32;
        let advance = face
            .glyph_hor_advance(ttf_parser::GlyphId(glyph_id))
            .map(|a| a as f32 / self.upem.max(1.0))
            .unwrap_or(1.0);
        Some(ColorGlyph {
            width: dw,
            height: dh,
            left_em: image.x as f32 / ppem,
            top_em: (image.y as f32 + image.height as f32) / ppem,
            width_em: image.width as f32 / ppem,
            height_em: image.height as f32 / ppem,
            advance_em: advance,
            rgba,
        })
    }

    /// Rasterize a glyph into a padded SDF bitmap.
    pub fn rasterize(&self, glyph_id: u16, px_size: f32) -> Option<SdfGlyph> {
        let px = px_size.clamp(4.0, MAX_GLYPH_PX);
        if !px.is_finite() {
            return None;
        }
        let font = self.font.as_ref()?;
        let (metrics, coverage) = font.rasterize_indexed(glyph_id, px);
        let w = metrics.width;
        let h = metrics.height;
        if w == 0 || h == 0 {
            // Whitespace / zero-ink glyph: retain the advance, no quad.
            return Some(SdfGlyph {
                width: 0,
                height: 0,
                left: 0.0,
                top: 0.0,
                advance: finite(metrics.advance_width),
                pixels: Vec::new(),
                px_range: SDF_PX_RANGE,
            });
        }
        if w > 512 || h > 512 {
            return None;
        }
        let left = metrics.xmin as f32;
        // Bitmap rows go top-down; the bitmap top is `ymin + height` above the
        // baseline.
        let top = (metrics.ymin + metrics.height as i32) as f32;
        let sdf = coverage_to_sdf(&coverage, w, h, SDF_PX_RANGE);
        Some(SdfGlyph {
            // `coverage_to_sdf` pads by 2 px on every side; report the padded
            // bitmap so `pixels.len() == width * height` is a hard invariant.
            width: (w + 4) as u32,
            height: (h + 4) as u32,
            left,
            top,
            advance: finite(metrics.advance_width),
            pixels: sdf,
            px_range: SDF_PX_RANGE,
        })
    }
}

#[inline]
fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// A rasterized fallback glyph in pixel units at the requested size.
#[derive(Clone, Debug)]
pub struct SdfGlyph {
    pub width: u32,
    pub height: u32,
    /// Left bearing relative to the pen (pixels).
    pub left: f32,
    /// Bitmap top relative to the baseline (positive is above).
    pub top: f32,
    /// Pen advance in pixels.
    pub advance: f32,
    /// Row-major SDF bytes (`128` edge, `>128` inside).
    pub pixels: Vec<u8>,
    pub px_range: f32,
}

/// A rasterized colour glyph, ready to pack into an `RGBA8` atlas page.
#[derive(Clone, Debug)]
pub struct ColorGlyph {
    /// Scaled bitmap dimensions in pixels.
    pub width: u32,
    pub height: u32,
    /// Left bearing relative to the pen, in `em` units.
    pub left_em: f32,
    /// Bitmap top relative to the baseline (positive is above), in `em` units.
    pub top_em: f32,
    /// Quad size in `em` units (from the font strike, not the scaled bitmap).
    pub width_em: f32,
    pub height_em: f32,
    /// Pen advance in `em` units.
    pub advance_em: f32,
    /// Row-major premultiplied `RGBA8` pixels (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

/// Return a box that fits inside `max × max` while preserving aspect ratio.
fn fit_square(w: u32, h: u32, max: u32) -> (u32, u32) {
    if w <= max && h <= max {
        return (w, h);
    }
    let scale = max as f32 / w.max(h) as f32;
    (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    )
}

/// Area-average downscale of tightly packed RGBA8 pixels.
fn downscale_rgba(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut out = vec![0u8; dw as usize * dh as usize * 4];
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 || src.len() < sw as usize * sh as usize * 4 {
        return out;
    }
    for dy in 0..dh {
        let y0 = (dy as u64 * sh as u64 / dh as u64) as u32;
        let y1 =
            (((dy + 1) as u64 * sh as u64 / dh as u64).max(y0 as u64 + 1)).min(sh as u64) as u32;
        for dx in 0..dw {
            let x0 = (dx as u64 * sw as u64 / dw as u64) as u32;
            let x1 = (((dx + 1) as u64 * sw as u64 / dw as u64).max(x0 as u64 + 1)).min(sw as u64)
                as u32;
            let mut acc = [0u32; 4];
            let mut count = 0u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * sw + x) * 4) as usize;
                    if i + 4 > src.len() {
                        continue;
                    }
                    for c in 0..4 {
                        acc[c] += src[i + c] as u32;
                    }
                    count += 1;
                }
            }
            let o = ((dy * dw + dx) * 4) as usize;
            if count > 0 {
                for c in 0..4 {
                    out[o + c] = (acc[c] / count) as u8;
                }
            }
        }
    }
    out
}

/// Convert straight RGBA to premultiplied RGBA (what every GPU sprite expects).
fn premultiply(src: &[u8]) -> Vec<u8> {
    let mut out = src.to_vec();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
        px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
        px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
    }
    out
}

/// Scalars that default to emoji presentation. Text-presentation symbols
/// (©, ®, ™) are intentionally excluded: they stay monochrome unless the
/// caller supplies U+FE0F, which this build does not yet sequence.
#[inline]
pub fn is_emoji_scalar(ch: char) -> bool {
    let c = ch as u32;
    (0x1F000..=0x1FAFF).contains(&c)
        || (0x2600..=0x27BF).contains(&c)
        || (0x2B00..=0x2BFF).contains(&c)
        || (0x1F1E6..=0x1F1FF).contains(&c)
        || matches!(c, 0x231A | 0x231B | 0x23E9..=0x23FA | 0x25FD | 0x25FE)
}

/// True when `grapheme` is a multi-scalar emoji cluster (ZWJ sequence, flag pair,
/// skin-tone modifier, keycap, or variation-selected emoji) that should be shaped
/// as one colour ligature rather than component scalars.
#[inline]
pub fn is_emoji_ligature_cluster(grapheme: &str) -> bool {
    let mut count = 0usize;
    let mut has_emoji = false;
    let mut has_zwj = false;
    let mut flags = 0usize;
    let mut has_mod_or_keycap = false;
    for ch in grapheme.chars() {
        count += 1;
        let c = ch as u32;
        if is_emoji_scalar(ch) {
            has_emoji = true;
        }
        if ch == '\u{200D}' {
            has_zwj = true;
        }
        if (0x1F1E6..=0x1F1FF).contains(&c) {
            flags += 1;
        }
        if ch == '\u{20E3}' || matches!(c, 0x1F3FB..=0x1F3FF | 0xFE0F | 0xE0020..=0xE007F) {
            has_mod_or_keycap = true;
        }
    }
    count > 1
        && (flags >= 2
            || has_zwj
            || (has_emoji && has_mod_or_keycap)
            || grapheme.contains('\u{20E3}'))
}

/// The discovered system faces, ordered from most specific to broadest.
#[derive(Debug, Default)]
pub struct SystemFallback {
    faces: Vec<FallbackFace>,
}

impl SystemFallback {
    /// Discover and parse available system fonts. Never fails: a host without
    /// usable fonts simply has no fallback and renders `U+FFFD`.
    pub fn discover() -> Self {
        let mut faces = Vec::new();
        for (path, index) in candidate_paths() {
            if faces.len() >= 8 {
                break;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() == 0 {
                continue;
            }
            // Small faces are read once; very large colour fonts are mapped so
            // the 188 MB Apple Color Emoji file does not become resident just
            // to look up one glyph. Non-colour faces keep the 48 MB read cap.
            let big = meta.len() > MAX_FONT_FILE_BYTES;
            let data = if big {
                #[cfg(unix)]
                {
                    MappedFile::open(&path, 512 * 1024 * 1024)
                        .map(|m| FontSource::Mapped(Arc::new(m)))
                }
                #[cfg(not(unix))]
                {
                    None
                }
            } else {
                std::fs::read(&path)
                    .ok()
                    .map(|v| FontSource::Owned(Arc::new(v)))
            };
            let Some(data) = data else {
                continue;
            };
            // ttf-parser is what fontdue uses internally; derive the em
            // metrics from the same face index it parsed.
            let Ok(ttf) = ttf_parser::Face::parse(data.bytes(), index) else {
                continue;
            };
            let upem = ttf.units_per_em() as f32;
            let ascender_em = ttf.ascender() as f32 / upem.max(1.0);
            let color = ttf.tables().sbix.is_some()
                || ttf.tables().cbdt.is_some()
                || ttf.tables().ebdt.is_some();
            // Colour-only bitmap faces have no outlines, and fontdue hashes the
            // entire file up front. Keep them lookup-only.
            let font = if color {
                None
            } else {
                Font::from_bytes(data.bytes(), FontSettings::default()).ok()
            };
            if font.is_none() && !color {
                continue;
            }
            faces.push(FallbackFace {
                path,
                data,
                index,
                font,
                ascender_em,
                upem,
                color,
            });
        }
        Self { faces }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.faces.len()
    }

    #[inline]
    pub fn face(&self, index: usize) -> Option<&FallbackFace> {
        self.faces.get(index)
    }

    /// First face that covers `ch`.
    pub fn face_for_char(&self, ch: char) -> Option<(usize, &FallbackFace)> {
        self.faces.iter().enumerate().find(|(_, f)| f.covers(ch))
    }

    /// First colour-bitmap face that covers `ch` (emoji, flags, pictographs).
    pub fn color_face_for_char(&self, ch: char) -> Option<(usize, &FallbackFace)> {
        self.faces
            .iter()
            .enumerate()
            .find(|(_, f)| f.is_color() && f.covers(ch))
    }

    /// First colour-bitmap face suitable for shaping an emoji ligature cluster.
    pub fn color_face_for_cluster(&self, grapheme: &str) -> Option<(usize, &FallbackFace)> {
        let bases: Vec<char> = grapheme
            .chars()
            .filter(|ch| {
                !matches!(*ch, '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}')
                    && !(0xE0020..=0xE007F).contains(&(*ch as u32))
            })
            .collect();
        if bases.is_empty() {
            return self.faces.iter().enumerate().find(|(_, f)| f.is_color());
        }
        self.faces
            .iter()
            .enumerate()
            .find(|(_, f)| f.is_color() && bases.iter().all(|c| f.covers(*c)))
            .or_else(|| {
                self.faces
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.is_color() && bases.iter().any(|c| f.covers(*c)))
            })
    }

    /// First face that covers every scalar in `text`.
    pub fn face_for_text(&self, text: &str) -> Option<(usize, &FallbackFace)> {
        let scalars: Vec<char> = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '\u{FFFD}')
            .collect();
        if scalars.is_empty() {
            return self.faces.first().map(|f| (0, f));
        }
        self.faces
            .iter()
            .enumerate()
            .find(|(_, f)| scalars.iter().all(|c| f.covers(*c)))
    }
}

/// Platform font candidates. Ordered so script-specific faces win before the
/// broad pan-Unicode face; the broad face is the safety net.
fn candidate_paths() -> Vec<(PathBuf, u32)> {
    #[cfg(target_os = "macos")]
    {
        let mut out = Vec::new();
        let dirs = [
            "/System/Library/Fonts",
            "/System/Library/Fonts/Supplemental",
            "/Library/Fonts",
        ];
        for dir in dirs {
            for name in [
                "Apple Color Emoji.ttc",
                "Hiragino Sans GB.ttc",
                "STHeiti Medium.ttc",
                "AppleSDGothicNeo.ttc",
                "Helvetica.ttc",
                "Arial Unicode.ttf",
                "ArialHB.ttc",
                "Apple Symbols.ttf",
            ] {
                let p = Path::new(dir).join(name);
                if p.exists() {
                    out.push((p, 0));
                }
            }
        }
        return out;
    }
    #[cfg(target_os = "windows")]
    {
        let mut out = Vec::new();
        let root = Path::new("C:/Windows/Fonts");
        for name in [
            "seguiemj.ttf",
            "segoeui.ttf",
            "YuGothR.ttc",
            "msyh.ttc",
            "malgun.ttf",
            "Nirmala.ttf",
            "NirmalaB.ttf",
            "arial.ttf",
            "seguisym.ttf",
        ] {
            let p = root.join(name);
            if p.exists() {
                out.push((p, 0));
            }
        }
        return out;
    }
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
    {
        let mut out = Vec::new();
        for dir in [
            "/usr/share/fonts",
            "/usr/local/share/fonts",
            "/system/fonts",
        ] {
            let root = Path::new(dir);
            if !root.exists() {
                continue;
            }
            let mut files = Vec::new();
            collect_fonts(root, &mut files, 0);
            // Stable order: CJK/Noto first, then DejaVu.
            files.sort_by_key(|p| {
                let s = p.to_string_lossy().to_ascii_lowercase();
                let score = if s.contains("emoji") {
                    0
                } else if s.contains("notosanscjk") {
                    1
                } else if s.contains("noto") {
                    2
                } else if s.contains("dejavu") {
                    3
                } else {
                    4
                };
                (score, s)
            });
            out.extend(files.into_iter().map(|p| (p, 0)));
        }
        return out;
    }
    #[allow(unreachable_code)]
    Vec::new()
}

#[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
fn collect_fonts(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 4 || out.len() > 64 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_fonts(&path, out, depth + 1);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        if matches!(ext.as_deref(), Some("ttf") | Some("otf") | Some("ttc")) {
            out.push(path);
        }
    }
}

// ── SDF conversion ─────────────────────────────────────────────────

/// Convert an anti-aliased coverage bitmap into a signed distance field.
///
/// Uses the exact Felzenszwalb-Huttenlocher squared Euclidean distance
/// transform, so cost is linear in the glyph area.
pub fn coverage_to_sdf(coverage: &[u8], w: usize, h: usize, px_range: f32) -> Vec<u8> {
    if w == 0 || h == 0 || coverage.len() < w * h {
        return Vec::new();
    }
    let pad = 2usize;
    let pw = w + pad * 2;
    let ph = h + pad * 2;
    let mut inside = vec![false; pw * ph];
    for y in 0..h {
        for x in 0..w {
            inside[(y + pad) * pw + (x + pad)] = coverage[y * w + x] >= 128;
        }
    }
    // Distance to the nearest *outside* pixel for inside pixels, and to the
    // nearest *inside* pixel for outside pixels.
    let dist_to_outside = edt_2d(&inside, pw, ph, true);
    let dist_to_inside = edt_2d(&inside, pw, ph, false);
    let scale = 127.0 / px_range.max(0.5);
    let mut out = vec![0u8; pw * ph];
    for y in 0..ph {
        for x in 0..pw {
            let i = y * pw + x;
            let signed = if inside[i] {
                dist_to_outside[i].sqrt()
            } else {
                -dist_to_inside[i].sqrt()
            };
            let v = 128.0 + signed * scale;
            out[i] = v.clamp(0.0, 255.0).round() as u8;
        }
    }
    out
}

/// Squared Euclidean distance transform. `target` selects which binary class
/// is measured (inside=true: distance from inside pixels to outside pixels).
fn edt_2d(mask: &[bool], w: usize, h: usize, target: bool) -> Vec<f32> {
    let big = 1e20f32;
    let mut grid = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            grid[i] = if mask[i] == target { big } else { 0.0 };
        }
    }
    let mut col = vec![0.0f32; h.max(w)];
    // Columns.
    for x in 0..w {
        for y in 0..h {
            col[y] = grid[y * w + x];
        }
        edt_1d(&mut col[..h]);
        for y in 0..h {
            grid[y * w + x] = col[y];
        }
    }
    // Rows.
    for y in 0..h {
        let row = &mut grid[y * w..y * w + w];
        edt_1d(row);
    }
    grid
}

/// 1D squared distance transform (Felzenszwalb & Huttenlocher).
fn edt_1d(f: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut d = vec![0.0f32; n];
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f32; n + 1];
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32))
                / (2.0 * q as f32 - 2.0 * p as f32);
            if s <= z[k] && k > 0 {
                k -= 1;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f32::INFINITY;
                break;
            }
        }
    }
    k = 0;
    for (q, out) in d.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let p = v[k];
        let dq = q as f32 - p as f32;
        *out = dq * dq + f[p];
    }
    f.copy_from_slice(&d);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    static FALLBACK: OnceLock<SystemFallback> = OnceLock::new();

    fn fallback() -> &'static SystemFallback {
        FALLBACK.get_or_init(SystemFallback::discover)
    }

    #[test]
    fn sdf_of_a_filled_block_is_inside_high_edge_mid_outside_low() {
        let w = 16;
        let h = 16;
        let coverage = vec![255u8; w * h];
        let sdf = coverage_to_sdf(&coverage, w, h, 4.0);
        let pw = w + 4;
        // Padding is outside, centre is deep inside.
        assert!(sdf[0] < 128);
        assert!(sdf[(2 + 8) * pw + 2 + 8] > 200);
    }

    #[test]
    fn zero_sized_bitmap_is_safe() {
        let sdf = coverage_to_sdf(&[], 0, 0, 4.0);
        assert!(sdf.is_empty());
    }

    #[test]
    fn discovered_faces_cover_common_scripts_when_available() {
        let f = fallback();
        if f.is_empty() {
            eprintln!("no system fallback fonts on this host; skipping coverage assertions");
            return;
        }
        for ch in ['日', 'م', '🌍', 'é'] {
            if let Some((_, face)) = f.face_for_char(ch) {
                let glyph = face.glyph_index(ch).unwrap();
                if face.is_color() {
                    // Colour-only faces have no outlines; their sbix/CBDT
                    // bitmap is the paint path.
                    let Some(raster) = face.rasterize_color(glyph, 32.0) else {
                        eprintln!("no colour bitmap for {ch:?} on this host");
                        continue;
                    };
                    assert!(raster.advance_em >= 0.0);
                    assert!(raster.rgba.len() == (raster.width * raster.height) as usize * 4);
                } else {
                    let raster = face.rasterize(glyph, 32.0).unwrap();
                    assert!(raster.advance >= 0.0);
                    assert!(raster.pixels.len() == (raster.width * raster.height) as usize);
                }
            } else {
                eprintln!("no font covers {ch:?} on this host");
            }
        }
    }

    #[test]
    fn colour_emoji_rasters_to_premultiplied_rgba_when_available() {
        let f = fallback();
        let Some((i, _)) = f.color_face_for_char('🌍') else {
            eprintln!("no colour emoji font on this host; skipping RGBA assertions");
            return;
        };
        let face = f.face(i).unwrap();
        let glyph = face.glyph_index('🌍').unwrap();
        let color = face.rasterize_color(glyph, EMOJI_RASTER_PX as f32).unwrap();
        assert_eq!(
            color.rgba.len(),
            (color.width * color.height * 4) as usize,
            "colour bitmap must be tightly packed"
        );
        assert!(color.width <= EMOJI_RASTER_PX && color.height <= EMOJI_RASTER_PX);
        assert!((color.advance_em - 1.0).abs() < 0.51);
        assert!(
            color.rgba.chunks_exact(4).any(|px| px[3] > 0),
            "expected emoji ink"
        );
        for px in color.rgba.chunks_exact(4) {
            assert!(
                px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3],
                "colour channels must be premultiplied by alpha"
            );
        }
    }

    #[test]
    fn emoji_ranges_do_not_capture_ascii() {
        assert!(is_emoji_scalar('🌍'));
        assert!(is_emoji_scalar('☺'));
        assert!(!is_emoji_scalar('A'));
        assert!(!is_emoji_scalar('1'));
        assert!(!is_emoji_scalar('日'));
    }

    #[test]
    fn hostile_sizes_are_clamped() {
        let f = fallback();
        if f.is_empty() {
            return;
        }
        let Some((i, _)) = f.face_for_char('日') else {
            return;
        };
        let face = f.face(i).unwrap();
        let glyph = face.glyph_index('日').unwrap();
        let big = face.rasterize(glyph, 10_000.0).unwrap();
        assert!(big.width <= 512 && big.height <= 512);
        assert!(big.pixels.iter().any(|v| *v > 128), "expected glyph ink");
    }
}
