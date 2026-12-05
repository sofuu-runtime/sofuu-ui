//! Legacy tone tables for the original 21 kit widgets.
//!
//! The catalog modules use [`crate::kit::tokens::Tokens`] instead. These
//! tables remain for the pre-catalog builders and are deliberately neutral:
//! no brand accent, no vendor palette. `accent`/`violet` intentionally fall
//! back to neutral — colour only enters through the four semantic states.

use crate::draw::rgba8;

/// Minimum interactive box (iOS 44 pt / Android 48 dp).
pub const TOUCH: f32 = 48.0;

/// Base tone family (`500` weight) used for translucent fills.
const TONES: [(&str, u32); 5] = [
    ("neutral", 0x65656d),
    ("info", 0x2f6f8f),
    ("ok", 0x28704f),
    ("warn", 0x9c5f0d),
    ("danger", 0xa83b32),
];

/// Readable deep family (`700`) for light-theme ink and solid fills.
const DEEP: [(&str, u32); 5] = [
    ("neutral", 0x18181b),
    ("info", 0x235b75),
    ("ok", 0x1f5f43),
    ("warn", 0x7d4c0b),
    ("danger", 0x8c2e26),
];

/// Readable bright family (`200`) for dark-theme ink.
const BRIGHT: [(&str, u32); 5] = [
    ("neutral", 0xd4d4d8),
    ("info", 0x6ea8c4),
    ("ok", 0x6fbf95),
    ("warn", 0xd9a24a),
    ("danger", 0xe07a6e),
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
        assert_eq!(tone("neutral", 40), color(0x65656d, 40));
        assert_eq!(deep("neutral"), color(0x18181b, 255));
        assert_eq!(ink("neutral", true), color(0xd4d4d8, 255));
    }

    #[test]
    fn unknown_tone_falls_back_to_neutral() {
        assert_eq!(tone("nope", 10), tone("neutral", 10));
        assert_eq!(tone("accent", 10), tone("neutral", 10));
        assert_eq!(key_of("nope"), "neutral");
    }
}
