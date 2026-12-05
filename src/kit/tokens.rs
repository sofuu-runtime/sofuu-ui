//! Neutral-first design tokens for the UI library.
//!
//! The shipped default is intentionally achromatic: no brand accent, no vendor
//! palette, no platform mimicry. Colour enters the system through two doors
//! only — the semantic state tones (info/ok/warn/danger) and an app-supplied
//! `accent`, which is *not* present in these tokens.
//!
//! Character presets (`bench`, `ledger`, `blueprint`, `ai`) override these
//! values through [`Preset`]; components never read a colour literal.

use serde::{Deserialize, Serialize};

use crate::draw::{hex_rgba, with_alpha};
use crate::theme::{ThemeMode, Tone};

/// Control density. Desktop defaults to `Default`, phone to `Comfortable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Compact,
    #[default]
    Default,
    Comfortable,
}

impl Density {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "compact" => Some(Self::Compact),
            "comfortable" | "phone" | "touch" => Some(Self::Comfortable),
            "default" | "desktop" => Some(Self::Default),
            _ => None,
        }
    }

    /// Control height in logical px.
    pub const fn control(self) -> f32 {
        match self {
            Self::Compact => 28.0,
            Self::Default => 36.0,
            Self::Comfortable => 44.0,
        }
    }

    /// Row height for list/table surfaces.
    pub const fn row(self) -> f32 {
        match self {
            Self::Compact => 32.0,
            Self::Default => 40.0,
            Self::Comfortable => 48.0,
        }
    }

    pub const fn pad(self) -> f32 {
        match self {
            Self::Compact => 8.0,
            Self::Default => 12.0,
            Self::Comfortable => 16.0,
        }
    }
}

/// Resolved, immutable token set for one scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    pub density: Density,

    // ── Surfaces ────────────────────────────────────────────────────────
    pub bg: u32,
    pub surface_0: u32,
    pub surface_1: u32,
    pub surface_2: u32,
    pub surface_3: u32,

    // ── Ink ─────────────────────────────────────────────────────────────
    pub text_1: u32,
    pub text_2: u32,
    pub text_3: u32,
    pub text_4: u32,
    /// Inverted call-to-action plate + its label.
    pub ink_bg: u32,
    pub ink_fg: u32,

    // ── State ───────────────────────────────────────────────────────────
    pub info: u32,
    pub ok: u32,
    pub warn: u32,
    pub danger: u32,

    // ── Lines / depth ───────────────────────────────────────────────────
    pub border: u32,
    pub border_strong: u32,
    pub shadow: u32,
    pub scrim: u32,
    pub focus_ring: u32,

    // ── Geometry ────────────────────────────────────────────────────────
    pub radius_control: f32,
    pub radius_card: f32,
    pub radius_pill: f32,
    pub space: f32,
    pub shadow_blur: f32,
    pub shadow_offset: f32,

    // ── Type ────────────────────────────────────────────────────────────
    pub caption: f32,
    pub label: f32,
    pub body: f32,
    pub title: f32,
    pub heading: f32,
    pub display: f32,
    pub mono: f32,
}

impl Default for Tokens {
    fn default() -> Self {
        Self::light()
    }
}

impl Tokens {
    pub const fn light() -> Self {
        Self {
            dark: false,
            density: Density::Default,
            bg: hex_rgba(0xFAFAFA, 255),
            surface_0: hex_rgba(0xF4F4F5, 255),
            surface_1: hex_rgba(0xFFFFFF, 255),
            surface_2: hex_rgba(0xF4F4F5, 255),
            surface_3: hex_rgba(0xE7E7EA, 255),
            text_1: hex_rgba(0x18181B, 255),
            text_2: hex_rgba(0x3F3F46, 255),
            text_3: hex_rgba(0x5A5A61, 255),
            text_4: hex_rgba(0x65656D, 255),
            ink_bg: hex_rgba(0x18181B, 255),
            ink_fg: hex_rgba(0xFAFAFA, 255),
            info: hex_rgba(0x2F6F8F, 255),
            ok: hex_rgba(0x28704F, 255),
            warn: hex_rgba(0x9C5F0D, 255),
            danger: hex_rgba(0xA83B32, 255),
            border: hex_rgba(0x18181B, 26),
            border_strong: hex_rgba(0x18181B, 56),
            shadow: hex_rgba(0x18181B, 22),
            scrim: hex_rgba(0x18181B, 112),
            focus_ring: hex_rgba(0x18181B, 190),
            radius_control: 6.0,
            radius_card: 12.0,
            radius_pill: 999.0,
            space: 4.0,
            shadow_blur: 14.0,
            shadow_offset: 2.0,
            caption: 11.0,
            label: 12.0,
            body: 13.0,
            title: 15.0,
            heading: 20.0,
            display: 28.0,
            mono: 12.0,
        }
    }

    pub const fn dark() -> Self {
        Self {
            dark: true,
            density: Density::Default,
            bg: hex_rgba(0x0B0B0C, 255),
            surface_0: hex_rgba(0x0F0F11, 255),
            surface_1: hex_rgba(0x161618, 255),
            surface_2: hex_rgba(0x1C1C20, 255),
            surface_3: hex_rgba(0x26262B, 255),
            text_1: hex_rgba(0xF4F4F5, 255),
            text_2: hex_rgba(0xD4D4D8, 255),
            text_3: hex_rgba(0xA1A1A9, 255),
            text_4: hex_rgba(0x8E8E96, 255),
            ink_bg: hex_rgba(0xF4F4F5, 255),
            ink_fg: hex_rgba(0x161618, 255),
            info: hex_rgba(0x6EA8C4, 255),
            ok: hex_rgba(0x6FBF95, 255),
            warn: hex_rgba(0xD9A24A, 255),
            danger: hex_rgba(0xE07A6E, 255),
            border: hex_rgba(0xFFFFFF, 26),
            border_strong: hex_rgba(0xFFFFFF, 56),
            shadow: hex_rgba(0x000000, 130),
            scrim: hex_rgba(0x000000, 150),
            focus_ring: hex_rgba(0xF4F4F5, 190),
            radius_control: 6.0,
            radius_card: 12.0,
            radius_pill: 999.0,
            space: 4.0,
            shadow_blur: 18.0,
            shadow_offset: 3.0,
            caption: 11.0,
            label: 12.0,
            body: 13.0,
            title: 15.0,
            heading: 20.0,
            display: 28.0,
            mono: 12.0,
        }
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    pub fn with_density(mut self, density: Density) -> Self {
        self.density = density;
        self
    }

    /// Surface ramp: `0` recessed, `1` card, `2` raised, `3` pressed.
    pub fn surface(&self, level: u8) -> u32 {
        match level {
            0 => self.surface_0,
            2 => self.surface_2,
            3 => self.surface_3,
            _ => self.surface_1,
        }
    }

    pub fn tone(&self, tone: Tone) -> u32 {
        match tone {
            Tone::Neutral => self.text_2,
            Tone::Info => self.info,
            Tone::Ok => self.ok,
            Tone::Warn => self.warn,
            Tone::Danger => self.danger,
        }
    }

    /// 12% tone wash for alert/callout surfaces.
    pub fn tone_wash(&self, tone: Tone) -> u32 {
        with_alpha(self.tone(tone), if self.dark { 26 } else { 20 })
    }

    /// 45% tone border.
    pub fn tone_edge(&self, tone: Tone) -> u32 {
        with_alpha(self.tone(tone), if self.dark { 96 } else { 72 })
    }

    /// Text colour that reads on top of a solid tone fill.
    pub fn on_tone(&self) -> u32 {
        self.ink_fg
    }

    pub fn alpha(&self, color: u32, a: u8) -> u32 {
        with_alpha(color, a)
    }

    /// Elevation: `(blur, offset_y, colour)`.
    pub fn elevation(&self, level: u8) -> (f32, f32, u32) {
        match level {
            0 => (0.0, 0.0, 0),
            1 => (self.shadow_blur, self.shadow_offset, self.shadow),
            2 => (
                self.shadow_blur * 1.8,
                self.shadow_offset * 1.5,
                with_alpha(self.shadow, if self.dark { 190 } else { 30 }),
            ),
            _ => (
                self.shadow_blur * 2.8,
                self.shadow_offset * 2.2,
                with_alpha(self.shadow, if self.dark { 220 } else { 40 }),
            ),
        }
    }

    pub fn control_h(&self) -> f32 {
        self.density.control()
    }

    pub fn row_h(&self) -> f32 {
        self.density.row()
    }

    /// Horizontal page padding used by `page` and `section`.
    pub fn gutter(&self) -> f32 {
        match self.density {
            Density::Compact => 12.0,
            Density::Default => 16.0,
            Density::Comfortable => 20.0,
        }
    }
}

/// The resolved scene tokens for a theme + optional density override.
pub fn resolve(theme: ThemeMode, density: Option<Density>) -> Tokens {
    let t = Tokens::for_mode(theme);
    match density {
        Some(d) => t.with_density(d),
        None => t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_preset_ships_no_accent() {
        // The only chromatic tokens are the four semantic state colours.
        let t = Tokens::light();
        assert_ne!(t.ink_bg, t.info);
        assert_eq!(t.ink_bg, t.text_1);
        assert_eq!(t.tone(Tone::Neutral), t.text_2);
    }

    #[test]
    fn surfaces_are_ordered() {
        let l = Tokens::light();
        assert_eq!(l.surface(0), l.surface_0);
        assert_eq!(l.surface(1), l.surface_1);
        assert_eq!(l.surface(3), l.surface_3);
    }

    #[test]
    fn density_changes_control_height_only() {
        let a = Tokens::light();
        let b = a.with_density(Density::Compact);
        assert_eq!(a.surface_1, b.surface_1);
        assert_eq!(a.control_h(), 36.0);
        assert_eq!(b.control_h(), 28.0);
    }
}
