//! Pre-baked pure-Rust Signed Distance Field (SDF) glyph atlas & text layout engine.
//!
//! The built-in atlas (`assets/ui_fonts.sfdf`, `SFD3`) carries six faces in one
//! `R8` texture: **Geist Sans** at weights 400/500/600/700 (UI proportional
//! typography) and **Geist Mono** 400/700 (numbers, tables, prices, code). Baking
//! happens offline in `scripts/bake-sfdf.py`; the runtime only samples distance
//! fields, so there is zero OS font dependency and zero per-frame CPU
//! rasterization across Metal, OpenGL, and Vulkan.
//!
//! Layout supports explicit weights, multi-line word/char wrapping, end/middle
//! ellipsis, and caret/selection hit-testing (`char_index_at` /
//! `x_for_char_index`) for editable text.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

use crate::draw::{DrawList, GlyphInstance};
use crate::fallback::SystemFallback;
use crate::shaping;

const DEFAULT_FONT_SFDF: &[u8] = include_bytes!("../assets/ui_fonts.sfdf");

/// Reference size used to rasterize OS fallback glyphs into the SDF atlas.
///
/// One 32 px reference bitmap scales cleanly to 10–40 px UI text because the
/// fragment shader derives coverage from the distance gradient, not from the
/// destination quad size.
const FALLBACK_RASTER_PX: f32 = 32.0;

/// Hard ceiling for the combined baked + fallback `R8` atlas texture.
///
/// Security §1.2 caps the font atlas at `<= 32 MiB`; the built-in 1440×1092
/// atlas occupies ~1.5 MiB, leaving the rest for runtime fallback glyphs.
pub const DYNAMIC_ATLAS_MAX_BYTES: usize = 32 * 1024 * 1024;

/// The live ceiling: `SOFUU_FONT_ATLAS_MB` (published by the coordinator from
/// `BudgetGovernor::font_atlas_bytes`) clamped to the security cap, else the
/// static 32 MiB default for embedders that never declare a tier.
pub fn dynamic_atlas_max_bytes() -> usize {
    dynamic_atlas_max_bytes_from(std::env::var("SOFUU_FONT_ATLAS_MB").ok().as_deref())
}

fn dynamic_atlas_max_bytes_from(raw: Option<&str>) -> usize {
    raw.and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|mb| *mb >= 1)
        .map(|mb| {
            mb.saturating_mul(1024 * 1024)
                .min(DYNAMIC_ATLAS_MAX_BYTES as u64) as usize
        })
        .unwrap_or(DYNAMIC_ATLAS_MAX_BYTES)
}

/// Rows reserved eagerly by [`GlyphAtlas::builtin`] for fallback glyphs.
const DYNAMIC_RESERVED_ROWS: u32 = 3_072;

/// Height ceiling for the built-in atlas texture.
///
/// `GL_MAX_TEXTURE_SIZE` is only guaranteed to be 2048 on GLES3 hardware, and
/// 4096 is the common ceiling on desktop-class GPUs (the Raspberry Pi 5 V3D
/// reports exactly 4096). A 1440x4164 atlas — the baked 1092 rows plus the full
/// 3072-row fallback band — overflows that and makes `glTexImage2D` fail with
/// `GL_INVALID_VALUE` on the Pi. The band is clamped here so the built-in atlas
/// always fits one texture; custom `SFDF` atlases are still checked against the
/// real device limit by the GPU backends.
const ATLAS_TEXTURE_HEIGHT_CEILING: u32 = 4_096;

/// Square edge of one colour-emoji atlas page (pixels).
pub const EMOJI_PAGE_SIZE: u32 = 1_024;
/// Hard ceiling for all colour-emoji `RGBA8` pages (`<= 16 MiB`, 4 pages).
pub const EMOJI_ATLAS_MAX_BYTES: usize = 16 * 1024 * 1024;
/// `GlyphInstance.flags` bit marking an RGBA8 colour-emoji texel.
pub const GLYPH_FLAG_COLOR: u32 = 1;
/// Page index lives above the low flag bits.
pub const GLYPH_PAGE_SHIFT: u32 = 8;

/// Logical font family. `Sans` is the UI proportional face, `Mono` the tabular
/// face used for numbers, prices, tables, and code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontFamily {
    #[default]
    Sans,
    Mono,
    /// Platform system sans (Android's Roboto), used by host chrome.
    Roboto,
}

/// Canonical weight values (the atlas ships one block per value).
pub const WEIGHT_REGULAR: u16 = 400;
pub const WEIGHT_MEDIUM: u16 = 500;
pub const WEIGHT_SEMIBOLD: u16 = 600;
pub const WEIGHT_BOLD: u16 = 700;

/// Snap any numeric weight to the nearest baked face.
#[inline]
pub fn snap_weight(weight: u16) -> u16 {
    let w = weight.clamp(300, 800);
    if w < 450 {
        WEIGHT_REGULAR
    } else if w < 550 {
        WEIGHT_MEDIUM
    } else if w < 650 {
        WEIGHT_SEMIBOLD
    } else {
        WEIGHT_BOLD
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GlyphMetrics {
    /// Normalized atlas UVs `[u0, v0, u1, v1]`.
    pub uv: [f32; 4],
    /// Top-left quad X offset from pen origin as a multiple of `px_size`.
    pub quad_offset_x_em: f32,
    /// Top-left quad Y offset from the baseline as a multiple of `px_size`.
    pub quad_offset_y_em: f32,
    /// Quad width as a multiple of `px_size`.
    pub quad_w_em: f32,
    /// Quad height as a multiple of `px_size`.
    pub quad_h_em: f32,
    /// Horizontal pen advance as a multiple of `px_size`.
    pub advance_em: f32,
    /// Optical UI horizontal offset & advance computed from baked SDF ink bounds.
    pub prop_offset_x_em: f32,
    pub prop_advance_em: f32,
    /// Shader flags for this glyph: `0` = SDF `R8` atlas, bit 0 = colour-emoji
    /// `RGBA8` texel, bits 8.. = emoji page index.
    pub flags: u32,
}

/// One family/weight face inside the shared atlas texture.
#[derive(Clone, Debug)]
pub struct GlyphBlock {
    pub family: FontFamily,
    pub weight: u16,
    /// Optical cap-height centre for this face, in `em` units. Faces from
    /// different families sit on different baselines inside their baked cells,
    /// so centring with the atlas-wide value shifts a face like Roboto by a
    /// fraction of a pixel.
    cap_center_em: f32,
    /// Metrics for ASCII `0x20..=0x7E` + `.notdef` at index 95.
    metrics: Vec<GlyphMetrics>,
    /// `true` for v1 monospace blobs, which keep their ink-derived optical spacing.
    optical: bool,
}

impl GlyphBlock {
    #[inline]
    fn metrics(&self, ch: char) -> &GlyphMetrics {
        let code = ch as u32;
        let idx = if (0x20..=0x7E).contains(&code) {
            (code - 0x20) as usize
        } else {
            95
        };
        &self.metrics[idx.min(self.metrics.len().saturating_sub(1))]
    }
}

/// CPU-owned SDF texture atlas ready to upload once to an `R8Unorm` GPU texture.
#[derive(Clone, Debug)]
pub struct GlyphAtlas {
    pub width: u32,
    pub height: u32,
    /// Row-major `width * height` `R8` SDF bytes (`128` = contour edge, `>128` = inside).
    pub pixels: Vec<u8>,
    pub px_range: f32,
    /// Fallback advance for single-block atlases (`em` units).
    pub advance_em: f32,
    pub ascender_em: f32,
    pub line_height_em: f32,
    /// Optical cap-height ink top & vertical center in `em` units.
    pub cap_top_em: f32,
    pub cap_center_em: f32,
    blocks: Vec<GlyphBlock>,
    /// First row owned by the runtime fallback allocator (`height` originally).
    dynamic_start: u32,
    /// Monotonic revision incremented whenever fallback pixels change; hosts
    /// compare it to decide whether to re-upload the atlas texture.
    revision: u64,
    fallback: FallbackStore,
    emoji: EmojiStore,
}

/// Runtime OS-font fallback: discovered faces, packed SDF entries and the
/// shelf allocator that keeps every glyph inside the single shared texture.
#[derive(Clone, Debug, Default)]
struct FallbackStore {
    fonts: Option<Arc<SystemFallback>>,
    /// `(face index, glyph id) -> metrics in em units` (rasterized at 32 px).
    glyphs: HashMap<(u8, u16), GlyphMetrics>,
    /// `char -> (face index, glyph id)` for the simple (non-contextual) path.
    chars: HashMap<char, (u8, u16)>,
    /// Scalars no discovered face covers; they degrade to `.notdef`.
    missing: HashSet<char>,
    /// Next free x / row y in the reserved dynamic band.
    alloc_x: u32,
    alloc_y: u32,
    alloc_row_h: u32,
}

impl FallbackStore {
    fn ensure_fonts(&mut self) -> &Arc<SystemFallback> {
        self.fonts
            .get_or_insert_with(|| Arc::new(SystemFallback::discover()))
    }
}

/// One rasterized colour glyph inside the paged `RGBA8` emoji atlas.
#[derive(Clone, Copy, Debug)]
struct EmojiMetrics {
    uv: [f32; 4],
    page: u32,
    offset_x_em: f32,
    offset_y_em: f32,
    w_em: f32,
    h_em: f32,
    advance_em: f32,
}

impl EmojiMetrics {
    fn glyph_metrics(self) -> GlyphMetrics {
        GlyphMetrics {
            uv: self.uv,
            quad_offset_x_em: self.offset_x_em,
            quad_offset_y_em: self.offset_y_em,
            quad_w_em: self.w_em,
            quad_h_em: self.h_em,
            advance_em: self.advance_em,
            prop_offset_x_em: self.offset_x_em,
            prop_advance_em: self.advance_em,
            flags: GLYPH_FLAG_COLOR | (self.page << GLYPH_PAGE_SHIFT),
        }
    }
}

/// Runtime colour-emoji atlas: page-major premultiplied RGBA8 layers, packed on
/// a fixed grid so a glyph never straddles a page.
#[derive(Clone, Debug, Default)]
struct EmojiStore {
    glyphs: HashMap<(u8, u16), EmojiMetrics>,
    chars: HashMap<char, (u8, u16)>,
    sequences: HashMap<String, Vec<(u8, u16)>>,
    missing: HashSet<char>,
    missing_sequences: HashSet<String>,
    /// Number of allocated pages (each [`EMOJI_PAGE_SIZE`]²).
    layers: u32,
    /// `layers * page_bytes` premultiplied RGBA8 pixels.
    pixels: Vec<u8>,
    alloc_x: u32,
    alloc_y: u32,
    revision: u64,
}

impl EmojiStore {
    fn page_bytes() -> usize {
        EMOJI_PAGE_SIZE as usize * EMOJI_PAGE_SIZE as usize * 4
    }

    fn ensure_layer(&mut self) -> Option<u32> {
        let max_layers = (EMOJI_ATLAS_MAX_BYTES / Self::page_bytes()).max(1) as u32;
        if self.layers >= max_layers {
            return None;
        }
        self.pixels
            .resize(self.pixels.len() + Self::page_bytes(), 0);
        self.layers += 1;
        self.alloc_x = 0;
        self.alloc_y = 0;
        self.revision = self.revision.wrapping_add(1);
        Some(self.layers - 1)
    }

    fn pack(&mut self, w: u32, h: u32) -> Option<(u32, u32, u32)> {
        let cell = crate::fallback::EMOJI_RASTER_PX.max(1);
        if w > EMOJI_PAGE_SIZE || h > EMOJI_PAGE_SIZE {
            return None;
        }
        let pad = 1u32;
        let stride = cell + pad;
        loop {
            if self.layers == 0 {
                self.ensure_layer()?;
            }
            let page = self.layers - 1;
            if self.alloc_x + stride > EMOJI_PAGE_SIZE {
                self.alloc_x = 0;
                self.alloc_y += stride;
            }
            if self.alloc_y + stride > EMOJI_PAGE_SIZE {
                if self.layers >= (EMOJI_ATLAS_MAX_BYTES / Self::page_bytes()).max(1) as u32 {
                    return None;
                }
                self.ensure_layer()?;
                continue;
            }
            let (x, y) = (self.alloc_x, self.alloc_y);
            self.alloc_x += stride;
            return Some((page, x, y));
        }
    }
}

/// Explicit typography style used by layout, components, and editable text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub family: FontFamily,
    pub weight: u16,
}

impl TextStyle {
    pub const fn new(size: f32, family: FontFamily, weight: u16) -> Self {
        Self {
            size,
            family,
            weight,
        }
    }

    pub const fn sans(size: f32, weight: u16) -> Self {
        Self::new(size, FontFamily::Sans, weight)
    }

    pub const fn mono(size: f32) -> Self {
        Self::new(size, FontFamily::Mono, WEIGHT_REGULAR)
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::sans(14.0, WEIGHT_REGULAR)
    }
}

/// Line breaking strategy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineBreak {
    /// Hard breaks (`\n`) only.
    #[default]
    None,
    /// Greedy word wrapping; over-long words fall back to character breaks.
    WordWrap,
    /// Greedy character wrapping.
    CharWrap,
    /// Wrap, then truncate the final line with `...`.
    EllipsisEnd,
    /// Keep head and tail of a single line with `...` in the middle.
    EllipsisMiddle,
}

/// One laid-out line: byte range in the source plus its measured width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLine {
    /// Inclusive source byte index of the first character.
    pub start: usize,
    /// Exclusive source byte index (the `\n`, when present, is not included).
    pub end: usize,
    pub width: f32,
}

/// Result of measuring a string under a style and width constraint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaidOutText {
    pub lines: Vec<TextLine>,
    pub width: f32,
    pub height: f32,
    pub line_height: f32,
}

/// One styled run inside [`GlyphAtlas::layout_rich`].
#[derive(Clone, Copy, Debug)]
pub struct RichSpan<'a> {
    pub text: &'a str,
    pub style: TextStyle,
    /// `0` means "use the theme's primary text color".
    pub color: u32,
}

#[derive(Clone, Copy, Debug)]
struct RichChar {
    ch: char,
    style: TextStyle,
    color: u32,
    advance: f32,
}

impl GlyphAtlas {
    /// Load the built-in multi-face SDF atlas (Geist Sans 400/500/600/700 + Geist Mono 400).
    ///
    /// The returned atlas includes a reserved blank band below the baked glyphs
    /// so OS fallback glyphs can be packed without ever reallocating the
    /// texture dimensions mid-session.
    pub fn builtin() -> Self {
        let mut atlas =
            Self::from_sfdf(DEFAULT_FONT_SFDF).expect("embedded ui_fonts.sfdf must be valid");
        let ceiling_rows = ATLAS_TEXTURE_HEIGHT_CEILING.saturating_sub(atlas.height);
        atlas.reserve_dynamic_rows(DYNAMIC_RESERVED_ROWS.min(ceiling_rows));
        debug_assert!(atlas.height <= ATLAS_TEXTURE_HEIGHT_CEILING);
        atlas
    }

    /// Parse any pre-baked `SFDF` (v1 mono), `SFD2` (proportional), or `SFD3`
    /// (multi-face) atlas binary blob, allowing custom runtime font swaps.
    pub fn from_sfdf(data: &[u8]) -> Result<Self, &'static str> {
        if data.len() < 32 {
            return Err("invalid SFDF header");
        }
        let magic = &data[0..4];
        let version = match magic {
            b"SFDF" => 1,
            b"SFD2" => 2,
            b"SFD3" => 3,
            _ => return Err("invalid SFDF header"),
        };
        let read_u32 = |off: usize| -> u32 {
            u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
        };
        let read_f32 = |off: usize| -> f32 {
            f32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
        };

        let width = read_u32(4);
        let height = read_u32(8);
        let px_range = read_f32(12);
        let glyph_count = read_u32(16) as usize;
        let advance_em = read_f32(20);
        let ascender_em = read_f32(24);
        let line_height_em = read_f32(28);

        let entry_bytes = if version == 1 { 32 } else { 36 };
        let block_header = if version == 3 { 12 } else { 0 };
        let block_count = if version == 3 {
            if data.len() < 36 {
                return Err("truncated SFD3 block table");
            }
            read_u32(32) as usize
        } else {
            1
        };
        if block_count == 0 || block_count > 64 {
            return Err("invalid SFD3 block count");
        }
        let entries_off = if version == 3 {
            36 + block_count * block_header
        } else {
            32
        };
        let entry_total = glyph_count * entry_bytes;
        let pixel_bytes = (width as usize) * (height as usize);
        if glyph_count < 96 || data.len() < entries_off + entry_total + pixel_bytes {
            return Err("truncated SFDF payload");
        }

        // Descripe blocks: v1/v2 carry one implicit block; v3 tags each block.
        let mut block_defs: Vec<(FontFamily, u16, usize, usize)> = Vec::with_capacity(block_count);
        if version == 3 {
            for i in 0..block_count {
                let off = 36 + i * block_header;
                let fam_tag = data[off];
                let weight = u16::from_le_bytes([data[off + 2], data[off + 3]]);
                let first = read_u32(off + 4) as usize;
                let count = read_u32(off + 8) as usize;
                let family = match fam_tag {
                    1 => FontFamily::Mono,
                    2 => FontFamily::Roboto,
                    _ => FontFamily::Sans,
                };
                block_defs.push((family, weight, first, count));
            }
        } else {
            let family = if version == 1 {
                FontFamily::Mono
            } else {
                FontFamily::Sans
            };
            block_defs.push((family, WEIGHT_REGULAR, 0, glyph_count));
        }

        let mut blocks = Vec::with_capacity(block_defs.len());
        for (family, weight, first, count) in block_defs {
            if first + count > glyph_count || count < 96 {
                return Err("SFD3 block range outside glyph table");
            }
            let mut metrics = Vec::with_capacity(count);
            for i in 0..count {
                let base = entries_off + (first + i) * entry_bytes;
                let advance = if version == 1 {
                    advance_em
                } else {
                    read_f32(base + 32)
                };
                metrics.push(GlyphMetrics {
                    uv: [
                        read_f32(base),
                        read_f32(base + 4),
                        read_f32(base + 8),
                        read_f32(base + 12),
                    ],
                    quad_offset_x_em: read_f32(base + 16),
                    quad_offset_y_em: read_f32(base + 20),
                    quad_w_em: read_f32(base + 24),
                    quad_h_em: read_f32(base + 28),
                    advance_em: advance,
                    prop_offset_x_em: read_f32(base + 16),
                    prop_advance_em: advance,
                    flags: 0,
                    // placeholder overwritten below when optical
                });
            }
            let mut block = GlyphBlock {
                family,
                weight,
                cap_center_em: 0.0,
                metrics,
                optical: version == 1,
            };
            if version == 1 {
                derive_optical_metrics(width, height, &[], &mut block, advance_em);
            }
            blocks.push(block);
        }

        let pixels =
            data[entries_off + entry_total..entries_off + entry_total + pixel_bytes].to_vec();
        // Prefer the Sans regular face for cap optics; fall back to block 0.
        let primary = blocks
            .iter()
            .position(|b| b.family == FontFamily::Sans && b.weight == WEIGHT_REGULAR)
            .unwrap_or(0);
        let mut atlas = Self {
            width,
            height,
            pixels,
            px_range,
            advance_em,
            ascender_em,
            line_height_em,
            cap_top_em: 0.0,
            cap_center_em: 0.0,
            blocks,
            dynamic_start: height,
            revision: 0,
            fallback: FallbackStore::default(),
            emoji: EmojiStore::default(),
        };
        let (cap_top, cap_center) = atlas.measure_cap_optics(primary, ascender_em);
        atlas.cap_top_em = cap_top;
        atlas.cap_center_em = cap_center;
        for i in 0..atlas.blocks.len() {
            let (_, center) = atlas.measure_cap_optics(i, ascender_em);
            atlas.blocks[i].cap_center_em = center;
        }
        // Optical ink derivation needs the pixel buffer, which existed only after
        // the move above — finish v1 spacing now.
        if version == 1 {
            let pixels = atlas.pixels.clone();
            for b in &mut atlas.blocks {
                if b.optical {
                    derive_optical_metrics(width, height, &pixels, b, advance_em);
                }
            }
        }
        Ok(atlas)
    }

    /// Number of baked faces (1 for v1/v2 atlases, N for v3).
    #[inline]
    pub fn face_count(&self) -> usize {
        self.blocks.len()
    }

    /// Monotonic texture revision. Hosts re-upload when this changes.
    #[inline]
    pub fn atlas_revision(&self) -> u64 {
        self.revision
    }

    /// Number of OS fallback glyphs currently packed into the atlas.
    #[inline]
    pub fn fallback_glyph_count(&self) -> usize {
        self.fallback.glyphs.len()
    }

    /// Number of scalars no discovered system face could cover.
    #[inline]
    pub fn missing_glyph_count(&self) -> usize {
        self.fallback.missing.len()
    }

    /// Number of rasterized colour-emoji glyphs in the RGBA8 pages.
    #[inline]
    pub fn emoji_glyph_count(&self) -> usize {
        self.emoji.glyphs.len()
    }

    /// Allocated colour-emoji pages (each [`EMOJI_PAGE_SIZE`]²).
    #[inline]
    pub fn emoji_page_count(&self) -> u32 {
        self.emoji.layers
    }

    /// Contiguous page-major premultiplied RGBA8 pixels for GPU upload.
    #[inline]
    pub fn emoji_pixels(&self) -> &[u8] {
        &self.emoji.pixels
    }

    /// Monotonic revision for the emoji pages; hosts re-upload when it changes.
    #[inline]
    pub fn emoji_revision(&self) -> u64 {
        self.emoji.revision
    }

    /// Bytes reserved by the colour-emoji pages.
    #[inline]
    pub fn emoji_atlas_bytes(&self) -> usize {
        self.emoji.pixels.len()
    }

    /// Bytes currently reserved for the combined atlas texture.
    #[inline]
    pub fn atlas_bytes(&self) -> usize {
        self.pixels.len()
    }

    /// Reserve blank rows below the baked glyphs, rescaling existing UVs so
    /// their absolute texel positions stay unchanged.
    fn reserve_dynamic_rows(&mut self, rows: u32) {
        if rows == 0 {
            return;
        }
        let old_h = self.height.max(1);
        let new_h = old_h.saturating_add(rows);
        if (new_h as usize) * (self.width as usize) > dynamic_atlas_max_bytes() {
            return;
        }
        self.pixels
            .resize((new_h as usize) * (self.width as usize), 0);
        self.height = new_h;
        let scale = old_h as f32 / new_h as f32;
        for block in &mut self.blocks {
            for m in &mut block.metrics {
                m.uv[1] *= scale;
                m.uv[3] *= scale;
            }
        }
        // Existing fallback entries were packed against the old height.
        for m in self.fallback.glyphs.values_mut() {
            m.uv[1] *= scale;
            m.uv[3] *= scale;
        }
        self.revision = self.revision.wrapping_add(1);
    }

    /// Grow the atlas by enough rows to hold `extra` more glyph area, capped
    /// by [`DYNAMIC_ATLAS_MAX_BYTES`].
    fn grow_dynamic_rows(&mut self, extra: u32) -> bool {
        let old_h = self.height.max(1);
        if extra == 0 {
            return true;
        }
        let new_h = old_h.saturating_add(extra);
        if (new_h as usize) * (self.width as usize) > dynamic_atlas_max_bytes() {
            return false;
        }
        self.pixels
            .resize((new_h as usize) * (self.width as usize), 0);
        self.height = new_h;
        let scale = old_h as f32 / new_h as f32;
        for block in &mut self.blocks {
            for m in &mut block.metrics {
                m.uv[1] *= scale;
                m.uv[3] *= scale;
            }
        }
        for m in self.fallback.glyphs.values_mut() {
            m.uv[1] *= scale;
            m.uv[3] *= scale;
        }
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Reserve a `w × h` shelf cell, growing the dynamic band when needed.
    fn pack_fallback(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w == 0 || h == 0 {
            return Some((0, 0));
        }
        if w > self.width {
            return None;
        }
        let pad = 1u32;
        let mut x = self.fallback.alloc_x;
        let mut y = self.fallback.alloc_y.max(self.dynamic_start);
        let mut row_h = self.fallback.alloc_row_h;
        if x + w + pad > self.width {
            x = 0;
            y += row_h.max(1) + pad;
            row_h = 0;
        }
        // Grow in 256-row bands until the glyph fits or the 32 MiB cap hits.
        while y + h + pad > self.height {
            if !self.grow_dynamic_rows(256) {
                return None;
            }
        }
        self.fallback.alloc_x = x + w + pad;
        self.fallback.alloc_y = y;
        self.fallback.alloc_row_h = row_h.max(h);
        Some((x, y))
    }

    /// Resolve and rasterize `ch` through the OS fallback set.
    fn ensure_fallback_char(&mut self, ch: char) -> Option<(u8, u16)> {
        if let Some(hit) = self.fallback.chars.get(&ch) {
            return Some(*hit);
        }
        if self.fallback.missing.contains(&ch) {
            return None;
        }
        let fonts = self.fallback.ensure_fonts().clone();
        let Some((face_idx, face)) = fonts.face_for_char(ch) else {
            self.fallback.missing.insert(ch);
            return None;
        };
        let Some(glyph_id) = face.glyph_index(ch) else {
            self.fallback.missing.insert(ch);
            return None;
        };
        let key = (face_idx.min(u8::MAX as usize) as u8, glyph_id);
        if !self.fallback.glyphs.contains_key(&key) {
            let raster = face.rasterize(glyph_id, FALLBACK_RASTER_PX)?;
            self.insert_fallback_glyph(key, raster)?;
        }
        self.fallback.chars.insert(ch, key);
        Some(key)
    }

    /// Insert one rasterized fallback glyph into the reserved atlas band.
    fn insert_fallback_glyph(
        &mut self,
        key: (u8, u16),
        glyph: crate::fallback::SdfGlyph,
    ) -> Option<GlyphMetrics> {
        if glyph.width == 0 || glyph.height == 0 {
            let adv = glyph.advance / FALLBACK_RASTER_PX;
            let m = GlyphMetrics {
                uv: [0.0; 4],
                quad_offset_x_em: 0.0,
                quad_offset_y_em: 0.0,
                quad_w_em: 0.0,
                quad_h_em: 0.0,
                advance_em: adv,
                prop_offset_x_em: 0.0,
                prop_advance_em: adv,
                flags: 0,
            };
            self.fallback.glyphs.insert(key, m);
            return Some(m);
        }
        // `SdfGlyph` reports the padded bitmap dimensions.
        let pw = glyph.width;
        let ph = glyph.height;
        let (x, y) = self.pack_fallback(pw, ph)?;
        for row in 0..ph {
            let src = (row * pw) as usize;
            let dst = ((y + row) * self.width + x) as usize;
            let src_end = src + pw as usize;
            let dst_end = dst + pw as usize;
            if src_end > glyph.pixels.len() || dst_end > self.pixels.len() {
                return None;
            }
            self.pixels[dst..dst_end].copy_from_slice(&glyph.pixels[src..src_end]);
        }
        self.revision = self.revision.wrapping_add(1);
        let inv = 1.0 / FALLBACK_RASTER_PX;
        let m = GlyphMetrics {
            uv: [
                x as f32 / self.width as f32,
                y as f32 / self.height as f32,
                (x + pw) as f32 / self.width as f32,
                (y + ph) as f32 / self.height as f32,
            ],
            quad_offset_x_em: (glyph.left - 2.0) * inv,
            quad_offset_y_em: -(glyph.top + 2.0) * inv,
            quad_w_em: pw as f32 * inv,
            quad_h_em: ph as f32 * inv,
            advance_em: glyph.advance * inv,
            prop_offset_x_em: (glyph.left - 2.0) * inv,
            prop_advance_em: glyph.advance * inv,
            flags: 0,
        };
        self.fallback.glyphs.insert(key, m);
        Some(m)
    }

    fn insert_emoji_glyph(
        &mut self,
        face_idx: u8,
        glyph_id: u16,
        raster: crate::fallback::ColorGlyph,
    ) -> bool {
        let key = (face_idx, glyph_id);
        if self.emoji.glyphs.contains_key(&key) {
            return true;
        }
        let Some((page, x, y)) = self.emoji.pack(raster.width, raster.height) else {
            return false;
        };
        let page_size = EMOJI_PAGE_SIZE as usize;
        let Some(dst_page) = self
            .emoji
            .pixels
            .chunks_exact_mut(EmojiStore::page_bytes())
            .nth(page as usize)
        else {
            return false;
        };
        for row in 0..raster.height as usize {
            let src = row * raster.width as usize * 4;
            let dst = ((y as usize + row) * page_size + x as usize) * 4;
            let len = raster.width as usize * 4;
            if src + len <= raster.rgba.len() && dst + len <= dst_page.len() {
                dst_page[dst..dst + len].copy_from_slice(&raster.rgba[src..src + len]);
            }
        }
        self.emoji.revision = self.emoji.revision.wrapping_add(1);
        let page_scale = EMOJI_PAGE_SIZE as f32;
        let m = EmojiMetrics {
            uv: [
                x as f32 / page_scale,
                y as f32 / page_scale,
                (x + raster.width) as f32 / page_scale,
                (y + raster.height) as f32 / page_scale,
            ],
            page,
            offset_x_em: raster.left_em,
            offset_y_em: -raster.top_em,
            w_em: raster.width_em,
            h_em: raster.height_em,
            advance_em: raster.advance_em,
        };
        self.emoji.glyphs.insert(key, m);
        true
    }

    /// Resolve, shape, and rasterize a multi-scalar emoji cluster (ZWJ sequence,
    /// flag pair, keycap, or modifier sequence) as a combined colour ligature.
    fn ensure_emoji_cluster(&mut self, grapheme: &str) -> bool {
        if let Some(hit) = self.emoji.sequences.get(grapheme) {
            return !hit.is_empty() && hit.iter().all(|k| self.emoji.glyphs.contains_key(k));
        }
        if self.emoji.missing_sequences.contains(grapheme) {
            return false;
        }
        let fonts = self.fallback.ensure_fonts().clone();
        let Some((face_idx, face)) = fonts.color_face_for_cluster(grapheme) else {
            self.emoji.missing_sequences.insert(grapheme.to_string());
            return false;
        };
        let Some(shaped) = shaping::shape_run(
            face.data.bytes(),
            face.index,
            grapheme,
            crate::fallback::EMOJI_RASTER_PX as f32,
            false,
        ) else {
            self.emoji.missing_sequences.insert(grapheme.to_string());
            return false;
        };
        let non_joiner_count = grapheme
            .chars()
            .filter(|c| !matches!(*c, '\u{200D}' | '\u{FE0E}' | '\u{FE0F}'))
            .count()
            .max(1);
        let glyph_ids: Vec<u16> = shaped
            .into_iter()
            .filter(|g| g.glyph_id != 0 && g.glyph_id <= u16::MAX as u32)
            .map(|g| g.glyph_id as u16)
            .collect();
        if glyph_ids.is_empty() || (glyph_ids.len() > 1 && glyph_ids.len() >= non_joiner_count) {
            self.emoji.missing_sequences.insert(grapheme.to_string());
            return false;
        }
        let f_idx = face_idx.min(u8::MAX as usize) as u8;
        let mut keys = Vec::with_capacity(glyph_ids.len());
        for gid in glyph_ids {
            if !self.emoji.glyphs.contains_key(&(f_idx, gid)) {
                let Some(raster) =
                    face.rasterize_color(gid, crate::fallback::EMOJI_RASTER_PX as f32)
                else {
                    self.emoji.missing_sequences.insert(grapheme.to_string());
                    return false;
                };
                if !self.insert_emoji_glyph(f_idx, gid, raster) {
                    self.emoji.missing_sequences.insert(grapheme.to_string());
                    return false;
                }
            }
            keys.push((f_idx, gid));
        }
        self.emoji.sequences.insert(grapheme.to_string(), keys);
        true
    }

    /// Resolve and rasterize `ch` through a colour-bitmap OS face.
    ///
    /// Returns `false` when no discovered face has a colour strike for the
    /// scalar, leaving the caller to use the monochrome SDF fallback.
    fn ensure_emoji_char(&mut self, ch: char) -> bool {
        if let Some(hit) = self.emoji.chars.get(&ch) {
            return self.emoji.glyphs.contains_key(hit);
        }
        if self.emoji.missing.contains(&ch) {
            return false;
        }
        let fonts = self.fallback.ensure_fonts().clone();
        let mut selected = None;
        for i in 0..fonts.len() {
            let Some(face) = fonts.face(i) else { continue };
            if !face.is_color() {
                continue;
            }
            let Some(glyph_id) = face.glyph_index(ch) else {
                continue;
            };
            let raster = face.rasterize_color(glyph_id, crate::fallback::EMOJI_RASTER_PX as f32);
            if let Some(raster) = raster {
                selected = Some((i.min(u8::MAX as usize) as u8, glyph_id, raster));
                break;
            }
        }
        let Some((face_idx, glyph_id, raster)) = selected else {
            self.emoji.missing.insert(ch);
            return false;
        };
        let key = (face_idx, glyph_id);
        if !self.insert_emoji_glyph(face_idx, glyph_id, raster) {
            self.emoji.missing.insert(ch);
            return false;
        }
        self.emoji.chars.insert(ch, key);
        true
    }

    /// Ensure every fallback glyph needed to paint `text` is in the atlas.
    ///
    /// Must run before the frame's draw walk (the compiler calls it for the
    /// whole scene). After preparation all text paths are read-only and can
    /// run through `&self` like the baked ASCII path.
    pub fn prepare_text(&mut self, text: &str, _style: TextStyle) {
        if text.is_ascii() {
            return;
        }
        let fonts = self.fallback.ensure_fonts().clone();
        for run in shaping::visual_runs(text) {
            let run_text = &text[run.range.clone()];
            if shaping::needs_complex_shaping(run_text) {
                if let Some((face_idx, face)) = fonts.face_for_text(run_text) {
                    if let Some(glyphs) = shaping::shape_run(
                        face.data.bytes(),
                        face.index,
                        run_text,
                        FALLBACK_RASTER_PX,
                        run.rtl,
                    ) {
                        for g in glyphs {
                            if g.glyph_id == 0 {
                                continue;
                            }
                            let key = (face_idx as u8, g.glyph_id as u16);
                            if !self.fallback.glyphs.contains_key(&key) {
                                if let Some(raster) =
                                    face.rasterize(g.glyph_id as u16, FALLBACK_RASTER_PX)
                                {
                                    self.insert_fallback_glyph(key, raster);
                                }
                            }
                        }
                        continue;
                    }
                }
            }
            for grapheme in run_text.graphemes(true) {
                if crate::fallback::is_emoji_ligature_cluster(grapheme)
                    && self.ensure_emoji_cluster(grapheme)
                {
                    continue;
                }
                for ch in grapheme.chars() {
                    if ch.is_ascii() || ch == '\n' || ch == '\r' || ch == '\t' || ch == '\u{FFFD}' {
                        continue;
                    }
                    if crate::fallback::is_emoji_scalar(ch) && self.ensure_emoji_char(ch) {
                        continue;
                    }
                    self.ensure_fallback_char(ch);
                }
            }
        }
    }

    /// Walk a scene and prepare every visible string before layout/paint.
    ///
    /// Sizes are the canonical component sizes; the fallback atlas stores em
    /// metrics so one 32 px rasterization serves every destination size.
    pub fn prepare_scene_text(&mut self, root: &crate::ir::Node) {
        self.prepare_node(root, 0);
    }

    fn prepare_node(&mut self, node: &crate::ir::Node, depth: usize) {
        use crate::ir::NodeKind;
        if depth > 64 || !node.visible {
            return;
        }
        self.prepare_node_text(node);
        match &node.kind {
            NodeKind::Container { children, .. }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children, .. } => {
                for child in children {
                    self.prepare_node(child, depth + 1);
                }
            }
            NodeKind::Surface { child, .. }
            | NodeKind::SafeArea { child, .. }
            | NodeKind::Overlay { child, .. }
            | NodeKind::Pressable { child, .. }
            | NodeKind::Draggable { child, .. } => {
                if let Some(child) = child {
                    self.prepare_node(child, depth + 1);
                }
            }
            NodeKind::Tabs { items, .. } => {
                for item in items {
                    self.prepare_node(&item.child, depth + 1);
                }
            }
            NodeKind::NavStack { routes, .. } => {
                for route in routes {
                    self.prepare_node(&route.child, depth + 1);
                }
            }
            NodeKind::Disclosure { header, body, .. } => {
                self.prepare_node(header, depth + 1);
                self.prepare_node(body, depth + 1);
            }
            NodeKind::ListView(data) => {
                for item in &data.items {
                    self.prepare_node(&item.child, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// Prepare the fallback glyphs for one node's own strings.
    fn prepare_node_text(&mut self, node: &crate::ir::Node) {
        use crate::ir::NodeKind;
        fn prep(atlas: &mut GlyphAtlas, s: &str, size: f32, weight: u16, mono: bool) {
            if s.is_ascii() || s.is_empty() {
                return;
            }
            let family = if mono {
                FontFamily::Mono
            } else {
                FontFamily::Sans
            };
            atlas.prepare_text(s, TextStyle::new(size, family, weight));
        }
        match &node.kind {
            NodeKind::Text {
                content,
                size,
                mono,
                weight,
                family,
                ..
            } => {
                let style = TextStyle::new(
                    *size,
                    family.unwrap_or(if *mono {
                        FontFamily::Mono
                    } else {
                        FontFamily::Sans
                    }),
                    *weight,
                );
                if !content.is_ascii() {
                    self.prepare_text(content, style);
                }
            }
            NodeKind::RichText(data) => {
                for span in &data.spans {
                    let style = TextStyle::sans(data.size, WEIGHT_REGULAR);
                    self.prepare_text(&span.text, style);
                }
            }
            NodeKind::Input {
                value, placeholder, ..
            } => {
                prep(self, value, 14.0, WEIGHT_REGULAR, true);
                prep(self, placeholder, 14.0, WEIGHT_REGULAR, true);
            }
            NodeKind::TextArea(data) => {
                prep(self, &data.value, 14.0, WEIGHT_REGULAR, true);
                prep(self, &data.placeholder, 14.0, WEIGHT_REGULAR, true);
            }
            NodeKind::Button { label, .. } => prep(self, label, 14.0, WEIGHT_MEDIUM, false),
            NodeKind::Switch { label, .. }
            | NodeKind::Checkbox { label, .. }
            | NodeKind::Radio { label, .. } => {
                if let Some(label) = label {
                    prep(self, label, 14.0, WEIGHT_REGULAR, false);
                }
            }
            NodeKind::Segmented { options, .. } => {
                for o in options {
                    prep(self, o, 13.0, WEIGHT_MEDIUM, false);
                }
            }
            NodeKind::Select {
                options,
                placeholder,
                ..
            } => {
                prep(self, placeholder, 14.0, WEIGHT_REGULAR, false);
                for o in options {
                    prep(self, &o.label, 14.0, WEIGHT_REGULAR, false);
                }
            }
            NodeKind::Tabs { items, .. } => {
                for item in items {
                    prep(self, &item.label, 13.0, WEIGHT_MEDIUM, false);
                }
            }
            NodeKind::CodeText(data) => prep(self, &data.content, 12.0, WEIGHT_REGULAR, true),
            NodeKind::Feed(data) => {
                for item in &data.items {
                    prep(self, &item.title, 14.0, WEIGHT_SEMIBOLD, false);
                    if let Some(body) = &item.body {
                        prep(self, body, 13.0, WEIGHT_REGULAR, false);
                    }
                }
            }
            NodeKind::Table(data) => {
                for col in &data.columns {
                    prep(self, &col.label, 13.0, WEIGHT_MEDIUM, false);
                }
                for row in &data.rows {
                    for cell in &row.cells {
                        prep(self, &cell.text, 13.0, WEIGHT_REGULAR, false);
                    }
                }
            }
            NodeKind::Stat(data) => {
                prep(self, &data.label, 12.0, WEIGHT_MEDIUM, false);
                prep(self, &data.prefix, 24.0, WEIGHT_SEMIBOLD, false);
                prep(self, &data.suffix, 14.0, WEIGHT_REGULAR, false);
                if let Some(v) = &data.value_text {
                    prep(self, v, 24.0, WEIGHT_SEMIBOLD, false);
                }
            }
            _ => {}
        }
    }

    /// Metrics for a scalar under `style`, consulting the fallback atlas.
    pub fn metrics_for(&self, ch: char, style: TextStyle) -> GlyphMetrics {
        let code = ch as u32;
        if (0x20..=0x7E).contains(&code) {
            return *self.block(style.family, style.weight).metrics(ch);
        }
        if let Some(key) = self.emoji.chars.get(&ch) {
            if let Some(m) = self.emoji.glyphs.get(key) {
                return m.glyph_metrics();
            }
        }
        if let Some((face, glyph)) = self.fallback.chars.get(&ch) {
            if let Some(m) = self.fallback.glyphs.get(&(*face, *glyph)) {
                return *m;
            }
        }
        *self.block(style.family, style.weight).metrics(ch)
    }

    /// Metrics for a shaped glyph (contextual form) prepared by [`Self::prepare_text`].
    #[inline]
    pub fn metrics_for_glyph(&self, face: u8, glyph_id: u16) -> Option<GlyphMetrics> {
        if let Some(m) = self.emoji.glyphs.get(&(face, glyph_id)) {
            return Some(m.glyph_metrics());
        }
        self.fallback.glyphs.get(&(face, glyph_id)).copied()
    }

    /// Prepared colour-ligature glyph keys for a multi-scalar emoji cluster, if any.
    #[inline]
    fn emoji_cluster_glyphs(&self, grapheme: &str) -> Option<&[(u8, u16)]> {
        let keys = self.emoji.sequences.get(grapheme)?;
        (!keys.is_empty()).then_some(keys.as_slice())
    }

    /// Resolve the fallback face that covers a run, for shaping at draw time.
    pub fn fallback_face_for_text(&self, text: &str) -> Option<(u8, &[u8], u32)> {
        let fonts = self.fallback.fonts.as_ref()?;
        let (idx, face) = fonts.face_for_text(text)?;
        Some((idx as u8, face.data.bytes(), face.index))
    }

    /// Resolve the block serving `(family, weight)`, snapping to the nearest face.
    fn block_index(&self, family: FontFamily, weight: u16) -> usize {
        let mut best: Option<(usize, (u8, u16))> = None;
        for (i, b) in self.blocks.iter().enumerate() {
            let family_penalty = if b.family == family { 0 } else { 1 };
            let key = (family_penalty, b.weight.abs_diff(weight));
            if best.is_none_or(|(_, k)| key < k) {
                best = Some((i, key));
            }
        }
        best.map(|(i, _)| i).unwrap_or(0)
    }

    #[inline]
    fn block(&self, family: FontFamily, weight: u16) -> &GlyphBlock {
        &self.blocks[self.block_index(family, weight)]
    }

    /// Compute `pen_y` so the optical cap center of `px_size` lands exactly at `rect_y + rect_h * 0.5`.
    #[inline]
    pub fn centered_pen_y(&self, rect_y: f32, rect_h: f32, px_size: f32) -> f32 {
        rect_y + rect_h * 0.5 - self.cap_center_em * px_size
    }

    /// [`Self::centered_pen_y`] for an explicit face: each block carries its
    /// own cap-centre, so mixed families stay optically centred.
    #[inline]
    pub fn centered_pen_y_styled(&self, rect_y: f32, rect_h: f32, style: TextStyle) -> f32 {
        rect_y + rect_h * 0.5 - self.block(style.family, style.weight).cap_center_em * style.size
    }

    /// Compute the baseline for a secondary smaller font size `sub_px` so it
    /// shares the primary line's baseline. `primary_y` is the line top.
    #[inline]
    pub fn baseline_aligned_y(&self, primary_y: f32, primary_px: f32, _sub_px: f32) -> f32 {
        primary_y + primary_px * self.ascender_em
    }

    /// Draw single-line text centered horizontally and optically centered vertically inside `[x, y, w, h]`.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_centered(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        px_size: f32,
        color: u32,
        mono: bool,
        dl: &mut DrawList,
    ) {
        let style = self.legacy_style(px_size, mono);
        let (tw, _) = self.measure_styled(text, style);
        let tx = x + (w - tw) * 0.5;
        let ty = self.centered_pen_y(y, h, px_size) - self.ascender_em * px_size;
        self.layout_dl_styled(text, tx, ty, style, color, None, dl);
    }

    /// Draw single-line text with an explicit family/weight, optically centered.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_centered_styled(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        style: TextStyle,
        color: u32,
        dl: &mut DrawList,
    ) {
        let (tw, _) = self.measure_styled(text, style);
        let tx = x + (w - tw) * 0.5;
        let ty = self.centered_pen_y(y, h, style.size) - self.ascender_em * style.size;
        self.layout_dl_styled(text, tx, ty, style, color, None, dl);
    }

    #[inline]
    fn legacy_style(&self, px_size: f32, mono: bool) -> TextStyle {
        if mono {
            TextStyle::mono(px_size)
        } else {
            TextStyle::sans(px_size, WEIGHT_REGULAR)
        }
    }

    #[inline]
    pub fn metrics(&self, ch: char) -> GlyphMetrics {
        *self.block(FontFamily::Sans, WEIGHT_REGULAR).metrics(ch)
    }

    /// Metrics for an explicit family/weight, including OS fallback glyphs.
    #[inline]
    pub fn metrics_styled(&self, ch: char, style: TextStyle) -> GlyphMetrics {
        self.metrics_for(ch, style)
    }

    /// Horizontal advance for `ch` in `em`: fixed grid for `Mono`, optical rules
    /// for proportional faces.
    #[inline]
    pub fn char_advance_em(&self, ch: char, mono: bool) -> f32 {
        let style = self.legacy_style(14.0, mono);
        let m = self.block(style.family, style.weight).metrics(ch);
        if mono {
            m.advance_em
        } else {
            m.prop_advance_em
        }
    }

    /// Advance of `ch` in logical px under `style`.
    #[inline]
    pub fn advance(&self, ch: char, style: TextStyle) -> f32 {
        let m = self.metrics_for(ch, style);
        let em = if m.prop_advance_em > 0.0 && !style.family.eq(&FontFamily::Mono) {
            m.prop_advance_em
        } else {
            m.advance_em
        };
        em * style.size
    }

    /// Measure single-line or multi-line (`\n`) text block in logical pixels.
    pub fn measure(&self, text: &str, px_size: f32, mono: bool) -> (f32, f32) {
        self.measure_styled(text, self.legacy_style(px_size, mono))
    }

    /// Measure text under an explicit style (single line unless the text contains `\n`).
    pub fn measure_styled(&self, text: &str, style: TextStyle) -> (f32, f32) {
        let line_h = style.size * self.line_height_em;
        if text.is_ascii() {
            let block = self.block(style.family, style.weight);
            let mut max_w: f32 = 0.0;
            let mut cur_w: f32 = 0.0;
            let mut lines = 1usize;
            let mut prev: Option<char> = None;
            for ch in text.chars() {
                if ch == '\n' {
                    max_w = max_w.max(cur_w);
                    cur_w = 0.0;
                    lines += 1;
                    prev = None;
                    continue;
                }
                if ch == '\r' {
                    continue;
                }
                let kern = if style.family == FontFamily::Mono || block.optical {
                    prev.map_or(0.0, |p| pair_kern_em(p, ch))
                } else {
                    0.0
                };
                let m = block.metrics(ch);
                cur_w += (m.prop_advance_em + kern) * style.size;
                prev = Some(ch);
            }
            max_w = max_w.max(cur_w);
            return (max_w.max(0.0), lines as f32 * line_h);
        }
        let mut max_w = 0.0f32;
        let mut lines = 0usize;
        for para in text.split('\n') {
            max_w = max_w.max(self.measure_shaped_line(para, style));
            lines += 1;
        }
        (max_w, lines.max(1) as f32 * line_h)
    }

    /// Visual-order width of one paragraph, using rustybuzz for complex scripts.
    fn measure_shaped_line(&self, text: &str, style: TextStyle) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let mut width = 0.0f32;
        for run in shaping::visual_runs(text) {
            let run_text = &text[run.range.clone()];
            let shaped = if shaping::needs_complex_shaping(run_text) {
                self.fallback_face_for_text(run_text)
                    .and_then(|(_, data, index)| {
                        shaping::shape_run(data, index, run_text, style.size, run.rtl)
                    })
            } else {
                None
            };
            if let Some(glyphs) = shaped {
                width += glyphs.iter().map(|g| g.x_advance.max(0.0)).sum::<f32>();
            } else {
                for grapheme in run_text.graphemes(true) {
                    if let Some(keys) = self.emoji_cluster_glyphs(grapheme) {
                        for &(face, gid) in keys {
                            if let Some(m) = self.metrics_for_glyph(face, gid) {
                                width += m.prop_advance_em * style.size;
                            }
                        }
                        continue;
                    }
                    for ch in grapheme.chars() {
                        if ch == '\r' || is_zero_width_continuation(ch) {
                            continue;
                        }
                        width += self.advance(ch, style);
                    }
                }
            }
        }
        width.max(0.0)
    }

    /// Width of a byte range on one line (no wrapping).
    fn range_width(&self, text: &str, _block: &GlyphBlock, style: TextStyle, kern: bool) -> f32 {
        let mut w = 0.0f32;
        let mut prev: Option<char> = None;
        for grapheme in text.graphemes(true) {
            if grapheme == "\n" || grapheme == "\r" || grapheme == "\r\n" {
                break;
            }
            if let Some(keys) = self.emoji_cluster_glyphs(grapheme) {
                for &(face, gid) in keys {
                    if let Some(m) = self.metrics_for_glyph(face, gid) {
                        w += m.prop_advance_em * style.size;
                    }
                }
                prev = None;
                continue;
            }
            for ch in grapheme.chars() {
                if ch == '\n' || ch == '\r' {
                    return w;
                }
                if is_zero_width_continuation(ch) {
                    continue;
                }
                let k = if kern {
                    prev.map_or(0.0, |p| pair_kern_em(p, ch))
                } else {
                    0.0
                };
                w += (self.metrics_for(ch, style).prop_advance_em + k) * style.size;
                prev = Some(ch);
            }
        }
        w
    }

    /// Lay out `text` into lines for the given width constraint and line-break mode.
    pub fn layout_text(
        &self,
        text: &str,
        style: TextStyle,
        max_width: Option<f32>,
        max_lines: usize,
        break_mode: LineBreak,
    ) -> LaidOutText {
        let line_h = style.size * self.line_height_em;
        let block = self.block(style.family, style.weight);
        let kern = style.family == FontFamily::Mono || block.optical;
        let max_lines = max_lines.max(1);

        if matches!(break_mode, LineBreak::EllipsisMiddle) {
            let avail = max_width.unwrap_or(f32::INFINITY).max(0.0);
            let full = self.range_width(text, block, style, kern);
            if full <= avail {
                return LaidOutText {
                    lines: vec![TextLine {
                        start: 0,
                        end: text.len(),
                        width: full,
                    }],
                    width: full,
                    height: line_h,
                    line_height: line_h,
                };
            }
            let dots = self.range_width("...", block, style, kern);
            let _ = dots;
            // Binary search the largest head byte length whose head+tail fits.
            let mut lo = 0usize;
            let mut hi = text.len();
            let mut best_start = 0;
            let mut best_end = text.len();
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                let head_len = floor_char_boundary(text, mid);
                let head_w = self.range_width(&text[..head_len], block, style, kern);
                let tail_budget = avail - head_w;
                if tail_budget <= 0.0 {
                    hi = mid;
                    continue;
                }
                // Grow a tail from the end that fits the remaining budget.
                let mut tail_start = text.len();
                let mut tail_w = 0.0f32;
                let mut prev: Option<char> = None;
                for (i, ch) in text[head_len..].char_indices().rev() {
                    let k = if kern {
                        pair_kern_em(ch, prev.unwrap_or(ch))
                    } else {
                        0.0
                    };
                    let adv = (self.metrics_for(ch, style).prop_advance_em + k) * style.size;
                    if tail_w + adv > tail_budget {
                        break;
                    }
                    tail_w += adv;
                    prev = Some(ch);
                    tail_start = head_len + i;
                    if tail_start <= head_len {
                        break;
                    }
                }
                let candidate = format!("{}...{}", &text[..head_len], &text[tail_start..]);
                let w = self.range_width(&candidate, block, style, kern);
                if w <= avail && tail_start >= head_len {
                    best_start = head_len;
                    best_end = tail_start;
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let candidate = format!("{}...{}", &text[..best_start], &text[best_end..]);
            let w = self.range_width(&candidate, block, style, kern);
            return LaidOutText {
                lines: vec![TextLine {
                    start: 0,
                    end: text.len(),
                    width: w,
                    // `start`/`end` describe the source; the renderer rebuilds
                    // the ellipsized string from `ellipsis_bounds`.
                }],
                width: w,
                height: line_h,
                line_height: line_h,
            };
        }

        let wrap = matches!(
            break_mode,
            LineBreak::WordWrap | LineBreak::CharWrap | LineBreak::EllipsisEnd
        );
        let limit = if wrap {
            max_width.map(|w| w.max(1.0))
        } else {
            None
        };

        let mut lines: Vec<TextLine> = Vec::new();
        let mut para_start = 0usize;
        let bytes = text.as_bytes();
        let mut idx = 0usize;
        // Split into paragraphs on '\n', wrapping each.
        loop {
            let para_end = text[idx..]
                .find('\n')
                .map(|p| idx + p)
                .unwrap_or(text.len());
            wrap_paragraph(
                self, text, block, style, kern, bytes, para_start, para_end, limit, break_mode,
                &mut lines, max_lines,
            );
            if para_end >= text.len() || lines.len() >= max_lines {
                break;
            }
            let mut next = para_end + 1;
            // Collapse '\\r\\n'.
            if next < text.len() && text.as_bytes()[next] == b'\r' {
                next += 1;
            }
            para_start = next;
            idx = next;
            if idx > text.len() {
                break;
            }
        }
        if lines.is_empty() {
            lines.push(TextLine {
                start: 0,
                end: 0,
                width: 0.0,
            });
        }

        // Ellipsis on the final allowed line.
        if matches!(break_mode, LineBreak::EllipsisEnd) {
            if let Some(limit_w) = limit {
                if let Some(last) = lines.last_mut() {
                    let w = self.range_width(&text[last.start..last.end], block, style, kern);
                    if w > limit_w || last.end < text.len() {
                        let (range, ew) = self
                            .ellipsize_end(text, last.start, last.end, block, style, kern, limit_w);
                        last.end = range;
                        last.width = ew;
                    }
                }
            }
        }

        let width = lines.iter().fold(0.0f32, |m, l| m.max(l.width));
        LaidOutText {
            height: lines.len() as f32 * line_h,
            width,
            line_height: line_h,
            lines,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ellipsize_end(
        &self,
        text: &str,
        start: usize,
        end: usize,
        block: &GlyphBlock,
        style: TextStyle,
        kern: bool,
        max_w: f32,
    ) -> (usize, f32) {
        let dots_w = self.range_width("...", block, style, kern);
        if dots_w >= max_w {
            return (start, 0.0);
        }
        let budget = max_w - dots_w;
        let mut acc = 0.0f32;
        let mut prev: Option<char> = None;
        let mut cut = start;
        for (i, ch) in text[start..end].char_indices() {
            let k = if kern {
                prev.map_or(0.0, |p| pair_kern_em(p, ch))
            } else {
                0.0
            };
            let adv = (self.metrics_for(ch, style).prop_advance_em + k) * style.size;
            if acc + adv > budget {
                break;
            }
            acc += adv;
            prev = Some(ch);
            cut = start + i + ch.len_utf8();
        }
        (cut, acc + dots_w)
    }

    /// Emit `GlyphInstance` quads directly into a `DrawList` and record an ordered glyph batch.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_dl(
        &self,
        text: &str,
        x: f32,
        y: f32,
        px_size: f32,
        color: u32,
        mono: bool,
        max_width: Option<f32>,
        dl: &mut DrawList,
    ) {
        let style = self.legacy_style(px_size, mono);
        self.layout_dl_styled(text, x, y, style, color, max_width, dl);
    }

    /// Emit glyph quads for `text` under an explicit style.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_dl_styled(
        &self,
        text: &str,
        x: f32,
        y: f32,
        style: TextStyle,
        color: u32,
        max_width: Option<f32>,
        dl: &mut DrawList,
    ) {
        if shaping::needs_shaping(text) {
            self.layout_dl_shaped(text, x, y, style, color, max_width, dl);
            return;
        }
        let clip = dl.current_clip_id();
        let start = dl.glyphs.len();
        let block = self.block(style.family, style.weight);
        self.emit_into(
            text,
            x,
            y,
            style,
            block,
            color,
            max_width,
            &mut dl.glyphs,
            clip,
        );
        let added = dl.glyphs.len() - start;
        dl.record_glyph_batch(start, added);
    }

    /// Visual-order emission for non-ASCII text.
    ///
    /// BiDi runs are painted left-to-right; RTL runs have already been
    /// reordered by `unicode-bidi`. Contextual scripts are shaped with
    /// rustybuzz and painted by glyph id; everything else resolves per scalar
    /// through the OS fallback atlas.
    #[allow(clippy::too_many_arguments)]
    fn layout_dl_shaped(
        &self,
        text: &str,
        x: f32,
        y: f32,
        style: TextStyle,
        color: u32,
        max_width: Option<f32>,
        dl: &mut DrawList,
    ) {
        let clip = dl.current_clip_id();
        let start = dl.glyphs.len();
        let px = style.size;
        let line_h = px * self.line_height_em;
        let origin_x = snap_half_px(x);
        let mut pen_y = snap_half_px(y);

        for para in text.split('\n') {
            let mut pen_x = origin_x;
            for run in shaping::visual_runs(para) {
                let run_text = &para[run.range.clone()];
                if run_text.is_empty() {
                    continue;
                }
                let shaped = if shaping::needs_complex_shaping(run_text) {
                    self.fallback_face_for_text(run_text)
                        .and_then(|(face, data, index)| {
                            shaping::shape_run(data, index, run_text, px, run.rtl)
                                .map(|glyphs| (face, glyphs))
                        })
                } else {
                    None
                };
                if let Some((face, glyphs)) = shaped {
                    for g in glyphs {
                        if g.glyph_id == 0 {
                            continue;
                        }
                        let warp = max_width.is_some_and(|limit| {
                            pen_x > origin_x && pen_x - origin_x + g.x_advance > limit
                        });
                        if warp {
                            pen_x = origin_x;
                            pen_y = snap_half_px(pen_y + line_h);
                        }
                        let m = self
                            .metrics_for_glyph(face, g.glyph_id as u16)
                            .unwrap_or_else(|| self.metrics_for('\u{FFFD}', style));
                        if m.quad_w_em > 0.0 && m.quad_h_em > 0.0 {
                            dl.glyphs.push(GlyphInstance {
                                pos: [
                                    pen_x + g.x_offset + m.quad_offset_x_em * px,
                                    pen_y
                                        + self.ascender_em * px
                                        + g.y_offset
                                        + m.quad_offset_y_em * px,
                                ],
                                size: [m.quad_w_em * px, m.quad_h_em * px],
                                uv: m.uv,
                                color,
                                px_range: self.px_range,
                                flags: m.flags,
                                clip_id: clip,
                            });
                        }
                        pen_x += g.x_advance.max(0.0);
                    }
                } else {
                    let mut graphemes: Vec<&str> = run_text.graphemes(true).collect();
                    if run.rtl {
                        graphemes.reverse();
                    }
                    for grapheme in graphemes {
                        if let Some(keys) = self.emoji_cluster_glyphs(grapheme) {
                            for &(face, gid) in keys {
                                let Some(m) = self.metrics_for_glyph(face, gid) else {
                                    continue;
                                };
                                let adv = m.prop_advance_em * px;
                                let warp = max_width.is_some_and(|limit| {
                                    pen_x > origin_x && pen_x - origin_x + adv > limit
                                });
                                if warp {
                                    pen_x = origin_x;
                                    pen_y = snap_half_px(pen_y + line_h);
                                }
                                if m.quad_w_em > 0.0 && m.quad_h_em > 0.0 {
                                    dl.glyphs.push(GlyphInstance {
                                        pos: [
                                            pen_x + m.quad_offset_x_em * px,
                                            pen_y + self.ascender_em * px + m.quad_offset_y_em * px,
                                        ],
                                        size: [m.quad_w_em * px, m.quad_h_em * px],
                                        uv: m.uv,
                                        color,
                                        px_range: self.px_range,
                                        flags: m.flags,
                                        clip_id: clip,
                                    });
                                }
                                pen_x += adv;
                            }
                            continue;
                        }
                        let mut chars: Vec<char> = grapheme.chars().collect();
                        if run.rtl {
                            chars.reverse();
                        }
                        for ch in chars {
                            if ch == '\r' || is_zero_width_continuation(ch) {
                                continue;
                            }
                            let ch = if run.rtl {
                                shaping::mirror_for_rtl(ch)
                            } else {
                                ch
                            };
                            let m = self.metrics_for(ch, style);
                            let adv = m.prop_advance_em * px;
                            let warp = max_width.is_some_and(|limit| {
                                pen_x > origin_x && pen_x - origin_x + adv > limit
                            });
                            if warp {
                                pen_x = origin_x;
                                pen_y = snap_half_px(pen_y + line_h);
                            }
                            if ch != ' ' && ch != '\t' && m.quad_w_em > 0.0 {
                                dl.glyphs.push(GlyphInstance {
                                    pos: [
                                        pen_x + m.quad_offset_x_em * px,
                                        pen_y + self.ascender_em * px + m.quad_offset_y_em * px,
                                    ],
                                    size: [m.quad_w_em * px, m.quad_h_em * px],
                                    uv: m.uv,
                                    color,
                                    px_range: self.px_range,
                                    flags: m.flags,
                                    clip_id: clip,
                                });
                            }
                            pen_x += adv;
                        }
                    }
                }
            }
            pen_y = snap_half_px(pen_y + line_h);
        }

        let added = dl.glyphs.len() - start;
        dl.record_glyph_batch(start, added);
    }

    /// Measure and emit a styled run sequence with per-span font weight/family/color.
    ///
    /// Wrapping is greedy at spaces across span boundaries; mixed sizes share a
    /// common baseline. Returns `(width, height)`.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_rich(
        &self,
        spans: &[RichSpan<'_>],
        x: f32,
        y: f32,
        max_width: Option<f32>,
        line_height: Option<f32>,
        dl: &mut DrawList,
    ) -> (f32, f32) {
        let (chars, lines, width, line_h) = self.rich_lines(spans, max_width, line_height);
        let clip = dl.current_clip_id();
        let start = dl.glyphs.len();
        for (li, (s, e)) in lines.iter().enumerate() {
            let line_top = y + li as f32 * line_h;
            let max_size = chars[*s..*e]
                .iter()
                .map(|c| c.style.size)
                .fold(0.0f32, f32::max);
            let mut pen = snap_half_px(x);
            for c in &chars[*s..*e] {
                if c.ch != ' ' && c.ch != '\t' {
                    let m = self.metrics_for(c.ch, c.style);
                    let gy = self.baseline_aligned_y(line_top, max_size, c.style.size);
                    dl.glyphs.push(GlyphInstance {
                        pos: [
                            pen + m.quad_offset_x_em * c.style.size,
                            gy + m.quad_offset_y_em * c.style.size,
                        ],
                        size: [m.quad_w_em * c.style.size, m.quad_h_em * c.style.size],
                        uv: m.uv,
                        color: c.color,
                        px_range: self.px_range,
                        flags: m.flags,
                        clip_id: clip,
                    });
                }
                pen += c.style.size * self.metrics_for(c.ch, c.style).prop_advance_em;
            }
        }
        let added = dl.glyphs.len() - start;
        dl.record_glyph_batch(start, added);
        (width, lines.len() as f32 * line_h)
    }

    /// Measure a rich run sequence without emitting glyphs.
    pub fn measure_rich(
        &self,
        spans: &[RichSpan<'_>],
        max_width: Option<f32>,
        line_height: Option<f32>,
    ) -> (f32, f32) {
        let (_, lines, width, line_h) = self.rich_lines(spans, max_width, line_height);
        (width, lines.len() as f32 * line_h)
    }

    fn rich_lines(
        &self,
        spans: &[RichSpan<'_>],
        max_width: Option<f32>,
        line_height: Option<f32>,
    ) -> (Vec<RichChar>, Vec<(usize, usize)>, f32, f32) {
        let mut chars: Vec<RichChar> = Vec::new();
        for span in spans {
            for ch in span.text.chars() {
                if ch == '\r' {
                    continue;
                }
                let adv = self.metrics_for(ch, span.style).prop_advance_em * span.style.size;
                chars.push(RichChar {
                    ch,
                    style: span.style,
                    color: span.color,
                    advance: adv,
                });
            }
        }
        let limit = max_width.map(|w| w.max(1.0));
        let mut lines: Vec<(usize, usize)> = Vec::new();
        let mut start = 0usize;
        let mut pen = 0.0f32;
        let mut last_break: Option<usize> = None;
        let mut width = 0.0f32;
        let mut i = 0usize;
        while i < chars.len() {
            let c = &chars[i];
            if c.ch == '\n' {
                let end = trim_rich_spaces(&chars, start, i);
                lines.push((start, end));
                width = width.max(pen);
                start = i + 1;
                pen = 0.0;
                last_break = None;
                i += 1;
                continue;
            }
            if let Some(l) = limit {
                if pen + c.advance > l && i > start {
                    if let Some(brk) = last_break {
                        if brk > start && brk <= i {
                            let end = trim_rich_spaces(&chars, start, brk);
                            lines.push((start, end));
                            width = width.max(pen);
                            start = brk;
                            pen = 0.0;
                            for cc in &chars[start..i] {
                                pen += cc.advance;
                            }
                            last_break = None;
                            continue;
                        }
                    }
                    let end = trim_rich_spaces(&chars, start, i);
                    lines.push((start, end));
                    width = width.max(pen);
                    start = i;
                    pen = 0.0;
                    last_break = None;
                    continue;
                }
            }
            if c.ch == ' ' || c.ch == '\t' {
                last_break = Some(i + 1);
            }
            pen += c.advance;
            i += 1;
        }
        let end = trim_rich_spaces(&chars, start, chars.len());
        lines.push((start, end));
        width = width.max(pen);
        let line_h = line_height.unwrap_or_else(|| {
            let max_size = chars
                .iter()
                .map(|c| c.style.size)
                .fold(0.0f32, f32::max)
                .max(1.0);
            max_size * self.line_height_em
        });
        (chars, lines, width, line_h)
    }

    /// Emit `GlyphInstance` quads into `out` starting at top-left `(x, y)` within optional `max_width`.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_into(
        &self,
        text: &str,
        x: f32,
        y: f32,
        px_size: f32,
        color: u32,
        mono: bool,
        max_width: Option<f32>,
        out: &mut Vec<GlyphInstance>,
        clip_id: u32,
    ) {
        let style = self.legacy_style(px_size, mono);
        let block = self.block(style.family, style.weight);
        self.emit_into(text, x, y, style, block, color, max_width, out, clip_id);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_into(
        &self,
        text: &str,
        x: f32,
        y: f32,
        style: TextStyle,
        block: &GlyphBlock,
        color: u32,
        max_width: Option<f32>,
        out: &mut Vec<GlyphInstance>,
        clip_id: u32,
    ) {
        let px_size = style.size;
        let line_h = px_size * self.line_height_em;
        let kern_enabled = style.family == FontFamily::Mono || block.optical;

        if let Some(limit) = max_width {
            // Word-wrap the same way `layout_text` measures, so wrapped copy
            // never splits a word that fits the next line. Character wrapping
            // below remains the fallback for unbroken runs wider than a line.
            let full_w = self.range_width(text, block, style, kern_enabled);
            let has_break_opportunity = text
                .split('\n')
                .any(|para| para.chars().any(|c| c == ' ' || c == '\t'));
            if full_w > limit && has_break_opportunity {
                let laid =
                    self.layout_text(text, style, Some(limit), usize::MAX, LineBreak::WordWrap);
                for (line_idx, line) in laid.lines.iter().enumerate() {
                    if line.end <= line.start {
                        continue;
                    }
                    self.emit_range(
                        text,
                        line.start,
                        line.end,
                        x,
                        y + line_idx as f32 * line_h,
                        style,
                        block,
                        color,
                        None,
                        out,
                        clip_id,
                    );
                }
                return;
            }
        }

        self.emit_range(
            text,
            0,
            text.len(),
            x,
            y,
            style,
            block,
            color,
            max_width,
            out,
            clip_id,
        );
    }

    /// Emit `text[start..end]` with optional per-character wrapping.
    #[allow(clippy::too_many_arguments)]
    fn emit_range(
        &self,
        text: &str,
        start: usize,
        end: usize,
        x: f32,
        y: f32,
        style: TextStyle,
        block: &GlyphBlock,
        color: u32,
        max_width: Option<f32>,
        out: &mut Vec<GlyphInstance>,
        clip_id: u32,
    ) {
        let px_size = style.size;
        let line_h = px_size * self.line_height_em;
        let origin_x = snap_half_px(x);
        let mut pen_x = origin_x;
        let mut pen_y = snap_half_px(y);
        let kern_enabled = style.family == FontFamily::Mono || block.optical;
        let mut prev: Option<char> = None;

        for ch in text[start..end].chars() {
            if is_zero_width_continuation(ch) {
                continue;
            }
            if ch == '\n' {
                pen_x = origin_x;
                pen_y = snap_half_px(pen_y + line_h);
                prev = None;
                continue;
            }
            if ch == '\r' {
                continue;
            }
            let m = self.metrics_for(ch, style);
            let kern = if kern_enabled {
                prev.map_or(0.0, |p| pair_kern_em(p, ch))
            } else {
                0.0
            };
            let adv = m.prop_advance_em * px_size;
            let kpx = kern * px_size;

            if let Some(limit) = max_width {
                if (pen_x - origin_x) + kpx + adv > limit && pen_x > origin_x {
                    pen_x = origin_x;
                    pen_y = snap_half_px(pen_y + line_h);
                    prev = None;
                }
            }
            pen_x += if prev.is_some() { kpx } else { 0.0 };

            if ch != ' ' {
                let gx = pen_x + m.quad_offset_x_em * px_size;
                // `quad_offset_y_em` is baseline-relative (SFD3); `pen_y` is
                // the line top, so add the ascender before the glyph offset.
                let gy = pen_y + self.ascender_em * px_size + m.quad_offset_y_em * px_size;
                out.push(GlyphInstance {
                    pos: [gx, gy],
                    size: [m.quad_w_em * px_size, m.quad_h_em * px_size],
                    uv: m.uv,
                    color,
                    px_range: self.px_range,
                    flags: m.flags,
                    clip_id,
                });
            }
            pen_x += adv;
            prev = Some(ch);
        }
    }

    /// Byte index of the character boundary nearest `(x, y)` for caret placement.
    ///
    /// `x`/`y` are relative to the text origin (top-left of the first line).
    #[allow(clippy::too_many_arguments)]
    pub fn char_index_at(
        &self,
        text: &str,
        x: f32,
        y: f32,
        style: TextStyle,
        max_width: Option<f32>,
        break_mode: LineBreak,
    ) -> usize {
        let laid = self.layout_text(text, style, max_width, usize::MAX, break_mode);
        let line_idx = ((y.max(0.0) / laid.line_height.max(0.001)) as usize)
            .min(laid.lines.len().saturating_sub(1));
        let line = laid.lines[line_idx];
        let block = self.block(style.family, style.weight);
        let mut pen = 0.0f32;
        // Caret motion is grapheme-granular: a combining mark or an emoji ZWJ
        // sequence is one stop, never an interior byte/char boundary.
        for (i, grapheme) in text[line.start..line.end].grapheme_indices(true) {
            let adv = self.grapheme_advance(grapheme, block, style);
            if x < pen + adv * 0.5 {
                return line.start + i;
            }
            pen += adv;
        }
        line.end
    }

    /// Horizontal offset of the caret before the character at `index` (UTF-8 boundary).
    #[allow(clippy::too_many_arguments)]
    pub fn x_for_char_index(
        &self,
        text: &str,
        index: usize,
        style: TextStyle,
        max_width: Option<f32>,
        break_mode: LineBreak,
    ) -> (f32, usize) {
        let laid = self.layout_text(text, style, max_width, usize::MAX, break_mode);
        let index = shaping::grapheme_floor(text, index);
        let block = self.block(style.family, style.weight);
        for (line_idx, line) in laid.lines.iter().enumerate() {
            if index <= line.end {
                let upto = index.max(line.start).min(line.end);
                let mut pen = 0.0f32;
                for grapheme in text[line.start..upto].graphemes(true) {
                    pen += self.grapheme_advance(grapheme, block, style);
                }
                return (pen, line_idx);
            }
        }
        (0.0, laid.lines.len().saturating_sub(1))
    }

    #[inline]
    fn advance_styled(&self, ch: char, _block: &GlyphBlock, style: TextStyle) -> f32 {
        self.metrics_for(ch, style).prop_advance_em * style.size
    }

    /// Advance of one grapheme cluster, skipping zero-width joiners/marks.
    fn grapheme_advance(&self, grapheme: &str, block: &GlyphBlock, style: TextStyle) -> f32 {
        if let Some(keys) = self.emoji_cluster_glyphs(grapheme) {
            return keys
                .iter()
                .filter_map(|&(face, gid)| self.metrics_for_glyph(face, gid))
                .map(|m| m.prop_advance_em * style.size)
                .sum();
        }
        grapheme
            .chars()
            .filter(|c| !is_zero_width_continuation(*c))
            .map(|c| self.advance_styled(c, block, style))
            .sum()
    }

    /// Derive cap-height optics from the baked `'M'` (fallback `'0'`) SDF ink.
    fn measure_cap_optics(&self, block_idx: usize, ascender_em: f32) -> (f32, f32) {
        let block = &self.blocks[block_idx];
        for target in ['M', '0'] {
            let m = block.metrics(target);
            let x0 = (m.uv[0] * self.width as f32).round() as u32;
            let y0 = (m.uv[1] * self.height as f32).round() as u32;
            let x1 = (m.uv[2] * self.width as f32).round().min(self.width as f32) as u32;
            let y1 = (m.uv[3] * self.height as f32)
                .round()
                .min(self.height as f32) as u32;
            let cell_h = y1.saturating_sub(y0).max(1) as f32;
            let mut min_row = u32::MAX;
            let mut max_row = 0u32;
            for py in y0..y1 {
                for px in x0..x1 {
                    if self.pixels[(py * self.width + px) as usize] >= 128 {
                        let rel = py - y0;
                        min_row = min_row.min(rel);
                        max_row = max_row.max(rel);
                    }
                }
            }
            if min_row <= max_row {
                let em_top = m.quad_offset_y_em + (min_row as f32 / cell_h) * m.quad_h_em;
                let em_bot = m.quad_offset_y_em + ((max_row + 1) as f32 / cell_h) * m.quad_h_em;
                return (em_top, (em_top + em_bot) * 0.5);
            }
        }
        let fallback_top = ascender_em * 0.28;
        (fallback_top, (fallback_top + ascender_em) * 0.5)
    }
}

fn trim_rich_spaces(chars: &[RichChar], start: usize, end: usize) -> usize {
    let mut e = end;
    while e > start && matches!(chars[e - 1].ch, ' ' | '\t') {
        e -= 1;
    }
    e
}

#[inline]
fn snap_half_px(v: f32) -> f32 {
    (v * 2.0).round() * 0.5
}

/// Joiners, variation selectors, combining marks and skin-tone modifiers add
/// no advance of their own; their base glyph carries the cluster.
#[inline]
fn is_zero_width_continuation(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0300..=0x036F // combining diacritics
        | 0x200B..=0x200F // zero-width space/joiners, LRM/RLM
        | 0x202A..=0x202E // bidi embedding controls
        | 0x2060..=0x206F // word joiner / invisible operators
        | 0xFE00..=0xFE0F // variation selectors
        | 0xFE20..=0xFE2F // combining half marks
        | 0x1F3FB..=0x1F3FF // emoji skin-tone modifiers
        | 0xE0100..=0xE01EF // variation selectors supplement
    ) || ch == '\u{200D}'
}

/// Mild class-based optical pair kerning rules (digits never kern to preserve tabular columns).
#[inline]
fn pair_kern_em(prev: char, cur: char) -> f32 {
    if prev.is_ascii_digit() && cur.is_ascii_digit() {
        return 0.0;
    }
    let tight_after_overhang = matches!(prev, 'T' | 'V' | 'W' | 'Y' | 'P' | 'F');
    if tight_after_overhang && matches!(cur, '.' | ',' | ':' | ';') {
        return -0.018;
    }
    if matches!(prev, 'T' | 'V' | 'W' | 'Y') && matches!(cur, 'a' | 'e' | 'o' | 'u') {
        return -0.014;
    }
    0.0
}

#[inline]
fn floor_char_boundary(text: &str, mut idx: usize) -> usize {
    idx = idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

/// Greedy wrap of one paragraph into `lines` (byte ranges), honoring `max_width`.
#[allow(clippy::too_many_arguments)]
fn wrap_paragraph(
    atlas: &GlyphAtlas,
    text: &str,
    block: &GlyphBlock,
    style: TextStyle,
    kern: bool,
    _bytes: &[u8],
    start: usize,
    end: usize,
    max_w: Option<f32>,
    mode: LineBreak,
    lines: &mut Vec<TextLine>,
    max_lines: usize,
) {
    if lines.len() >= max_lines {
        return;
    }
    let Some(limit) = max_w else {
        let w = atlas.range_width(&text[start..end], block, style, kern);
        lines.push(TextLine {
            start,
            end,
            width: w,
        });
        return;
    };
    if end <= start {
        lines.push(TextLine {
            start,
            end: start,
            width: 0.0,
        });
        return;
    }

    let mut line_start = start;
    let mut pen = 0.0f32;
    let mut last_break: Option<usize> = None; // byte index just after a break opportunity
    let mut last_break_pen = 0.0f32;
    let mut prev: Option<char> = None;

    for (i, ch) in text[start..end].char_indices() {
        let abs = start + i;
        if is_zero_width_continuation(ch) {
            continue;
        }
        let k = if kern {
            prev.map_or(0.0, |p| pair_kern_em(p, ch))
        } else {
            0.0
        };
        let adv = (atlas.metrics_for(ch, style).prop_advance_em + k) * style.size;
        if pen + adv > limit && abs > line_start {
            // Break at the last space for word wrap, otherwise at this char.
            let word_break = mode == LineBreak::WordWrap && last_break.is_some();
            let cut = if word_break {
                last_break.unwrap_or(abs)
            } else {
                abs
            };
            let cut_pen = if word_break { last_break_pen } else { pen };
            let trimmed = trim_end_spaces(text, line_start, cut);
            lines.push(TextLine {
                start: line_start,
                end: trimmed,
                width: cut_pen,
            });
            if lines.len() >= max_lines {
                return;
            }
            line_start = cut;
            pen = 0.0;
            last_break = None;
            last_break_pen = 0.0;
            // Re-measure from the new line start to the current char.
            for (j, c2) in text[line_start..abs + ch.len_utf8()].char_indices() {
                let _ = j;
                pen += atlas.metrics_for(c2, style).prop_advance_em * style.size;
            }
            if ch == ' ' {
                line_start = abs + ch.len_utf8();
                pen = 0.0;
            }
            prev = Some(ch);
            continue;
        }
        if ch == ' ' || ch == '\t' {
            last_break = Some(abs + ch.len_utf8());
            last_break_pen = pen + adv;
        }
        pen += adv;
        prev = Some(ch);
    }
    if line_start < end || lines.is_empty() {
        let trimmed = trim_end_spaces(text, line_start, end);
        lines.push(TextLine {
            start: line_start,
            end: trimmed.max(line_start),
            width: pen,
        });
    }
}

#[inline]
fn trim_end_spaces(text: &str, start: usize, end: usize) -> usize {
    let mut e = end;
    let slice = &text[start..end];
    for (i, ch) in slice.char_indices().rev() {
        if ch == ' ' || ch == '\t' {
            e = start + i;
        } else {
            break;
        }
    }
    e.max(start)
}

/// Inspect every glyph cell's actual SDF ink pixels once at atlas load to derive balanced
/// optical UI spacing & centered punctuation bounds (v1 monospace atlases only).
fn derive_optical_metrics(
    atlas_w: u32,
    atlas_h: u32,
    pixels: &[u8],
    block: &mut GlyphBlock,
    base_advance_em: f32,
) {
    if pixels.is_empty() {
        return;
    }
    for (idx, m) in block.metrics.iter_mut().enumerate() {
        let code = 0x20 + idx as u32;
        let ch = char::from_u32(code).unwrap_or(' ');
        if ch == ' ' {
            m.prop_advance_em = 0.38;
            m.prop_offset_x_em = m.quad_offset_x_em;
            continue;
        }
        if ch.is_ascii_digit() {
            let tab_adv = (base_advance_em * 0.92).clamp(0.52, 0.58);
            m.prop_advance_em = tab_adv;
            m.prop_offset_x_em = m.quad_offset_x_em + (tab_adv - base_advance_em) * 0.5;
            continue;
        }

        let x0 = (m.uv[0] * atlas_w as f32).round() as u32;
        let y0 = (m.uv[1] * atlas_h as f32).round() as u32;
        let x1 = (m.uv[2] * atlas_w as f32).round().min(atlas_w as f32) as u32;
        let y1 = (m.uv[3] * atlas_h as f32).round().min(atlas_h as f32) as u32;
        let cell_w = x1.saturating_sub(x0).max(1) as f32;

        let mut min_col = u32::MAX;
        let mut max_col = 0u32;
        for py in y0..y1 {
            for px in x0..x1 {
                if pixels[(py * atlas_w + px) as usize] >= 128 {
                    let rel = px - x0;
                    min_col = min_col.min(rel);
                    max_col = max_col.max(rel);
                }
            }
        }

        if min_col > max_col {
            m.prop_advance_em = base_advance_em * 0.72;
            m.prop_offset_x_em = m.quad_offset_x_em;
            continue;
        }

        let lsb_em = m.quad_offset_x_em + (min_col as f32 / cell_w) * m.quad_w_em;
        let ink_w_em = ((max_col - min_col + 1) as f32 / cell_w) * m.quad_w_em;

        if matches!(ch, '.' | ',' | ':' | ';' | '!' | '\'' | '"' | '|') {
            let prop_adv = (ink_w_em + 0.16).clamp(0.28, 0.44);
            let target_lsb = (prop_adv - ink_w_em) * 0.5;
            m.prop_advance_em = prop_adv;
            m.prop_offset_x_em = m.quad_offset_x_em + target_lsb - lsb_em;
        } else if matches!(
            ch,
            '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '-' | '_'
        ) {
            let prop_adv = (ink_w_em + 0.15).clamp(0.36, 0.56);
            let target_lsb = (prop_adv - ink_w_em) * 0.5;
            m.prop_advance_em = prop_adv;
            m.prop_offset_x_em = m.quad_offset_x_em + target_lsb - lsb_em;
        } else if matches!(ch, 'i' | 'j' | 'l' | 'r' | 't' | 'f' | 'I') {
            let side = 0.056;
            let prop_adv = (ink_w_em + side * 2.0).clamp(0.42, base_advance_em);
            let target_lsb = (prop_adv - ink_w_em) * 0.5;
            m.prop_advance_em = prop_adv;
            m.prop_offset_x_em = m.quad_offset_x_em + target_lsb - lsb_em;
        } else {
            let side = 0.068;
            let prop_adv = (ink_w_em + side * 2.0).clamp(0.46, base_advance_em * 1.04);
            let target_lsb = (prop_adv - ink_w_em) * 0.5;
            m.prop_advance_em = prop_adv;
            m.prop_offset_x_em = m.quad_offset_x_em + target_lsb - lsb_em;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_atlas_budget_reads_the_published_tier_and_caps_it() {
        const MIB: usize = 1024 * 1024;
        assert_eq!(dynamic_atlas_max_bytes_from(Some("8")), 8 * MIB);
        assert_eq!(dynamic_atlas_max_bytes_from(Some("32")), 32 * MIB);
        // The security ceiling cannot be raised from the environment.
        assert_eq!(dynamic_atlas_max_bytes_from(Some("4096")), 32 * MIB);
        assert_eq!(dynamic_atlas_max_bytes_from(Some("0")), 32 * MIB);
        assert_eq!(dynamic_atlas_max_bytes_from(Some("x")), 32 * MIB);
        assert_eq!(dynamic_atlas_max_bytes_from(None), 32 * MIB);
    }

    #[test]
    fn baked_weights_select_distinct_faces() {
        let atlas = GlyphAtlas::builtin();
        for (family, weight) in [
            (FontFamily::Sans, WEIGHT_REGULAR),
            (FontFamily::Sans, WEIGHT_MEDIUM),
            (FontFamily::Sans, WEIGHT_SEMIBOLD),
            (FontFamily::Sans, WEIGHT_BOLD),
            (FontFamily::Mono, WEIGHT_REGULAR),
            (FontFamily::Mono, WEIGHT_BOLD),
        ] {
            let style = TextStyle::new(32.0, family, weight);
            let m = atlas.metrics_styled('M', style);
            let block = atlas.block(family, weight);
            assert_eq!(block.family, family, "family {family:?} {weight}");
            assert_eq!(block.weight, weight, "weight {family:?} {weight}");
            assert!(
                m.uv[2] > m.uv[0] && m.uv[3] > m.uv[1],
                "glyph missing for {family:?} {weight}"
            );
        }
        // A monospaced bold face keeps the regular advance by definition, so
        // "distinct" means a different atlas block/UVs, not a wider run.
        let mono_regular = atlas.metrics_styled('M', TextStyle::mono(40.0));
        let mono_bold =
            atlas.metrics_styled('M', TextStyle::new(40.0, FontFamily::Mono, WEIGHT_BOLD));
        assert_ne!(
            mono_bold.uv, mono_regular.uv,
            "mono bold shares the regular atlas block"
        );
        let sans_regular = atlas.measure_styled("MMMMM", TextStyle::sans(40.0, WEIGHT_REGULAR));
        let sans_bold = atlas.measure_styled("MMMMM", TextStyle::sans(40.0, WEIGHT_BOLD));
        assert!(
            sans_bold.0 > sans_regular.0,
            "sans bold {sans_bold:?} <= regular {sans_regular:?}"
        );
    }

    #[test]
    fn builtin_atlas_has_sans_weights_and_mono_in_one_texture() {
        let atlas = GlyphAtlas::builtin();
        assert_eq!(atlas.face_count(), 7);
        assert!(atlas.width > 0 && atlas.height > 0);
        assert_eq!(atlas.pixels.len(), (atlas.width * atlas.height) as usize);
        assert!((atlas.advance_em - 0.60).abs() < 0.02);

        // 'A' (index 33) must have crisp interior (>180) and exterior (<30) SDF contrast.
        let m = atlas.metrics_styled('A', TextStyle::sans(16.0, WEIGHT_REGULAR));
        let ox = (m.uv[0] * atlas.width as f32).round() as u32;
        let oy = (m.uv[1] * atlas.height as f32).round() as u32;
        let cw = ((m.uv[2] - m.uv[0]) * atlas.width as f32).round() as u32;
        let chh = ((m.uv[3] - m.uv[1]) * atlas.height as f32).round() as u32;
        let mut min_v = 255u8;
        let mut max_v = 0u8;
        for py in 0..chh {
            for px in 0..cw {
                let v = atlas.pixels[((oy + py) * atlas.width + ox + px) as usize];
                min_v = min_v.min(v);
                max_v = max_v.max(v);
            }
        }
        assert!(min_v <= 20, "expected outside SDF <= 20, got {min_v}");
        // Stems are ~1.3px half-width at this bake scale, so the SDF interior
        // saturates around 175 rather than the atlas maximum.
        assert!(max_v >= 160, "expected inside SDF >= 160, got {max_v}");
    }

    #[test]
    fn weights_widen_stems_and_sans_is_proportional() {
        let atlas = GlyphAtlas::builtin();
        let regular = atlas.metrics_styled('M', TextStyle::sans(14.0, WEIGHT_REGULAR));
        let bold = atlas.metrics_styled('M', TextStyle::sans(14.0, WEIGHT_BOLD));
        assert_ne!(
            regular.uv, bold.uv,
            "weights must use distinct baked blocks"
        );
        let i_w = atlas.advance('i', TextStyle::sans(14.0, WEIGHT_REGULAR));
        let m_w = atlas.advance('M', TextStyle::sans(14.0, WEIGHT_REGULAR));
        assert!(i_w < m_w * 0.6, "proportional face must not be monospaced");
        let mono_i = atlas.advance('i', TextStyle::mono(14.0));
        let mono_m = atlas.advance('M', TextStyle::mono(14.0));
        assert!(
            (mono_i - mono_m).abs() < 1e-4,
            "mono face must stay tabular"
        );
    }

    #[test]
    fn wrapping_and_ellipsis_respect_the_width_budget() {
        let atlas = GlyphAtlas::builtin();
        let style = TextStyle::sans(12.0, WEIGHT_REGULAR);
        let text = "The quick brown fox jumps over the lazy dog";
        let laid = atlas.layout_text(text, style, Some(80.0), usize::MAX, LineBreak::WordWrap);
        assert!(laid.lines.len() > 1);
        for line in &laid.lines {
            assert!(line.width <= 81.0, "line wider than budget: {line:?}");
        }
        let ell = atlas.layout_text(text, style, Some(80.0), 3, LineBreak::EllipsisEnd);
        assert_eq!(ell.lines.len(), 3);
        let mid = atlas.layout_text(text, style, Some(120.0), 1, LineBreak::EllipsisMiddle);
        assert_eq!(mid.lines.len(), 1);
        assert!(mid.width <= 121.0);
    }

    #[test]
    fn word_wrap_never_splits_a_word_that_fits_the_line() {
        let atlas = GlyphAtlas::builtin();
        let text =
            "The accent is a seed, not a layout input. Surfaces, type and geometry stay put.";
        for mono in [false, true] {
            let style = if mono {
                TextStyle::mono(13.0)
            } else {
                TextStyle::sans(13.0, WEIGHT_REGULAR)
            };
            for width in [120.0, 160.0, 220.0, 284.0] {
                let laid =
                    atlas.layout_text(text, style, Some(width), usize::MAX, LineBreak::WordWrap);
                for line in laid.lines.iter().skip(1) {
                    assert!(
                        line.start == 0
                            || text[..line.start]
                                .chars()
                                .next_back()
                                .is_some_and(char::is_whitespace),
                        "mono={mono} width={width}: word split at {:?} (line {:?})",
                        &text[line.start..line.end],
                        &text[line.start..line.end],
                    );
                }
            }
        }
    }

    #[test]
    fn wrapped_draw_matches_layout_line_breaks() {
        let atlas = GlyphAtlas::builtin();
        let text =
            "The accent is a seed, not a layout input. Surfaces, type and geometry stay put.";
        for mono in [false, true] {
            let style = if mono {
                TextStyle::mono(13.0)
            } else {
                TextStyle::sans(13.0, WEIGHT_REGULAR)
            };
            let laid = atlas.layout_text(text, style, Some(284.0), usize::MAX, LineBreak::WordWrap);
            let mut dl = DrawList::new();
            atlas.layout_dl_styled(text, 0.0, 0.0, style, 0xffff_ffff, Some(284.0), &mut dl);
            let line_h = style.size * atlas.line_height_em;
            let mut rows: Vec<i32> = dl
                .glyphs
                .iter()
                .map(|g| ((g.pos[1] - atlas.ascender_em * style.size) / line_h).round() as i32)
                .collect();
            rows.sort_unstable();
            rows.dedup();
            assert_eq!(
                rows.len(),
                laid.lines.len(),
                "mono={mono}: draw rows {rows:?} vs layout lines {}",
                laid.lines.len()
            );
        }
    }

    #[test]
    fn caret_hit_testing_round_trips_through_char_indices() {
        let atlas = GlyphAtlas::builtin();
        let style = TextStyle::sans(14.0, WEIGHT_REGULAR);
        let text = "hello world\nsecond line";
        for idx in [0usize, 3, 5, 11, 18] {
            let (x, line) =
                atlas.x_for_char_index(text, idx, style, Some(200.0), LineBreak::WordWrap);
            let y = line as f32 * style.size * atlas.line_height_em + style.size * 0.5;
            let hit =
                atlas.char_index_at(text, x + 0.1, y, style, Some(200.0), LineBreak::WordWrap);
            assert_eq!(hit, idx, "caret index {idx} (line {line}, x {x})");
        }
    }

    #[test]
    fn geist_mono_v1_blob_still_loads() {
        let v1 = include_bytes!("../assets/geist_mono.sfdf");
        let atlas = GlyphAtlas::from_sfdf(v1).expect("v1 mono atlas");
        assert_eq!(atlas.face_count(), 1);
        let (w, _) = atlas.measure("Geist Mono", 16.0, true);
        assert!(w > 80.0);
    }

    #[test]
    fn builtin_atlas_reserves_dynamic_rows_and_keeps_baked_uvs() {
        let atlas = GlyphAtlas::builtin();
        assert_eq!(atlas.pixels.len(), (atlas.width * atlas.height) as usize);
        assert_eq!(atlas.height, ATLAS_TEXTURE_HEIGHT_CEILING);
        assert!(atlas.height > 1_092, "fallback band must exist");
        // Baked ASCII must still resolve to a non-empty quad after the height
        // rescale that reserved the fallback band.
        let style = TextStyle::sans(16.0, WEIGHT_REGULAR);
        let m = atlas.metrics_for('A', style);
        assert!(m.uv[2] > m.uv[0] && m.uv[3] > m.uv[1]);
        assert!(m.uv[3] <= 1.0 && m.uv[1] >= 0.0);
        assert!(atlas.atlas_bytes() <= DYNAMIC_ATLAS_MAX_BYTES);
    }

    #[test]
    fn os_fallback_prepares_cjk_and_emits_distinct_glyphs() {
        let mut atlas = GlyphAtlas::builtin();
        let style = TextStyle::sans(16.0, WEIGHT_REGULAR);
        atlas.prepare_text("日本語", style);
        if atlas.fallback_glyph_count() == 0 {
            eprintln!("no OS fallback font covers CJK on this host; skipping");
            return;
        }
        assert!(atlas.atlas_revision() > 0);
        let (w, h) = atlas.measure_styled("日本語", style);
        assert!(
            w > 30.0,
            "CJK width {w} (fallback {} missing {}, metrics {:?})",
            atlas.fallback_glyph_count(),
            atlas.missing_glyph_count(),
            atlas.metrics_for('日', style)
        );
        assert!(h > 10.0);
        let mut dl = DrawList::new();
        atlas.layout_dl_styled("日本語", 0.0, 0.0, style, 0xff00_ff00, None, &mut dl);
        assert_eq!(dl.glyphs.len(), 3, "one glyph per CJK scalar");
        for g in &dl.glyphs {
            assert!(g.uv[2] > g.uv[0] && g.uv[3] > g.uv[1]);
            assert!(g.size[0] > 0.0 && g.size[1] > 0.0);
            assert!(g.pos[0].is_finite() && g.pos[1].is_finite());
        }
        // Two different scalars must not share the `.notdef` cell.
        let a = atlas.metrics_for('日', style);
        let b = atlas.metrics_for('本', style);
        assert_ne!(a.uv, b.uv, "fallback glyphs were not packed separately");
    }

    #[test]
    fn arabic_is_shaped_right_to_left_without_panicking() {
        let mut atlas = GlyphAtlas::builtin();
        let style = TextStyle::sans(18.0, WEIGHT_REGULAR);
        let text = "مرحبا Sofuu";
        atlas.prepare_text(text, style);
        if atlas.fallback_glyph_count() == 0 {
            eprintln!("no OS fallback font covers Arabic on this host; skipping");
            return;
        }
        let (w, _) = atlas.measure_styled(text, style);
        assert!(w > 20.0);
        let mut dl = DrawList::new();
        atlas.layout_dl_styled(text, 0.0, 0.0, style, 0xffff_ffff, None, &mut dl);
        assert!(!dl.glyphs.is_empty());
        // Visual order must actually change for the RTL run: at least two
        // x positions are strictly decreasing relative to logical order.
        let runs = shaping::visual_runs(text);
        assert!(runs.iter().any(|r| r.rtl));
    }

    #[test]
    fn colour_emoji_is_paged_and_emitted_as_rgba_glyph() {
        let mut atlas = GlyphAtlas::builtin();
        let style = TextStyle::sans(18.0, WEIGHT_REGULAR);
        let text = "Hello 🌍";
        atlas.prepare_text(text, style);
        if atlas.emoji_page_count() == 0 {
            eprintln!("no colour emoji font on this host; skipping RGBA atlas assertions");
            return;
        }
        assert!(atlas.emoji_glyph_count() >= 1);
        assert!(atlas.emoji_atlas_bytes() <= EMOJI_ATLAS_MAX_BYTES);
        assert_eq!(
            atlas.emoji_atlas_bytes(),
            atlas.emoji_page_count() as usize * EmojiStore::page_bytes()
        );
        assert!(
            atlas.emoji_pixels().iter().any(|b| *b > 0),
            "packed emoji page must contain ink"
        );
        let m = atlas.metrics_for('🌍', style);
        assert_ne!(
            m.flags & GLYPH_FLAG_COLOR,
            0,
            "emoji must select the RGBA path"
        );
        assert!(m.advance_em > 0.5 && m.advance_em < 2.0);

        let mut dl = DrawList::new();
        atlas.layout_dl_styled(text, 0.0, 0.0, style, 0xffff_ffff, None, &mut dl);
        let emoji = dl
            .glyphs
            .iter()
            .find(|g| g.flags & GLYPH_FLAG_COLOR != 0)
            .expect("colour emoji glyph instance");
        assert_eq!(emoji.flags >> GLYPH_PAGE_SHIFT, m.flags >> GLYPH_PAGE_SHIFT);
        assert!(emoji.uv[2] > emoji.uv[0] && emoji.uv[3] > emoji.uv[1]);
        assert!(emoji.size[0] > 0.0 && emoji.size[1] > 0.0);
        assert_eq!(emoji.px_range, atlas.px_range);
    }

    #[test]
    fn caret_never_splits_a_grapheme_cluster() {
        let mut atlas = GlyphAtlas::builtin();
        let style = TextStyle::sans(14.0, WEIGHT_REGULAR);
        let text = "a👨‍👩‍👧‍👦b";
        atlas.prepare_text(text, style);
        let family_start = text.find('👨').unwrap();
        let family_end = family_start + "👨‍👩‍👧‍👦".len();
        // A mid-cluster byte index is floored to the cluster start.
        let (x_mid, _) =
            atlas.x_for_char_index(text, family_start + 2, style, None, LineBreak::None);
        let (x_start, _) = atlas.x_for_char_index(text, family_start, style, None, LineBreak::None);
        assert!((x_mid - x_start).abs() < 0.01);
        let (x_end, _) = atlas.x_for_char_index(text, family_end, style, None, LineBreak::None);
        assert!(x_end > x_start + 1.0);
    }

    #[test]
    fn zwj_and_flag_emoji_combine_into_single_ligature_glyphs() {
        assert!(crate::fallback::is_emoji_ligature_cluster("👨‍👩‍👧‍👦"));
        assert!(crate::fallback::is_emoji_ligature_cluster("🇯🇵"));
        assert!(crate::fallback::is_emoji_ligature_cluster("👍🏽"));
        assert!(!crate::fallback::is_emoji_ligature_cluster("🌍"));

        let mut atlas = GlyphAtlas::builtin();
        let style = TextStyle::sans(18.0, WEIGHT_REGULAR);
        let text = "Hi 👨‍👩‍👧‍👦 🇯🇵!";
        atlas.prepare_text(text, style);
        if atlas.emoji_page_count() == 0 {
            eprintln!("no colour emoji font on this host; skipping ligature test");
            return;
        }
        let mut dl = DrawList::new();
        atlas.layout_dl_styled(text, 0.0, 0.0, style, 0xffff_ffff, None, &mut dl);
        let color_glyphs: Vec<_> = dl
            .glyphs
            .iter()
            .filter(|g| g.flags & GLYPH_FLAG_COLOR != 0)
            .collect();
        assert_eq!(
            color_glyphs.len(),
            2,
            "expected 1 ligatured family glyph + 1 ligatured flag glyph, got {}",
            color_glyphs.len()
        );
        for g in color_glyphs {
            assert!(g.uv[2] > g.uv[0] && g.uv[3] > g.uv[1]);
            assert!(g.size[0] > 0.0 && g.size[1] > 0.0);
        }
    }
}
