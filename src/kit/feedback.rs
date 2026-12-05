//! Feedback and status components.
//!
//! Signature rule: **state is a stamp**. Every status surface carries either a
//! 2px tone rail or a mono stamp with a timestamp; there are no floating pills
//! and no emoji. Progress is always labelled with its own fraction.

use serde_json::Value;

use crate::fx::{FxKind, FxSpec};
use crate::ir::{
    Align, Axis, BoxStyle, Insets, Node, NodeKind, ProgressData, ProgressVariant, SizeSpec,
    StackAlign,
};
use crate::kit::compose::{
    col, icon, led, mono, nid, pressable, require_id, row_fill, spacer, tap_target, text,
    text_action, tone,
};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitEvent, KitHandle, KitOutput, KitResult};
use crate::theme::Tone;

/// `alert` — tone panel with a 2px left rail, glyph, copy and actions.
pub fn alert(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = tone(p);
    let mut rail = Node::new(
        nid(&id, "rail"),
        NodeKind::Surface {
            style: BoxStyle {
                bg: Some(t.tone(tone)),
                radius: [1.0; 4],
                ..BoxStyle::default()
            },
            interactive: false,
            child: None,
        },
    );
    rail.width = SizeSpec::Px(2.0);
    rail.height = SizeSpec::Fill(1.0);
    let glyph = p.str("icon").unwrap_or(match tone {
        Tone::Danger => "alert-triangle",
        Tone::Warn => "alert-circle",
        Tone::Ok => "check-circle",
        Tone::Info => "info",
        Tone::Neutral => "info",
    });
    let mut copy = Vec::new();
    let mut head = vec![icon(nid(&id, "i"), glyph, 15.0, t.tone(tone))];
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "t"), title, t.label, t.text_1, false));
    }
    if let Some(stamp) = p.str("stamp").filter(|s| !s.is_empty()) {
        head.push(spacer(nid(&id, "sp")));
        head.push(mono(nid(&id, "s"), stamp, t.caption - 1.0, t.text_3, false));
    }
    if head.len() > 1 {
        copy.push(row_fill(nid(&id, "h"), head, 7.0, Align::Center));
    }
    if let Some(body) = p.str("body").or_else(|| p.str("text")) {
        copy.push(text(nid(&id, "b"), body, t.caption + 1.0, t.text_2, true));
    }
    let mut handles = Vec::new();
    if let Some(action) = p.str("action").filter(|s| !s.is_empty()) {
        let aid = nid(&id, "a");
        copy.push(text_action(aid.clone(), action, t.text_1, t));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    let mut plate = Node::new(
        nid(&id, "plate"),
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Stretch,
            gap: 10.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.tone_wash(tone)),
                border: Some(t.tone_edge(tone)),
                border_width: 1.0,
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: vec![rail, col(nid(&id, "c"), copy, 5.0, Align::Stretch)],
        },
    );
    plate.width = SizeSpec::Fill(1.0);
    plate.padding = Insets {
        top: 9.0,
        right: 11.0,
        bottom: 9.0,
        left: 9.0,
    };
    let mut n = row_fill(id, vec![plate], 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `skeleton` — shimmering placeholder bars and an optional avatar disc.
pub fn skeleton(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let rows = p
        .get("rows")
        .and_then(Value::as_u64)
        .unwrap_or(3)
        .clamp(1, 12) as usize;
    let mut lines = Vec::new();
    for i in 0..rows {
        let frac = if i + 1 == rows { 0.62 } else { 1.0 };
        let mut bar = Node::new(
            nid(&id, &format!("r{i}")),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(t.surface_2),
                    radius: [3.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        bar.width = SizeSpec::Fill(frac);
        bar.height = SizeSpec::Px(9.0);
        bar.fx = vec![FxSpec::new(FxKind::Shimmer)];
        lines.push(bar);
    }
    let stack = col(nid(&id, "lines"), lines, 8.0, Align::Stretch);
    let mut kids = Vec::new();
    if p.bool_or("avatar", false) {
        let mut disc = Node::new(
            nid(&id, "av"),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(t.surface_2),
                    radius: [20.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        disc.width = SizeSpec::Px(36.0);
        disc.height = SizeSpec::Px(36.0);
        disc.fx = vec![FxSpec::new(FxKind::Shimmer)];
        kids.push(row_fill(
            nid(&id, "top"),
            vec![disc, stack],
            12.0,
            Align::Start,
        ));
    } else {
        kids.push(stack);
    }
    let mut n = col(id, kids, 10.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `badge` — capsule count, mono face, tone wash.
pub fn badge(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = tone(p);
    let label = p.str("label").or_else(|| p.str("text")).unwrap_or("");
    let mut kids = Vec::new();
    if p.bool_or("dot", false) {
        kids.push(led(&nid(&id, "d"), tone, 6.0, t));
    }
    if !label.is_empty() {
        kids.push(mono(
            nid(&id, "t"),
            label,
            t.caption - 1.0,
            t.tone(tone),
            false,
        ));
    }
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
    n.height = SizeSpec::Px(18.0);
    n.padding = Insets {
        top: 0.0,
        right: 6.0,
        bottom: 0.0,
        left: 6.0,
    };
    Ok(KitOutput::new(n))
}

/// `status_bar` — LED, label, mono telemetry, action.
pub fn status_bar(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = tone(p);
    let mut kids = vec![led(&nid(&id, "l"), tone, 7.0, t)];
    if let Some(label) = p.str("label").or_else(|| p.str("text")) {
        kids.push(text(nid(&id, "t"), label, t.label, t.text_2, false));
    }
    kids.push(spacer(nid(&id, "sp")));
    for (i, part) in p.array("meta").iter().enumerate() {
        if let Some(s) = part.as_str() {
            kids.push(mono(
                nid(&id, &format!("m{i}")),
                s,
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
    }
    let mut handles = Vec::new();
    if let Some(action) = p.str("action").filter(|s| !s.is_empty()) {
        let aid = nid(&id, "a");
        kids.push(text_action(aid.clone(), action, t.text_1, t));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    let mut n = row_fill(id, kids, 8.0, Align::Center);
    n.height = SizeSpec::Px(t.control_h().max(28.0));
    n.padding = Insets {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 8.0,
    };
    crate::kit::compose::set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_1),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `progress_line` — label row, linear meter, mono fraction.
pub fn progress_line(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.f32_or("value", 0.0).clamp(0.0, 1.0);
    let mut head = vec![text(
        nid(&id, "t"),
        p.str("label").unwrap_or(""),
        t.caption,
        t.text_2,
        false,
    )];
    head.push(spacer(nid(&id, "sp")));
    head.push(mono(
        nid(&id, "v"),
        format!("{:.0}%", value * 100.0),
        t.caption,
        t.text_3,
        false,
    ));
    let mut meter = Node::new(
        nid(&id, "meter"),
        NodeKind::Progress(ProgressData {
            value,
            variant: ProgressVariant::Linear,
            tone: tone(p),
            label: None,
            indeterminate: p.bool_or("indeterminate", false),
        }),
    );
    meter.width = SizeSpec::Fill(1.0);
    meter.height = SizeSpec::Px(4.0);
    let head_id = nid(&id, "h");
    let mut n = col(
        id,
        vec![row_fill(head_id, head, 8.0, Align::Center), meter],
        7.0,
        Align::Stretch,
    );
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `toast_stack` — up to three plates, newest first, each with a tone rail.
pub fn toast_stack(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().take(3).enumerate() {
        let tone = crate::kit::compose::tone_named(
            item.get("tone")
                .and_then(Value::as_str)
                .unwrap_or("neutral"),
        );
        let title = item.get("title").and_then(Value::as_str).unwrap_or("");
        let body = item.get("text").and_then(Value::as_str).unwrap_or("");
        let tid = nid(&id, &format!("t{i}"));
        let mut rail = Node::new(
            nid(&tid, "rail"),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(t.tone(tone)),
                    radius: [1.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        rail.width = SizeSpec::Px(2.0);
        rail.height = SizeSpec::Fill(1.0);
        let mut copy = vec![text(
            nid(&tid, "t"),
            title,
            t.caption + 1.0,
            t.text_1,
            false,
        )];
        if !body.is_empty() {
            copy.push(text(nid(&tid, "b"), body, t.caption, t.text_3, true));
        }
        let mut plate = Node::new(
            tid.clone(),
            NodeKind::Container {
                axis: Axis::Row,
                align: Align::Stretch,
                gap: 8.0,
                fold_width: None,
                scrollable: false,
                interactive: false,
                style: Some(BoxStyle {
                    bg: Some(t.surface_1),
                    border: Some(t.border),
                    border_width: 1.0,
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
                children: vec![rail, col(nid(&tid, "c"), copy, 2.0, Align::Stretch)],
            },
        );
        plate.width = SizeSpec::Fill(1.0);
        plate.min_height = t.control_h().max(28.0);
        plate.padding = Insets::all(9.0);
        if let NodeKind::Container { interactive, .. } = &mut plate.kind {
            *interactive = true;
        }
        plate.fx = vec![FxSpec::new(FxKind::Enter)
            .with_slide(0.0, 8.0)
            .with_delay_ms(i as f32 * 40.0)];
        kids.push(plate);
        handles.push(KitHandle::indexed(tid, KitEvent::Dismiss, i));
    }
    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    n = n.with_max_size(Some(p.f32_or("width", 360.0)), None);
    Ok(KitOutput::with_handles(n, handles))
}

/// `checklist` — drawn check plates with a done strike.
pub fn checklist(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        let done = item.get("done").and_then(Value::as_bool).unwrap_or(false);
        let cid = nid(&id, &format!("c{i}"));
        let mut box_children = vec![];
        if done {
            box_children.push(icon(nid(&cid, "ck"), "check", 11.0, t.ink_fg));
        }
        let mut plate = Node::new(
            nid(&cid, "box"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: if done { Some(t.ink_bg) } else { None },
                    border: if done { None } else { Some(t.border_strong) },
                    border_width: if done { 0.0 } else { 1.5 },
                    radius: [4.0; 4],
                    ..BoxStyle::default()
                }),
                children: box_children,
            },
        );
        plate.width = SizeSpec::Px(16.0);
        plate.height = SizeSpec::Px(16.0);
        let mut row = row_fill(
            nid(&cid, "in"),
            vec![
                plate,
                text(
                    nid(&cid, "t"),
                    label,
                    t.body,
                    if done { t.text_3 } else { t.text_2 },
                    false,
                ),
            ],
            9.0,
            Align::Center,
        );
        row.height = SizeSpec::Px(t.control_h());
        let mut btn = pressable(cid.clone(), row, false);
        btn.width = SizeSpec::Fill(1.0);
        kids.push(btn);
        handles.push(KitHandle::indexed(cid, KitEvent::Change, i));
    }
    let mut n = col(id, kids, 2.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `notification_bell` — bell plate with a count stamp beside it.
pub fn notification_bell(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let count = p.get("count").and_then(Value::as_u64).unwrap_or(0).min(99);
    let mut kids = vec![icon(
        nid(&id, "i"),
        "bell",
        19.0,
        if count > 0 { t.text_1 } else { t.text_3 },
    )];
    if count > 0 {
        let mut stamp = Node::new(
            nid(&id, "b"),
            NodeKind::Container {
                axis: Axis::Row,
                align: Align::Center,
                gap: 0.0,
                fold_width: None,
                scrollable: false,
                interactive: false,
                style: Some(BoxStyle {
                    bg: Some(t.tone_wash(Tone::Danger)),
                    border: Some(t.tone_edge(Tone::Danger)),
                    border_width: 1.0,
                    radius: [t.radius_pill; 4],
                    ..BoxStyle::default()
                }),
                children: vec![mono(nid(&id, "n"), count.to_string(), 9.0, t.danger, false)],
            },
        );
        stamp.width = SizeSpec::Auto;
        stamp.height = SizeSpec::Px(15.0);
        stamp.padding = Insets {
            top: 0.0,
            right: 4.0,
            bottom: 0.0,
            left: 4.0,
        };
        kids.push(stamp);
    }
    let row = {
        let mut r = row_fill(nid(&id, "in"), kids, 5.0, Align::Center);
        r.height = SizeSpec::Px(24.0);
        r
    };
    let n = tap_target(id.clone(), row, t);
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Click)],
    ))
}

/// `connection_state` — link glyph, latency stamp, tone LED.
/// `connection_state` — link glyph, latency stamp, tone LED.
pub fn connection_state(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = tone(p);
    let glyph = match tone {
        Tone::Danger => "wifi-off",
        Tone::Warn => "wifi",
        _ => "wifi",
    };
    let mut kids = vec![
        led(&nid(&id, "l"), tone, 6.0, t),
        icon(nid(&id, "i"), glyph, 14.0, t.text_3),
    ];
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "t"), label, t.caption, t.text_2, false));
    }
    if let Some(latency) = p.str("latency").filter(|s| !s.is_empty()) {
        kids.push(mono(
            nid(&id, "m"),
            latency,
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let mut n = row_fill(id, kids, 6.0, Align::Center);
    n.height = SizeSpec::Px(22.0);
    Ok(KitOutput::new(n))
}
