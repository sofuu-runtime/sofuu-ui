//! Data-display components.
//!
//! Signature rule: **quiet chrome, loud numbers**. Metadata is mono and muted;
//! the number is the only element allowed to be large. Separators are inset
//! after the leading glyph, never full-bleed.

use serde_json::Value;

use crate::ir::{
    Align, Axis, BoxStyle, Insets, Node, NodeKind, ProgressData, ProgressVariant, SizeSpec,
};
use crate::kit::compose::{
    actions, chip, col, col_auto, hairline, icon, mono, nid, require_id, row_fill, spacer, text,
    tone,
};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitOutput, KitResult};
use crate::theme::Tone;

/// Circular avatar plate with initials fallback.
pub(crate) fn avatar_plate(id: &str, name: &str, size: f32, t: &Tokens) -> Node {
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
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
                bg: Some(t.surface_3),
                border: Some(t.border),
                border_width: 1.0,
                radius: [size * 0.5; 4],
                ..BoxStyle::default()
            }),
            children: vec![text(
                nid(id, "t"),
                initials,
                (size * 0.34).max(9.0),
                t.text_2,
                false,
            )],
        },
    );
    n.width = SizeSpec::Px(size);
    n.height = SizeSpec::Px(size);
    n
}

/// `stat_row` — compact label/value/delta line.
pub fn stat_row(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let label = p.str("label").unwrap_or("");
    let value = p
        .str("value")
        .map(str::to_string)
        .unwrap_or_else(|| format_number(p.f32_or("number", 0.0), p));
    let mut kids = vec![col(
        nid(&id, "l"),
        vec![
            text(nid(&id, "lab"), label, t.label, t.text_3, false),
            mono(nid(&id, "v"), value, t.heading - 4.0, t.text_1, false),
        ],
        1.0,
        Align::Stretch,
    )];
    if let Some(delta) = p.str("delta").filter(|s| !s.is_empty()) {
        kids.push(delta_pill(
            &nid(&id, "d"),
            delta,
            p.bool_or("up", !delta.starts_with('-')),
            t,
        ));
    }
    let mut r = row_fill(id, kids, 12.0, Align::Center);
    r.height = SizeSpec::Px(t.row_h() + 8.0);
    Ok(KitOutput::new(r))
}

fn format_number(v: f32, p: &Props) -> String {
    let precision = p.get("precision").and_then(Value::as_u64).unwrap_or(2) as usize;
    format!("{v:.precision$}")
}

fn delta_pill(id: &str, value: &str, up: bool, t: &Tokens) -> Node {
    let tone = if up { Tone::Ok } else { Tone::Danger };
    let mut kids = vec![icon(
        nid(id, "i"),
        if up { "arrow-up" } else { "arrow-down" },
        11.0,
        t.tone(tone),
    )];
    kids.push(mono(nid(id, "v"), value, t.caption, t.tone(tone), false));
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 2.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.tone_wash(tone)),
                border: Some(t.tone_edge(tone)),
                border_width: 1.0,
                radius: [t.radius_pill; 4],
                ..BoxStyle::default()
            }),
            children: kids,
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

/// `delta` — standalone signed change pill.
pub fn delta(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("0");
    let up = p.bool_or("up", !value.starts_with('-'));
    Ok(KitOutput::new(delta_pill(&id, value, up, t)))
}

/// `key_value` — label/value row with a dotted leader.
pub fn key_value(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let key = p.str("label").or_else(|| p.str("key")).unwrap_or("");
    let value = p.str("value").unwrap_or("");
    let mut kids = vec![
        text(nid(&id, "k"), key, t.label, t.text_3, false),
        spacer(nid(&id, "sp")),
    ];
    kids.push(mono(nid(&id, "v"), value, t.label, t.text_1, false));
    let mut n = row_fill(id, kids, 10.0, Align::Center);
    n.height = SizeSpec::Px(t.row_h());
    Ok(KitOutput::new(n))
}

/// `description_list` — stacked key/value rows with hairline dividers.
pub fn description_list(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let key = item.get("label").and_then(Value::as_str).unwrap_or("");
        let value = item.get("value").and_then(Value::as_str).unwrap_or("");
        let row_id = nid(&id, &format!("r{i}"));
        let mut eq = vec![
            text(nid(&row_id, "k"), key, t.label, t.text_3, false),
            spacer(nid(&row_id, "sp")),
            mono(nid(&row_id, "v"), value, t.label, t.text_1, false),
        ];
        if let Some(tone_name) = item.get("tone").and_then(Value::as_str) {
            let tone = crate::kit::compose::tone_named(tone_name);
            let _ = eq.pop();
            eq.push(text(
                nid(&row_id, "vt"),
                value,
                t.label,
                t.tone(tone),
                false,
            ));
        }
        kids.push(row_fill(row_id, eq, 10.0, Align::Center));
        if i + 1 < p.array("items").len() && p.bool_or("dividers", true) {
            kids.push(hairline(&nid(&id, &format!("d{i}")), t.border));
        }
    }
    let mut n = col(id, kids, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `empty_state` — glyph, one-line title, body, single action.
pub fn empty_state(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    empty_like(
        p,
        t,
        p.str("icon").unwrap_or("archive"),
        Tone::Neutral,
        false,
    )
}

/// `error_state` — danger-toned empty state with a retry action.
pub fn error_state(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    empty_like(
        p,
        t,
        p.str("icon").unwrap_or("alert-triangle"),
        Tone::Danger,
        true,
    )
}

fn empty_like(p: &Props, t: &Tokens, glyph: &str, tone: Tone, retry: bool) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut plate = Node::new(
        nid(&id, "glyph"),
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 0.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(if tone == Tone::Neutral {
                    t.surface_2
                } else {
                    t.tone_wash(tone)
                }),
                border: Some(if tone == Tone::Neutral {
                    t.border
                } else {
                    t.tone_edge(tone)
                }),
                border_width: 1.0,
                radius: [999.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![icon(
                nid(&id, "i"),
                glyph,
                20.0,
                if tone == Tone::Neutral {
                    t.text_3
                } else {
                    t.tone(tone)
                },
            )],
        },
    );
    plate.width = SizeSpec::Px(52.0);
    plate.height = SizeSpec::Px(52.0);
    let mut kids = vec![plate];
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "title"), title, t.title, t.text_1, true));
    }
    if let Some(body) = p
        .str("text")
        .or_else(|| p.str("body"))
        .filter(|s| !s.is_empty())
    {
        kids.push(text(nid(&id, "body"), body, t.body, t.text_3, true));
    }
    let mut acts: Vec<Node> = Vec::new();
    let mut handles = Vec::new();
    if retry && p.array("actions").is_empty() {
        let a = crate::kit::compose::action_button(
            nid(&id, "retry"),
            p.str("retryLabel").unwrap_or("Retry"),
            Tone::Neutral,
            Some("refresh"),
            t,
        );
        handles.push(crate::kit::KitHandle::new(
            nid(&id, "retry"),
            crate::kit::KitEvent::Click,
        ));
        acts.push(a);
    } else {
        let (a, h) = actions(p, &id, t);
        acts.extend(a);
        handles.extend(h);
    }
    if !acts.is_empty() {
        kids.push(row_fill(nid(&id, "acts"), acts, 8.0, Align::Center));
    }
    let mut n = col(id, kids, 8.0, Align::Center);
    n.padding = Insets::all(24.0);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `loading_state` — indeterminate spinner plus label.
pub fn loading_state(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut spinner = Node::new(
        nid(&id, "sp"),
        NodeKind::Progress(ProgressData {
            value: p.f32_or("value", 0.0),
            variant: ProgressVariant::Circular,
            tone: tone(p),
            label: None,
            indeterminate: true,
        }),
    );
    spinner.width = SizeSpec::Px(28.0);
    spinner.height = SizeSpec::Px(28.0);
    let mut kids = vec![spinner];
    if let Some(label) = p
        .str("text")
        .or_else(|| p.str("label"))
        .filter(|s| !s.is_empty())
    {
        kids.push(text(nid(&id, "t"), label, t.body, t.text_3, false));
    }
    let mut n = col(id, kids, 10.0, Align::Center);
    n.padding = Insets::all(20.0);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `presence` — status LED plus label.
pub fn presence(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = tone(p);
    let mut kids = vec![crate::kit::compose::led(&nid(&id, "led"), tone, 8.0, t)];
    if let Some(label) = p
        .str("label")
        .or_else(|| p.str("text"))
        .filter(|s| !s.is_empty())
    {
        kids.push(text(nid(&id, "t"), label, t.caption, t.text_2, false));
    }
    let mut n = row_fill(id, kids, 6.0, Align::Center);
    n.height = SizeSpec::Px(20.0);
    Ok(KitOutput::new(n))
}

/// `meter` — segmented level bar with an optional caption.
pub fn meter(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.f32_or("value", 0.5).clamp(0.0, 1.0);
    let segments = p
        .get("segments")
        .and_then(Value::as_u64)
        .unwrap_or(5)
        .clamp(1, 24) as usize;
    let filled = (value * segments as f32).round() as usize;
    let tone = tone(p);
    let mut bars = Vec::new();
    for i in 0..segments {
        let mut bar = Node::new(
            nid(&id, &format!("s{i}")),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(if i < filled {
                        t.tone(tone)
                    } else {
                        t.surface_3
                    }),
                    radius: [2.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        bar.width = SizeSpec::Fill(1.0);
        bar.height = SizeSpec::Px(6.0);
        bars.push(bar);
    }
    let mut row = row_fill(nid(&id, "bars"), bars, 3.0, Align::Stretch);
    row.height = SizeSpec::Px(6.0);
    let mut kids = vec![row];
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "l"), label, t.caption, t.text_3, false));
    }
    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `rating` — star row, filled ink against a muted track.
pub fn rating(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = p
        .get("max")
        .and_then(Value::as_u64)
        .unwrap_or(5)
        .clamp(1, 10) as usize;
    let value = p.f32_or("value", 0.0).clamp(0.0, max as f32).round() as usize;
    let mut stars = Vec::new();
    for i in 0..max {
        stars.push(icon(
            nid(&id, &format!("s{i}")),
            if i < value { "star" } else { "star" },
            14.0,
            if i < value { t.text_1 } else { t.text_4 },
        ));
    }
    let mut n = row_fill(id, stars, 3.0, Align::Center);
    n.height = SizeSpec::Px(20.0);
    Ok(KitOutput::new(n))
}

/// `avatar_group` — overlapping-free row of avatar plates plus an overflow count.
pub fn avatar_group(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let size = p.f32_or("size", 28.0);
    let mut kids = Vec::new();
    let names = p.array("names");
    let shown = names
        .len()
        .min(p.get("max").and_then(Value::as_u64).unwrap_or(4) as usize);
    for i in 0..shown {
        let name = names[i].as_str().unwrap_or("?");
        kids.push(avatar_plate(&nid(&id, &format!("a{i}")), name, size, t));
    }
    if names.len() > shown {
        kids.push(chip(
            &nid(&id, "more"),
            &format!("+{}", names.len() - shown),
            Tone::Neutral,
            t,
            true,
        ));
    }
    let mut n = row_fill(id, kids, 6.0, Align::Center);
    n.height = SizeSpec::Px(size);
    Ok(KitOutput::new(n))
}

/// `timeline` — vertical event rail: dot, connector, title, mono meta.
pub fn timeline(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut rows = Vec::new();
    let items = p.array("items");
    for (i, item) in items.iter().enumerate() {
        let title = item.get("title").and_then(Value::as_str).unwrap_or("");
        let meta = item.get("meta").and_then(Value::as_str).unwrap_or("");
        let tone = item
            .get("tone")
            .and_then(Value::as_str)
            .map(crate::kit::compose::tone_named)
            .unwrap_or(Tone::Neutral);
        let row_id = nid(&id, &format!("r{i}"));
        let mut rail = vec![crate::kit::compose::led(&nid(&row_id, "dot"), tone, 8.0, t)];
        if i + 1 < items.len() {
            let mut line = Node::new(
                nid(&row_id, "line"),
                NodeKind::Surface {
                    style: BoxStyle {
                        bg: Some(t.border),
                        radius: [1.0; 4],
                        ..BoxStyle::default()
                    },
                    interactive: false,
                    child: None,
                },
            );
            line.width = SizeSpec::Px(1.0);
            line.height = SizeSpec::Px(20.0);
            rail.push(line);
        }
        let rail_col = col_auto(nid(&row_id, "rail"), rail, 2.0, Align::Center);
        let mut body = vec![text(nid(&row_id, "t"), title, t.body, t.text_1, true)];
        if !meta.is_empty() {
            body.push(mono(nid(&row_id, "m"), meta, t.caption, t.text_4, false));
        }
        let content = col(nid(&row_id, "c"), body, 2.0, Align::Stretch);
        let mut row = row_fill(row_id, vec![rail_col, content], 10.0, Align::Start);
        row.height = SizeSpec::Auto;
        rows.push(row);
    }
    let mut n = col(id, rows, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}
