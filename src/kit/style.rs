//! Design tokens shared by every pure-Rust `sofuu.uiKit` widget.
//!
//! These are the exact values the JS kit used, ported verbatim so the Rust
//! builders produce byte-identical scenes. The palette is intentionally
//! independent of [`crate::theme::Theme`]: kit widgets keep their own
//! readable 700/200 tone families on both themes.

use crate::draw::rgba8;

/// Minimum interactive box (iOS 44 pt / Android 48 dp).
pub const TOUCH: f32 = 48.0;

/// Base tone family (`500` weight) used for translucent fills.
const TONES: [(&str, u32); 7] = [
    ("neutral", 0x64748b),
    ("info", 0x3b82f6),
    ("ok", 0x22c55e),
    ("warn", 0xf59e0b),
    ("danger", 0xef4444),
    ("accent", 0x3b82f6),
    ("violet", 0x8b5cf6),
];

/// Readable deep family (`700`) for light-theme ink and solid fills.
const DEEP: [(&str, u32); 7] = [
    ("neutral", 0x334155),
    ("info", 0x1d4ed8),
    ("ok", 0x15803d),
    ("warn", 0xb45309),
    ("danger", 0xb91c1c),
    ("accent", 0x1d4ed8),
    ("violet", 0x6d28d9),
];

/// Readable bright family (`200`) for dark-theme ink.
const BRIGHT: [(&str, u32); 7] = [
    ("neutral", 0xcbd5e1),
    ("info", 0x93c5fd),
    ("ok", 0x86efac),
    ("warn", 0xfcd34d),
    ("danger", 0xfca5a5),
    ("accent", 0x93c5fd),
    ("violet", 0xc4b5fd),
];

fn lookup(table: &[(&str, u32)], name: &str) -> u32 {
    table
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
        .unwrap_or(table[0].1)
}

/// Pack `0xRRGGBB` + alpha into the renderer's `0xAABBGGRR` word.
#[inline]
pub fn color(rgb: u32, alpha: u8) -> u32 {
    rgba8(
        ((rgb >> 16) & 0xff) as u8,
        ((rgb >> 8) & 0xff) as u8,
        (rgb & 0xff) as u8,
        alpha,
    )
}

/// Translucent `500`-family fill.
#[inline]
pub fn tone(name: &str, alpha: u8) -> u32 {
    color(lookup(&TONES, name), alpha)
}

/// Solid `700`-family fill (keeps >= 4.5:1 against white text).
#[inline]
pub fn deep(name: &str) -> u32 {
    color(lookup(&DEEP, name), 255)
}

/// Readable accent/text color for the active theme.
#[inline]
pub fn ink(name: &str, dark: bool) -> u32 {
    color(lookup(if dark { &BRIGHT } else { &DEEP }, name), 255)
}

/// Foreground that stays >= 4.5:1 on a `deep` solid fill.
#[inline]
pub fn on_fill() -> u32 {
    color(0x0b1220, 255)
}

/// Normalize a tone name to a known key (unknown -> `neutral`).
#[inline]
pub fn key_of(name: &str) -> &str {
    if TONES.iter().any(|(k, _)| *k == name) {
        name
    } else {
        "neutral"
    }
}

/// `[tl, tr, br, bl]` from a number, `[all]`, `[x, y]` or four values.
pub fn radius(r: Option<&serde_json::Value>, fallback: [f32; 4]) -> [f32; 4] {
    crate::kit::props::radius_value(r, fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_packs_abgr() {
        assert_eq!(color(0x112233, 0x44), 0x44332211);
        assert_eq!(tone("accent", 40), color(0x3b82f6, 40));
        assert_eq!(deep("accent"), color(0x1d4ed8, 255));
        assert_eq!(ink("accent", true), color(0x93c5fd, 255));
    }

    #[test]
    fn unknown_tone_falls_back_to_neutral() {
        assert_eq!(tone("nope", 10), tone("neutral", 10));
        assert_eq!(key_of("nope"), "neutral");
    }
}
