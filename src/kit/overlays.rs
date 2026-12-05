//! Overlay components.
//!
//! Signature rule: **a plate over a scrim**, never a floating card with a heavy
//! shadow. Dialogs open with a mono kicker on the header strip and close with
//! the same hairline geometry; sheets carry a grabber, not a title bar.

use serde_json::Value;

use crate::ir::{Align, Axis, BoxStyle, Insets, Node, NodeKind, SizeSpec, StackAlign};
use crate::kit::compose::{
    action_button, body_children, close_button, col, hairline, icon, kbd_text, mono, nid,
    pressable, require_id, row_fill, spacer, text, text_action,
};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitEvent, KitHandle, KitOutput, KitResult};
use crate::theme::Tone;

fn panel_style(t: &Tokens, radius: f32) -> BoxStyle {
    BoxStyle {
        bg: Some(t.surface_1),
        border: Some(t.border),
        border_width: 1.0,
        radius: [radius; 4],
        shadow_blur: 32.0,
        shadow_offset_y: 12.0,
        shadow_color: Some(t.shadow),
        ..BoxStyle::default()
    }
}

fn overlay(id: String, align: StackAlign, child: Node, t: &Tokens, dismissable: bool) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Overlay {
            scrim: Some(t.scrim),
            dismissable,
            align,
            style: None,
            child: Some(Box::new(child)),
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Fill(1.0);
    n
}

fn header_strip(
    id: &str,
    kicker: &str,
    title: &str,
    t: &Tokens,
    close: bool,
) -> (Node, Option<KitHandle>) {
    let mut rows = Vec::new();
    if !kicker.is_empty() {
        rows.push(mono(
            nid(id, "k"),
            kicker.to_uppercase(),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let mut head = vec![text(nid(id, "t"), title, t.title, t.text_1, true)];
    head.push(spacer(nid(id, "sp")));
    if close {
        head.push(close_button(nid(id, "x"), 15.0, t.text_3, t));
    }
    rows.push(row_fill(nid(id, "row"), head, 10.0, Align::Center));
    let mut strip = col(nid(id, "h"), rows, 3.0, Align::Stretch);
    strip.height = SizeSpec::Auto;
    let handle = if close {
        Some(KitHandle::new(nid(id, "x"), KitEvent::Dismiss))
    } else {
        None
    };
    (strip, handle)
}

fn action_row(p: &Props, id: &str, t: &Tokens, align: Align) -> (Option<Node>, Vec<KitHandle>) {
    let mut nodes = Vec::new();
    let mut handles = Vec::new();
    for (i, a) in p.array("actions").iter().enumerate() {
        let label = a.get("label").and_then(Value::as_str).unwrap_or("Action");
        let tone = a
            .get("tone")
            .and_then(Value::as_str)
            .map(crate::kit::compose::tone_named)
            .unwrap_or(Tone::Neutral);
        let glyph = a.get("icon").and_then(Value::as_str);
        let aid = nid(id, &format!("a{i}"));
        nodes.push(action_button(aid.clone(), label, tone, glyph, t));
        handles.push(KitHandle::indexed(aid, KitEvent::Click, i));
    }
    if nodes.is_empty() {
        (None, handles)
    } else {
        (Some(row_fill(nid(id, "acts"), nodes, 8.0, align)), handles)
    }
}

/// `dialog` — scrim + centered plate with a mono kicker and action row.
pub fn dialog(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let (head, handle_opt) = header_strip(
        &nid(&id, "head"),
        p.str("kicker").unwrap_or("Dialog"),
        p.str("title").unwrap_or(""),
        t,
        p.bool_or("close", true),
    );
    let mut handles: Vec<KitHandle> = handle_opt.into_iter().collect();
    let mut kids = vec![head, hairline(&nid(&id, "rule"), t.border)];
    let body = body_children(p, "body", &id, t, 8.0)?;
    if !body.is_empty() {
        kids.push(col(nid(&id, "body"), body, 8.0, Align::Stretch));
    }
    let (acts, ah) = action_row(p, &id, t, Align::End);
    handles.extend(ah);
    if let Some(a) = acts {
        kids.push(a);
    }
    let mut panel = Node::new(
        nid(&id, "panel"),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 14.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(panel_style(t, t.radius_card)),
            children: kids,
        },
    );
    panel.width = SizeSpec::Px(p.f32_or("width", 400.0));
    panel.height = SizeSpec::Auto;
    panel.padding = Insets::all(18.0);
    let n = overlay(
        id,
        StackAlign::Center,
        panel,
        t,
        p.bool_or("dismissable", true),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `confirm_dialog` — compact plate with one destructive action emphasized.
pub fn confirm_dialog(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut head = vec![icon(nid(&id, "i"), "alert-triangle", 18.0, t.danger)];
    head.push(text(
        nid(&id, "t"),
        p.str("title").unwrap_or("Are you sure?"),
        t.title,
        t.text_1,
        true,
    ));
    let mut kids = vec![row_fill(nid(&id, "head"), head, 8.0, Align::Start)];
    if let Some(body) = p.str("body").or_else(|| p.str("text")) {
        kids.push(text(nid(&id, "b"), body, t.body, t.text_2, true));
    }
    let mut acts = Vec::new();
    let mut handles = Vec::new();
    let cancel = nid(&id, "cancel");
    acts.push(action_button(
        cancel.clone(),
        p.str("cancelLabel").unwrap_or("Cancel"),
        Tone::Neutral,
        None,
        t,
    ));
    handles.push(KitHandle::new(cancel, KitEvent::Dismiss));
    let go = nid(&id, "go");
    acts.push(action_button(
        go.clone(),
        p.str("confirmLabel").unwrap_or("Delete"),
        Tone::Danger,
        None,
        t,
    ));
    handles.push(KitHandle::new(go, KitEvent::Click));
    kids.push(row_fill(nid(&id, "acts"), acts, 8.0, Align::End));
    let mut panel = Node::new(
        nid(&id, "panel"),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 14.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(panel_style(t, t.radius_card)),
            children: kids,
        },
    );
    panel.width = SizeSpec::Px(p.f32_or("width", 340.0));
    panel.padding = Insets::all(18.0);
    let n = overlay(id, StackAlign::Center, panel, t, true);
    Ok(KitOutput::with_handles(n, handles))
}

/// `sheet` — bottom plate with a grabber and a scrollable body.
pub fn sheet(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut grabber = Node::new(
        nid(&id, "grab"),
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
    grabber.width = SizeSpec::Px(36.0);
    grabber.height = SizeSpec::Px(4.0);
    let mut kids = vec![row_fill(
        nid(&id, "grow"),
        vec![grabber],
        0.0,
        Align::Center,
    )];
    let (head, handle_opt) = header_strip(
        &nid(&id, "head"),
        p.str("kicker").unwrap_or(""),
        p.str("title").unwrap_or(""),
        t,
        p.bool_or("close", true),
    );
    let mut handles: Vec<KitHandle> = handle_opt.into_iter().collect();
    kids.push(head);
    let body = body_children(p, "body", &id, t, 10.0)?;
    if !body.is_empty() {
        let mut scroller = Node::new(
            nid(&id, "scroll"),
            NodeKind::Container {
                axis: Axis::Column,
                align: Align::Stretch,
                gap: 10.0,
                fold_width: None,
                scrollable: true,
                interactive: false,
                style: None,
                children: body,
            },
        );
        scroller.width = SizeSpec::Fill(1.0);
        scroller.height = SizeSpec::Px(p.f32_or("bodyHeight", 240.0));
        kids.push(scroller);
    }
    let (acts, ah) = action_row(p, &id, t, Align::End);
    handles.extend(ah);
    if let Some(a) = acts {
        kids.push(a);
    }
    let mut panel = Node::new(
        nid(&id, "panel"),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 12.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.surface_1),
                border: Some(t.border),
                border_width: 1.0,
                radius: [t.radius_card, t.radius_card, 0.0, 0.0],
                ..BoxStyle::default()
            }),
            children: kids,
        },
    );
    panel.width = SizeSpec::Fill(1.0);
    panel.height = SizeSpec::Auto;
    panel.padding = Insets {
        top: 12.0,
        right: t.gutter(),
        bottom: 20.0,
        left: t.gutter(),
    };
    let n = overlay(id, StackAlign::Bottom, panel, t, true);
    Ok(KitOutput::with_handles(n, handles))
}

/// `drawer` — side plate with a header and a vertical item spine.
pub fn drawer(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let (head, handle_opt) = header_strip(
        &nid(&id, "head"),
        p.str("kicker").unwrap_or("Panel"),
        p.str("title").unwrap_or(""),
        t,
        true,
    );
    let mut handles: Vec<KitHandle> = handle_opt.into_iter().collect();
    let mut kids = vec![head, hairline(&nid(&id, "rule"), t.border)];
    let body = body_children(p, "body", &id, t, 8.0)?;
    if !body.is_empty() {
        kids.push(col(nid(&id, "body"), body, 8.0, Align::Stretch));
    }
    let (acts, ah) = action_row(p, &id, t, Align::Start);
    handles.extend(ah);
    if let Some(a) = acts {
        kids.push(a);
    }
    let mut panel = Node::new(
        nid(&id, "panel"),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 14.0,
            fold_width: None,
            scrollable: true,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.surface_1),
                border: Some(t.border),
                border_width: 1.0,
                radius: [t.radius_card, 0.0, 0.0, t.radius_card],
                ..BoxStyle::default()
            }),
            children: kids,
        },
    );
    panel.width = SizeSpec::Px(p.f32_or("width", 320.0));
    panel.height = SizeSpec::Fill(1.0);
    panel.padding = Insets::all(16.0);
    let n = overlay(id, StackAlign::Right, panel, t, true);
    Ok(KitOutput::with_handles(n, handles))
}

/// `popover` — small anchored plate with a 2px ink cap.
pub fn popover(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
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
    cap.width = SizeSpec::Px(24.0);
    cap.height = SizeSpec::Px(2.0);
    let mut kids = vec![cap];
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "t"), title, t.label, t.text_1, false));
    }
    let body = body_children(p, "body", &id, t, 6.0)?;
    if !body.is_empty() {
        kids.push(col(nid(&id, "b"), body, 6.0, Align::Stretch));
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 8.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(panel_style(t, t.radius_control)),
            children: kids,
        },
    );
    n.width = SizeSpec::Px(p.f32_or("width", 240.0));
    n.padding = Insets::all(12.0);
    Ok(KitOutput::new(n))
}

/// `tooltip` — ink plate, 12px mono, no border radius above 4.
pub fn tooltip(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut label = text(
        nid(&id, "t"),
        p.str("text").or_else(|| p.str("label")).unwrap_or(""),
        t.caption,
        t.ink_fg,
        false,
    );
    label.width = SizeSpec::Auto;
    let mut plate = Node::new(
        nid(&id, "plate"),
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 5.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.ink_bg),
                radius: [4.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![label],
        },
    );
    plate.width = SizeSpec::Auto;
    plate.height = SizeSpec::Px(24.0);
    plate.padding = Insets {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 8.0,
    };
    let mut n = col(id, vec![plate], 0.0, Align::Center);
    n.width = SizeSpec::Auto;
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `toast` — 320px plate with a tone rail and one action.
pub fn toast(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = crate::kit::compose::tone(p);
    let mut handles = Vec::new();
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
    let mut col_kids = Vec::new();
    let mut head = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "t"), title, t.label, t.text_1, false));
    }
    if p.bool_or("dismissable", true) {
        head.push(spacer(nid(&id, "sp")));
        head.push(close_button(nid(&id, "x"), 13.0, t.text_4, t));
    }
    if !head.is_empty() {
        col_kids.push(row_fill(nid(&id, "h"), head, 8.0, Align::Center));
    }
    if let Some(body) = p.str("text").or_else(|| p.str("body")) {
        col_kids.push(text(nid(&id, "b"), body, t.caption + 1.0, t.text_2, true));
    }
    if let Some(action) = p.str("action").filter(|s| !s.is_empty()) {
        let aid = nid(&id, "a");
        col_kids.push(row_fill(
            nid(&id, "ar"),
            vec![text_action(aid.clone(), action, t.text_1, t)],
            6.0,
            Align::Center,
        ));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    let content = col(nid(&id, "c"), col_kids, 4.0, Align::Stretch);
    let mut plate = Node::new(
        nid(&id, "plate"),
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 10.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(panel_style(t, t.radius_control)),
            children: vec![rail, content],
        },
    );
    plate.width = SizeSpec::Px(p.f32_or("width", 320.0));
    plate.padding = Insets {
        top: 10.0,
        right: 10.0,
        bottom: 10.0,
        left: 10.0,
    };
    let mut n = row_fill(id, vec![plate], 0.0, Align::Start);
    n.height = SizeSpec::Auto;
    if p.bool_or("dismissable", true) {
        handles.push(KitHandle::new(nid(&n.id, "x"), KitEvent::Dismiss));
    }
    Ok(KitOutput::with_handles(n, handles))
}

/// `banner` — full-width tone bar with dismiss and action.
pub fn banner(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = crate::kit::compose::tone(p);
    let mut kids = vec![icon(
        nid(&id, "i"),
        p.str("icon").unwrap_or("info"),
        15.0,
        t.tone(tone),
    )];
    let mut copy = vec![text(
        nid(&id, "t"),
        p.str("title").or_else(|| p.str("text")).unwrap_or(""),
        t.label,
        t.text_1,
        true,
    )];
    if let Some(body) = p.str("body").filter(|s| !s.is_empty()) {
        copy.push(text(nid(&id, "b"), body, t.caption, t.text_2, true));
    }
    kids.push(col(nid(&id, "c"), copy, 2.0, Align::Stretch));
    kids.push(spacer(nid(&id, "sp")));
    let mut handles = Vec::new();
    if let Some(action) = p.str("action").filter(|s| !s.is_empty()) {
        let aid = nid(&id, "a");
        kids.push(text_action(aid.clone(), action, t.text_1, t));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    if p.bool_or("dismissable", true) {
        kids.push(close_button(nid(&id, "x"), 13.0, t.text_3, t));
        handles.push(KitHandle::new(nid(&id, "x"), KitEvent::Dismiss));
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 9.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.tone_wash(tone)),
                border: None,
                border_width: 0.0,
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: kids,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Auto;
    n.padding = Insets {
        top: 9.0,
        right: 12.0,
        bottom: 9.0,
        left: 10.0,
    };
    Ok(KitOutput::with_handles(n, handles))
}

/// `command_palette` — search plate over a result list with mono keys.
pub fn command_palette(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let input = Node::new(
        nid(&id, "input"),
        NodeKind::Input {
            value: p.str("query").unwrap_or("").to_string(),
            placeholder: p
                .str("placeholder")
                .unwrap_or("Type a command…")
                .to_string(),
            tone: Tone::Neutral,
            keyboard: crate::ir::KeyboardHint::Search,
            prefix_icon: Some("search".to_string()),
            clearable: true,
            error: None,
        },
    );
    let mut input = input;
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h().max(40.0));
    let mut kids = vec![input, hairline(&nid(&id, "rule"), t.border)];
    let active = p.get("active").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let group = item.get("group").and_then(Value::as_str).unwrap_or("");
        let glyph = item
            .get("icon")
            .and_then(Value::as_str)
            .unwrap_or("chevron-right");
        let key = item.get("shortcut").and_then(Value::as_str);
        let on = i == active;
        let rid = nid(&id, &format!("r{i}"));
        let mut cells = vec![icon(
            nid(&rid, "i"),
            glyph,
            14.0,
            if on { t.text_1 } else { t.text_3 },
        )];
        cells.push(text(
            nid(&rid, "l"),
            label,
            t.body,
            if on { t.text_1 } else { t.text_2 },
            false,
        ));
        if !group.is_empty() {
            cells.push(mono(
                nid(&rid, "g"),
                group,
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        cells.push(spacer(nid(&rid, "sp")));
        if let Some(k) = key {
            cells.push(kbd_text(&nid(&rid, "k"), k, t));
        }
        let mut inner = row_fill(nid(&rid, "in"), cells, 8.0, Align::Center);
        inner.height = SizeSpec::Px(t.control_h());
        if on {
            crate::kit::compose::set_style(
                &mut inner,
                Some(BoxStyle {
                    bg: Some(t.surface_2),
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
            );
        }
        let mut row_btn = pressable(rid.clone(), inner, false);
        row_btn.width = SizeSpec::Fill(1.0);
        row_btn.height = SizeSpec::Px(t.control_h());
        kids.push(row_btn);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, i));
    }
    let mut panel = Node::new(
        nid(&id, "panel"),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 2.0,
            fold_width: None,
            scrollable: true,
            interactive: false,
            style: Some(panel_style(t, t.radius_card)),
            children: kids,
        },
    );
    panel.width = SizeSpec::Px(p.f32_or("width", 520.0));
    panel.height = SizeSpec::Auto;
    panel.padding = Insets::all(8.0);
    panel = panel.with_max_size(None, Some(p.f32_or("maxHeight", 420.0)));
    let n = overlay(id, StackAlign::Top, panel, t, true);
    Ok(KitOutput::with_handles(n, handles))
}

/// `context_menu` — floating menu with separators and a danger slot.
pub fn context_menu(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        if item
            .get("separator")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            kids.push(hairline(&nid(&id, &format!("s{i}")), t.border));
            continue;
        }
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let glyph = item.get("icon").and_then(Value::as_str);
        let danger = item
            .get("tone")
            .and_then(Value::as_str)
            .map(|s| s == "danger")
            .unwrap_or(false);
        let mid = nid(&id, &format!("m{i}"));
        let mut cells = Vec::new();
        if let Some(name) = glyph {
            cells.push(icon(
                nid(&mid, "i"),
                name,
                13.0,
                if danger { t.danger } else { t.text_3 },
            ));
        }
        cells.push(text(
            nid(&mid, "l"),
            label,
            t.caption + 1.0,
            if danger { t.danger } else { t.text_1 },
            false,
        ));
        cells.push(spacer(nid(&mid, "sp")));
        if let Some(key) = item.get("shortcut").and_then(Value::as_str) {
            cells.push(mono(nid(&mid, "k"), key, t.caption - 1.0, t.text_4, false));
        }
        let mut inner = row_fill(nid(&mid, "in"), cells, 8.0, Align::Center);
        inner.height = SizeSpec::Px(28.0);
        let mut row_btn = pressable(mid.clone(), inner, false);
        row_btn.width = SizeSpec::Fill(1.0);
        row_btn.height = SizeSpec::Px(t.control_h());
        kids.push(row_btn);
        handles.push(KitHandle::indexed(mid, KitEvent::Click, i));
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 1.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(panel_style(t, t.radius_control)),
            children: kids,
        },
    );
    n.width = SizeSpec::Px(p.f32_or("width", 200.0));
    n.padding = Insets::all(4.0);
    Ok(KitOutput::with_handles(n, handles))
}
