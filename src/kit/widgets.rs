//! Pure-Rust builders for every `sofuu.uiKit` widget.
//!
//! Each builder returns a [`KitOutput`] containing the scene subtree and the
//! child ids that need a JS callback. No layout, token, or composition logic
//! lives in the JS execution layer.

use serde_json::Value;

use crate::draw::with_alpha;
use crate::fx::{FxKind, FxSpec};
use crate::images::ImageFit;
use crate::ir::{
    Align, Axis, BoxStyle, Insets, Node, NodeKind, ProgressData, ProgressVariant, RangeSliderData,
    SelectOption, SizeSpec, SliderData, StackAlign,
};
use crate::kit::props::{finite_or, Props};
use crate::kit::style;
use crate::kit::{KitError, KitEvent, KitHandle, KitOutput, KitResult};
use crate::theme::{ThemeMode, Tone};

// ── Shared node helpers ────────────────────────────────────────────────────

fn require_id(p: &Props) -> KitResult<String> {
    let id = p.string("id");
    if id.trim().is_empty() {
        Err(KitError::id())
    } else {
        Ok(id)
    }
}

fn tone_from_str(name: &str) -> Tone {
    match name {
        "info" => Tone::Info,
        "ok" => Tone::Ok,
        "warn" => Tone::Warn,
        "danger" => Tone::Danger,
        _ => Tone::Neutral,
    }
}

fn text_node(
    id: impl Into<String>,
    content: impl Into<String>,
    size: f32,
    color: Option<u32>,
    wrap: bool,
    width: SizeSpec,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Text {
            content: content.into(),
            size: finite_or(size, 13.0).max(1.0),
            color,
            mono: false,
            wrap,
            weight: 400,
            family: None,
        },
    );
    n.width = width;
    n
}

fn icon_node(
    id: impl Into<String>,
    name: impl Into<String>,
    size: f32,
    color: Option<u32>,
) -> Node {
    let s = finite_or(size, 18.0).max(1.0);
    let mut n = Node::new(
        id,
        NodeKind::Icon {
            name: name.into(),
            size: s,
            color,
        },
    );
    n.width = SizeSpec::Px(s);
    n.height = SizeSpec::Px(s);
    n
}

#[allow(clippy::too_many_arguments)]
fn row_node(
    id: impl Into<String>,
    children: Vec<Node>,
    gap: f32,
    align: Align,
    style: Option<BoxStyle>,
    width: SizeSpec,
    height: SizeSpec,
    padding: Insets,
    fold_width: Option<f32>,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Row,
            align,
            gap: finite_or(gap, 0.0).max(0.0),
            fold_width,
            scrollable: false,
            interactive: false,
            style,
            children,
        },
    );
    n.width = width;
    n.height = height;
    n.padding = padding;
    n
}

#[allow(clippy::too_many_arguments)]
fn col_node(
    id: impl Into<String>,
    children: Vec<Node>,
    gap: f32,
    align: Align,
    style: Option<BoxStyle>,
    width: SizeSpec,
    height: SizeSpec,
    padding: Insets,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align,
            gap: finite_or(gap, 0.0).max(0.0),
            fold_width: None,
            scrollable: false,
            interactive: false,
            style,
            children,
        },
    );
    n.width = width;
    n.height = height;
    n.padding = padding;
    n
}

#[allow(clippy::too_many_arguments)]
fn stack_node(
    id: impl Into<String>,
    children: Vec<Node>,
    align: StackAlign,
    gap: f32,
    style: Option<BoxStyle>,
    width: SizeSpec,
    height: SizeSpec,
    padding: Insets,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Stack {
            align,
            gap: finite_or(gap, 0.0).max(0.0),
            style,
            children,
        },
    );
    n.width = width;
    n.height = height;
    n.padding = padding;
    n
}

fn pressable_node(id: impl Into<String>, child: Node, disabled: bool, hit_slop: f32) -> Node {
    Node::new(
        id,
        NodeKind::Pressable {
            hit_slop: finite_or(hit_slop, 0.0).max(0.0),
            disabled,
            child: Some(Box::new(child)),
        },
    )
}

// Legacy flat-widget helpers. The live dispatch table uses the split
// `kit::{feedback,navigation,overlays}` modules; keep these until R3 removes
// the duplicate catalog entries.
#[allow(dead_code)]
fn overlay_node(
    id: impl Into<String>,
    child: Node,
    scrim: Option<u32>,
    dismissable: bool,
    align: StackAlign,
) -> Node {
    Node::new(
        id,
        NodeKind::Overlay {
            scrim,
            dismissable,
            align,
            style: None,
            child: Some(Box::new(child)),
        },
    )
}

/// A `body` prop that may be a single node or an array of nodes.
fn body_node(p: &Props, key: &str, id: &str, gap: f32) -> KitResult<Option<Node>> {
    body_from_value(p.get(key), id, gap)
}

fn body_from_value(v: Option<&Value>, id: &str, gap: f32) -> KitResult<Option<Node>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => {
            let children: Vec<Node> = items
                .iter()
                .filter(|v| !v.is_null())
                .map(|v| {
                    serde_json::from_value(v.clone())
                        .map_err(|e| KitError::props(format!("{id}: {e}")))
                })
                .collect::<KitResult<_>>()?;
            if children.is_empty() {
                Ok(None)
            } else {
                Ok(Some(col_node(
                    id,
                    children,
                    gap,
                    Align::Stretch,
                    None,
                    SizeSpec::Fill(1.0),
                    SizeSpec::Auto,
                    Insets::ZERO,
                )))
            }
        }
        Some(v) => serde_json::from_value(v.clone())
            .map(Some)
            .map_err(|e| KitError::props(format!("{id}: {e}"))),
    }
}

fn label(
    id: impl Into<String>,
    text: impl Into<String>,
    size: f32,
    color: Option<u32>,
    wrap: bool,
) -> Node {
    text_node(id, text, size, color, wrap, SizeSpec::Fill(1.0))
}

fn panel(
    id: impl Into<String>,
    children: Vec<Node>,
    style: BoxStyle,
    align: StackAlign,
    padding: Insets,
    width: SizeSpec,
    height: SizeSpec,
) -> Node {
    stack_node(
        id,
        children,
        align,
        0.0,
        Some(style),
        width,
        height,
        padding,
    )
}

fn column_panel(
    id: impl Into<String>,
    children: Vec<Node>,
    style: BoxStyle,
    padding: f32,
    gap: f32,
) -> Node {
    col_node(
        id,
        children,
        gap,
        Align::Stretch,
        Some(style),
        SizeSpec::Auto,
        SizeSpec::Auto,
        Insets::all(padding),
    )
}

fn card_style(p: &Props, fallback: BoxStyle) -> BoxStyle {
    p.style(fallback)
}

// ── Widgets ────────────────────────────────────────────────────────────────

fn card(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let pad = p.f32_or("padding", 14.0);
    let panel_gap = p.f32_or("gap", 10.0);
    let body_gap = p.f32("gap").unwrap_or(8.0);
    let mut kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        let mut head = vec![label(
            format!("{id}_title"),
            title,
            p.f32_or("titleSize", 14.0),
            None,
            false,
        )];
        if let Some(action) = p.node("action")? {
            head.push(action);
        }
        kids.push(row_node(
            format!("{id}_head"),
            head,
            8.0,
            Align::Center,
            None,
            SizeSpec::Fill(1.0),
            SizeSpec::Px(22.0),
            Insets::ZERO,
            Some(0.0),
        ));
    }
    if let Some(body) = body_node(p, "body", &format!("{id}_body"), body_gap)? {
        kids.push(body);
    }
    let style = card_style(
        p,
        BoxStyle {
            shadow_blur: 16.0,
            ..BoxStyle::default()
        },
    );
    let mut node = column_panel(id, kids, style, pad, panel_gap);
    node.width = p.size("width", "w");
    node.height = p.size("height", "h");
    Ok(KitOutput::new(node))
}

fn list_tile(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let leading = if let Some(n) = p.node("leading")? {
        Some(n)
    } else {
        p.str("icon")
            .filter(|s| !s.is_empty())
            .map(|icon| icon_node(format!("{id}_icon"), icon, 20.0, p.color("iconColor")))
    };
    let mut lines = vec![label(
        format!("{id}_title"),
        p.string("title"),
        p.f32_or("titleSize", 13.5),
        None,
        false,
    )];
    if let Some(sub) = p.str("subtitle").filter(|s| !s.is_empty()) {
        lines.push(label(
            format!("{id}_sub"),
            sub,
            p.f32_or("subtitleSize", 11.5),
            None,
            false,
        ));
    }
    let trailing = if let Some(n) = p.node("trailing")? {
        Some(n)
    } else if p.bool_or("chevron", true) {
        Some(icon_node(format!("{id}_chev"), "chevron-right", 16.0, None))
    } else {
        None
    };
    let mut row_kids = Vec::new();
    if let Some(l) = leading {
        row_kids.push(l);
    }
    row_kids.push(col_node(
        format!("{id}_text"),
        lines,
        2.0,
        Align::Stretch,
        None,
        SizeSpec::Fill(1.0),
        SizeSpec::Auto,
        Insets::ZERO,
    ));
    if let Some(t) = trailing {
        row_kids.push(t);
    }
    let tile = row_node(
        format!("{id}_row"),
        row_kids,
        10.0,
        Align::Center,
        None,
        SizeSpec::Fill(1.0),
        SizeSpec::Auto,
        Insets::all(p.f32_or("padding", 10.0)),
        Some(0.0),
    );
    let mut n = pressable_node(id.clone(), tile, p.bool_or("disabled", false), 0.0);
    n.width = p.size("width", "w");
    if matches!(n.width, SizeSpec::Auto) {
        n.width = SizeSpec::Fill(1.0);
    }
    n.min_height = style::TOUCH;
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Click)],
    ))
}

#[allow(dead_code)]
fn badge(p: &Props, theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let name = p.str("tone").unwrap_or("neutral");
    let bg = p.color("bg").unwrap_or_else(|| style::tone(name, 40));
    let fg = p
        .color("color")
        .unwrap_or_else(|| style::ink(name, theme == ThemeMode::Dark));
    let label = text_node(
        format!("{id}_txt"),
        p.string("text"),
        p.f32_or("size", 10.5),
        Some(fg),
        false,
        SizeSpec::Auto,
    );
    let style = BoxStyle {
        bg: Some(bg),
        radius: p.radius([999.0; 4]),
        border: Some(0),
        border_width: 0.0,
        shadow_blur: 0.0,
        ..BoxStyle::default()
    };
    let node = panel(
        id,
        vec![label],
        style,
        StackAlign::Center,
        Insets::all(p.f32_or("padding", 6.0)),
        p.size("width", "w"),
        SizeSpec::Auto,
    );
    Ok(KitOutput::new(node))
}

fn chip(p: &Props, theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let selected = p.bool_or("selected", false);
    let name = p.str("tone").unwrap_or("accent");
    let bg = if selected {
        style::tone(name, 46)
    } else {
        style::tone("neutral", 24)
    };
    let fg = if selected {
        Some(style::ink(name, theme == ThemeMode::Dark))
    } else {
        None
    };
    let inner = text_node(
        format!("{id}_txt"),
        p.string("text"),
        12.0,
        fg,
        false,
        SizeSpec::Auto,
    );
    let style = BoxStyle {
        bg: Some(bg),
        radius: [999.0; 4],
        border: Some(style::tone(name, if selected { 150 } else { 60 })),
        border_width: 1.0,
        shadow_blur: 0.0,
        ..BoxStyle::default()
    };
    let body = panel(
        format!("{id}_bg"),
        vec![inner],
        style,
        StackAlign::Center,
        Insets::all(p.f32_or("padding", 9.0)),
        SizeSpec::Auto,
        SizeSpec::Auto,
    );
    let mut n = pressable_node(id.clone(), body, false, 0.0);
    n.min_height = style::TOUCH;
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Click)],
    ))
}

fn avatar(p: &Props, theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let size = p.f32_or("size", 36.0).max(1.0);
    if let Some(src) = p.str("src").filter(|s| !s.is_empty()) {
        let mut n = Node::new(
            id,
            NodeKind::Image {
                src: src.to_string(),
                fit: ImageFit::Cover,
                radius: [size * 0.5; 4],
                tint: None,
                placeholder: None,
                alt: p.string("alt"),
            },
        );
        n.width = SizeSpec::Px(size);
        n.height = SizeSpec::Px(size);
        return Ok(KitOutput::new(n));
    }
    let seed = p.str("name").or_else(|| p.str("initials")).unwrap_or("?");
    let initials: String = seed
        .trim()
        .chars()
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let names = ["accent", "violet", "ok", "warn", "info", "danger"];
    let mut hash: u32 = 0;
    for b in seed.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(b as u32);
    }
    let name = p
        .str("tone")
        .unwrap_or_else(|| names[(hash as usize) % names.len()]);
    let bg = style::deep(name);
    let label = text_node(
        format!("{id}_init"),
        initials,
        size * 0.36,
        Some(crate::kit::tokens::Tokens::for_mode(theme).on_tone()),
        false,
        SizeSpec::Auto,
    );
    let style = BoxStyle {
        bg: Some(bg),
        radius: [size * 0.5; 4],
        border: Some(0),
        border_width: 0.0,
        shadow_blur: 0.0,
        ..BoxStyle::default()
    };
    let node = panel(
        id,
        vec![label],
        style,
        StackAlign::Center,
        Insets::ZERO,
        SizeSpec::Px(size),
        SizeSpec::Px(size),
    );
    Ok(KitOutput::new(node))
}

#[allow(dead_code)]
fn dialog(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let actions = p.array("actions");
    let mut acts = Vec::new();
    let mut handles = Vec::new();
    for (i, a) in actions.iter().enumerate() {
        let label = a.get("label").and_then(Value::as_str).unwrap_or("");
        let tone = a.get("tone").and_then(Value::as_str).unwrap_or("neutral");
        let mut btn = Node::new(
            format!("{id}_act{i}"),
            NodeKind::Button {
                label: label.to_string(),
                tone: tone_from_str(tone),
                disabled: a.get("disabled").and_then(Value::as_bool).unwrap_or(false),
            },
        );
        if let Some(w) = a.get("width") {
            btn.width = crate::kit::props::size_spec(w);
        }
        acts.push(btn);
        handles.push(KitHandle::indexed(
            format!("{id}_act{i}"),
            KitEvent::Click,
            i,
        ));
    }
    let mut card_kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        card_kids.push(label(format!("{id}_title"), title, 16.0, None, false));
    }
    if let Some(body) = body_node(p, "body", &format!("{id}_body"), 10.0)? {
        card_kids.push(body);
    }
    if !acts.is_empty() {
        card_kids.push(row_node(
            format!("{id}_acts"),
            acts,
            8.0,
            Align::End,
            None,
            SizeSpec::Fill(1.0),
            SizeSpec::Auto,
            Insets::ZERO,
            Some(0.0),
        ));
    }
    let style = card_style(
        p,
        BoxStyle {
            radius: [16.0; 4],
            border_width: 1.0,
            shadow_blur: 36.0,
            shadow_offset_y: 14.0,
            ..BoxStyle::default()
        },
    );
    let mut card = column_panel(format!("{id}_card"), card_kids, style, 18.0, 12.0);
    card.width = p.size("width", "w");
    if matches!(card.width, SizeSpec::Auto) {
        card.width = SizeSpec::Px(340.0);
    }
    let mut n = overlay_node(
        id.clone(),
        card,
        p.color("scrim").or(Some(0x9900_0000)),
        p.bool_or("dismissable", true),
        StackAlign::Center,
    );
    n.visible = p.bool_or("visible", true);
    handles.push(KitHandle::new(id, KitEvent::Dismiss));
    Ok(KitOutput::with_handles(n, handles))
}

#[allow(dead_code)]
fn toast(p: &Props, theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let name = p.str("tone").unwrap_or("neutral");
    let fg = p
        .color("color")
        .unwrap_or_else(|| crate::kit::tokens::Tokens::for_mode(theme).on_tone());
    let bg = p
        .color("bg")
        .unwrap_or_else(|| with_alpha(style::deep(name), 245));
    let label = text_node(
        format!("{id}_txt"),
        p.string("text"),
        12.5,
        Some(fg),
        false,
        SizeSpec::Auto,
    );
    let style = BoxStyle {
        bg: Some(bg),
        radius: [12.0; 4],
        border: Some(0),
        border_width: 0.0,
        shadow_blur: 22.0,
        shadow_offset_y: 8.0,
        ..BoxStyle::default()
    };
    let card = panel(
        format!("{id}_card"),
        vec![label],
        style,
        StackAlign::Center,
        Insets::all(12.0),
        p.size("width", "w"),
        SizeSpec::Auto,
    );
    let mut n = overlay_node(id, card, Some(0), false, StackAlign::BottomLeft);
    n.visible = p.bool_or("visible", true);
    Ok(KitOutput::new(n))
}

#[allow(dead_code)]
fn sheet(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = vec![stack_node(
        format!("{id}_grab"),
        Vec::new(),
        StackAlign::Center,
        0.0,
        Some(BoxStyle {
            bg: Some(style::tone("neutral", 120)),
            radius: [2.0; 4],
            border_width: 0.0,
            shadow_blur: 0.0,
            ..BoxStyle::default()
        }),
        SizeSpec::Px(36.0),
        SizeSpec::Px(4.0),
        Insets::ZERO,
    )];
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(label(format!("{id}_title"), title, 16.0, None, false));
    }
    if let Some(body) = body_node(p, "body", &format!("{id}_body"), 10.0)? {
        kids.push(body);
    }
    let style = card_style(
        p,
        BoxStyle {
            radius: [18.0, 18.0, 0.0, 0.0],
            border_width: 1.0,
            shadow_blur: 30.0,
            shadow_offset_y: -6.0,
            ..BoxStyle::default()
        },
    );
    let mut card = column_panel(format!("{id}_card"), kids, style, 16.0, 10.0);
    card.width = p.size("width", "w");
    let mut n = overlay_node(
        id.clone(),
        card,
        p.color("scrim").or(Some(0x9900_0000)),
        p.bool_or("dismissable", true),
        StackAlign::Bottom,
    );
    n.visible = p.bool_or("visible", true);
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Dismiss)],
    ))
}

fn accordion(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let items = p.array("items");
    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let item_id = format!("{id}_item{i}");
        let title = it.get("title").and_then(Value::as_str).unwrap_or("");
        let open = it.get("open").and_then(Value::as_bool).unwrap_or(false);
        let chev = icon_node(
            format!("{id}_chev{i}"),
            if open { "chevron-up" } else { "chevron-down" },
            16.0,
            None,
        );
        let head_row = row_node(
            format!("{id}_hrow{i}"),
            vec![
                label(format!("{id}_htitle{i}"), title, 13.5, None, false),
                chev,
            ],
            8.0,
            Align::Center,
            None,
            SizeSpec::Fill(1.0),
            SizeSpec::Auto,
            Insets::ZERO,
            Some(0.0),
        );
        let mut head = pressable_node(format!("{id}_head{i}"), head_row, false, 0.0);
        head.min_height = style::TOUCH;
        head.width = SizeSpec::Fill(1.0);
        let body =
            body_from_value(it.get("body"), &format!("{id}_body{i}"), 8.0)?.unwrap_or_else(|| {
                col_node(
                    format!("{id}_body{i}"),
                    Vec::new(),
                    8.0,
                    Align::Stretch,
                    None,
                    SizeSpec::Fill(1.0),
                    SizeSpec::Auto,
                    Insets::ZERO,
                )
            });
        let mut disc = Node::new(
            item_id.clone(),
            NodeKind::Disclosure {
                open,
                header: Box::new(head),
                body: Box::new(body),
            },
        );
        disc.width = SizeSpec::Fill(1.0);
        rows.push(disc);
        handles.push(KitHandle::indexed(item_id, KitEvent::Change, i));
    }
    let node = col_node(
        id,
        rows,
        p.f32_or("gap", 10.0),
        Align::Stretch,
        None,
        SizeSpec::Fill(1.0),
        SizeSpec::Auto,
        Insets::ZERO,
    );
    Ok(KitOutput::with_handles(node, handles))
}

#[allow(dead_code)]
fn bottom_nav(p: &Props, theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let items = p.array("items");
    let active = p.f32_or("active", 0.0).max(0.0) as usize;
    let active_tone = p.str("activeTone").unwrap_or("accent");
    let inactive = p.color("inactiveColor");
    let mut cells = Vec::new();
    let mut handles = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let on = i == active;
        let col = if on {
            Some(style::ink(active_tone, theme == ThemeMode::Dark))
        } else {
            inactive
        };
        let icon = icon_node(
            format!("{id}_tabicon{i}"),
            it.get("icon").and_then(Value::as_str).unwrap_or("circle"),
            20.0,
            col,
        );
        let label = text_node(
            format!("{id}_tablabel{i}"),
            it.get("label").and_then(Value::as_str).unwrap_or(""),
            10.5,
            col,
            false,
            SizeSpec::Auto,
        );
        let cell_style = if on {
            Some(BoxStyle {
                bg: Some(style::tone(active_tone, 34)),
                radius: [10.0; 4],
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            })
        } else {
            None
        };
        let body = col_node(
            format!("{id}_tabcol{i}"),
            vec![icon, label],
            3.0,
            Align::Center,
            cell_style,
            SizeSpec::Fill(1.0),
            SizeSpec::Auto,
            Insets {
                top: 3.0,
                right: 4.0,
                bottom: 3.0,
                left: 4.0,
            },
        );
        let mut cell = pressable_node(format!("{id}_tab{i}"), body, false, 0.0);
        cell.min_height = style::TOUCH;
        cell.width = SizeSpec::Fill(1.0);
        cells.push(cell);
        handles.push(KitHandle::indexed(
            format!("{id}_tab{i}"),
            KitEvent::Select,
            i,
        ));
    }
    let style = BoxStyle {
        bg: p.color("bg"),
        border: p.color("border"),
        border_width: if p.color("border").is_some() {
            1.0
        } else {
            0.0
        },
        radius: p.radius([0.0; 4]),
        shadow_blur: 0.0,
        ..BoxStyle::default()
    };
    let node = row_node(
        id,
        cells,
        0.0,
        Align::Center,
        Some(style),
        SizeSpec::Fill(1.0),
        SizeSpec::Px(p.f32_or("height", 56.0)),
        Insets {
            top: 4.0,
            right: 8.0,
            bottom: 4.0,
            left: 8.0,
        },
        Some(0.0),
    );
    Ok(KitOutput::with_handles(node, handles))
}

#[allow(dead_code)]
fn sidebar(p: &Props, theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let items = p.array("items");
    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let active = it.get("active").and_then(Value::as_bool).unwrap_or(false);
        let mut row_kids = Vec::new();
        if let Some(icon) = it.get("icon").and_then(Value::as_str) {
            row_kids.push(icon_node(
                format!("{id}_icon{i}"),
                icon,
                16.0,
                if active {
                    Some(style::ink("accent", theme == ThemeMode::Dark))
                } else {
                    p.color("iconColor")
                },
            ));
        }
        row_kids.push(text_node(
            format!("{id}_label{i}"),
            it.get("label").and_then(Value::as_str).unwrap_or(""),
            12.5,
            if active {
                Some(style::ink("accent", theme == ThemeMode::Dark))
            } else {
                None
            },
            false,
            SizeSpec::Fill(1.0),
        ));
        if let Some(badge) = it.get("badge") {
            if let Ok(node) = serde_json::from_value::<Node>(badge.clone()) {
                row_kids.push(node);
            }
        }
        let cell_style = if active {
            Some(BoxStyle {
                bg: Some(style::tone("accent", 30)),
                radius: [9.0; 4],
                border_width: 0.0,
                shadow_blur: 0.0,
                ..BoxStyle::default()
            })
        } else {
            None
        };
        let body = row_node(
            format!("{id}_row{i}"),
            row_kids,
            9.0,
            Align::Center,
            cell_style,
            SizeSpec::Fill(1.0),
            SizeSpec::Auto,
            Insets {
                top: 8.0,
                right: 10.0,
                bottom: 8.0,
                left: 10.0,
            },
            Some(0.0),
        );
        let mut cell = pressable_node(format!("{id}_item{i}"), body, false, 0.0);
        cell.min_height = style::TOUCH;
        cell.width = SizeSpec::Fill(1.0);
        rows.push(cell);
        handles.push(KitHandle::indexed(
            format!("{id}_item{i}"),
            KitEvent::Select,
            i,
        ));
    }
    let style = BoxStyle {
        bg: p.color("bg"),
        border: p.color("border"),
        border_width: if p.color("border").is_some() {
            1.0
        } else {
            0.0
        },
        radius: p.radius([0.0; 4]),
        shadow_blur: 0.0,
        ..BoxStyle::default()
    };
    let node = col_node(
        id,
        rows,
        2.0,
        Align::Stretch,
        Some(style),
        p.size("width", "w"),
        SizeSpec::Auto,
        Insets {
            top: 10.0,
            right: 8.0,
            bottom: 10.0,
            left: 8.0,
        },
    );
    Ok(KitOutput::with_handles(node, handles))
}

fn app_bar(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    let mut handles = Vec::new();
    if let Some(leading) = p.node("leading")? {
        kids.push(leading);
    } else if p.bool_or("back", false) {
        let icon = icon_node(format!("{id}_backicon"), "chevron-left", 20.0, None);
        let mut back = pressable_node(format!("{id}_back"), icon, false, 8.0);
        back.width = SizeSpec::Px(style::TOUCH);
        back.height = SizeSpec::Px(style::TOUCH);
        kids.push(back);
        handles.push(KitHandle::new(format!("{id}_back"), KitEvent::Back));
    }
    kids.push(label(
        format!("{id}_title"),
        p.string("title"),
        p.f32_or("titleSize", 16.0),
        None,
        false,
    ));
    let actions = p.children("actions")?;
    if !actions.is_empty() {
        kids.push(row_node(
            format!("{id}_acts"),
            actions,
            4.0,
            Align::Center,
            None,
            SizeSpec::Auto,
            SizeSpec::Auto,
            Insets::ZERO,
            Some(0.0),
        ));
    }
    let style = BoxStyle {
        bg: p.color("bg"),
        border: p.color("border"),
        border_width: if p.color("border").is_some() {
            1.0
        } else {
            0.0
        },
        radius: p.radius([0.0; 4]),
        shadow_blur: p.f32_or("shadowBlur", 0.0),
        ..BoxStyle::default()
    };
    let node = row_node(
        id,
        kids,
        10.0,
        Align::Center,
        Some(style),
        SizeSpec::Fill(1.0),
        SizeSpec::Px(p.f32_or("height", 52.0)),
        Insets {
            top: 6.0,
            right: 12.0,
            bottom: 6.0,
            left: 12.0,
        },
        Some(0.0),
    );
    Ok(KitOutput::with_handles(node, handles))
}

fn checkbox(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut n = Node::new(
        id.clone(),
        NodeKind::Checkbox {
            checked: p.bool_or("checked", false),
            label: p.str("label").map(str::to_string),
            tone: tone_from_str(p.str("tone").unwrap_or("accent")),
            disabled: p.bool_or("disabled", false),
        },
    );
    n.width = p.size("width", "w");
    if matches!(n.width, SizeSpec::Auto) {
        n.width = SizeSpec::Fill(1.0);
    }
    n.min_height = style::TOUCH;
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Change)],
    ))
}

fn radio(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut n = Node::new(
        id.clone(),
        NodeKind::Radio {
            checked: p.bool_or("checked", false),
            label: p.str("label").map(str::to_string),
            tone: tone_from_str(p.str("tone").unwrap_or("accent")),
            disabled: p.bool_or("disabled", false),
        },
    );
    n.width = p.size("width", "w");
    if matches!(n.width, SizeSpec::Auto) {
        n.width = SizeSpec::Fill(1.0);
    }
    n.min_height = style::TOUCH;
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Change)],
    ))
}

fn slider(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let data = SliderData {
        value: p.f32_or("value", 0.0),
        min: p.f32_or("min", 0.0),
        max: p.f32_or("max", 1.0),
        step: p.f32_or("step", 0.0),
        tone: tone_from_str(p.str("tone").unwrap_or("neutral")),
        label: p.str("label").map(str::to_string),
        show_value: p.bool_or("showValue", true),
    };
    let mut n = Node::new(id.clone(), NodeKind::Slider(data));
    n.width = p.size("width", "w");
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Change)],
    ))
}

fn range_slider(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let high = p
        .f32("high")
        .or_else(|| p.f32("value"))
        .unwrap_or_else(|| p.f32_or("max", 1.0));
    let data = RangeSliderData {
        low: p.f32_or("low", 0.0),
        high,
        min: p.f32_or("min", 0.0),
        max: p.f32_or("max", 1.0),
        step: p.f32_or("step", 0.0),
        tone: tone_from_str(p.str("tone").unwrap_or("neutral")),
        label: p.str("label").map(str::to_string),
        show_value: p.bool_or("showValue", true),
    };
    let mut n = Node::new(id.clone(), NodeKind::RangeSlider(data));
    n.width = p.size("width", "w");
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Change)],
    ))
}

fn progress(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut value = p.f32_or("value", 0.0);
    if value > 1.0 {
        value /= 100.0;
    }
    let data = ProgressData {
        value: finite_or(value, 0.0).clamp(0.0, 1.0),
        variant: if p.str("variant") == Some("circular") {
            ProgressVariant::Circular
        } else {
            ProgressVariant::Linear
        },
        tone: tone_from_str(p.str("tone").unwrap_or("neutral")),
        label: p.str("label").map(str::to_string),
        indeterminate: p.bool_or("indeterminate", false),
    };
    let mut n = Node::new(id, NodeKind::Progress(data));
    n.width = p.size("width", "w");
    n.height = p.size("height", "h");
    Ok(KitOutput::new(n))
}

fn spinner(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let size = p.f32_or("size", 24.0).max(1.0);
    let data = ProgressData {
        value: 0.0,
        variant: ProgressVariant::Circular,
        tone: tone_from_str(p.str("tone").unwrap_or("info")),
        label: None,
        indeterminate: true,
    };
    let mut n = Node::new(id, NodeKind::Progress(data));
    n.width = SizeSpec::Px(size);
    n.height = SizeSpec::Px(size);
    Ok(KitOutput::new(n))
}

fn select(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let options: Vec<SelectOption> = p
        .array("options")
        .iter()
        .map(|o| SelectOption {
            label: o
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            value: o.get("value").and_then(Value::as_str).map(str::to_string),
        })
        .collect();
    let selected = p.f32_or("active", 0.0).max(0.0) as usize;
    let mut n = Node::new(
        id.clone(),
        NodeKind::Select {
            options,
            selected,
            open: false,
            placeholder: p.string("placeholder"),
            tone: tone_from_str(p.str("tone").unwrap_or("neutral")),
        },
    );
    n.width = p.size("width", "w");
    if matches!(n.width, SizeSpec::Auto) {
        n.width = SizeSpec::Fill(1.0);
    }
    n.height = SizeSpec::Px(style::TOUCH);
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Select)],
    ))
}

#[allow(dead_code)]
fn skeleton(p: &Props, _theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let bg = p.color("bg").unwrap_or_else(|| style::tone("neutral", 34));
    let style = BoxStyle {
        bg: Some(bg),
        radius: p.radius([8.0; 4]),
        border: Some(0),
        border_width: 0.0,
        shadow_blur: 0.0,
        ..BoxStyle::default()
    };
    let mut n = stack_node(
        id,
        Vec::new(),
        StackAlign::TopLeft,
        0.0,
        Some(style),
        p.size("width", "w"),
        p.size("height", "h"),
        Insets::ZERO,
    );
    if matches!(n.width, SizeSpec::Auto) {
        n.width = SizeSpec::Fill(1.0);
    }
    if matches!(n.height, SizeSpec::Auto) {
        n.height = SizeSpec::Px(12.0);
    }
    let mut fx = FxSpec::new(FxKind::Shimmer);
    fx.speed = 1.1;
    fx.intensity = p.f32_or("intensity", 0.55);
    n.fx.push(fx);
    Ok(KitOutput::new(n))
}

fn breakpoint(width: f32) -> &'static str {
    if width < 680.0 {
        "mobile"
    } else if width < 1080.0 {
        "tablet"
    } else {
        "desktop"
    }
}

fn adaptive_shell(p: &Props, theme: ThemeMode) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mode = p
        .str("mode")
        .map(str::to_string)
        .unwrap_or_else(|| breakpoint(p.f32_or("width", 0.0)).to_string());

    let app_bar = if let Some(n) = p.node("appBar")? {
        n
    } else {
        let mut ab = Node::new(
            format!("{id}_appbar"),
            NodeKind::Container {
                axis: Axis::Row,
                align: Align::Center,
                gap: 10.0,
                fold_width: Some(0.0),
                scrollable: false,
                interactive: false,
                style: None,
                children: Vec::new(),
            },
        );
        ab.width = SizeSpec::Fill(1.0);
        ab.height = SizeSpec::Px(52.0);
        ab.padding = Insets {
            top: 6.0,
            right: 12.0,
            bottom: 6.0,
            left: 12.0,
        };
        // Build the same tree as `app_bar` without re-parsing props.
        let mut kids = Vec::new();
        if p.bool_or("back", false) {
            let icon = icon_node(format!("{id}_appbar_backicon"), "chevron-left", 20.0, None);
            let mut back = pressable_node(format!("{id}_appbar_back"), icon, false, 8.0);
            back.width = SizeSpec::Px(style::TOUCH);
            back.height = SizeSpec::Px(style::TOUCH);
            kids.push(back);
        }
        kids.push(label(
            format!("{id}_appbar_title"),
            p.string("title"),
            16.0,
            None,
            false,
        ));
        let actions = p.children("actions")?;
        if !actions.is_empty() {
            kids.push(row_node(
                format!("{id}_appbar_acts"),
                actions,
                4.0,
                Align::Center,
                None,
                SizeSpec::Auto,
                SizeSpec::Auto,
                Insets::ZERO,
                Some(0.0),
            ));
        }
        if let NodeKind::Container { children, .. } = &mut ab.kind {
            *children = kids;
        }
        ab
    };

    let body = match p.get("body") {
        Some(Value::Array(_)) => {
            let children = p.children("body")?;
            if children.is_empty() {
                let mut spacer = Node::new(format!("{id}_body"), NodeKind::Spacer);
                spacer.width = SizeSpec::Fill(1.0);
                spacer.height = SizeSpec::Fill(1.0);
                spacer
            } else {
                let mut c = col_node(
                    format!("{id}_body"),
                    children,
                    12.0,
                    Align::Stretch,
                    None,
                    SizeSpec::Fill(1.0),
                    SizeSpec::Fill(1.0),
                    Insets::ZERO,
                );
                if let NodeKind::Container { scrollable, .. } = &mut c.kind {
                    *scrollable = true;
                }
                c
            }
        }
        Some(_) => p.node("body")?.unwrap_or_else(|| {
            let mut spacer = Node::new(format!("{id}_body"), NodeKind::Spacer);
            spacer.width = SizeSpec::Fill(1.0);
            spacer.height = SizeSpec::Fill(1.0);
            spacer
        }),
        None => {
            let mut spacer = Node::new(format!("{id}_body"), NodeKind::Spacer);
            spacer.width = SizeSpec::Fill(1.0);
            spacer.height = SizeSpec::Fill(1.0);
            spacer
        }
    };

    let mut body = body;
    if matches!(body.width, SizeSpec::Auto) {
        body.width = SizeSpec::Fill(1.0);
    }
    if matches!(body.height, SizeSpec::Auto) {
        body.height = SizeSpec::Fill(1.0);
    }

    let mut handles = Vec::new();
    if p.bool_or("back", false) {
        handles.push(KitHandle::new(format!("{id}_appbar_back"), KitEvent::Back));
    }

    if mode == "mobile" {
        let bottom = p.node("bottomNav")?;
        let mut kids = vec![app_bar, body];
        if let Some(b) = bottom {
            kids.push(b);
        }
        let node = col_node(
            id,
            kids,
            0.0,
            Align::Stretch,
            None,
            SizeSpec::Fill(1.0),
            SizeSpec::Fill(1.0),
            Insets::ZERO,
        );
        return Ok(KitOutput::with_handles(node, handles));
    }

    if mode == "tablet" {
        let rail = if let Some(n) = p.node("rail")? {
            n
        } else {
            let tabs = p.array("tabs");
            let mut rows = Vec::new();
            for (i, t) in tabs.iter().enumerate() {
                let active = t.get("active").and_then(Value::as_bool).unwrap_or(false);
                let icon = icon_node(
                    format!("{id}_rail_icon{i}"),
                    t.get("icon").and_then(Value::as_str).unwrap_or("circle"),
                    18.0,
                    if active {
                        Some(style::ink("accent", theme == ThemeMode::Dark))
                    } else {
                        None
                    },
                );
                let mut cell = pressable_node(format!("{id}_rail_item{i}"), icon, false, 0.0);
                cell.min_height = style::TOUCH;
                cell.width = SizeSpec::Fill(1.0);
                rows.push(cell);
                handles.push(KitHandle::indexed(
                    format!("{id}_rail_item{i}"),
                    KitEvent::Select,
                    i,
                ));
            }
            let mut rail = col_node(
                format!("{id}_rail"),
                rows,
                2.0,
                Align::Stretch,
                None,
                SizeSpec::Px(64.0),
                SizeSpec::Auto,
                Insets {
                    top: 10.0,
                    right: 8.0,
                    bottom: 10.0,
                    left: 8.0,
                },
            );
            rail.height = SizeSpec::Fill(1.0);
            rail
        };
        let main = col_node(
            format!("{id}_main"),
            vec![app_bar, body],
            0.0,
            Align::Stretch,
            None,
            SizeSpec::Fill(1.0),
            SizeSpec::Fill(1.0),
            Insets::ZERO,
        );
        let node = row_node(
            id,
            vec![rail, main],
            0.0,
            Align::Stretch,
            None,
            SizeSpec::Fill(1.0),
            SizeSpec::Fill(1.0),
            Insets::ZERO,
            Some(0.0),
        );
        return Ok(KitOutput::with_handles(node, handles));
    }

    let side = if let Some(n) = p.node("sidebar")? {
        n
    } else {
        let nav = p.array("nav");
        let mut rows = Vec::new();
        for (i, it) in nav.iter().enumerate() {
            let active = it.get("active").and_then(Value::as_bool).unwrap_or(false);
            let mut row_kids = Vec::new();
            if let Some(icon) = it.get("icon").and_then(Value::as_str) {
                row_kids.push(icon_node(
                    format!("{id}_side_icon{i}"),
                    icon,
                    16.0,
                    if active {
                        Some(style::ink("accent", theme == ThemeMode::Dark))
                    } else {
                        None
                    },
                ));
            }
            row_kids.push(text_node(
                format!("{id}_side_label{i}"),
                it.get("label").and_then(Value::as_str).unwrap_or(""),
                12.5,
                if active {
                    Some(style::ink("accent", theme == ThemeMode::Dark))
                } else {
                    None
                },
                false,
                SizeSpec::Fill(1.0),
            ));
            let cell_style = if active {
                Some(BoxStyle {
                    bg: Some(style::tone("accent", 30)),
                    radius: [9.0; 4],
                    border_width: 0.0,
                    shadow_blur: 0.0,
                    ..BoxStyle::default()
                })
            } else {
                None
            };
            let body = row_node(
                format!("{id}_side_row{i}"),
                row_kids,
                9.0,
                Align::Center,
                cell_style,
                SizeSpec::Fill(1.0),
                SizeSpec::Auto,
                Insets {
                    top: 8.0,
                    right: 10.0,
                    bottom: 8.0,
                    left: 10.0,
                },
                Some(0.0),
            );
            let mut cell = pressable_node(format!("{id}_side_item{i}"), body, false, 0.0);
            cell.min_height = style::TOUCH;
            cell.width = SizeSpec::Fill(1.0);
            rows.push(cell);
            handles.push(KitHandle::indexed(
                format!("{id}_side_item{i}"),
                KitEvent::Select,
                i,
            ));
        }
        col_node(
            format!("{id}_side"),
            rows,
            2.0,
            Align::Stretch,
            None,
            SizeSpec::Px(p.f32_or("sidebarWidth", 240.0)),
            SizeSpec::Fill(1.0),
            Insets {
                top: 10.0,
                right: 8.0,
                bottom: 10.0,
                left: 8.0,
            },
        )
    };
    let main = col_node(
        format!("{id}_main"),
        vec![app_bar, body],
        0.0,
        Align::Stretch,
        None,
        SizeSpec::Fill(1.0),
        SizeSpec::Fill(1.0),
        Insets::ZERO,
    );
    let node = row_node(
        id,
        vec![side, main],
        0.0,
        Align::Stretch,
        None,
        SizeSpec::Fill(1.0),
        SizeSpec::Fill(1.0),
        Insets::ZERO,
        Some(0.0),
    );
    Ok(KitOutput::with_handles(node, handles))
}

// ── Dispatch ───────────────────────────────────────────────────────────────

pub fn build(widget: &str, props: &Value, theme: ThemeMode) -> KitResult<KitOutput> {
    let p = Props::new(props);
    let t = crate::kit::tokens::resolve(theme, crate::kit::compose::density(&p));
    match widget {
        // ── Shell ──────────────────────────────────────────────────────
        "card" => card(&p, theme),
        "list_tile" => list_tile(&p, theme),
        "chip" => chip(&p, theme),
        "avatar" => avatar(&p, theme),
        "accordion" => accordion(&p, theme),
        "app_bar" => app_bar(&p, theme),
        "checkbox" => checkbox(&p, theme),
        "radio" => radio(&p, theme),
        "slider" => slider(&p, theme),
        "range_slider" => range_slider(&p, theme),
        "progress" => progress(&p, theme),
        "spinner" => spinner(&p, theme),
        "select" => select(&p, theme),
        "adaptive_shell" => adaptive_shell(&p, theme),

        // ── Typography & content ───────────────────────────────────────
        "heading" => crate::kit::typography::heading(&p, &t),
        "section" => crate::kit::typography::section(&p, &t),
        "label" => crate::kit::typography::label(&p, &t),
        "caption" => crate::kit::typography::caption(&p, &t),
        "code_text" => crate::kit::typography::code_text(&p, &t),
        "kbd" => crate::kit::typography::kbd(&p, &t),
        "blockquote" => crate::kit::typography::blockquote(&p, &t),
        "callout" => crate::kit::typography::callout(&p, &t),

        // ── Layout ─────────────────────────────────────────────────────
        "page" => crate::kit::layout::page(&p, &t),
        "cluster" => crate::kit::layout::cluster(&p, &t),
        "split_pane" => crate::kit::layout::split_pane(&p, &t),
        "sticky_header" => crate::kit::layout::sticky_header(&p, &t),
        // ── kit-r2-ai-desktop ──────────────────────────────────────────
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tag_input" => crate::kit::r2::tag_input(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "color_picker" => crate::kit::r2::color_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "time_picker" => crate::kit::r2::time_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "date_picker" => crate::kit::r2::date_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "autocomplete" => crate::kit::r2::autocomplete(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "combobox" => crate::kit::r2::combobox(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "inline_edit" => crate::kit::r2::inline_edit(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "fieldset" => crate::kit::r2::fieldset(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "masked_input" => crate::kit::r2::masked_input(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "form" => crate::kit::r2::form(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "transfer" => crate::kit::r2::transfer(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "cascader" => crate::kit::r2::cascader(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "stepper_field" => crate::kit::r2::stepper_field(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "filter_group" => crate::kit::r2::filter_group(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "currency_field" => crate::kit::r2::currency_field(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "phone_field" => crate::kit::r2::phone_field(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "url_field" => crate::kit::r2::url_field(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "date_range_picker" => crate::kit::r2::date_range_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "autosave_field" => crate::kit::r2::autosave_field(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "multi_select" => crate::kit::r2::multi_select(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "icon_picker" => crate::kit::r2::icon_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "split_button" => crate::kit::r2::split_button(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "fab" => crate::kit::r2::fab(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tri_state_checkbox" => crate::kit::r2::tri_state_checkbox(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "link" => crate::kit::r2::link(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "copy_button" => crate::kit::r2::copy_button(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "skeleton_group" => crate::kit::r2::skeleton_group(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "popconfirm" => crate::kit::r2::popconfirm(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "inline_message" => crate::kit::r2::inline_message(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "rating_input" => crate::kit::r2::rating_input(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "file_list" => crate::kit::r2::file_list(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "center" => crate::kit::r2::center(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "cover" => crate::kit::r2::cover(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "log_viewer" => crate::kit::r2::log_viewer(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "terminal" => crate::kit::r2::terminal(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "json_viewer" => crate::kit::r2::json_viewer(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "comment" => crate::kit::r2::comment(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "markdown_view" => crate::kit::r2::markdown_view(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "suggestion_chips" => crate::kit::r2::suggestion_chips(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "citation_inspector" => crate::kit::r2::citation_inspector(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "agent_trace" => crate::kit::r2::agent_trace(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "budget_meter" => crate::kit::r2::budget_meter(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "model_picker" => crate::kit::r2::model_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "token_usage" => crate::kit::r2::token_usage(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "approval_card" => crate::kit::r2::approval_card(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "prompt_library" => crate::kit::r2::prompt_library(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "key_value_editor" => crate::kit::r2::key_value_editor(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "copy_field" => crate::kit::r2::copy_field(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "coachmark" => crate::kit::r2::coachmark(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "notification_center" => crate::kit::r2::notification_center(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "settings_list" => crate::kit::r2::settings_list(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "profile_card" => crate::kit::r2::profile_card(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "offline_banner" => crate::kit::r2::offline_banner(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "sync_status" => crate::kit::r2::sync_status(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "page_header" => crate::kit::r2::page_header(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "data_grid_toolbar" => crate::kit::r2::data_grid_toolbar(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "wizard" => crate::kit::r2::wizard(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "table_of_contents" => crate::kit::r2::table_of_contents(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "help_panel" => crate::kit::r2::help_panel(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "error_boundary" => crate::kit::r2::error_boundary(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "segmented_field" => crate::kit::r2::segmented_field(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "empty_search" => crate::kit::r2::empty_search(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "column_picker" => crate::kit::r2::column_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "chat_thread" => crate::kit::r2::chat_thread(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "approval_queue" => crate::kit::r2::approval_queue(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "diff_stat" => crate::kit::r2::diff_stat(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "chat_controls" => crate::kit::r2::chat_controls(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "table_footer" => crate::kit::r2::table_footer(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "code_header" => crate::kit::r2::code_header(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "action_sheet" => crate::kit::r2::action_sheet(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "metric_tile" => crate::kit::r2::metric_tile(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "emoji_picker" => crate::kit::r2::emoji_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "font_size_picker" => crate::kit::r2::font_size_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "country_picker" => crate::kit::r2::country_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "timezone_picker" => crate::kit::r2::timezone_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "avatar_picker" => crate::kit::r2::avatar_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "file_picker" => crate::kit::r2::file_picker(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "focus_ring" => crate::kit::r2::focus_ring(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "skip_link" => crate::kit::r2::skip_link(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "code_block" => crate::kit::r2::code_block(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "breadcrumb_overflow" => crate::kit::r2::breadcrumb_overflow(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "input_chip" => crate::kit::r2::input_chip(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "toggle_button" => crate::kit::r2::toggle_button(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "nav_rail" => crate::kit::r2::nav_rail(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tab_strip" => crate::kit::r2::tab_strip(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "meta_strip" => crate::kit::r2::meta_strip(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "avatar_label" => crate::kit::r2::avatar_label(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "kanban_card" => crate::kit::r2::kanban_card(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "kanban_column" => crate::kit::r2::kanban_column(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "heatmap_row" => crate::kit::r2::heatmap_row(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "progress_segments" => crate::kit::r2::progress_segments(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "diff_line" => crate::kit::r2::diff_line(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "signal_bars" => crate::kit::r2::signal_bars(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "sparkline" => crate::kit::r2::sparkline(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "gauge" => crate::kit::r2::gauge(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "bar_row" => crate::kit::r2::bar_row(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "legend_row" => crate::kit::r2::legend_row(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "sheet_header" => crate::kit::r2::sheet_header(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "dialog_footer" => crate::kit::r2::dialog_footer(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "prompt_editor" => crate::kit::r2::prompt_editor(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "context_badges" => crate::kit::r2::context_badges(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tool_result" => crate::kit::r2::tool_result(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "agent_plan" => crate::kit::r2::agent_plan(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "mention_input" => crate::kit::r2::mention_input(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "chat_attachment" => crate::kit::r2::chat_attachment(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "sort_header" => crate::kit::r2::sort_header(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "bulk_action_bar" => crate::kit::r2::bulk_action_bar(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "checkbox_card" => crate::kit::r2::checkbox_card(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "notice_bar" => crate::kit::r2::notice_bar(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "run_header" => crate::kit::r2::run_header(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "agent_team" => crate::kit::r2::agent_team(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "toggle_group" => crate::kit::r2::toggle_group(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tour_steps" => crate::kit::r2::tour_steps(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "command_item" => crate::kit::r2::command_item(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "kbd_combo" => crate::kit::r2::kbd_combo(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "timeline_scrubber" => crate::kit::r2::timeline_scrubber(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "rule_builder" => crate::kit::r2::rule_builder(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "clip_badge" => crate::kit::r2::clip_badge(&p, &t),
        #[cfg(feature = "kit-r2-ai-desktop")]
        "eval_score" => crate::kit::r2::eval_score(&p, &t),

        // ── Data display ───────────────────────────────────────────────
        "stat_row" => crate::kit::display::stat_row(&p, &t),
        "delta" => crate::kit::display::delta(&p, &t),
        "key_value" => crate::kit::display::key_value(&p, &t),
        "description_list" => crate::kit::display::description_list(&p, &t),
        "empty_state" => crate::kit::display::empty_state(&p, &t),
        "error_state" => crate::kit::display::error_state(&p, &t),
        "loading_state" => crate::kit::display::loading_state(&p, &t),
        "presence" => crate::kit::display::presence(&p, &t),
        "meter" => crate::kit::display::meter(&p, &t),
        "rating" => crate::kit::display::rating(&p, &t),
        "avatar_group" => crate::kit::display::avatar_group(&p, &t),
        "timeline" => crate::kit::display::timeline(&p, &t),

        // ── Forms ──────────────────────────────────────────────────────
        "field" => crate::kit::forms::field(&p, &t),
        "form_actions" => crate::kit::forms::form_actions(&p, &t),
        "search_field" => crate::kit::forms::search_field(&p, &t),
        "number_field" => crate::kit::forms::number_field(&p, &t),
        "password_field" => crate::kit::forms::password_field(&p, &t),
        "otp_field" => crate::kit::forms::otp_field(&p, &t),
        "checkbox_group" => crate::kit::forms::checkbox_group(&p, &t),
        "radio_group" => crate::kit::forms::radio_group(&p, &t),
        "switch_row" => crate::kit::forms::switch_row(&p, &t),
        "slider_row" => crate::kit::forms::slider_row(&p, &t),
        "validation_summary" => crate::kit::forms::validation_summary(&p, &t),
        "file_drop" => crate::kit::forms::file_drop(&p, &t),

        // ── Navigation ─────────────────────────────────────────────────
        "sidebar" => crate::kit::navigation::sidebar(&p, &t),
        "breadcrumb" => crate::kit::navigation::breadcrumb(&p, &t),
        "pagination" => crate::kit::navigation::pagination(&p, &t),
        "steps" => crate::kit::navigation::steps(&p, &t),
        "toolbar" => crate::kit::navigation::toolbar(&p, &t),
        "bottom_nav" => crate::kit::navigation::bottom_nav(&p, &t),
        "menu" => crate::kit::navigation::menu(&p, &t),
        "tree" => crate::kit::navigation::tree(&p, &t),
        "footer" => crate::kit::navigation::footer(&p, &t),

        // ── Overlays ───────────────────────────────────────────────────
        "dialog" => crate::kit::overlays::dialog(&p, &t),
        "confirm_dialog" => crate::kit::overlays::confirm_dialog(&p, &t),
        "sheet" => crate::kit::overlays::sheet(&p, &t),
        "drawer" => crate::kit::overlays::drawer(&p, &t),
        "popover" => crate::kit::overlays::popover(&p, &t),
        "tooltip" => crate::kit::overlays::tooltip(&p, &t),
        "toast" => crate::kit::overlays::toast(&p, &t),
        "banner" => crate::kit::overlays::banner(&p, &t),
        "command_palette" => crate::kit::overlays::command_palette(&p, &t),
        "context_menu" => crate::kit::overlays::context_menu(&p, &t),

        // ── Feedback & status ──────────────────────────────────────────
        "alert" => crate::kit::feedback::alert(&p, &t),
        "skeleton" => crate::kit::feedback::skeleton(&p, &t),
        "badge" => crate::kit::feedback::badge(&p, &t),
        "status_bar" => crate::kit::feedback::status_bar(&p, &t),
        "progress_line" => crate::kit::feedback::progress_line(&p, &t),
        "toast_stack" => crate::kit::feedback::toast_stack(&p, &t),
        "checklist" => crate::kit::feedback::checklist(&p, &t),
        "notification_bell" => crate::kit::feedback::notification_bell(&p, &t),
        "connection_state" => crate::kit::feedback::connection_state(&p, &t),

        // ── Assistant / agent ──────────────────────────────────────────
        "agent_message" => crate::kit::ai::agent_message(&p, &t),
        "tool_call" => crate::kit::ai::tool_call(&p, &t),
        "reasoning" => crate::kit::ai::reasoning(&p, &t),
        "composer" => crate::kit::ai::composer(&p, &t),
        "citation" => crate::kit::ai::citation(&p, &t),
        "diff_block" => crate::kit::ai::diff_block(&p, &t),
        "agent_status" => crate::kit::ai::agent_status(&p, &t),
        "artifact" => crate::kit::ai::artifact(&p, &t),

        other => Err(KitError::unknown(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn build_ok(widget: &str, props: Value) -> KitOutput {
        build(widget, &props, ThemeMode::Light).expect("widget builds")
    }

    #[test]
    fn every_widget_builds_with_minimal_props() {
        let cases: &[(&str, Value)] = &[
            ("card", json!({ "id": "c", "title": "T", "body": [] })),
            ("list_tile", json!({ "id": "lt", "title": "Row" })),
            ("badge", json!({ "id": "b", "text": "New" })),
            ("chip", json!({ "id": "ch", "text": "All" })),
            ("avatar", json!({ "id": "av", "name": "Ada Lovelace" })),
            (
                "dialog",
                json!({ "id": "d", "title": "Hi", "actions": [{ "label": "OK" }] }),
            ),
            ("toast", json!({ "id": "t", "text": "Saved" })),
            ("sheet", json!({ "id": "s", "title": "Sheet" })),
            (
                "accordion",
                json!({ "id": "a", "items": [{ "title": "One", "open": true }] }),
            ),
            (
                "bottom_nav",
                json!({ "id": "bn", "items": [{ "icon": "home", "label": "Home" }] }),
            ),
            (
                "sidebar",
                json!({ "id": "sb", "items": [{ "icon": "home", "label": "Home" }] }),
            ),
            (
                "app_bar",
                json!({ "id": "ab", "title": "App", "back": true }),
            ),
            (
                "checkbox",
                json!({ "id": "cb", "label": "Agree", "checked": true }),
            ),
            ("radio", json!({ "id": "rd", "label": "One" })),
            ("slider", json!({ "id": "sl", "value": 0.5 })),
            (
                "range_slider",
                json!({ "id": "rs", "low": 0.2, "high": 0.8 }),
            ),
            ("progress", json!({ "id": "pr", "value": 0.4 })),
            ("spinner", json!({ "id": "sp" })),
            (
                "select",
                json!({ "id": "se", "options": [{ "label": "A" }, { "label": "B" }] }),
            ),
            ("skeleton", json!({ "id": "sk" })),
            (
                "adaptive_shell",
                json!({ "id": "as", "mode": "mobile", "title": "Home" }),
            ),
        ];
        for (widget, props) in cases {
            let out = build_ok(widget, props.clone());
            assert_eq!(out.node.id, props["id"].as_str().unwrap(), "{widget}");
        }
    }

    #[test]
    fn catalog_widgets_build_with_minimal_props() {
        let names: &[&str] = &[
            // typography
            "heading",
            "section",
            "label",
            "caption",
            "code_text",
            "kbd",
            "blockquote",
            "callout",
            // layout
            "page",
            "cluster",
            "split_pane",
            "sticky_header",
            // display
            "stat_row",
            "delta",
            "key_value",
            "description_list",
            "empty_state",
            "error_state",
            "loading_state",
            "presence",
            "meter",
            "rating",
            "avatar_group",
            "timeline",
            // forms
            "field",
            "form_actions",
            "search_field",
            "number_field",
            "password_field",
            "otp_field",
            "checkbox_group",
            "radio_group",
            "switch_row",
            "slider_row",
            "validation_summary",
            "file_drop",
            // navigation
            "breadcrumb",
            "pagination",
            "steps",
            "toolbar",
            "menu",
            "tree",
            "footer",
            // overlays
            "confirm_dialog",
            "drawer",
            "popover",
            "tooltip",
            "banner",
            "command_palette",
            "context_menu",
            // feedback
            "alert",
            "status_bar",
            "progress_line",
            "toast_stack",
            "checklist",
            "notification_bell",
            "connection_state",
            // assistant
            "agent_message",
            "tool_call",
            "reasoning",
            "composer",
            "citation",
            "diff_block",
            "agent_status",
            "artifact",
            // overlapping names now served by the catalog
            "badge",
            "dialog",
            "sheet",
            "sidebar",
            "bottom_nav",
            "skeleton",
            "toast",
        ];
        for name in names {
            let props = json!({ "id": format!("w_{name}") });
            let out = build(name, &props, ThemeMode::Light)
                .unwrap_or_else(|e| panic!("{name} failed: {e:?}"));
            assert_eq!(out.node.id, format!("w_{name}"), "{name}");
        }
    }

    fn collect_ids(node: &Node, out: &mut Vec<String>) {
        out.push(node.id.clone());
        match &node.kind {
            NodeKind::Container { children, .. }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children, .. } => {
                for c in children {
                    collect_ids(c, out);
                }
            }
            NodeKind::Tabs { items, .. } => {
                for i in items {
                    collect_ids(&i.child, out);
                }
            }
            NodeKind::Surface { child, .. }
            | NodeKind::SafeArea { child, .. }
            | NodeKind::Overlay { child, .. }
            | NodeKind::Pressable { child, .. }
            | NodeKind::Draggable { child, .. } => {
                if let Some(c) = child {
                    collect_ids(c, out);
                }
            }
            NodeKind::NavStack { routes, .. } => {
                for r in routes {
                    collect_ids(&r.child, out);
                }
            }
            NodeKind::ListView(list) => {
                for i in &list.items {
                    collect_ids(&i.child, out);
                }
            }
            NodeKind::Disclosure { header, body, .. } => {
                collect_ids(header, out);
                collect_ids(body, out);
            }
            _ => {}
        }
    }

    /// Ids are the contract with the JS handle binder, so a repeated id inside
    /// one subtree is always a bug: layout maps and `adopt` both key on them.
    #[test]
    fn every_catalog_widget_has_unique_node_ids_with_rich_props() {
        let names: &[&str] = &[
            "heading",
            "section",
            "label",
            "caption",
            "code_text",
            "kbd",
            "blockquote",
            "callout",
            "page",
            "cluster",
            "split_pane",
            "sticky_header",
            "stat_row",
            "delta",
            "key_value",
            "description_list",
            "empty_state",
            "error_state",
            "loading_state",
            "presence",
            "meter",
            "rating",
            "avatar_group",
            "timeline",
            "field",
            "form_actions",
            "search_field",
            "number_field",
            "password_field",
            "otp_field",
            "checkbox_group",
            "radio_group",
            "switch_row",
            "slider_row",
            "validation_summary",
            "file_drop",
            "sidebar",
            "breadcrumb",
            "pagination",
            "steps",
            "toolbar",
            "bottom_nav",
            "menu",
            "tree",
            "footer",
            "dialog",
            "confirm_dialog",
            "sheet",
            "drawer",
            "popover",
            "tooltip",
            "toast",
            "banner",
            "command_palette",
            "context_menu",
            "alert",
            "skeleton",
            "badge",
            "status_bar",
            "progress_line",
            "toast_stack",
            "checklist",
            "notification_bell",
            "connection_state",
            "agent_message",
            "tool_call",
            "reasoning",
            "composer",
            "citation",
            "diff_block",
            "agent_status",
            "artifact",
        ];
        let rich = json!({
            "id": "w",
            "title": "Title",
            "subtitle": "Subtitle",
            "overline": "Overline",
            "text": "Body copy",
            "body": "Body copy",
            "meta": "12:04 · 412ms",
            "label": "Label",
            "value": "Value",
            "placeholder": "Placeholder",
            "collapsed": "+2 more",
            "tool": "read_file",
            "status": "ok",
            "duration": "412ms",
            "args": "path/to/file",
            "result": "read 4 KB",
            "role": "agent",
            "model": "kaze-1",
            "speaker": "AGENT",
            "stamp": "09:12",
            "icon": "check",
            "tone": "info",
            "href": "/x",
            "page": 2,
            "total": 8,
            "digits": 4,
            "required": true,
            "steps": ["First", "Second"],
            "items": [
                { "label": "One", "title": "One", "text": "Body", "meta": "meta",
                  "icon": "home", "done": true, "tone": "ok", "value": "1" },
                { "label": "Two", "title": "Two", "text": "Body", "meta": "meta",
                  "icon": "user", "done": false, "tone": "warn", "value": "2" }
            ],
            "actions": [ { "label": "Confirm", "icon": "check", "tone": "neutral" } ],
            "links": [ { "label": "Docs", "href": "/docs" } ]
        });
        for name in names {
            let props = {
                let mut p = rich.clone();
                p["id"] = json!(format!("w_{name}"));
                if matches!(*name, "alert" | "status_bar" | "banner" | "toast") {
                    p["action"] = json!("Action");
                }
                if *name == "cluster" {
                    p["items"] = json!(["One", "Two"]);
                }
                p
            };
            let out = build(name, &props, ThemeMode::Dark)
                .unwrap_or_else(|e| panic!("{name} failed: {e:?}"));
            let mut ids = Vec::new();
            collect_ids(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in &ids {
                assert!(seen.insert(id.clone()), "{name}: duplicate node id `{id}`");
            }
        }
    }

    #[test]
    fn catalog_handles_target_real_child_ids() {
        let cases: &[(&str, Value)] = &[
            ("pagination", json!({ "id": "p", "page": 2, "total": 8 })),
            (
                "sidebar",
                json!({ "id": "sb", "items": [{ "label": "Home" }] }),
            ),
            ("checklist", json!({ "id": "cl", "items": ["One"] })),
            ("otp_field", json!({ "id": "otp", "digits": 4 })),
            (
                "toolbar",
                json!({ "id": "tb", "items": [{ "icon": "bold" }] }),
            ),
            ("toast", json!({ "id": "t", "text": "Saved" })),
        ];
        for (widget, props) in cases {
            let out = build(widget, props, ThemeMode::Dark).expect("builds");
            assert!(!out.handles.is_empty(), "{widget} exposes handles");
            for h in &out.handles {
                assert!(
                    out.node.find(&h.id).is_some(),
                    "{widget}: handle {} is not in the tree",
                    h.id
                );
            }
        }
    }

    fn hit_target(kind: &NodeKind) -> bool {
        matches!(
            kind,
            NodeKind::Button { .. }
                | NodeKind::Pressable { .. }
                | NodeKind::Switch { .. }
                | NodeKind::Checkbox { .. }
                | NodeKind::Radio { .. }
                | NodeKind::Slider(_)
                | NodeKind::RangeSlider(_)
                | NodeKind::Select { .. }
                | NodeKind::Input { .. }
                | NodeKind::TextArea(_)
                | NodeKind::ListView(_)
                | NodeKind::Table(_)
                | NodeKind::Tabs { .. }
                | NodeKind::Segmented { .. }
                | NodeKind::Disclosure { .. }
                | NodeKind::Container {
                    interactive: true,
                    ..
                }
        )
    }

    #[test]
    fn catalog_handles_land_on_hit_targets() {
        let names: &[&str] = &[
            "heading",
            "section",
            "label",
            "caption",
            "code_text",
            "kbd",
            "blockquote",
            "callout",
            "page",
            "cluster",
            "split_pane",
            "sticky_header",
            "stat_row",
            "delta",
            "key_value",
            "description_list",
            "empty_state",
            "error_state",
            "loading_state",
            "presence",
            "meter",
            "rating",
            "avatar_group",
            "timeline",
            "field",
            "form_actions",
            "search_field",
            "number_field",
            "password_field",
            "otp_field",
            "checkbox_group",
            "radio_group",
            "switch_row",
            "slider_row",
            "validation_summary",
            "file_drop",
            "sidebar",
            "breadcrumb",
            "pagination",
            "steps",
            "toolbar",
            "bottom_nav",
            "menu",
            "tree",
            "footer",
            "dialog",
            "confirm_dialog",
            "sheet",
            "drawer",
            "popover",
            "tooltip",
            "toast",
            "banner",
            "command_palette",
            "context_menu",
            "alert",
            "skeleton",
            "badge",
            "status_bar",
            "progress_line",
            "toast_stack",
            "checklist",
            "notification_bell",
            "connection_state",
            "agent_message",
            "tool_call",
            "reasoning",
            "composer",
            "citation",
            "diff_block",
            "agent_status",
            "artifact",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "tag_input",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "color_picker",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "time_picker",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "date_picker",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "autocomplete",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "combobox",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "inline_edit",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "masked_input",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "form",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "transfer",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "cascader",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "stepper_field",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "filter_group",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "currency_field",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "phone_field",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "url_field",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "date_range_picker",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "autosave_field",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "multi_select",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "icon_picker",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "split_button",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "fab",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "tri_state_checkbox",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "link",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "copy_button",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "popconfirm",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "inline_message",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "rating_input",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "suggestion_chips",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "citation_inspector",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "profile_card",
            #[cfg(feature = "kit-r2-ai-desktop")]
            "chat_thread",
        ];
        let base = json!({
            "messages": [{ "id": "m1", "role": "agent", "text": "hi", "actions": [{ "label": "Copy" }] }],
            "suggestions": ["One", "Two"],
            "id": "w",
            "title": "Title", "subtitle": "Subtitle", "text": "Body", "body": "Body",
            "label": "Label", "value": "Value", "meta": "12:04",
            "page": 2, "total": 8, "digits": 4,
            "items": [
                { "label": "One", "title": "One", "icon": "home", "done": true },
                { "label": "Two", "title": "Two", "icon": "user", "done": false }
            ],
            "actions": [{ "label": "OK" }],
            "steps": ["First", "Second"],
            "links": [{ "label": "Docs" }]
        });
        let mut bad = Vec::new();
        for name in names {
            let mut props = base.clone();
            props["id"] = json!(format!("w_{name}"));
            if matches!(
                *name,
                "alert" | "status_bar" | "banner" | "toast" | "inline_message"
            ) {
                props["action"] = json!("Action");
            }
            if *name == "color_picker" {
                props["colors"] = json!(["#000000", "#ffffff"]);
            }
            if *name == "cluster" {
                props["items"] = json!(["One", "Two"]);
            }
            if *name == "cascader" {
                props["columns"] = json!([["One", "Two"]]);
            }
            if *name == "filter_group" {
                props["options"] = json!(["One", "Two"]);
            }
            if *name == "icon_picker" {
                props["max"] = json!(8);
            }
            let out = build(name, &props, ThemeMode::Dark)
                .unwrap_or_else(|e| panic!("{name} failed: {e:?}"));
            for h in &out.handles {
                match out.node.find(&h.id) {
                    None => bad.push(format!("{name}: handle {} missing", h.id)),
                    Some(node) if !hit_target(&node.kind) => bad.push(format!(
                        "{name}: handle {} ({:?}) is {:?}",
                        h.id, h.event, node.kind
                    )),
                    Some(_) => {}
                }
            }
        }
        assert!(
            bad.is_empty(),
            "handles not on hit targets:\n{}",
            bad.join("\n")
        );
    }

    /// Components that emit at least one `KitHandle`. The rest are purely
    /// declarative (typography, data display, states): they take no callback
    /// props, so the JS layer must not invent handlers for them. Pinning the
    /// list here means losing a callback — the dead-handle bug class — is a
    /// test failure rather than a silently dead control.
    const WIRED: &[&str] = &[
        "agent_message",
        "alert",
        "artifact",
        "banner",
        "bottom_nav",
        "breadcrumb",
        "checkbox_group",
        "checklist",
        "citation",
        "command_palette",
        "composer",
        "confirm_dialog",
        "context_menu",
        "dialog",
        "drawer",
        "empty_state",
        "error_state",
        "field",
        "file_drop",
        "footer",
        "form_actions",
        "menu",
        "notification_bell",
        "number_field",
        "otp_field",
        "pagination",
        "password_field",
        "radio_group",
        "search_field",
        "sheet",
        "sidebar",
        "slider_row",
        "status_bar",
        "switch_row",
        "toast",
        "toast_stack",
        "toolbar",
        "tree",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tag_input",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "color_picker",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "time_picker",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "date_picker",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "autocomplete",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "combobox",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "inline_edit",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "masked_input",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "form",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "transfer",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "cascader",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "stepper_field",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "filter_group",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "currency_field",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "phone_field",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "url_field",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "date_range_picker",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "autosave_field",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "multi_select",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "icon_picker",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "split_button",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "fab",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tri_state_checkbox",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "link",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "copy_button",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "popconfirm",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "inline_message",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "rating_input",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "suggestion_chips",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "citation_inspector",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "approval_card",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "key_value_editor",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "copy_field",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "coachmark",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "notification_center",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "settings_list",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "profile_card",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "offline_banner",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "sync_status",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "page_header",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "data_grid_toolbar",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "wizard",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "table_of_contents",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "error_boundary",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "segmented_field",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "empty_search",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "column_picker",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "chat_thread",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "approval_queue",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "chat_controls",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "table_footer",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "code_header",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "action_sheet",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "emoji_picker",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "font_size_picker",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "focus_ring",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "skip_link",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "code_block",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "breadcrumb_overflow",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "input_chip",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "toggle_button",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "nav_rail",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tab_strip",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "kanban_card",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "kanban_column",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "sheet_header",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "dialog_footer",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "prompt_editor",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "agent_plan",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "mention_input",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "sort_header",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "checkbox_card",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "run_header",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "tour_steps",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "command_item",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "rule_builder",
        #[cfg(feature = "kit-r2-ai-desktop")]
        "clip_badge",
    ];

    #[test]
    fn catalog_callback_coverage_matches_the_documented_split() {
        let props_for = |name: &str| {
            let mut props = json!({
                "id": "w",
                "title": "Title", "subtitle": "Subtitle", "text": "Body", "body": "Body",
                "label": "Label", "value": "Value", "meta": "12:04",
                "page": 2, "total": 8, "digits": 4,
                "items": [
                    { "label": "One", "title": "One", "icon": "home", "done": true },
                    { "label": "Two", "title": "Two", "icon": "user", "done": false }
                ],
                "actions": [{ "label": "OK" }],
                "steps": ["First", "Second"],
                "links": [{ "label": "Docs" }],
                "suggestions": ["One", "Two"]
            });
            props["id"] = json!(format!("w_{name}"));
            if matches!(
                name,
                "alert" | "status_bar" | "banner" | "toast" | "inline_message"
            ) {
                props["action"] = json!("Action");
            }
            if name == "color_picker" {
                props["colors"] = json!(["#000000", "#ffffff"]);
            }
            if name == "cascader" {
                props["columns"] = json!([["One", "Two"]]);
            }
            if name == "filter_group" {
                props["options"] = json!(["One", "Two"]);
            }
            if name == "profile_card" {
                props["actions"] = json!(["Follow"]);
            }
            if name == "segmented_field" {
                props["options"] = json!(["One", "Two"]);
            }
            if name == "column_picker" {
                props["columns"] = json!(["One", "Two"]);
            }
            if name == "chat_thread" {
                props["messages"] = json!([
                    { "id": "m1", "role": "agent", "text": "hi", "actions": [{ "label": "Copy" }] }
                ]);
            }
            if name == "approval_queue" {
                props["requests"] = json!([{ "title": "Run", "args": ["cmd"] }]);
            }
            if name == "table_footer" {
                props["total"] = json!(40);
            }
            if name == "emoji_picker" {
                props["emojis"] = json!(["😀", "🎉"]);
            }
            if name == "cluster" {
                props["items"] = json!(["One", "Two"]);
            }
            if name == "table_of_contents" {
                props["headings"] = json!(["One", "Two"]);
            }
            props
        };

        let mut wired: Vec<&str> = Vec::new();
        for meta in crate::kit::registry::COMPONENTS {
            let out = build(meta.name, &props_for(meta.name), ThemeMode::Dark)
                .unwrap_or_else(|e| panic!("{} failed: {e:?}", meta.name));
            if !out.handles.is_empty() {
                wired.push(meta.name);
            }
        }
        wired.sort_unstable();

        let mut expected = WIRED.to_vec();
        expected.sort_unstable();
        assert_eq!(
            wired, expected,
            "\nwired set drifted from the documented split\n  wired: {wired:?}"
        );

        // Every wired name must exist in the registry, so the list cannot rot
        // into a stale string.
        for name in WIRED {
            assert!(
                crate::kit::registry::component(name).is_some(),
                "WIRED lists unknown component `{name}`"
            );
        }
    }

    #[test]
    fn agent_message_children_stay_inside_their_body_at_phone_width() {
        let props = json!({
            "id": "agent",
            "role": "agent",
            "model": "kaze-1",
            "title": "I reconciled the invoice against the usage ledger.",
            "text": "Two seat overages billed at the annual rate. The credit note is ready for review.",
            "meta": "09:14 · 812 tok · 1.8s",
            "density": "comfortable",
            "actions": [{ "label": "Review note", "icon": "file-text" }]
        });
        let out = build("agent_message", &props, ThemeMode::Light).expect("builds");
        let root = crate::kit::compose::col("root", vec![out.node], 0.0, Align::Stretch);
        let atlas = crate::text::GlyphAtlas::builtin();
        let mut map = crate::layout::LayoutMap::default();
        map.solve(&root, [353.0, 2000.0], &atlas);
        let body = map.get("agent__body").expect("body column").clone();
        for child in ["agent__t", "agent__b", "agent__acts", "agent__m"] {
            let r = map.get(child).unwrap_or_else(|| panic!("{child} missing"));
            assert!(
                r.y + r.h <= body.y + body.h + 0.5,
                "{child} escapes body: child {:?} body {:?}",
                (r.x, r.y, r.w, r.h),
                (body.x, body.y, body.w, body.h)
            );
        }
    }

    #[test]
    fn non_finite_props_are_sanitized() {
        let out = build_ok(
            "card",
            json!({ "id": "c", "padding": 1e40, "gap": -5, "body": [] }),
        );
        assert!(out.node.padding.top.is_finite());
        if let NodeKind::Container { gap, .. } = out.node.kind {
            assert!(gap.is_finite() && gap >= 0.0);
        }
    }

    #[test]
    fn stateful_widgets_expose_change_handles() {
        let cb = build_ok("checkbox", json!({ "id": "cb", "label": "x" }));
        assert_eq!(cb.handles[0].event, KitEvent::Change);
        let sel = build_ok(
            "select",
            json!({ "id": "s", "options": [{ "label": "A" }] }),
        );
        assert_eq!(sel.handles[0].event, KitEvent::Select);
    }

    #[test]
    fn adaptive_shell_modes_pick_the_expected_scaffold() {
        let mobile = build_ok("adaptive_shell", json!({ "id": "m", "mode": "mobile" }));
        assert!(matches!(
            mobile.node.kind,
            NodeKind::Container {
                axis: Axis::Column,
                ..
            }
        ));
        let desktop = build_ok("adaptive_shell", json!({ "id": "d", "mode": "desktop" }));
        assert!(matches!(
            desktop.node.kind,
            NodeKind::Container {
                axis: Axis::Row,
                ..
            }
        ));
    }
}
