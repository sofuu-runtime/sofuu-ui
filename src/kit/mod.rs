//! Pure-Rust `sofuu.uiKit` — Tier-2 composable app widgets.
//!
//! Every widget is authored here, in Rust. The JS execution layer only
//! forwards an object literal and adopts the returned [`Node`] tree; it never
//! computes layout, tokens, or composition. Stateful widgets (`Checkbox`,
//! `Radio`, `Disclosure`, `Select`) keep their state in the scene IR and are
//! toggled by the Rust compiler/hit-tester.
//!
//! The wire contract is intentionally small:
//!
//! ```json
//! { "node": { ...Scene IR... }, "handles": [{ "id": "...", "event": "click" }] }
//! ```
//!
//! `handles` tells the JS wrapper which child ids need a user callback; the
//! wrapper maps them back to the call site's `onClick`/`onChange`/`onSelect`.

pub mod props;
pub mod style;
pub mod widgets;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ir::Node;
use crate::theme::ThemeMode;

/// Typed, machine-actionable builder error (`RULES.md §3.5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitError {
    pub code: String,
    pub message: String,
}

impl KitError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }

    pub fn unknown(widget: &str) -> Self {
        Self::new("E_KIT_UNKNOWN", format!("unknown uiKit widget: {widget}"))
    }

    pub fn props(message: impl Into<String>) -> Self {
        Self::new("E_KIT_PROPS", message)
    }

    pub fn id() -> Self {
        Self::new("E_KIT_ID", "uiKit widgets require a non-empty string id")
    }
}

pub type KitResult<T> = Result<T, KitError>;

/// The callback a JS wrapper should attach to a returned child id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitEvent {
    Click,
    Change,
    Select,
    Back,
    Dismiss,
}

/// One child id that needs a user callback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitHandle {
    pub id: String,
    pub event: KitEvent,
    /// Optional item index for list-like widgets (`BottomNav`, `Sidebar`,
    /// `Select`, `Dialog` actions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
}

impl KitHandle {
    pub fn new(id: impl Into<String>, event: KitEvent) -> Self {
        Self {
            id: id.into(),
            event,
            index: None,
        }
    }

    pub fn indexed(id: impl Into<String>, event: KitEvent, index: usize) -> Self {
        Self {
            id: id.into(),
            event,
            index: Some(index),
        }
    }
}

/// A built widget: the scene subtree plus the callback wiring.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KitOutput {
    pub node: Node,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handles: Vec<KitHandle>,
}

impl KitOutput {
    pub fn new(node: Node) -> Self {
        Self {
            node,
            handles: Vec::new(),
        }
    }

    pub fn with_handles(node: Node, handles: Vec<KitHandle>) -> Self {
        Self { node, handles }
    }
}

/// Build one widget from its JS props.
///
/// `theme` is the active scene theme; the kit's own tone palette is
/// theme-aware (`ink`/`deep`) but the widget surfaces still read the engine
/// theme for borders and text.
pub fn build(widget: &str, props: &Value, theme: ThemeMode) -> KitResult<KitOutput> {
    widgets::build(widget, props, theme)
}

/// Design tokens exposed to the JS layer (`sofuu.uiKit.tokens`).
pub fn tokens() -> Value {
    serde_json::json!({
        "tones": {
            "neutral": 0x64748b,
            "info": 0x3b82f6,
            "ok": 0x22c55e,
            "warn": 0xf59e0b,
            "danger": 0xef4444,
            "accent": 0x3b82f6,
            "violet": 0x8b5cf6,
        },
        "modes": ["mobile", "tablet", "desktop"],
        "touch": style::TOUCH,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unknown_widget_is_a_typed_error() {
        let err = build("nope", &json!({}), ThemeMode::Light).unwrap_err();
        assert_eq!(err.code, "E_KIT_UNKNOWN");
    }

    #[test]
    fn empty_id_is_rejected() {
        let err = build("card", &json!({ "id": "" }), ThemeMode::Light).unwrap_err();
        assert_eq!(err.code, "E_KIT_ID");
    }

    #[test]
    fn tokens_are_domain_agnostic() {
        let t = tokens();
        assert_eq!(t["modes"][0], "mobile");
        assert_eq!(t["tones"]["accent"], 0x3b82f6);
    }
}
