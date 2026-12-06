//! Design-library catalog: components, core controls, effects and icons.
//!
//! Every entry is pure Rust metadata plus a builder that returns a Scene IR
//! node. The library window renders previews with the normal `sofuu-ui`
//! compiler; nothing here executes app JS.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::fx::{FxKind, FxSpec};
use crate::ir::{
    Align, Axis, BoxStyle, Insets, ListItem, ListViewData, Node, NodeKind, SizeSpec, StackAlign,
    TabItem,
};
use crate::theme::{ThemeMode, Tone};

use super::doc::InstanceSource;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogKind {
    Kit,
    Core,
    Fx,
    Icon,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub label: String,
    pub category: String,
    pub kind: CatalogKind,
    pub defaults: Value,
    pub keywords: Vec<String>,
}

impl CatalogEntry {
    fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        category: &str,
        kind: CatalogKind,
        defaults: Value,
        keywords: &[&str],
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            category: category.to_string(),
            kind,
            defaults,
            keywords: keywords.iter().map(|s| s.to_string()).collect(),
        }
    }

    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return true;
        }
        self.label.to_ascii_lowercase().contains(&q)
            || self.category.to_ascii_lowercase().contains(&q)
            || self.id.to_ascii_lowercase().contains(&q)
            || self
                .keywords
                .iter()
                .any(|k| k.to_ascii_lowercase().contains(&q))
    }
}

const KIT: &[(&str, &str, &str, &[&str])] = &[
    ("card", "Card", "Layout", &["panel", "surface"]),
    ("list_tile", "List tile", "Layout", &["row", "item"]),
    ("badge", "Badge", "Feedback", &["status", "pill"]),
    ("chip", "Chip", "Controls", &["tag", "filter"]),
    ("avatar", "Avatar", "Data", &["person", "profile"]),
    ("dialog", "Dialog", "Overlays", &["modal", "confirm"]),
    ("toast", "Toast", "Overlays", &["notification", "snack"]),
    ("sheet", "Sheet", "Overlays", &["drawer", "panel"]),
    (
        "accordion",
        "Accordion",
        "Layout",
        &["collapse", "disclosure"],
    ),
    ("bottom_nav", "Bottom nav", "Navigation", &["tab", "mobile"]),
    ("sidebar", "Sidebar", "Navigation", &["rail", "desktop"]),
    ("app_bar", "App bar", "Navigation", &["header", "title"]),
    ("checkbox", "Checkbox", "Controls", &["toggle", "form"]),
    ("radio", "Radio", "Controls", &["select", "form"]),
    ("slider", "Slider", "Controls", &["range", "value"]),
    (
        "range_slider",
        "Range slider",
        "Controls",
        &["range", "dual"],
    ),
    ("progress", "Progress", "Feedback", &["bar", "loading"]),
    ("spinner", "Spinner", "Feedback", &["loading", "busy"]),
    ("select", "Select", "Controls", &["dropdown", "menu"]),
    (
        "skeleton",
        "Skeleton",
        "Feedback",
        &["loading", "placeholder"],
    ),
    (
        "adaptive_shell",
        "Adaptive shell",
        "Layout",
        &["responsive", "page"],
    ),
];

fn kit_defaults(widget: &str) -> Value {
    match widget {
        "card" => json!({ "id": "card", "title": "Card", "body": [] }),
        "list_tile" => {
            json!({ "id": "list_tile", "title": "List tile", "subtitle": "Supporting text" })
        }
        "badge" => json!({ "id": "badge", "text": "New" }),
        "chip" => json!({ "id": "chip", "text": "Chip" }),
        "avatar" => json!({ "id": "avatar", "name": "Ada Lovelace" }),
        "dialog" => json!({ "id": "dialog", "title": "Dialog", "actions": [{ "label": "OK" }] }),
        "toast" => json!({ "id": "toast", "text": "Saved" }),
        "sheet" => json!({ "id": "sheet", "title": "Sheet" }),
        "accordion" => {
            json!({ "id": "accordion", "items": [{ "title": "Section", "open": true }] })
        }
        "bottom_nav" => json!({ "id": "bottom_nav", "items": [
            { "icon": "home", "label": "Home" },
            { "icon": "settings", "label": "Settings" }
        ] }),
        "sidebar" => json!({ "id": "sidebar", "items": [
            { "icon": "home", "label": "Home" },
            { "icon": "bell", "label": "Alerts" }
        ] }),
        "app_bar" => json!({ "id": "app_bar", "title": "App", "back": true }),
        "checkbox" => json!({ "id": "checkbox", "label": "Checkbox", "checked": true }),
        "radio" => json!({ "id": "radio", "label": "Radio", "checked": true }),
        "slider" => json!({ "id": "slider", "value": 0.4 }),
        "range_slider" => json!({ "id": "range_slider", "low": 0.2, "high": 0.7 }),
        "progress" => json!({ "id": "progress", "value": 0.6 }),
        "spinner" => json!({ "id": "spinner" }),
        "select" => json!({ "id": "select", "placeholder": "Choose", "options": ["One", "Two"] }),
        "skeleton" => json!({ "id": "skeleton" }),
        "adaptive_shell" => json!({ "id": "adaptive_shell", "title": "Page" }),
        _ => json!({ "id": widget }),
    }
}

pub fn entries(theme: ThemeMode) -> Vec<CatalogEntry> {
    let mut out = Vec::new();
    for (widget, label, category, keywords) in KIT {
        out.push(CatalogEntry::new(
            format!("kit:{widget}"),
            *label,
            category,
            CatalogKind::Kit,
            kit_defaults(widget),
            keywords,
        ));
    }
    for (id, label, category, node, keywords) in core_entries() {
        out.push(CatalogEntry::new(
            format!("core:{id}"),
            label,
            category,
            CatalogKind::Core,
            serde_json::to_value(node).unwrap_or(Value::Null),
            keywords,
        ));
    }
    for kind in FxKind::ALL {
        let (category, label) = fx_meta(kind);
        out.push(CatalogEntry::new(
            format!("fx:{}", fx_id(kind)),
            label,
            category,
            CatalogKind::Fx,
            json!({ "kind": kind }),
            &["effect", "motion", "animate"],
        ));
    }
    for name in crate::icons::IconAtlas::builtin().names() {
        out.push(CatalogEntry::new(
            format!("icon:{name}"),
            name.replace('-', " "),
            "Icons",
            CatalogKind::Icon,
            json!({ "name": name, "size": 24 }),
            &["icon", "glyph"],
        ));
    }
    // Theme is not used to build metadata today, but keeping it in the
    // signature makes the theme-aware preview contract explicit.
    let _ = theme;
    out
}

fn text(id: &str, content: &str, size: f32) -> Node {
    Node::new(
        id,
        NodeKind::Text {
            content: content.to_string(),
            size,
            color: None,
            mono: false,
            wrap: false,
            weight: 400,
            family: None,
        },
    )
}

fn core_entries() -> Vec<(
    &'static str,
    &'static str,
    &'static str,
    Node,
    &'static [&'static str],
)> {
    let button = Node::new(
        "core-button",
        NodeKind::Button {
            label: "Button".to_string(),
            tone: Tone::Neutral,
            disabled: false,
        },
    );
    let text_node = text("core-text", "Text", 14.0);
    let icon = Node::new(
        "core-icon",
        NodeKind::Icon {
            name: "sparkles".to_string(),
            size: 24.0,
            color: None,
        },
    );
    let rule = Node::new(
        "core-rule",
        NodeKind::Rule {
            thickness: 1.0,
            color: None,
        },
    );
    let spacer = Node::new("core-spacer", NodeKind::Spacer);
    let switch = Node::new(
        "core-switch",
        NodeKind::Switch {
            checked: true,
            label: Some("Switch".to_string()),
            tone: Tone::Neutral,
        },
    );
    let checkbox = Node::new(
        "core-checkbox",
        NodeKind::Checkbox {
            checked: true,
            label: Some("Checkbox".to_string()),
            tone: Tone::Neutral,
            disabled: false,
        },
    );
    let radio = Node::new(
        "core-radio",
        NodeKind::Radio {
            checked: true,
            label: Some("Radio".to_string()),
            tone: Tone::Neutral,
            disabled: false,
        },
    );
    let segmented = Node::new(
        "core-segmented",
        NodeKind::Segmented {
            active: 0,
            options: vec!["One".to_string(), "Two".to_string()],
        },
    );
    let tabs = Node::new(
        "core-tabs",
        NodeKind::Tabs {
            active: 0,
            items: vec![
                TabItem {
                    label: "One".to_string(),
                    child: text("core-tab-1", "Tab one", 13.0),
                },
                TabItem {
                    label: "Two".to_string(),
                    child: text("core-tab-2", "Tab two", 13.0),
                },
            ],
        },
    );
    let input = Node::new(
        "core-input",
        NodeKind::Input {
            value: String::new(),
            placeholder: "Type…".to_string(),
            tone: Tone::Neutral,
            keyboard: Default::default(),
            prefix_icon: None,
            clearable: false,
            error: None,
        },
    );
    let stat = Node::new(
        "core-stat",
        NodeKind::Stat(crate::components::stat::StatData {
            label: "Metric".to_string(),
            value: 42.0,
            ..Default::default()
        }),
    );
    let table = Node::new(
        "core-table",
        NodeKind::Table(crate::components::table::TableData {
            columns: vec![
                crate::components::table::TableColumn::new("a", "Name"),
                crate::components::table::TableColumn::new("b", "Value"),
            ],
            rows: vec![
                crate::components::table::TableRow::new("r1", vec!["Alpha".into(), "12".into()]),
                crate::components::table::TableRow::new("r2", vec!["Beta".into(), "34".into()]),
            ],
            ..Default::default()
        }),
    );
    let list = Node::new(
        "core-list",
        NodeKind::ListView(ListViewData {
            items: vec![
                ListItem {
                    id: "i1".to_string(),
                    height: None,
                    child: text("core-list-1", "First row", 13.0),
                },
                ListItem {
                    id: "i2".to_string(),
                    height: None,
                    child: text("core-list-2", "Second row", 13.0),
                },
            ],
            estimated_height: 40.0,
            spacing: 4.0,
            overscan: 1.0,
            style: None,
        }),
    );
    let image = Node::new(
        "core-image",
        NodeKind::Image {
            src: String::new(),
            fit: Default::default(),
            radius: [8.0; 4],
            tint: None,
            placeholder: None,
            alt: String::new(),
        },
    );
    let theme_toggle = Node::new("core-theme-toggle", NodeKind::ThemeToggle { size: 24.0 });
    let surface = Node::new(
        "core-surface",
        NodeKind::Surface {
            style: BoxStyle::card(10.0),
            interactive: false,
            child: Some(Box::new(text("core-surface-text", "Surface", 13.0))),
        },
    );
    let stack = Node::new(
        "core-stack",
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: None,
            children: vec![
                Node::new(
                    "core-stack-bg",
                    NodeKind::Surface {
                        style: BoxStyle::flat(crate::theme::Theme::light().surface_2),
                        interactive: false,
                        child: None,
                    },
                )
                .with_size(SizeSpec::Fill(1.0), SizeSpec::Fill(1.0)),
                text("core-stack-label", "Stack", 13.0),
            ],
        },
    );

    vec![
        ("button", "Button", "Controls", button, &["action", "cta"]),
        ("text", "Text", "Typography", text_node, &["label", "copy"]),
        ("icon", "Icon", "Icons", icon, &["glyph", "symbol"]),
        ("rule", "Rule", "Layout", rule, &["divider", "line"]),
        ("spacer", "Spacer", "Layout", spacer, &["gap", "space"]),
        ("switch", "Switch", "Controls", switch, &["toggle"]),
        ("checkbox", "Checkbox", "Controls", checkbox, &["check"]),
        ("radio", "Radio", "Controls", radio, &["option"]),
        (
            "segmented",
            "Segmented",
            "Controls",
            segmented,
            &["tabs", "group"],
        ),
        ("tabs", "Tabs", "Navigation", tabs, &["pages"]),
        ("input", "Input", "Controls", input, &["field", "text"]),
        ("stat", "Stat", "Data", stat, &["metric", "kpi"]),
        ("table", "Table", "Data", table, &["grid", "rows"]),
        ("list", "List", "Data", list, &["rows", "scroll"]),
        ("image", "Image", "Data", image, &["picture", "media"]),
        (
            "theme_toggle",
            "Theme toggle",
            "Controls",
            theme_toggle,
            &["dark", "light"],
        ),
        ("surface", "Surface", "Layout", surface, &["panel", "card"]),
        ("stack", "Stack", "Layout", stack, &["layers", "overlay"]),
    ]
}

pub fn fx_id(kind: FxKind) -> &'static str {
    match kind {
        FxKind::Enter => "enter",
        FxKind::Fade => "fade",
        FxKind::Slide => "slide",
        FxKind::ScalePop => "scale_pop",
        FxKind::Shake => "shake",
        FxKind::NumberRoll => "number_roll",
        FxKind::Shared => "shared",
        FxKind::Shimmer => "shimmer",
        FxKind::TouchRipple => "touch_ripple",
        FxKind::BorderBeam => "border_beam",
        FxKind::CursorGlow => "cursor_glow",
        FxKind::Aurora => "aurora",
        FxKind::PulseRing => "pulse_ring",
        FxKind::VoiceOrb => "voice_orb",
        FxKind::BackdropBlur => "backdrop_blur",
        FxKind::TextShimmer => "text_shimmer",
        FxKind::TextScramble => "text_scramble",
        FxKind::Typewriter => "typewriter",
        FxKind::Confetti => "confetti",
        FxKind::SparkBurst => "spark_burst",
        FxKind::CaretBlink => "caret_blink",
        FxKind::Float => "float",
        FxKind::Breathe => "breathe",
        FxKind::DrawIn => "draw_in",
        FxKind::Marquee => "marquee",
        FxKind::Parallax => "parallax",
        FxKind::HoverLift => "hover_lift",
        FxKind::PressCompress => "press_compress",
    }
}

pub fn fx_kind(id: &str) -> Option<FxKind> {
    FxKind::ALL.iter().copied().find(|kind| fx_id(*kind) == id)
}

/// Default spec for an `fx:<id>` catalog entry (effects are applied to the
/// selected node, never inserted as layout children).
pub fn fx_spec(entry_id: &str) -> Option<FxSpec> {
    let id = entry_id.strip_prefix("fx:").unwrap_or(entry_id);
    let kind = fx_kind(id)?;
    Some(FxSpec {
        kind,
        active: true,
        ..Default::default()
    })
}

pub fn fx_meta(kind: FxKind) -> (&'static str, &'static str) {
    match kind {
        FxKind::Enter
        | FxKind::Fade
        | FxKind::Slide
        | FxKind::ScalePop
        | FxKind::Shake
        | FxKind::NumberRoll
        | FxKind::Shared => ("Motion", "Motion"),
        FxKind::Confetti | FxKind::SparkBurst | FxKind::TouchRipple => ("Bursts", "Burst"),
        FxKind::CaretBlink
        | FxKind::Float
        | FxKind::Breathe
        | FxKind::DrawIn
        | FxKind::Marquee
        | FxKind::Parallax
        | FxKind::HoverLift
        | FxKind::PressCompress => ("Interaction", "Interaction"),
        _ => ("Surface", "Surface"),
    }
}

pub fn find(entry_id: &str) -> Option<CatalogEntry> {
    entries(ThemeMode::Light)
        .into_iter()
        .find(|entry| entry.id == entry_id)
}

/// Build the node behind an instance source. Kit children are prefixed by the
/// caller (`project::build_instance`) so duplicate ids cannot collide.
pub fn build_source(source: &InstanceSource, theme: ThemeMode) -> Result<Node, String> {
    match source {
        InstanceSource::Kit { widget, props } => crate::kit::build(widget, props, theme)
            .map(|out| out.node)
            .map_err(|e| format!("{}: {}", e.code, e.message)),
        InstanceSource::Node { node } => Ok(node.clone()),
        InstanceSource::Icon {
            name,
            size,
            tone,
            color,
        } => {
            if !crate::icons::IconAtlas::builtin()
                .names()
                .any(|n| n == name.as_str())
            {
                return Err(format!("unknown icon '{name}'"));
            }
            let _ = tone;
            Ok(Node::new(
                format!("icon_{name}"),
                NodeKind::Icon {
                    name: name.clone(),
                    size: (*size).max(8.0),
                    color: *color,
                },
            ))
        }
    }
}

pub fn entry_source(entry: &CatalogEntry) -> Result<InstanceSource, String> {
    match entry.kind {
        CatalogKind::Kit => Ok(InstanceSource::Kit {
            widget: entry.id.trim_start_matches("kit:").to_string(),
            props: entry.defaults.clone(),
        }),
        CatalogKind::Core => {
            let node: Node = serde_json::from_value(entry.defaults.clone())
                .map_err(|e| format!("build core '{}': {e}", entry.id))?;
            Ok(InstanceSource::Node { node })
        }
        CatalogKind::Icon => Ok(InstanceSource::Icon {
            name: entry
                .defaults
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("sparkles")
                .to_string(),
            size: 24.0,
            tone: Tone::Neutral,
            color: None,
        }),
        CatalogKind::Fx => Err("effects are applied, not inserted".to_string()),
    }
}

pub fn preview_node(entry: &CatalogEntry, theme: ThemeMode) -> Node {
    if entry.kind == CatalogKind::Fx {
        let kind = fx_kind(entry.id.trim_start_matches("fx:"))
            .or_else(|| {
                entry
                    .defaults
                    .get("kind")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
            })
            .unwrap_or(FxKind::BorderBeam);
        let mut card = crate::kit::build(
            "card",
            &json!({ "id": "fx-preview", "title": entry.label, "body": [] }),
            theme,
        )
        .map(|out| out.node)
        .unwrap_or_else(|_| {
            Node::new(
                "fx-preview",
                NodeKind::Surface {
                    style: BoxStyle::card(10.0),
                    interactive: false,
                    child: Some(Box::new(text("fx-preview-text", &entry.label, 13.0))),
                },
            )
        });
        card.fx = vec![FxSpec {
            kind,
            active: true,
            ..Default::default()
        }];
        return card;
    }
    entry_source(entry)
        .and_then(|source| build_source(&source, theme))
        .unwrap_or_else(|_| {
            Node::new(
                "preview",
                NodeKind::Surface {
                    style: BoxStyle::card(8.0),
                    interactive: false,
                    child: Some(Box::new(text("preview-text", &entry.label, 12.0))),
                },
            )
        })
}

/// Small representative preview used by the library tiles.
pub fn preview_scene_node(entry: &CatalogEntry, theme: ThemeMode) -> Node {
    let mut node = preview_node(entry, theme);
    node.width = SizeSpec::Fill(1.0);
    node.height = SizeSpec::Px(88.0);
    node
}

pub fn catalog_json() -> Value {
    json!({
        "version": 1,
        "count": entries(ThemeMode::Light).len(),
        "entries": entries(ThemeMode::Light)
            .into_iter()
            .map(|e| json!({
                "id": e.id,
                "label": e.label,
                "category": e.category,
                "kind": e.kind,
                "keywords": e.keywords,
            }))
            .collect::<Vec<_>>()
    })
}

pub fn default_container() -> Node {
    Node::new(
        "root",
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 8.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: None,
            children: Vec::new(),
        },
    )
}

pub fn card_preview_props() -> Value {
    json!({
        "id": "preview",
        "title": "Preview",
        "body": [],
        "padding": Insets::all(12.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_entry_builds_or_applies() {
        for entry in entries(ThemeMode::Light) {
            if entry.kind == CatalogKind::Fx {
                assert!(
                    fx_kind(entry.id.trim_start_matches("fx:")).is_some(),
                    "{}",
                    entry.id
                );
                continue;
            }
            let source = entry_source(&entry).unwrap_or_else(|e| panic!("{}: {e}", entry.id));
            let node = build_source(&source, ThemeMode::Light)
                .unwrap_or_else(|e| panic!("{}: {e}", entry.id));
            assert!(!node.id.is_empty(), "{}", entry.id);
            let _ = preview_node(&entry, ThemeMode::Dark);
        }
    }

    #[test]
    fn catalog_covers_every_fx_kind_and_icon() {
        let all = entries(ThemeMode::Light);
        for kind in FxKind::ALL {
            assert!(all.iter().any(|e| e.id == format!("fx:{}", fx_id(kind))));
        }
        for name in crate::icons::IconAtlas::builtin().names() {
            assert!(all.iter().any(|e| e.id == format!("icon:{name}")));
        }
    }

    #[test]
    fn search_matches_name_category_and_keywords() {
        let entry = find("kit:card").unwrap();
        assert!(entry.matches("card"));
        assert!(entry.matches("layout"));
        assert!(entry.matches("panel"));
        assert!(!entry.matches("zzz"));
    }
}
