//! Form components.
//!
//! Signature rule: **the field is a ledger line**. Labels sit above, the control
//! is flat, and validation enters from the left as a 2px tone rail — never as a
//! floating red bubble.

use serde_json::Value;

use crate::ir::{
    Align, Axis, BoxStyle, Insets, KeyboardHint, Node, NodeKind, SizeSpec, SliderData,
};
use crate::kit::compose::{actions, col, icon, icon_button, nid, require_id, row_fill, text, tone};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitEvent, KitHandle, KitOutput, KitResult};
use crate::theme::Tone;

fn keyboard(name: Option<&str>) -> KeyboardHint {
    match name {
        Some("email") => KeyboardHint::Email,
        Some("number") => KeyboardHint::Number,
        Some("phone") => KeyboardHint::Phone,
        Some("url") => KeyboardHint::Url,
        Some("search") => KeyboardHint::Search,
        Some("password") => KeyboardHint::Password,
        Some("decimal") => KeyboardHint::Decimal,
        _ => KeyboardHint::Text,
    }
}

#[allow(clippy::too_many_arguments)]
fn input_node(
    id: String,
    value: &str,
    placeholder: &str,
    kb: KeyboardHint,
    prefix: Option<&str>,
    clearable: bool,
    error: Option<&str>,
    label: Option<&str>,
    t: &Tokens,
) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Input {
            value: value.to_string(),
            placeholder: placeholder.to_string(),
            tone: Tone::Neutral,
            keyboard: kb,
            prefix_icon: prefix.map(str::to_string),
            clearable,
            error: error.map(str::to_string),
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Px(t.control_h());
    if let Some(label) = label.filter(|s| !s.is_empty()) {
        // The IR has no label slot on `Input`; the field wrapper renders it.
        let _ = label;
    }
    n
}

/// `field` — label + control + description + error rail.
pub fn field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let label = p.str("label").unwrap_or("");
    let required = p.bool_or("required", false);
    let error = p.str("error");
    let mut kids = Vec::new();
    if !label.is_empty() {
        let mut head = vec![text(nid(&id, "lab"), label, t.label, t.text_2, false)];
        if required {
            head.push(text(nid(&id, "req"), "*", t.label, t.danger, false));
        }
        kids.push(row_fill(nid(&id, "head"), head, 3.0, Align::Center));
    }
    let mut handles = Vec::new();
    match p.node("control")? {
        Some(control) => kids.push(control),
        None => {
            let input_id = nid(&id, "input");
            kids.push(input_node(
                input_id.clone(),
                p.str("value").unwrap_or(""),
                p.str("placeholder").unwrap_or(""),
                keyboard(p.str("keyboard")),
                p.str("icon"),
                p.bool_or("clearable", false),
                error,
                None,
                t,
            ));
            handles.push(KitHandle::new(input_id, KitEvent::Change));
        }
    }
    if let Some(desc) = p.str("description").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "desc"), desc, t.caption, t.text_3, true));
    }
    if let Some(err) = error.filter(|s| !s.is_empty()) {
        let mut rail = vec![icon(nid(&id, "ei"), "alert-circle", 12.0, t.danger)];
        rail.push(text(nid(&id, "et"), err, t.caption, t.danger, true));
        kids.push(row_fill(nid(&id, "erow"), rail, 5.0, Align::Start));
    }
    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `form_actions` — trailing action row (`submit` first, then secondary).
pub fn form_actions(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let (mut nodes, handles) = actions(p, &id, t);
    if nodes.is_empty() {
        nodes.push(crate::kit::compose::action_button(
            nid(&id, "submit"),
            p.str("submit").unwrap_or("Save"),
            Tone::Neutral,
            None,
            t,
        ));
    }
    let mut n = row_fill(id, nodes, 8.0, Align::End);
    n.padding = Insets {
        top: 4.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `search_field` — leading glyph, mono shortcut hint, clearable input.
pub fn search_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let input_id = nid(&id, "input");
    let input = input_node(
        input_id.clone(),
        p.str("value").unwrap_or(""),
        p.str("placeholder").unwrap_or("Search"),
        KeyboardHint::Search,
        Some(p.str("icon").unwrap_or("search")),
        true,
        None,
        None,
        t,
    );
    let mut kids = vec![input];
    if p.bool_or("shortcut", true) {
        kids.push(keycap(
            &nid(&id, "kbd"),
            p.str("shortcutKey").unwrap_or("/"),
            t,
        ));
    }
    let mut n = row_fill(id, kids, 8.0, Align::Center);
    n.height = SizeSpec::Px(t.control_h());
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(input_id, KitEvent::Change)],
    ))
}

/// Keycap node shared by `search_field` and the navigation family.
fn keycap(id: &str, label: &str, t: &Tokens) -> Node {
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
            children: vec![crate::kit::compose::mono(
                nid(id, "t"),
                label,
                t.caption,
                t.text_3,
                false,
            )],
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

/// `number_field` — stepper plates around a mono value field.
pub fn number_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut minus =
        crate::kit::compose::action_button(nid(&id, "minus"), "−", Tone::Neutral, None, t);
    minus.width = SizeSpec::Px(t.control_h());
    let mut plus =
        crate::kit::compose::action_button(nid(&id, "plus"), "+", Tone::Neutral, None, t);
    plus.width = SizeSpec::Px(t.control_h());
    let input_id = nid(&id, "input");
    let input = input_node(
        input_id.clone(),
        &p.f32_or("value", 0.0).to_string(),
        "0",
        KeyboardHint::Number,
        None,
        false,
        None,
        None,
        t,
    );
    let minus_id = nid(&id, "minus");
    let plus_id = nid(&id, "plus");
    let mut n = row_fill(id, vec![minus, input, plus], 4.0, Align::Center);
    n.height = SizeSpec::Px(t.control_h());
    Ok(KitOutput::with_handles(
        n,
        vec![
            KitHandle::indexed(minus_id, KitEvent::Click, 0),
            KitHandle::indexed(plus_id, KitEvent::Click, 1),
            KitHandle::new(input_id, KitEvent::Change),
        ],
    ))
}

/// `password_field` — locked input with a reveal affordance.
pub fn password_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let input_id = nid(&id, "input");
    let input = input_node(
        input_id.clone(),
        p.str("value").unwrap_or(""),
        p.str("placeholder").unwrap_or("Password"),
        KeyboardHint::Password,
        Some("lock"),
        false,
        None,
        None,
        t,
    );
    let eye_id = nid(&id, "eye");
    let mut n = row_fill(
        id,
        vec![input, icon_button(eye_id.clone(), "eye", 16.0, t.text_3, t)],
        8.0,
        Align::Center,
    );
    n.height = SizeSpec::Px(t.control_h());
    Ok(KitOutput::with_handles(
        n,
        vec![
            KitHandle::new(eye_id, KitEvent::Click),
            KitHandle::new(input_id, KitEvent::Change),
        ],
    ))
}

/// `otp_field` — fixed-width digit cells with a mono face.
pub fn otp_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let digits = p
        .get("digits")
        .and_then(Value::as_u64)
        .unwrap_or(6)
        .clamp(3, 10) as usize;
    let mut cells = Vec::new();
    let mut handles = Vec::new();
    for i in 0..digits {
        let cell_id = nid(&id, &format!("d{i}"));
        let mut cell = input_node(
            cell_id.clone(),
            "",
            "•",
            KeyboardHint::Number,
            None,
            false,
            None,
            None,
            t,
        );
        cell.width = SizeSpec::Px(t.control_h());
        cells.push(cell);
        handles.push(KitHandle::indexed(cell_id, KitEvent::Change, i));
    }
    let mut n = row_fill(id, cells, 6.0, Align::Center);
    n.height = SizeSpec::Px(t.control_h());
    Ok(KitOutput::with_handles(n, handles))
}

/// `checkbox_group` — vertical list of checkboxes with change handles.
pub fn checkbox_group(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let checked = item
            .get("checked")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let cid = nid(&id, &format!("c{i}"));
        let mut n = Node::new(
            cid.clone(),
            NodeKind::Checkbox {
                checked,
                label: Some(label.to_string()),
                tone: tone(p),
                disabled: item
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            },
        );
        n.width = SizeSpec::Fill(1.0);
        n.height = SizeSpec::Px(t.row_h());
        kids.push(n);
        handles.push(KitHandle::indexed(cid, KitEvent::Change, i));
    }
    let mut n = col(id, kids, p.f32_or("gap", 2.0), Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `radio_group` — vertical list with a single selection.
pub fn radio_group(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let selected = p.get("selected").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let rid = nid(&id, &format!("r{i}"));
        let mut n = Node::new(
            rid.clone(),
            NodeKind::Radio {
                checked: i == selected,
                label: Some(label.to_string()),
                tone: tone(p),
                disabled: item
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            },
        );
        n.width = SizeSpec::Fill(1.0);
        n.height = SizeSpec::Px(t.row_h());
        kids.push(n);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, i));
    }
    let mut n = col(id, kids, p.f32_or("gap", 2.0), Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `switch_row` — label + description + switch, clickable across the row.
pub fn switch_row(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let sid = nid(&id, "sw");
    let mut left = vec![text(
        nid(&id, "t"),
        p.str("label").or_else(|| p.str("title")).unwrap_or(""),
        t.body,
        t.text_1,
        true,
    )];
    if let Some(desc) = p.str("description").filter(|s| !s.is_empty()) {
        left.push(text(nid(&id, "d"), desc, t.caption, t.text_3, true));
    }
    let mut sw = Node::new(
        sid.clone(),
        NodeKind::Switch {
            checked: p.bool_or("checked", false),
            label: None,
            tone: tone(p),
        },
    );
    /* The track is drawn at 22px and centred, so the node itself can carry a
     * full-height touch target without changing the picture. 42px of track is
     * narrower than the 44px iOS minimum, so widen the target to match. */
    sw.width = SizeSpec::Px(t.control_h().max(44.0));
    sw.height = SizeSpec::Px(t.control_h().max(28.0));
    let left_id = nid(&id, "l");
    let mut n = row_fill(
        id,
        vec![col(left_id, left, 2.0, Align::Stretch), sw],
        12.0,
        Align::Center,
    );
    n.height = SizeSpec::Px(t.row_h() + 8.0);
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(sid, KitEvent::Change)],
    ))
}

/// `slider_row` — label, live value, slider.
pub fn slider_row(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.f32_or("value", 0.0);
    let max = p.f32_or("max", 1.0);
    let mut head = vec![text(
        nid(&id, "t"),
        p.str("label").unwrap_or(""),
        t.body,
        t.text_2,
        false,
    )];
    head.push(crate::kit::compose::spacer(nid(&id, "sp")));
    head.push(crate::kit::compose::mono(
        nid(&id, "v"),
        format!("{value:.0}"),
        t.caption,
        t.text_3,
        false,
    ));
    let mut slider = Node::new(
        nid(&id, "sl"),
        NodeKind::Slider(SliderData {
            value,
            min: p.f32_or("min", 0.0),
            max,
            step: p.f32_or("step", 0.0),
            tone: tone(p),
            label: None,
            show_value: false,
        }),
    );
    /* Track and knob centre themselves in the rect, so growing the node only
     * grows the drag/tap target (28px was below the 44px phone minimum). */
    slider.height = SizeSpec::Px(t.control_h());
    let head_id = nid(&id, "h");
    let slider_id = nid(&id, "sl");
    let mut n = col(
        id,
        vec![row_fill(head_id, head, 8.0, Align::Center), slider],
        6.0,
        Align::Stretch,
    );
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(slider_id, KitEvent::Change)],
    ))
}

/// `validation_summary` — danger panel listing every failed rule.
pub fn validation_summary(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut head = vec![icon(nid(&id, "i"), "alert-triangle", 14.0, t.danger)];
    head.push(text(
        nid(&id, "t"),
        p.str("title").unwrap_or("Please fix the following"),
        t.label,
        t.text_1,
        false,
    ));
    let mut kids = vec![row_fill(nid(&id, "head"), head, 6.0, Align::Center)];
    for (i, item) in p.array("errors").iter().enumerate() {
        let msg = item.as_str().unwrap_or("");
        kids.push(text(
            nid(&id, &format!("e{i}")),
            format!("• {msg}"),
            t.caption,
            t.danger,
            true,
        ));
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 4.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.tone_wash(Tone::Danger)),
                border: None,
                border_width: 0.0,
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: kids,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.padding = Insets::all(10.0);
    Ok(KitOutput::new(n))
}

/// `file_drop` — upload target with corner brackets and a mono size hint.
pub fn file_drop(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = vec![icon(
        nid(&id, "i"),
        p.str("icon").unwrap_or("upload"),
        22.0,
        t.text_3,
    )];
    kids.push(text(
        nid(&id, "t"),
        p.str("label").unwrap_or("Drop files or browse"),
        t.body,
        t.text_1,
        true,
    ));
    if let Some(hint) = p.str("hint").filter(|s| !s.is_empty()) {
        kids.push(crate::kit::compose::mono(
            nid(&id, "h"),
            hint,
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut body = col(nid(&id, "c"), kids, 6.0, Align::Center);
    body.padding = Insets::all(24.0);
    let mut n = Node::new(
        id.clone(),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 0.0,
            fold_width: None,
            scrollable: false,
            interactive: true,
            style: Some(BoxStyle {
                bg: Some(t.surface_0),
                border: Some(t.border_strong),
                border_width: 1.0,
                radius: [t.radius_card; 4],
                ..BoxStyle::default()
            }),
            children: vec![body],
        },
    );
    n.width = SizeSpec::Fill(1.0);
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(id, KitEvent::Click)],
    ))
}
