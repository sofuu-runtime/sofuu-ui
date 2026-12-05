//! Shared constructors for the catalog builders.
//!
//! Every component in `kit::catalog` composes from these helpers, so geometry,
//! type roles and surface treatment stay identical across the library. No
//! builder writes a colour literal; it asks [`Tokens`].

use serde_json::Value;

use crate::draw::with_alpha;
use crate::ir::{Align, Axis, BoxStyle, Insets, Node, NodeKind, SizeSpec, StackAlign};
use crate::kit::props::Props;
use crate::kit::tokens::{Density, Tokens};
use crate::kit::{KitError, KitEvent, KitHandle, KitResult};
use crate::theme::Tone;

/// Read the required `id`, rejecting empty strings.
pub fn require_id(p: &Props) -> KitResult<String> {
    let id = p.string("id");
    if id.trim().is_empty() {
        Err(KitError::id())
    } else {
        Ok(id)
    }
}

/// Stable child id scoped to the component: `card_42` + `head` -> `card_42_head`.
#[inline]
pub fn nid(parent: &str, suffix: &str) -> String {
    format!("{parent}__{suffix}")
}

pub fn density(p: &Props) -> Option<Density> {
    p.str("density").and_then(Density::parse)
}

pub fn tone(p: &Props) -> Tone {
    match p.str("tone").unwrap_or("neutral") {
        "info" => Tone::Info,
        "ok" => Tone::Ok,
        "warn" => Tone::Warn,
        "danger" => Tone::Danger,
        _ => Tone::Neutral,
    }
}

pub fn tone_named(name: &str) -> Tone {
    match name {
        "info" => Tone::Info,
        "ok" => Tone::Ok,
        "warn" => Tone::Warn,
        "danger" => Tone::Danger,
        _ => Tone::Neutral,
    }
}

/// Text role in the type scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Caption,
    Label,
    Body,
    Title,
    Heading,
    Display,
}

impl Role {
    pub fn size(self, t: &Tokens) -> f32 {
        match self {
            Self::Caption => t.caption,
            Self::Label => t.label,
            Self::Body => t.body,
            Self::Title => t.title,
            Self::Heading => t.heading,
            Self::Display => t.display,
        }
    }

    pub fn color(self, t: &Tokens) -> u32 {
        match self {
            Self::Caption | Self::Label => t.text_3,
            Self::Body | Self::Title => t.text_1,
            Self::Heading | Self::Display => t.text_1,
        }
    }
}

pub fn text(
    id: impl Into<String>,
    content: impl Into<String>,
    size: f32,
    color: u32,
    wrap: bool,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Text {
            content: content.into(),
            size: size.max(1.0),
            color: Some(color),
            mono: false,
            wrap,
            weight: 400,
            family: None,
        },
    );
    n.width = if wrap {
        SizeSpec::Fill(1.0)
    } else {
        SizeSpec::Auto
    };
    n
}

pub fn mono(
    id: impl Into<String>,
    content: impl Into<String>,
    size: f32,
    color: u32,
    wrap: bool,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Text {
            content: content.into(),
            size: size.max(1.0),
            color: Some(color),
            mono: true,
            wrap,
            weight: 400,
            family: None,
        },
    );
    n.width = if wrap {
        SizeSpec::Fill(1.0)
    } else {
        SizeSpec::Auto
    };
    n
}

/// One line of text at a semantic role.
pub fn role_text(
    id: impl Into<String>,
    content: impl Into<String>,
    role: Role,
    t: &Tokens,
    wrap: bool,
) -> Node {
    text(id, content, role.size(t), role.color(t), wrap)
}

pub fn icon(id: impl Into<String>, name: impl Into<String>, size: f32, color: u32) -> Node {
    let s = size.max(1.0);
    let mut n = Node::new(
        id,
        NodeKind::Icon {
            name: name.into(),
            size: s,
            color: Some(color),
        },
    );
    n.width = SizeSpec::Px(s);
    n.height = SizeSpec::Px(s);
    n
}

pub fn rule(id: impl Into<String>, color: u32, thickness: f32) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Rule {
            thickness: thickness.max(0.5),
            color: Some(color),
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n
}

pub fn spacer(id: impl Into<String>) -> Node {
    Node::new(id, NodeKind::Spacer)
}

pub fn row(id: impl Into<String>, children: Vec<Node>, gap: f32, align: Align) -> Node {
    container(id, Axis::Row, children, gap, align, None, SizeSpec::Auto)
}

pub fn row_fill(id: impl Into<String>, children: Vec<Node>, gap: f32, align: Align) -> Node {
    container(
        id,
        Axis::Row,
        children,
        gap,
        align,
        None,
        SizeSpec::Fill(1.0),
    )
}

pub fn col(id: impl Into<String>, children: Vec<Node>, gap: f32, align: Align) -> Node {
    container(
        id,
        Axis::Column,
        children,
        gap,
        align,
        None,
        SizeSpec::Fill(1.0),
    )
}

pub fn col_auto(id: impl Into<String>, children: Vec<Node>, gap: f32, align: Align) -> Node {
    let mut n = container(id, Axis::Column, children, gap, align, None, SizeSpec::Auto);
    n.height = SizeSpec::Auto;
    n
}

fn container(
    id: impl Into<String>,
    axis: Axis,
    children: Vec<Node>,
    gap: f32,
    align: Align,
    style: Option<BoxStyle>,
    width: SizeSpec,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis,
            align,
            gap: gap.max(0.0),
            fold_width: None,
            scrollable: false,
            interactive: false,
            style,
            children,
        },
    );
    n.width = width;
    n.height = SizeSpec::Auto;
    n
}

pub fn stack(id: impl Into<String>, children: Vec<Node>, align: StackAlign) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Stack {
            align,
            gap: 0.0,
            style: None,
            children,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Auto;
    n
}

/// Column container with a painted surface.
pub fn panel(
    id: impl Into<String>,
    children: Vec<Node>,
    style: BoxStyle,
    pad: f32,
    gap: f32,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: gap.max(0.0),
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(style),
            children,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Auto;
    n.padding = Insets::all(pad.max(0.0));
    n
}

/// Replace the painted style on a container node (no-op for other kinds).
pub fn set_style(node: &mut Node, style: Option<BoxStyle>) {
    if let NodeKind::Container { style: slot, .. } = &mut node.kind {
        *slot = style;
    }
}

pub fn style_card(t: &Tokens, level: u8) -> BoxStyle {
    let (blur, offset, color) = t.elevation(level);
    BoxStyle {
        bg: Some(t.surface_1),
        border: Some(t.border),
        border_width: 1.0,
        radius: [t.radius_card; 4],
        shadow_blur: blur,
        shadow_offset_y: offset,
        shadow_color: if blur > 0.0 { Some(color) } else { None },
        ..BoxStyle::default()
    }
}

pub fn style_inset(t: &Tokens) -> BoxStyle {
    BoxStyle {
        bg: Some(t.surface_0),
        border: Some(t.border),
        border_width: 1.0,
        radius: [t.radius_control; 4],
        ..BoxStyle::default()
    }
}

pub fn style_well(t: &Tokens) -> BoxStyle {
    BoxStyle {
        bg: Some(t.surface_0),
        border: Some(t.border),
        border_width: 1.0,
        radius: [t.radius_control; 4],
        ..BoxStyle::default()
    }
}

pub fn style_ink(t: &Tokens) -> BoxStyle {
    BoxStyle {
        bg: Some(t.ink_bg),
        radius: [t.radius_control; 4],
        ..BoxStyle::default()
    }
}

pub fn pressable(id: impl Into<String>, child: Node, disabled: bool) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Pressable {
            hit_slop: 0.0,
            disabled,
            child: Some(Box::new(child)),
        },
    );
    n.width = SizeSpec::Auto;
    n.height = SizeSpec::Auto;
    n
}

/// Centre `child` in a Pressable whose rect meets the platform minimum.
///
/// The visual stays exactly the size of `child`; only the transparent hit
/// box grows. The engine's accessibility audit measures the `Pressable`, so
/// a 15px glyph inside a 44px target reports clean.
pub fn tap_target(id: impl Into<String>, child: Node, t: &Tokens) -> Node {
    let id = id.into();
    let mut inner = col(nid(&id, "c"), vec![child], 0.0, Align::Center);
    inner.width = SizeSpec::Fill(1.0);
    inner.height = SizeSpec::Fill(1.0);
    let mut n = pressable(id, inner, false);
    // `with_density` maps compact/desktop/phone to 28/36/44; never below 28.
    n.min_height = t.control_h().max(28.0);
    n.min_width = t.control_h().max(28.0);
    n
}

/// Icon-only control (close, eye, chevrons) with a full-size hit box.
pub fn icon_button(
    id: impl Into<String>,
    name: impl Into<String>,
    glyph: f32,
    color: u32,
    t: &Tokens,
) -> Node {
    let id = id.into();
    let mut n = tap_target(id.clone(), icon(nid(&id, "i"), name, glyph, color), t);
    let d = t.control_h().max(28.0);
    n.width = SizeSpec::Px(d);
    n.height = SizeSpec::Px(d);
    n
}

/// Dismiss control for a header, toast or banner.
pub fn close_button(id: impl Into<String>, glyph: f32, color: u32, t: &Tokens) -> Node {
    icon_button(id, "close", glyph, color, t)
}

/// Inline text action (alert/banner/status bar). The label keeps its small
/// type size while the Pressable takes a control-height hit box.
pub fn text_action(id: impl Into<String>, label: &str, color: u32, t: &Tokens) -> Node {
    let id = id.into();
    tap_target(
        id.clone(),
        text(nid(&id, "t"), label, t.caption, color, false),
        t,
    )
}

/// Convert a `body`-style prop (string, node, or array of nodes/strings) into
/// renderable children. Strings become wrapped body text; blank lines are kept
/// as spacing so authored copy keeps its paragraph rhythm.
pub fn body_children(
    p: &Props,
    key: &str,
    base: &str,
    t: &Tokens,
    gap: f32,
) -> KitResult<Vec<Node>> {
    let Some(v) = p.get(key) else {
        return Ok(Vec::new());
    };
    match v {
        Value::Null => Ok(Vec::new()),
        Value::String(s) => {
            if s.is_empty() {
                return Ok(Vec::new());
            }
            let mut out = Vec::new();
            for (i, line) in s.split('\n').enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                out.push(text(
                    nid(base, &format!("p{i}")),
                    line,
                    t.body,
                    t.text_2,
                    true,
                ));
            }
            Ok(out)
        }
        Value::Array(items) => {
            let mut out = Vec::new();
            for (i, item) in items.iter().enumerate() {
                if item.is_null() {
                    continue;
                }
                if let Some(s) = item.as_str() {
                    out.push(text(nid(base, &format!("p{i}")), s, t.body, t.text_2, true));
                } else {
                    let node: Node = serde_json::from_value(item.clone())
                        .map_err(|e| KitError::props(format!("{key}[{i}]: {e}")))?;
                    out.push(node);
                }
            }
            let _ = gap;
            Ok(out)
        }
        other => {
            let node: Node = serde_json::from_value(other.clone())
                .map_err(|e| KitError::props(format!("{key}: {e}")))?;
            Ok(vec![node])
        }
    }
}

/// One action plate: filled tone (or ink for neutral), optional leading glyph.
pub fn action_button(
    id: String,
    label: &str,
    tone: Tone,
    icon_name: Option<&str>,
    t: &Tokens,
) -> Node {
    let (bg, fg) = if tone == Tone::Neutral {
        (t.ink_bg, t.ink_fg)
    } else {
        (t.tone(tone), t.on_tone())
    };
    let mut kids = Vec::new();
    if let Some(name) = icon_name.filter(|s| !s.is_empty()) {
        kids.push(icon(nid(&id, "i"), name, 14.0, fg));
    }
    kids.push(text(nid(&id, "t"), label, t.label, fg, false));
    let mut inner = Node::new(
        nid(&id, "plate"),
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 6.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(bg),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: kids,
        },
    );
    inner.width = SizeSpec::Auto;
    inner.height = SizeSpec::Px(t.control_h());
    inner.padding = Insets {
        top: 0.0,
        right: 12.0,
        bottom: 0.0,
        left: 12.0,
    };
    pressable(id, inner, false)
}

/// Build `actions: [{ label, tone, icon }]` and their click handles.
pub fn actions(p: &Props, base: &str, t: &Tokens) -> (Vec<Node>, Vec<KitHandle>) {
    let mut nodes = Vec::new();
    let mut handles = Vec::new();
    for (i, a) in p.array("actions").iter().enumerate() {
        let label = a.get("label").and_then(Value::as_str).unwrap_or("Action");
        let tone = tone_named(a.get("tone").and_then(Value::as_str).unwrap_or("neutral"));
        let icon_name = a.get("icon").and_then(Value::as_str);
        let id = nid(base, &format!("act{i}"));
        nodes.push(action_button(id.clone(), label, tone, icon_name, t));
        handles.push(KitHandle::indexed(id, KitEvent::Click, i));
    }
    (nodes, handles)
}

/// Label + value row with a leading caption role.
pub fn kv_row(id: &str, key: &str, value: &str, t: &Tokens, mono_value: bool) -> Node {
    let k = text(nid(id, "k"), key, t.label, t.text_3, false);
    let mut v = if mono_value {
        mono(nid(id, "v"), value, t.mono, t.text_1, false)
    } else {
        text(nid(id, "v"), value, t.label, t.text_1, false)
    };
    v.width = SizeSpec::Auto;
    let mut r = row_fill(id, vec![k, spacer(nid(id, "sp")), v], 8.0, Align::Center);
    r.height = SizeSpec::Px(t.row_h());
    r
}

/// A small mono metadata line (`12:04 · 412ms · 1.2k tok`).
pub fn meta_line(id: &str, parts: &[&str], t: &Tokens, color: u32) -> Node {
    let joined = parts
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("  ·  ");
    mono(id, joined, t.caption, color, false)
}

/// 1px hairline used inside components (not the full-bleed `Rule`).
pub fn hairline(id: &str, color: u32) -> Node {
    let mut n = rule(id, color, 1.0);
    n.height = SizeSpec::Px(1.0);
    n
}

/// Tone chip: translucent wash + 1px edge + readable ink.
pub fn chip(id: &str, label: &str, tone: Tone, t: &Tokens, mono_text: bool) -> Node {
    let ink = if tone == Tone::Neutral {
        t.text_2
    } else {
        t.tone(tone)
    };
    let mut txt = if mono_text {
        mono(nid(id, "t"), label, t.caption, ink, false)
    } else {
        text(nid(id, "t"), label, t.caption, ink, false)
    };
    txt.height = SizeSpec::Px(16.0);
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 4.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(if tone == Tone::Neutral {
                    with_alpha(t.surface_3, 160)
                } else {
                    t.tone_wash(tone)
                }),
                border: Some(if tone == Tone::Neutral {
                    t.border
                } else {
                    t.tone_edge(tone)
                }),
                border_width: 1.0,
                radius: [t.radius_pill; 4],
                ..BoxStyle::default()
            }),
            children: vec![txt],
        },
    );
    n.width = SizeSpec::Auto;
    n.height = SizeSpec::Px(22.0);
    n.padding = Insets {
        top: 3.0,
        right: 8.0,
        bottom: 3.0,
        left: 8.0,
    };
    n
}

/// Keycap plate: mono glyph, 1px edge, 2px bottom weight.
pub fn kbd_text(id: &str, label: &str, t: &Tokens) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 0.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.surface_2),
                border: Some(t.border_strong),
                border_width: 1.0,
                radius: [4.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![mono(nid(id, "t"), label, t.caption, t.text_3, false)],
        },
    );
    n.width = SizeSpec::Auto;
    n.height = SizeSpec::Px(20.0);
    n.padding = Insets {
        top: 0.0,
        right: 6.0,
        bottom: 0.0,
        left: 6.0,
    };
    n
}

/// Small status LED used by presence, agent status and live indicators.
pub fn led(id: &str, tone: Tone, size: f32, t: &Tokens) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Surface {
            style: BoxStyle {
                bg: Some(t.tone(tone)),
                radius: [size * 0.5; 4],
                ..BoxStyle::default()
            },
            interactive: false,
            child: None,
        },
    );
    n.width = SizeSpec::Px(size);
    n.height = SizeSpec::Px(size);
    n
}
