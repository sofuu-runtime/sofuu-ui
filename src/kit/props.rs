//! Validated property access for the pure-Rust `sofuu.uiKit` builders.
//!
//! The JS execution layer only forwards an object literal; every value that
//! reaches a builder is untrusted. All numeric reads pass through
//! [`finite_or`] and all structural reads return a typed [`KitError`] instead
//! of panicking, so a malformed script can never abort the host process.

use serde_json::Value;

use crate::ir::{Align, BoxStyle, Insets, LayoutHints, Node, SizeSpec, StackAlign};
use crate::kit::{KitError, KitResult};

/// Clamp a possibly non-finite float to a finite fallback.
#[inline]
pub fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

/// Clamp a possibly non-finite float into `[min, max]`.
#[inline]
pub fn clamp_finite(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
    finite_or(v, fallback).clamp(min, max)
}

/// A borrowed, validated view over one widget's JSON props.
pub struct Props<'a> {
    raw: &'a Value,
}

impl<'a> Props<'a> {
    pub fn new(raw: &'a Value) -> Self {
        Self { raw }
    }

    pub fn raw(&self) -> &'a Value {
        self.raw
    }

    pub fn get(&self, key: &str) -> Option<&'a Value> {
        self.raw.get(key).filter(|v| !v.is_null())
    }

    /// Accept both the JS-style camelCase option and the raw IR snake_case name.
    pub fn pick(&self, snake: &str, camel: &str) -> Option<&'a Value> {
        self.get(snake).or_else(|| self.get(camel))
    }

    pub fn str(&self, key: &str) -> Option<&'a str> {
        self.get(key).and_then(Value::as_str)
    }

    pub fn string(&self, key: &str) -> String {
        self.str(key).unwrap_or("").to_string()
    }

    pub fn f32(&self, key: &str) -> Option<f32> {
        self.get(key)
            .and_then(Value::as_f64)
            .map(|v| v as f32)
            .filter(|v| v.is_finite())
    }

    pub fn f32_or(&self, key: &str, default: f32) -> f32 {
        self.f32(key).unwrap_or(default)
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Value::as_bool)
    }

    pub fn bool_or(&self, key: &str, default: bool) -> bool {
        self.bool(key).unwrap_or(default)
    }

    pub fn color(&self, key: &str) -> Option<u32> {
        self.get(key).and_then(Value::as_u64).map(|v| v as u32)
    }

    pub fn node(&self, key: &str) -> KitResult<Option<Node>> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => serde_json::from_value(v.clone())
                .map(Some)
                .map_err(|e| KitError::props(format!("{key}: {e}"))),
        }
    }

    pub fn children(&self, key: &str) -> KitResult<Vec<Node>> {
        let Some(v) = self.get(key) else {
            return Ok(Vec::new());
        };
        let arr = v
            .as_array()
            .ok_or_else(|| KitError::props(format!("{key}: expected an array")))?;
        arr.iter()
            .filter(|v| !v.is_null())
            .map(|v| {
                serde_json::from_value(v.clone())
                    .map_err(|e| KitError::props(format!("{key}: {e}")))
            })
            .collect()
    }

    pub fn array(&self, key: &str) -> &'a [Value] {
        self.get(key)
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn object(&self, key: &str) -> Option<&'a Value> {
        self.get(key).filter(|v| v.is_object())
    }

    /// `width`/`w` (or `flex`/`grow`/`fill`) resolved to an IR [`SizeSpec`].
    pub fn size(&self, key: &str, alias: &str) -> SizeSpec {
        if let Some(v) = self.get(key).or_else(|| self.get(alias)) {
            return size_spec(v);
        }
        if let Some(v) = self.get("flex").or_else(|| self.get("grow")) {
            return fill_size(v);
        }
        if self.bool_or("fill", false) {
            return SizeSpec::Fill(1.0);
        }
        SizeSpec::Auto
    }

    pub fn padding(&self) -> Insets {
        match self.get("padding") {
            Some(Value::Number(n)) => Insets::all(finite_or(n.as_f64().unwrap_or(0.0) as f32, 0.0)),
            Some(Value::Object(o)) => Insets {
                top: finite_or(
                    o.get("top").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                    0.0,
                ),
                right: finite_or(
                    o.get("right").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                    0.0,
                ),
                bottom: finite_or(
                    o.get("bottom").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                    0.0,
                ),
                left: finite_or(
                    o.get("left").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                    0.0,
                ),
            },
            _ => Insets::ZERO,
        }
    }

    /// Corner radii: number, `[all]`, `[x, y]`, or `[tl, tr, br, bl]`.
    pub fn radius(&self, fallback: [f32; 4]) -> [f32; 4] {
        radius_value(self.get("radius"), fallback)
    }

    /// Build a [`BoxStyle`] from the flat props, then overlay an explicit
    /// `style` object (snake_case IR keys win, matching the JS kit).
    pub fn style(&self, fallback: BoxStyle) -> BoxStyle {
        let mut style = BoxStyle {
            bg: self.color("bg").or(fallback.bg),
            bg_bottom: self.color("bg_bottom").or(fallback.bg_bottom),
            hover_bg: self.color("hover_bg").or(fallback.hover_bg),
            border: self.color("border").or(fallback.border),
            border_width: finite_or(
                self.pick("border_width", "borderWidth")
                    .and_then(Value::as_f64)
                    .map(|v| v as f32)
                    .unwrap_or(fallback.border_width),
                0.0,
            ),
            radius: self.radius(fallback.radius),
            shadow_color: self
                .pick("shadow_color", "shadowColor")
                .and_then(Value::as_u64)
                .map(|v| v as u32)
                .or(fallback.shadow_color),
            shadow_blur: finite_or(
                self.pick("shadow_blur", "shadowBlur")
                    .and_then(Value::as_f64)
                    .map(|v| v as f32)
                    .unwrap_or(fallback.shadow_blur),
                0.0,
            ),
            shadow_offset_y: finite_or(
                self.pick("shadow_offset_y", "shadowOffsetY")
                    .and_then(Value::as_f64)
                    .map(|v| v as f32)
                    .unwrap_or(fallback.shadow_offset_y),
                0.0,
            ),
            opacity: clamp_finite(
                self.f32_or("opacity", fallback.opacity),
                0.0,
                1.0,
                fallback.opacity,
            ),
        };
        if let Some(Value::Object(over)) = self.get("style") {
            if let Ok(mut base) = serde_json::to_value(style) {
                if let Value::Object(map) = &mut base {
                    for (k, v) in over {
                        map.insert(k.clone(), v.clone());
                    }
                }
                if let Ok(merged) = serde_json::from_value::<BoxStyle>(base) {
                    style = merged;
                }
            }
        }
        style
    }

    pub fn layout(&self) -> LayoutHints {
        let mut hints = LayoutHints::default();
        if let Some(v) = self.pick("max_width", "maxWidth").and_then(Value::as_f64) {
            hints.max_width = Some(finite_or(v as f32, 0.0).max(0.0));
        }
        if let Some(v) = self.pick("max_height", "maxHeight").and_then(Value::as_f64) {
            hints.max_height = Some(finite_or(v as f32, 0.0).max(0.0));
        }
        if let Some(v) = self
            .pick("aspect_ratio", "aspectRatio")
            .and_then(Value::as_f64)
        {
            let ratio = finite_or(v as f32, 0.0);
            if ratio > 0.0 {
                hints.aspect_ratio = Some(ratio);
            }
        }
        if let Some(v) = self
            .pick("flex_shrink", "flexShrink")
            .and_then(Value::as_f64)
        {
            hints.flex_shrink = finite_or(v as f32, 1.0).max(0.0);
        }
        if let Some(v) = self.pick("align_self", "alignSelf").and_then(Value::as_str) {
            hints.align_self = Some(align_value(v, Align::Stretch));
        }
        if let Some(v) = self.get("z").and_then(Value::as_i64) {
            hints.z = v as i32;
        }
        hints
    }

    pub fn align(&self, key: &str, fallback: Align) -> Align {
        self.str(key)
            .map(|v| align_value(v, fallback))
            .unwrap_or(fallback)
    }

    pub fn stack_align(&self, key: &str, fallback: StackAlign) -> StackAlign {
        self.str(key)
            .map(|v| stack_align_value(v, fallback))
            .unwrap_or(fallback)
    }
}

pub fn size_spec(v: &Value) -> SizeSpec {
    match v {
        Value::Number(n) => SizeSpec::Px(finite_or(n.as_f64().unwrap_or(0.0) as f32, 0.0)),
        Value::String(s) if s == "auto" => SizeSpec::Auto,
        Value::Object(o) => {
            if let Some(f) = o.get("fill").and_then(Value::as_f64) {
                SizeSpec::Fill(finite_or(f as f32, 1.0).max(0.0))
            } else if let Some(p) = o.get("px").and_then(Value::as_f64) {
                SizeSpec::Px(finite_or(p as f32, 0.0))
            } else {
                SizeSpec::Auto
            }
        }
        _ => SizeSpec::Auto,
    }
}

fn fill_size(v: &Value) -> SizeSpec {
    let n = v.as_f64().unwrap_or(1.0) as f32;
    SizeSpec::Fill(if n > 0.0 { finite_or(n, 1.0) } else { 1.0 })
}

pub fn radius_value(v: Option<&Value>, fallback: [f32; 4]) -> [f32; 4] {
    match v {
        Some(Value::Number(n)) => {
            let r = finite_or(n.as_f64().unwrap_or(0.0) as f32, 0.0).max(0.0);
            [r, r, r, r]
        }
        Some(Value::Array(a)) => match a.len() {
            1 => {
                let r = finite_or(a[0].as_f64().unwrap_or(0.0) as f32, 0.0).max(0.0);
                [r, r, r, r]
            }
            2 => {
                let x = finite_or(a[0].as_f64().unwrap_or(0.0) as f32, 0.0).max(0.0);
                let y = finite_or(a[1].as_f64().unwrap_or(0.0) as f32, 0.0).max(0.0);
                [x, x, y, y]
            }
            4 => [
                finite_or(a[0].as_f64().unwrap_or(0.0) as f32, 0.0).max(0.0),
                finite_or(a[1].as_f64().unwrap_or(0.0) as f32, 0.0).max(0.0),
                finite_or(a[2].as_f64().unwrap_or(0.0) as f32, 0.0).max(0.0),
                finite_or(a[3].as_f64().unwrap_or(0.0) as f32, 0.0).max(0.0),
            ],
            _ => fallback,
        },
        _ => fallback,
    }
}

pub fn align_value(v: &str, fallback: Align) -> Align {
    match v {
        "stretch" => Align::Stretch,
        "start" | "flex_start" | "left" | "top" => Align::Start,
        "center" => Align::Center,
        "end" | "flex_end" | "right" | "bottom" => Align::End,
        _ => fallback,
    }
}

pub fn stack_align_value(v: &str, fallback: StackAlign) -> StackAlign {
    match v {
        "top_left" => StackAlign::TopLeft,
        "top" => StackAlign::Top,
        "top_right" => StackAlign::TopRight,
        "left" => StackAlign::Left,
        "center" => StackAlign::Center,
        "right" => StackAlign::Right,
        "bottom_left" => StackAlign::BottomLeft,
        "bottom" => StackAlign::Bottom,
        "bottom_right" => StackAlign::BottomRight,
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn non_finite_numbers_never_escape() {
        let raw = json!({ "w": 1e40, "h": -3.0, "opacity": 9.0, "radius": [1.0, 2.0] });
        let p = Props::new(&raw);
        assert!(matches!(p.size("width", "w"), SizeSpec::Px(v) if v.is_finite()));
        assert_eq!(p.padding(), Insets::ZERO);
        assert_eq!(p.radius([0.0; 4]), [1.0, 1.0, 2.0, 2.0]);
        assert_eq!(p.style(BoxStyle::default()).opacity, 1.0);
    }

    #[test]
    fn size_specs_match_the_js_wire_shape() {
        let raw = json!({ "a": "auto", "b": 12, "c": { "fill": 2 }, "d": { "px": 4 } });
        let p = Props::new(&raw);
        assert_eq!(p.size("a", "a"), SizeSpec::Auto);
        assert_eq!(p.size("b", "b"), SizeSpec::Px(12.0));
        assert_eq!(p.size("c", "c"), SizeSpec::Fill(2.0));
        assert_eq!(p.size("d", "d"), SizeSpec::Px(4.0));
    }

    #[test]
    fn explicit_style_overlays_flat_props() {
        let raw = json!({ "bg": 1, "style": { "bg": 2, "border_width": 3 } });
        let p = Props::new(&raw);
        let s = p.style(BoxStyle::default());
        assert_eq!(s.bg, Some(2));
        assert_eq!(s.border_width, 3.0);
    }
}
