//! Unicode shaping, BiDi ordering and grapheme-safe caret boundaries.
//!
//! The baked `SFD3` atlas is ASCII-only by design (instant boot, one texture,
//! stable tabular metrics). Anything outside `0x20..=0x7E` is resolved through
//! [`crate::fallback`] and shaped here:
//!
//! * `unicode-bidi` resolves paragraph levels and produces visual runs so RTL
//!   text reads right-to-left while numbers stay left-to-right inside it.
//! * `rustybuzz` shapes complex scripts (Arabic joins, Indic clusters) and
//!   returns per-glyph advances/offsets plus cluster mapping back to UTF-8.
//! * `unicode-segmentation` supplies grapheme boundaries so caret motion and
//!   selection never split an emoji ZWJ sequence, a combining mark or an Indic
//!   syllable.
//!
//! Nothing in this module touches the GPU; it is pure CPU text preparation.

use std::ops::Range;

use unicode_bidi::BidiInfo;
use unicode_segmentation::UnicodeSegmentation;

/// One shaped glyph positioned relative to the run origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedGlyph {
    /// Glyph id inside the shaping face (not a Unicode scalar).
    pub glyph_id: u32,
    /// Byte offset of the source cluster in the *run* text.
    pub cluster: usize,
    /// Pen advance in pixels.
    pub x_advance: f32,
    /// Horizontal offset from the pen in pixels.
    pub x_offset: f32,
    /// Vertical offset from the baseline in pixels (positive is down).
    pub y_offset: f32,
}

/// A visually ordered run from the BiDi algorithm.
#[derive(Clone, Debug, PartialEq)]
pub struct VisualRun {
    /// Byte range in the source text.
    pub range: Range<usize>,
    /// Embedding level; odd levels are right-to-left.
    pub level: u8,
    /// `true` when the run must be painted right-to-left.
    pub rtl: bool,
}

impl VisualRun {
    #[inline]
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.range.clone()]
    }
}

/// Resolve the visual order of `text` for one paragraph.
///
/// A newline splits paragraphs; callers that render multi-line text should
/// split first. Even-level runs stay in logical order, odd-level runs are
/// returned in visual order and must be painted left-to-right after mirroring
/// their brackets and reordering their characters.
pub fn visual_runs(text: &str) -> Vec<VisualRun> {
    if text.is_empty() {
        return Vec::new();
    }
    if text.is_ascii() {
        return vec![VisualRun {
            range: 0..text.len(),
            level: 0,
            rtl: false,
        }];
    }
    let bidi = BidiInfo::new(text, None);
    let Some(para) = bidi.paragraphs.first() else {
        return vec![VisualRun {
            range: 0..text.len(),
            level: 0,
            rtl: false,
        }];
    };
    let (levels, runs) = bidi.visual_runs(para, para.range.clone());
    let mut out = Vec::with_capacity(runs.len());
    for run in runs {
        let level = levels
            .get(run.start)
            .copied()
            .unwrap_or_else(|| {
                    bidi.levels
                        .get(run.start)
                        .copied()
                        .unwrap_or(unicode_bidi::Level::ltr())
                });
        out.push(VisualRun {
            range: run.clone(),
            level: level.number(),
            rtl: level.is_rtl(),
        });
    }
    if out.is_empty() {
        out.push(VisualRun {
            range: 0..text.len(),
            level: 0,
            rtl: false,
        });
    }
    out
}

/// Byte offsets of every grapheme boundary, including `0` and `text.len()`.
pub fn grapheme_boundaries(text: &str) -> Vec<usize> {
    let mut out = Vec::with_capacity(text.len().min(64) + 2);
    out.push(0);
    for (idx, _) in text.grapheme_indices(true) {
        if idx != 0 {
            out.push(idx);
        }
    }
    if text.len() > 0 {
        out.push(text.len());
    }
    out.dedup();
    out
}

/// Largest grapheme boundary `<= index` (never splits a cluster).
pub fn grapheme_floor(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    grapheme_boundaries(text)
        .into_iter()
        .take_while(|b| *b <= index)
        .last()
        .unwrap_or(0)
}

/// Smallest grapheme boundary `>= index` (never splits a cluster).
pub fn grapheme_ceil(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    grapheme_boundaries(text)
        .into_iter()
        .find(|b| *b >= index)
        .unwrap_or(text.len())
}

/// Previous grapheme boundary strictly before `index`.
pub fn grapheme_prev(text: &str, index: usize) -> usize {
    let floor = grapheme_floor(text, index);
    grapheme_boundaries(text)
        .into_iter()
        .take_while(|b| *b < floor)
        .last()
        .unwrap_or(0)
}

/// Next grapheme boundary strictly after `index`.
pub fn grapheme_next(text: &str, index: usize) -> usize {
    grapheme_boundaries(text)
        .into_iter()
        .find(|b| *b > index)
        .unwrap_or(text.len())
}

/// Apply Unicode BiDi bracket mirroring for an RTL run.
#[inline]
pub fn mirror_for_rtl(ch: char) -> char {
    unicode_bidi_mirroring::get_mirrored(ch).unwrap_or(ch)
}

/// Shape one run with `font_data` at `px_size`.
///
/// Returns glyphs in visual order for the run. `font_data` is a full SFNT/TTC
/// blob; `face_index` selects the face inside a collection.
pub fn shape_run(
    font_data: &[u8],
    face_index: u32,
    text: &str,
    px_size: f32,
    rtl: bool,
) -> Option<Vec<ShapedGlyph>> {
    if text.is_empty() || px_size <= 0.0 {
        return Some(Vec::new());
    }
    let face = rustybuzz::Face::from_slice(font_data, face_index)?;
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(if rtl {
        rustybuzz::Direction::RightToLeft
    } else {
        rustybuzz::Direction::LeftToRight
    });
    // `guess_segment_properties` would overwrite the explicit direction, so set
    // the script/language heuristically from the text instead.
    buffer.guess_segment_properties();
    buffer.set_direction(if rtl {
        rustybuzz::Direction::RightToLeft
    } else {
        rustybuzz::Direction::LeftToRight
    });
    let glyphs = rustybuzz::shape(&face, &[], buffer);
    let infos = glyphs.glyph_infos();
    let positions = glyphs.glyph_positions();
    let upem = face.units_per_em().max(1) as f32;
    let scale = px_size / upem;
    let mut out = Vec::with_capacity(infos.len());
    for (info, pos) in infos.iter().zip(positions.iter()) {
        out.push(ShapedGlyph {
            glyph_id: info.glyph_id,
            cluster: info.cluster as usize,
            x_advance: pos.x_advance as f32 * scale,
            x_offset: pos.x_offset as f32 * scale,
            y_offset: pos.y_offset as f32 * scale,
        });
    }
    Some(out)
}

/// Whether `text` needs the shaping path for painting.
///
/// ASCII text always uses the baked atlas fast path. Any non-ASCII scalar
/// needs fallback resolution; scripts with contextual forms additionally need
/// `shape_run`.
pub fn needs_shaping(text: &str) -> bool {
    !text.is_ascii()
}

/// Scripts whose glyph forms depend on neighbouring characters.
pub fn needs_complex_shaping(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x0600..=0x06FF   // Arabic
            | 0x0700..=0x074F // Syriac
            | 0x0750..=0x077F // Arabic Supplement
            | 0x0780..=0x07BF // Thaana
            | 0x08A0..=0x08FF // Arabic Extended-A
            | 0x0900..=0x0DFF // Devanagari..Sinhala
            | 0x0E00..=0x0E7F // Thai
            | 0x0E80..=0x0EFF // Lao
            | 0x1000..=0x109F // Myanmar
            | 0x1780..=0x17FF // Khmer
            | 0x1A20..=0x1AAF // Tai Tham
            | 0xFB50..=0xFDFF // Arabic Presentation Forms-A
            | 0xFE70..=0xFEFF // Arabic Presentation Forms-B
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_is_one_visual_run() {
        let runs = visual_runs("hello");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].range, 0..5);
        assert!(!runs[0].rtl);
    }

    #[test]
    fn mixed_direction_text_produces_visual_runs() {
        // "hello " + Arabic "مرحبا" + " 123"
        let text = "hello مرحبا 123";
        let runs = visual_runs(text);
        assert!(runs.len() >= 2, "expected split runs, got {runs:?}");
        assert!(runs.iter().any(|r| r.rtl), "expected an RTL run: {runs:?}");
        // Every byte is covered exactly once, in visual order.
        let mut covered: Vec<usize> = runs
            .iter()
            .flat_map(|r| r.range.clone())
            .collect();
        covered.sort_unstable();
        assert_eq!(covered, (0..text.len()).collect::<Vec<_>>());
    }

    #[test]
    fn grapheme_boundaries_do_not_split_zwj_emoji() {
        let text = "hi 👨‍👩‍👧‍👦!";
        let boundaries = grapheme_boundaries(text);
        let family_start = text.find('👨').unwrap();
        let family_len = "👨‍👩‍👧‍👦".len();
        assert!(boundaries.contains(&family_start));
        assert!(boundaries.contains(&(family_start + family_len)));
        assert_eq!(grapheme_floor(text, family_start + 1), family_start);
        assert_eq!(grapheme_ceil(text, family_start + 1), family_start + family_len);
        assert_eq!(grapheme_prev(text, family_start + family_len), family_start);
        assert_eq!(grapheme_next(text, family_start), family_start + family_len);
    }

    #[test]
    fn combining_mark_stays_with_its_base() {
        let text = "e\u{0301}x";
        assert_eq!(grapheme_boundaries(text), vec![0, 3, 4]);
        assert_eq!(grapheme_floor(text, 1), 0);
        assert_eq!(grapheme_next(text, 0), 3);
    }

    #[test]
    fn rtl_brackets_mirror() {
        assert_eq!(mirror_for_rtl('('), ')');
        assert_eq!(mirror_for_rtl(')'), '(');
        assert_eq!(mirror_for_rtl('a'), 'a');
    }

    #[test]
    fn complex_scripts_are_detected() {
        assert!(needs_complex_shaping("مرحبا"));
        assert!(needs_complex_shaping("नमस्ते"));
        assert!(!needs_complex_shaping("日本語"));
        assert!(!needs_complex_shaping("hello"));
    }
}
