//! Assistant / agent surfaces.
//!
//! Signature rule: **a ledger, not a conversation**. Entries are full-width
//! rows with a mono speaker stamp in a fixed left column; tool work is a
//! receipt with a status stamp; reasoning is a rail with numbered steps.
//! No bubbles, no avatars, no typing dots.

use serde_json::Value;

use crate::fx::{FxKind, FxSpec};
use crate::ir::{
    Align, Axis, BoxStyle, Insets, KeyboardHint, Node, NodeKind, SizeSpec, StackAlign, TextAreaData,
};
use crate::kit::compose::{
    actions, col, col_auto, hairline, icon, mono, nid, pressable, require_id, row_fill, spacer,
    text,
};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitEvent, KitHandle, KitOutput, KitResult};
use crate::theme::Tone;

fn stamp(id: &str, label: &str, t: &Tokens) -> Node {
    let mut n = mono(id, label, t.caption - 1.0, t.text_4, false);
    n.width = SizeSpec::Px(72.0);
    n
}

/// `agent_message` — ledger entry: mono speaker stamp, body, meta foot.
pub fn agent_message(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let role = p.str("role").unwrap_or("agent");
    let speaker = p.str("speaker").unwrap_or(match role {
        "user" => "YOU",
        "system" => "SYSTEM",
        "tool" => "TOOL",
        _ => "AGENT",
    });
    let mut body = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        body.push(text(nid(&id, "t"), title, t.title, t.text_1, true));
    }
    if let Some(content) = p.str("text").or_else(|| p.str("body")) {
        body.push(text(nid(&id, "b"), content, t.body, t.text_2, true));
    }
    let mut handles = Vec::new();
    let (acts, ah) = actions(p, &id, t);
    handles.extend(ah);
    if !acts.is_empty() {
        body.push(row_fill(nid(&id, "acts"), acts, 8.0, Align::Start));
    }
    if let Some(meta) = p.str("meta").filter(|s| !s.is_empty()) {
        body.push(mono(nid(&id, "m"), meta, t.caption - 1.0, t.text_4, false));
    }
    let mut left = vec![stamp(&nid(&id, "s"), speaker, t)];
    if let Some(model) = p.str("model").filter(|s| !s.is_empty()) {
        left.push(mono(
            nid(&id, "mod"),
            model,
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    let mut body_row = row_fill(
        nid(&id, "row"),
        vec![
            col_auto(nid(&id, "l"), left, 3.0, Align::Stretch),
            col(nid(&id, "body"), body, 6.0, Align::Stretch),
        ],
        14.0,
        Align::Start,
    );
    body_row.padding = Insets {
        top: 12.0,
        right: 0.0,
        bottom: 12.0,
        left: 0.0,
    };
    let rule_id = nid(&id, "rule");
    let mut n = col(
        id,
        vec![hairline(&rule_id, t.border), body_row],
        0.0,
        Align::Stretch,
    );
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `tool_call` — receipt: mono tool path, status stamp, args, one-line result.
pub fn tool_call(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tool = p.str("tool").or_else(|| p.str("name")).unwrap_or("tool");
    let tone = if p.str("status").map(|s| s == "error").unwrap_or(false) {
        Tone::Danger
    } else {
        Tone::Ok
    };
    let mut head = vec![
        icon(
            nid(&id, "i"),
            p.str("icon").unwrap_or("terminal"),
            14.0,
            t.text_3,
        ),
        mono(nid(&id, "tool"), tool, t.caption + 1.0, t.text_1, false),
        spacer(nid(&id, "sp")),
    ];
    if let Some(status) = p.str("status") {
        head.push(mono(
            nid(&id, "st"),
            status.to_uppercase(),
            t.caption - 1.0,
            t.tone(tone),
            false,
        ));
    }
    if let Some(dur) = p.str("duration").filter(|s| !s.is_empty()) {
        head.push(mono(nid(&id, "d"), dur, t.caption - 1.0, t.text_4, false));
    }
    let mut kids = vec![row_fill(nid(&id, "h"), head, 7.0, Align::Center)];
    if let Some(args) = p.str("args").filter(|s| !s.is_empty()) {
        let mut block = Node::new(
            nid(&id, "args"),
            NodeKind::Container {
                axis: Axis::Column,
                align: Align::Stretch,
                gap: 0.0,
                fold_width: None,
                scrollable: false,
                interactive: false,
                style: Some(BoxStyle {
                    bg: Some(t.surface_0),
                    border: Some(t.border),
                    border_width: 1.0,
                    radius: [4.0; 4],
                    ..BoxStyle::default()
                }),
                children: vec![mono(nid(&id, "a"), args, t.mono, t.text_2, true)],
            },
        );
        block.width = SizeSpec::Fill(1.0);
        block.padding = Insets {
            top: 6.0,
            right: 8.0,
            bottom: 6.0,
            left: 8.0,
        };
        kids.push(block);
    }
    if let Some(result) = p.str("result").filter(|s| !s.is_empty()) {
        let mut line = vec![icon(nid(&id, "ri"), "corner-down-left", 11.0, t.text_4)];
        line.push(mono(nid(&id, "r"), result, t.caption, t.text_3, true));
        kids.push(row_fill(nid(&id, "rl"), line, 5.0, Align::Start));
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 7.0,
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
            children: kids,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.padding = Insets::all(9.0);
    Ok(KitOutput::new(n))
}

/// `reasoning` — numbered rail, mono steps, optional collapsed remainder.
pub fn reasoning(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut head = vec![mono(
        nid(&id, "k"),
        p.str("title").unwrap_or("REASONING").to_uppercase(),
        t.caption - 1.0,
        t.text_4,
        false,
    )];
    head.push(spacer(nid(&id, "sp")));
    if let Some(meta) = p.str("meta").filter(|s| !s.is_empty()) {
        head.push(mono(nid(&id, "m"), meta, t.caption - 1.0, t.text_4, false));
    }
    let mut kids = vec![row_fill(nid(&id, "h"), head, 8.0, Align::Center)];
    let steps = p.array("steps");
    for (i, step) in steps.iter().enumerate() {
        let line = step.as_str().unwrap_or("");
        let sid = nid(&id, &format!("s{i}"));
        let mut node = vec![
            mono(
                nid(&sid, "n"),
                format!("{:02}", i + 1),
                t.caption - 1.0,
                t.text_4,
                false,
            ),
            text(nid(&sid, "t"), line, t.caption + 1.0, t.text_3, true),
        ];
        let mut marker = Node::new(
            nid(&sid, "dot"),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(t.border_strong),
                    radius: [2.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        marker.width = SizeSpec::Px(4.0);
        marker.height = SizeSpec::Px(4.0);
        node.insert(0, marker);
        let mut row = row_fill(sid, node, 8.0, Align::Start);
        row.height = SizeSpec::Auto;
        kids.push(row);
    }
    if let Some(more) = p.str("collapsed").filter(|s| !s.is_empty()) {
        kids.push(mono(
            nid(&id, "more"),
            more,
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let mut rail = Node::new(
        nid(&id, "rail"),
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
    rail.width = SizeSpec::Px(1.0);
    rail.height = SizeSpec::Fill(1.0);
    let content = col(nid(&id, "cbody"), kids, 6.0, Align::Stretch);
    let mut n = row_fill(id, vec![rail, content], 10.0, Align::Stretch);
    n.padding = Insets {
        top: 8.0,
        right: 0.0,
        bottom: 8.0,
        left: 0.0,
    };
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `composer` — prompt field with attach, model stamp and a mono send hint.
pub fn composer(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let area_id = nid(&id, "area");
    let area = Node::new(
        area_id.clone(),
        NodeKind::TextArea(TextAreaData {
            value: p.str("value").unwrap_or("").to_string(),
            placeholder: p
                .str("placeholder")
                .unwrap_or("Ask, plan or paste context…")
                .to_string(),
            rows: p
                .get("rows")
                .and_then(Value::as_u64)
                .unwrap_or(3)
                .clamp(1, 12) as u32,
            tone: Tone::Neutral,
            secure: false,
            max_len: 0,
            keyboard: KeyboardHint::Text,
        }),
    );
    let mut area = area;
    area.width = SizeSpec::Fill(1.0);
    area.height = SizeSpec::Auto;
    let mut foot = vec![
        icon(nid(&id, "clip"), "paperclip", 15.0, t.text_3),
        icon(nid(&id, "code"), "code", 15.0, t.text_3),
        spacer(nid(&id, "sp")),
    ];
    if let Some(model) = p.str("model").filter(|s| !s.is_empty()) {
        foot.push(mono(
            nid(&id, "model"),
            model,
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    foot.push(mono(
        nid(&id, "hint"),
        "⏎",
        t.caption - 1.0,
        t.text_4,
        false,
    ));
    let send_id = nid(&id, "send");
    let send = Node::new(
        nid(&send_id, "s"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.ink_bg),
                radius: [999.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![icon(nid(&id, "si"), "arrow-up", 15.0, t.ink_fg)],
        },
    );
    let mut send = send;
    send.width = SizeSpec::Px(30.0);
    send.height = SizeSpec::Px(30.0);
    let mut send_btn = pressable(send_id.clone(), send, false);
    send_btn.min_width = t.control_h().max(28.0);
    send_btn.min_height = t.control_h().max(28.0);
    foot.push(send_btn);
    let foot_id = nid(&id, "f");
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 8.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.surface_1),
                border: Some(t.border_strong),
                border_width: 1.0,
                radius: [t.radius_card; 4],
                ..BoxStyle::default()
            }),
            children: vec![area, row_fill(foot_id, foot, 10.0, Align::Center)],
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.padding = Insets::all(12.0);
    Ok(KitOutput::with_handles(
        n,
        vec![
            KitHandle::new(send_id, KitEvent::Click),
            KitHandle::new(area_id, KitEvent::Change),
        ],
    ))
}

/// `citation` — bracketed index, source title, mono domain.
pub fn citation(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let index = p.get("index").and_then(Value::as_u64).unwrap_or(1).min(99);
    let mut bracket = Node::new(
        nid(&id, "br"),
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 0.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.surface_2),
                radius: [3.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![mono(
                nid(&id, "n"),
                format!("{index}"),
                9.0,
                t.text_2,
                false,
            )],
        },
    );
    bracket.width = SizeSpec::Px(16.0);
    bracket.height = SizeSpec::Px(16.0);
    bracket = bracket.with_max_size(Some(16.0), None);
    let mut kids = vec![bracket];
    if let Some(title) = p.str("title").or_else(|| p.str("label")) {
        kids.push(text(nid(&id, "t"), title, t.caption, t.text_2, false));
    }
    if let Some(url) = p.str("domain").or_else(|| p.str("url")) {
        kids.push(mono(nid(&id, "u"), url, t.caption - 1.0, t.text_4, false));
    }
    let mut n = row_fill(id.clone(), kids, 5.0, Align::Center);
    if let NodeKind::Container { interactive, .. } = &mut n.kind {
        *interactive = true;
    }
    n.height = SizeSpec::Auto;
    n.min_height = t.control_h().max(22.0);
    n.padding = Insets {
        top: 0.0,
        right: 6.0,
        bottom: 0.0,
        left: 0.0,
    };
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Click)],
    ))
}

/// `diff_block` — file stamp, +/- counts, gutter-aligned mono lines.
pub fn diff_block(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut head = vec![icon(nid(&id, "i"), "file-text", 13.0, t.text_3)];
    head.push(mono(
        nid(&id, "f"),
        p.str("file").or_else(|| p.str("path")).unwrap_or("file"),
        t.caption,
        t.text_2,
        false,
    ));
    head.push(spacer(nid(&id, "sp")));
    let added = p.get("added").and_then(Value::as_u64).unwrap_or(0);
    let removed = p.get("removed").and_then(Value::as_u64).unwrap_or(0);
    head.push(mono(
        nid(&id, "a"),
        format!("+{added}"),
        t.caption - 1.0,
        t.ok,
        false,
    ));
    head.push(mono(
        nid(&id, "d"),
        format!("-{removed}"),
        t.caption - 1.0,
        t.danger,
        false,
    ));
    let mut kids = vec![
        row_fill(nid(&id, "h"), head, 7.0, Align::Center),
        hairline(&nid(&id, "r0"), t.border),
    ];
    for (i, line) in p.array("lines").iter().enumerate() {
        let kind = line
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("context");
        let content = line
            .get("text")
            .and_then(Value::as_str)
            .or_else(|| line.as_str())
            .unwrap_or("");
        let (sign, tone) = match kind {
            "add" => ("+", Tone::Ok),
            "del" | "remove" => ("-", Tone::Danger),
            _ => (" ", Tone::Neutral),
        };
        let lid = nid(&id, &format!("l{i}"));
        let mut cells = vec![mono(
            nid(&lid, "s"),
            sign,
            t.mono,
            if kind == "context" {
                t.text_4
            } else {
                t.tone(tone)
            },
            false,
        )];
        cells.push(mono(nid(&lid, "t"), content, t.mono, t.text_2, false));
        let mut row = row_fill(lid.clone(), cells, 6.0, Align::Start);
        row.height = SizeSpec::Px(20.0);
        if kind != "context" {
            crate::kit::compose::set_style(
                &mut row,
                Some(BoxStyle {
                    bg: Some(t.tone_wash(tone)),
                    radius: [0.0; 4],
                    ..BoxStyle::default()
                }),
            );
        }
        kids.push(row);
    }
    let _ = (added, removed);
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 0.0,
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
            children: kids,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.padding = Insets {
        top: 7.0,
        right: 8.0,
        bottom: 7.0,
        left: 8.0,
    };
    Ok(KitOutput::new(n))
}

/// `agent_status` — pulsing LED, phase, elapsed and token stamps.
pub fn agent_status(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = crate::kit::compose::tone(p);
    let mut dot = Node::new(
        nid(&id, "dot"),
        NodeKind::Surface {
            style: BoxStyle {
                bg: Some(t.tone(tone)),
                radius: [4.0; 4],
                ..BoxStyle::default()
            },
            interactive: false,
            child: None,
        },
    );
    dot.width = SizeSpec::Px(8.0);
    dot.height = SizeSpec::Px(8.0);
    let mut pulse = FxSpec::new(FxKind::PulseRing).with_tone(tone);
    pulse.radius = 14.0;
    pulse.intensity = 0.9;
    dot.fx = vec![pulse];
    let mut kids = vec![dot];
    kids.push(text(
        nid(&id, "t"),
        p.str("phase")
            .or_else(|| p.str("label"))
            .unwrap_or("Working"),
        t.caption,
        t.text_2,
        false,
    ));
    kids.push(spacer(nid(&id, "sp")));
    if let Some(elapsed) = p.str("elapsed").filter(|s| !s.is_empty()) {
        kids.push(mono(
            nid(&id, "e"),
            elapsed,
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    if let Some(tokens) = p.str("tokens").filter(|s| !s.is_empty()) {
        kids.push(mono(
            nid(&id, "k"),
            tokens,
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let mut n = row_fill(id, kids, 8.0, Align::Center);
    n.height = SizeSpec::Px(24.0);
    Ok(KitOutput::new(n))
}

/// `artifact` — 2px ink cap, glyph, mono name, kind stamp, actions.
pub fn artifact(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut cap = Node::new(
        nid(&id, "cap"),
        NodeKind::Surface {
            style: BoxStyle {
                bg: Some(t.text_1),
                radius: [1.0; 4],
                ..BoxStyle::default()
            },
            interactive: false,
            child: None,
        },
    );
    cap.width = SizeSpec::Px(28.0);
    cap.height = SizeSpec::Px(2.0);
    let mut head = vec![
        icon(
            nid(&id, "i"),
            p.str("icon").unwrap_or("file-text"),
            16.0,
            t.text_3,
        ),
        mono(
            nid(&id, "n"),
            p.str("name")
                .or_else(|| p.str("title"))
                .unwrap_or("artifact"),
            t.caption + 1.0,
            t.text_1,
            false,
        ),
        spacer(nid(&id, "sp")),
    ];
    if let Some(kind) = p.str("kind").filter(|s| !s.is_empty()) {
        head.push(mono(
            nid(&id, "k"),
            kind.to_uppercase(),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let mut kids = vec![cap, row_fill(nid(&id, "h"), head, 8.0, Align::Center)];
    if let Some(meta) = p.str("meta").filter(|s| !s.is_empty()) {
        kids.push(mono(nid(&id, "m"), meta, t.caption - 1.0, t.text_4, false));
    }
    let (acts, handles) = actions(p, &id, t);
    if !acts.is_empty() {
        kids.push(row_fill(nid(&id, "a"), acts, 6.0, Align::Start));
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 7.0,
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
            children: kids,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.padding = Insets::all(11.0);
    Ok(KitOutput::with_handles(n, handles))
}
