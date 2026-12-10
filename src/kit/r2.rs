//! `kit-r2-ai-desktop` components.
//!
//! Compiled only when the `kit-r2-ai-desktop` feature is enabled. Every
//! component here is still pure Rust: it emits `Node` IR and (where it has
//! controls) `KitHandle`s, exactly like the Release 1 families.
//!
//! The tier is a staging umbrella: Release 1 stays the default surface, and
//! enabling the feature adds these to `kit::registry` and `kit::widgets::build`
//! without changing the 72/28 default.

#![cfg(feature = "kit-r2-ai-desktop")]

use serde_json::Value;

use crate::ir::{
    Align, Axis, BoxStyle, Insets, KeyboardHint, Node, NodeKind, ProgressData, ProgressVariant,
    SizeSpec, SliderData, StackAlign,
};
use crate::kit::compose::{
    body_children, chip, col, icon_button, nid, pressable, require_id, row, row_fill, set_style,
    spacer, text, text_action,
};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitEvent, KitHandle, KitOutput, KitResult};
use crate::theme::Tone;

/// `tag_input` — a token field: removable chips above a text entry.
///
/// Handles: `t{i}` click removes tag `i`, `in` change is the typed text, and
/// `add` click commits the entry. `max` clamps how many tags render (the rest
/// are summarized by the counter).
pub fn tag_input(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tags = p.array("tags");
    let max = p
        .get("max")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(usize::MAX);
    let shown = tags.len().min(max);
    let mut kids = Vec::new();
    let mut handles = Vec::new();

    // Header: label on the left, mono counter on the right.
    let mut head = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }
    if p.bool_or("count", true) {
        head.push(spacer(nid(&id, "sp")));
        let count = if max == usize::MAX {
            format!("{shown}")
        } else {
            format!("{shown}/{max}")
        };
        head.push(crate::kit::compose::mono(
            nid(&id, "n"),
            count,
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    if head.len() > 1 {
        kids.push(row_fill(nid(&id, "head"), head, 6.0, Align::Center));
    }

    let mut plate_kids = Vec::new();
    if shown > 0 {
        let mut chips = Vec::new();
        for (i, item) in tags.iter().take(shown).enumerate() {
            let label = item
                .as_str()
                .or_else(|| item.get("label").and_then(Value::as_str))
                .unwrap_or("");
            let cid = nid(&id, &format!("t{i}"));
            let plate = chip(&nid(&cid, "c"), label, Tone::Neutral, t, false);
            // The chip stays 24px visually; the press target is the full
            // control height so the removal is reachable on a phone.
            let mut btn = pressable(cid.clone(), plate, false);
            btn.min_height = t.control_h();
            chips.push(btn);
            handles.push(KitHandle::indexed(cid, KitEvent::Click, i));
        }
        let mut grid = Node::new(
            nid(&id, "grid"),
            NodeKind::Grid {
                columns: 0,
                min_col_width: p.f32_or("min_col_width", 96.0).max(24.0),
                gap: 6.0,
                style: None,
                children: chips,
            },
        );
        grid.width = SizeSpec::Fill(1.0);
        plate_kids.push(grid);
    }

    // Entry row: input plus an add affordance.
    let input_id = nid(&id, "in");
    let mut input = Node::new(
        input_id.clone(),
        NodeKind::Input {
            value: p.str("value").unwrap_or("").to_string(),
            placeholder: p.str("placeholder").unwrap_or("Add a tag").to_string(),
            tone: Tone::Neutral,
            keyboard: KeyboardHint::Text,
            prefix_icon: None,
            clearable: false,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    let mut row = vec![input];
    handles.push(KitHandle::new(input_id, KitEvent::Change));
    if p.bool_or("add", true) {
        let aid = nid(&id, "add");
        row.push(icon_button(aid.clone(), "plus", 15.0, t.text_2, t));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    plate_kids.push(row_fill(nid(&id, "row"), row, 6.0, Align::Center));

    let mut plate = col(nid(&id, "plate"), plate_kids, 6.0, Align::Stretch);
    plate.padding = Insets::all(8.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    kids.push(plate);

    if let Some(hint) = p.str("hint").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "hint"), hint, t.caption, t.text_3, true));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `color_picker` — a swatch grid where a ring, not the fill, marks the
/// chosen color.
///
/// `colors` accepts `u32` RGBA values or `"#rrggbb"` / `"#rrggbbaa"` strings;
/// `value` is matched against them (also `u32` or hex string). Each swatch
/// reports an indexed click handle `s{i}` and sits on a full-size press target.
pub fn color_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let colors: Vec<u32> = p.array("colors").iter().filter_map(parse_color).collect();
    let value = p.get("value").and_then(parse_color);
    let swatch = p.f32_or("swatch", 24.0).clamp(12.0, 40.0);
    let columns = p
        .get("columns")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(0);

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        let mut head = vec![text(nid(&id, "lab"), label, t.label, t.text_2, false)];
        if let Some(v) = value {
            head.push(spacer(nid(&id, "sp")));
            head.push(crate::kit::compose::mono(
                nid(&id, "v"),
                hex_color(v),
                t.caption - 1.0,
                t.text_3,
                false,
            ));
        }
        kids.push(row_fill(nid(&id, "head"), head, 6.0, Align::Center));
    }

    let mut swatches = Vec::new();
    for (i, &color) in colors.iter().enumerate() {
        let sid = nid(&id, &format!("s{i}"));
        let selected = value == Some(color);

        let mut dot = Node::new(
            nid(&sid, "d"),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(color),
                    radius: [t.radius_control; 4],
                    border: Some(t.border_strong),
                    border_width: 1.0,
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        dot.width = SizeSpec::Px(swatch);
        dot.height = SizeSpec::Px(swatch);

        // The ring is the selection state: the fill stays the user's color.
        let mut ring = Node::new(
            nid(&sid, "r"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: selected.then(|| BoxStyle {
                    bg: None,
                    border: Some(t.ink_bg),
                    border_width: 2.0,
                    radius: [t.radius_control + 2.0; 4],
                    ..BoxStyle::default()
                }),
                children: vec![dot],
            },
        );
        ring.min_width = t.control_h();
        ring.min_height = t.control_h();

        // The pressable carries the handle id, so the callback lands on the
        // node the engine actually hit-tests.
        let mut btn = pressable(sid.clone(), ring, false);
        btn.min_width = t.control_h();
        btn.min_height = t.control_h();
        swatches.push(btn);
        handles.push(KitHandle::indexed(sid, KitEvent::Click, i));
    }

    let mut grid = Node::new(
        nid(&id, "grid"),
        NodeKind::Grid {
            columns,
            min_col_width: t.control_h() + 4.0,
            gap: 2.0,
            style: None,
            children: swatches,
        },
    );
    grid.width = SizeSpec::Fill(1.0);
    kids.push(grid);

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn parse_color(v: &Value) -> Option<u32> {
    if let Some(n) = v.as_u64() {
        return Some(n as u32);
    }
    let s = v.as_str()?.trim();
    let h = s.strip_prefix('#')?;
    match h.len() {
        6 => u32::from_str_radix(h, 16).ok().map(|c| (c << 8) | 0xff),
        8 => u32::from_str_radix(h, 16).ok(),
        _ => None,
    }
}

fn hex_color(c: u32) -> String {
    if c & 0xff == 0xff {
        format!("#{:06x}", c >> 8)
    } else {
        format!("#{c:08x}")
    }
}

/// `time_picker` — a mono clock where every segment is its own stepper.
///
/// Values are normalized in Rust: `hour` clamps to 0–23, `minute` to 0–59 and
/// snaps down to `step`. In 12-hour mode the hour renders as 12-hour clock
/// with an `AM`/`PM` toggle; `hour24` drops the period segment.
///
/// Handles (indexed clicks): `0` hour, `1` minute, `2` period. The app owns
/// the actual increment so the component stays declarative.
pub fn time_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let hour24 = p.bool_or("hour24", false);
    let step = int_prop(p, "step", 1).clamp(1, 30);
    let hour = int_prop(p, "hour", 9).clamp(0, 23);
    let minute = int_prop(p, "minute", 41).clamp(0, 59);
    let minute = (minute / step) * step;

    let hour12 = if hour % 12 == 0 { 12 } else { hour % 12 };
    let period = if hour < 12 { "AM" } else { "PM" };
    let stamp = if hour24 {
        format!("{hour:02}:{minute:02}")
    } else {
        format!("{hour12:02}:{minute:02} {period}")
    };

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    let mut head = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }
    head.push(spacer(nid(&id, "sp")));
    head.push(crate::kit::compose::mono(
        nid(&id, "v"),
        stamp,
        t.caption - 1.0,
        t.text_3,
        false,
    ));
    kids.push(row_fill(nid(&id, "head"), head, 6.0, Align::Center));

    let mut cells = Vec::new();
    let h_cell = int_prop(p, "hour", 9).clamp(0, 23);
    let h_display = if hour24 { h_cell } else { hour12 };
    cells.push(stepper_cell(&nid(&id, "h"), &format!("{h_display:02}"), t));
    handles.push(KitHandle::indexed(nid(&id, "h"), KitEvent::Click, 0));

    cells.push(crate::kit::compose::mono(
        nid(&id, "sep"),
        ":".to_string(),
        15.0,
        t.text_3,
        false,
    ));

    cells.push(stepper_cell(&nid(&id, "m"), &format!("{minute:02}"), t));
    handles.push(KitHandle::indexed(nid(&id, "m"), KitEvent::Click, 1));

    if !hour24 {
        let pid = nid(&id, "p");
        let mut btn = pressable(
            pid.clone(),
            crate::kit::compose::mono(nid(&pid, "t"), period.to_string(), 11.0, t.text_2, true),
            false,
        );
        btn.min_width = t.control_h();
        btn.min_height = t.control_h();
        cells.push(btn);
        handles.push(KitHandle::indexed(pid, KitEvent::Click, 2));
    }

    let mut plate = row_fill(nid(&id, "plate"), cells, 4.0, Align::Center);
    plate.padding = Insets::xy(6.0, 4.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    kids.push(plate);

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn stepper_cell(id: &str, value: &str, t: &Tokens) -> Node {
    let body = crate::kit::compose::row(
        nid(id, "in"),
        vec![
            crate::kit::compose::mono(nid(id, "t"), value.to_string(), 15.0, t.text_1, true),
            crate::kit::compose::icon(nid(id, "c"), "chevron-down", 9.0, t.text_4),
        ],
        2.0,
        Align::Center,
    );
    let mut btn = pressable(id.to_string(), body, false);
    btn.min_width = t.control_h() + 16.0;
    btn.min_height = t.control_h();
    btn
}

fn int_prop(p: &Props, key: &str, default: i64) -> i64 {
    p.get(key).and_then(Value::as_i64).unwrap_or(default)
}

/// `date_picker` — a month grid where the selected day is an ink plate.
///
/// `year`/`month` clamp to 1–9999 / 1–12, `day` clamps to the month length,
/// `min`/`max` disable out-of-range days (no handle), and `week_start` rotates
/// the weekday header (0 = Sunday). Leap years are computed, not assumed.
///
/// Handles: each enabled day reports a `select` handle indexed by day number;
/// the month arrows report plain `click` handles on `prev`/`next`.
pub fn date_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let year = int_prop(p, "year", 2026).clamp(1, 9999);
    let month = int_prop(p, "month", 12).clamp(1, 12);
    let days = days_in_month(year, month);
    let day = int_prop(p, "day", 1).clamp(1, days);
    let today = p.get("today").and_then(Value::as_i64);
    let min = p.get("min").and_then(Value::as_i64);
    let max = p.get("max").and_then(Value::as_i64);
    let week_start = int_prop(p, "week_start", 0).rem_euclid(2);
    let first = weekday(year, month, 1); // 0 = Sunday
    let lead = ((first - week_start + 7) % 7) as usize;

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    // Month header with arrows.
    let mut head = Vec::new();
    let pid = nid(&id, "prev");
    let nid_next = nid(&id, "next");
    head.push(icon_button(pid.clone(), "chevron-left", 15.0, t.text_3, t));
    head.push(spacer(nid(&id, "sp1")));
    head.push(crate::kit::compose::mono(
        nid(&id, "m"),
        format!("{} {year}", MONTHS[(month - 1) as usize]),
        t.caption,
        t.text_2,
        false,
    ));
    head.push(spacer(nid(&id, "sp2")));
    head.push(icon_button(
        nid_next.clone(),
        "chevron-right",
        15.0,
        t.text_3,
        t,
    ));
    kids.push(row_fill(nid(&id, "head"), head, 4.0, Align::Center));
    handles.push(KitHandle::new(pid, KitEvent::Click));
    handles.push(KitHandle::new(nid_next, KitEvent::Click));

    // Weekday header.
    let mut week = Vec::new();
    for i in 0..7 {
        let wd = ((week_start as usize + i) % 7) as usize;
        week.push(crate::kit::compose::mono(
            nid(&id, &format!("w{i}")),
            WEEKDAYS[wd].to_string(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    kids.push(grid(nid(&id, "week"), week, 7, 0.0, t));

    // Day cells.
    let mut cells: Vec<Node> = Vec::new();
    for i in 0..lead {
        cells.push(spacer(nid(&id, &format!("b{i}"))));
    }
    for d in 1..=days {
        let cid = nid(&id, &format!("d{d}"));
        let enabled = min.is_none_or(|m| d >= m) && max.is_none_or(|m| d <= m);
        let plate = day_plate(&cid, d, d == day, today == Some(d), enabled, t);
        let mut btn = pressable(cid.clone(), plate, false);
        btn.min_width = t.control_h();
        btn.min_height = t.control_h();
        cells.push(btn);
        if enabled {
            handles.push(KitHandle::indexed(cid, KitEvent::Select, d as usize));
        }
    }
    kids.push(grid(nid(&id, "grid"), cells, 7, 2.0, t));

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

fn grid(id: String, children: Vec<Node>, columns: usize, gap: f32, _t: &Tokens) -> Node {
    let mut g = Node::new(
        id,
        NodeKind::Grid {
            columns,
            min_col_width: 0.0,
            gap,
            style: None,
            children,
        },
    );
    g.width = SizeSpec::Fill(1.0);
    g
}

fn day_plate(id: &str, day: i64, selected: bool, today: bool, enabled: bool, t: &Tokens) -> Node {
    let fg = if selected {
        t.ink_fg
    } else if enabled {
        t.text_2
    } else {
        t.text_4
    };
    let mut plate = Node::new(
        nid(id, "p"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: selected.then_some(t.ink_bg),
                border: today.then_some(t.ink_bg),
                border_width: if today && !selected { 1.5 } else { 0.0 },
                radius: [999.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![crate::kit::compose::mono(
                nid(id, "t"),
                day.to_string(),
                t.caption,
                fg,
                true,
            )],
        },
    );
    plate.width = SizeSpec::Px(28.0);
    plate.height = SizeSpec::Px(28.0);
    plate
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
    }
}

/// Day of week for a Gregorian date (0 = Sunday), Sakamoto's method.
fn weekday(year: i64, month: i64, day: i64) -> i64 {
    const T: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    (y + y / 4 - y / 100 + y / 400 + T[(month - 1) as usize] + day).rem_euclid(7)
}

/// `autocomplete` — a search field over a suggestion list that keeps source
/// order.
///
/// `suggestions` accepts strings or `{ label, meta?, disabled? }`. When
/// `filter` is true (default) and `value` is non-empty, only labels containing
/// it (case-insensitive) render; the rest keep their original order. `active`
/// highlights one row, `max` caps the list, and disabled rows render without a
/// handle.
///
/// Handles: `in` change for the text, `s{i}` select for each enabled row.
pub fn autocomplete(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("");
    let filter = p.bool_or("filter", true);
    let max = int_prop(p, "max", 8).clamp(1, 32) as usize;
    let active = p.get("active").and_then(Value::as_i64).unwrap_or(-1);

    // Keep the source index with each row: filtering never renumbers the
    // handles, so the app can map a selection back to its own list.
    let mut rows: Vec<(usize, String, Option<String>, bool)> = Vec::new();
    for (src, item) in p.array("suggestions").iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        if filter && !value.is_empty() && !label.to_lowercase().contains(&value.to_lowercase()) {
            continue;
        }
        let disabled = item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let meta = item.get("meta").and_then(Value::as_str).map(str::to_string);
        rows.push((src, label.to_string(), meta, disabled));
        if rows.len() == max {
            break;
        }
    }

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    let mut head = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }
    head.push(spacer(nid(&id, "sp")));
    head.push(crate::kit::compose::mono(
        nid(&id, "n"),
        rows.len().to_string(),
        t.caption - 1.0,
        t.text_3,
        false,
    ));
    kids.push(row_fill(nid(&id, "head"), head, 6.0, Align::Center));

    let input_id = nid(&id, "in");
    let mut input = Node::new(
        input_id.clone(),
        NodeKind::Input {
            value: value.to_string(),
            placeholder: p.str("placeholder").unwrap_or("Search").to_string(),
            tone: Tone::Neutral,
            keyboard: KeyboardHint::Text,
            prefix_icon: Some("search".to_string()),
            clearable: false,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    kids.push(input);
    handles.push(KitHandle::new(input_id, KitEvent::Change));

    if rows.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            p.str("empty").unwrap_or("No matches"),
            t.caption,
            t.text_4,
            false,
        ));
    } else {
        let mut list = Vec::new();
        for (src, label, meta, disabled) in rows.iter() {
            let rid = nid(&id, &format!("s{src}"));
            let mut line = vec![text(
                nid(&rid, "t"),
                label,
                t.label,
                if *disabled { t.text_4 } else { t.text_1 },
                false,
            )];
            if let Some(meta) = meta {
                line.push(spacer(nid(&rid, "sp")));
                line.push(crate::kit::compose::mono(
                    nid(&rid, "m"),
                    meta.clone(),
                    t.caption - 1.0,
                    t.text_4,
                    false,
                ));
            }
            let mut plate = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
            plate.height = SizeSpec::Px(t.control_h());
            plate.padding = Insets::xy(8.0, 0.0);
            if *src as i64 == active {
                set_style(
                    &mut plate,
                    Some(BoxStyle {
                        bg: Some(t.surface_1),
                        radius: [t.radius_control; 4],
                        ..BoxStyle::default()
                    }),
                );
            }
            if *disabled {
                list.push(plate);
            } else {
                let mut btn = pressable(rid.clone(), plate, false);
                btn.min_height = t.control_h();
                list.push(btn);
                handles.push(KitHandle::indexed(rid, KitEvent::Select, *src));
            }
        }
        kids.push(col(nid(&id, "list"), list, 2.0, Align::Stretch));
    }

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `combobox` — a field and its option list are one control.
///
/// `open` is host-owned (the app re-renders), the chevron toggles, and the
/// selected option is marked with a check. `options` accepts strings or
/// `{ label, meta?, disabled? }`; `max` caps the list; `active` highlights a
/// row. Disabled rows render without a handle.
///
/// Handles: `in` change (typed text), `tg` click (toggle), `o{i}` select for
/// each enabled option (source index `i`).
pub fn combobox(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let open = p.bool_or("open", false);
    let value = p.str("value").unwrap_or("");
    let active = int_prop(p, "active", -1);
    let max = int_prop(p, "max", 8).clamp(1, 32) as usize;

    let mut rows: Vec<(usize, String, Option<String>, bool)> = Vec::new();
    for (src, item) in p.array("options").iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let disabled = item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let meta = item.get("meta").and_then(Value::as_str).map(str::to_string);
        rows.push((src, label.to_string(), meta, disabled));
        if rows.len() == max {
            break;
        }
    }

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    let input_id = nid(&id, "in");
    let mut input = Node::new(
        input_id.clone(),
        NodeKind::Input {
            value: value.to_string(),
            placeholder: p.str("placeholder").unwrap_or("Choose").to_string(),
            tone: Tone::Neutral,
            keyboard: KeyboardHint::Text,
            prefix_icon: None,
            clearable: false,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    handles.push(KitHandle::new(input_id, KitEvent::Change));

    let tid = nid(&id, "tg");
    let toggle = icon_button(
        tid.clone(),
        if open { "chevron-up" } else { "chevron-down" },
        14.0,
        t.text_3,
        t,
    );
    handles.push(KitHandle::new(tid, KitEvent::Click));
    kids.push(row_fill(
        nid(&id, "row"),
        vec![input, toggle],
        4.0,
        Align::Center,
    ));

    if open {
        if rows.is_empty() {
            kids.push(text(
                nid(&id, "empty"),
                p.str("empty").unwrap_or("No options"),
                t.caption,
                t.text_4,
                false,
            ));
        } else {
            let mut list = Vec::new();
            for (src, label, meta, disabled) in &rows {
                let rid = nid(&id, &format!("o{src}"));
                let selected = value == label;
                let mut line = vec![text(
                    nid(&rid, "t"),
                    label,
                    t.label,
                    if *disabled { t.text_4 } else { t.text_1 },
                    false,
                )];
                if let Some(meta) = meta {
                    line.push(spacer(nid(&rid, "sp")));
                    line.push(crate::kit::compose::mono(
                        nid(&rid, "m"),
                        meta.clone(),
                        t.caption - 1.0,
                        t.text_4,
                        false,
                    ));
                }
                if selected {
                    line.push(crate::kit::compose::icon(
                        nid(&rid, "ck"),
                        "check",
                        11.0,
                        t.text_1,
                    ));
                }
                let mut plate = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
                plate.height = SizeSpec::Px(t.control_h());
                plate.padding = Insets::xy(8.0, 0.0);
                if *src as i64 == active {
                    set_style(
                        &mut plate,
                        Some(BoxStyle {
                            bg: Some(t.surface_1),
                            radius: [t.radius_control; 4],
                            ..BoxStyle::default()
                        }),
                    );
                }
                if *disabled {
                    list.push(plate);
                } else {
                    let mut btn = pressable(rid.clone(), plate, false);
                    btn.min_height = t.control_h();
                    list.push(btn);
                    handles.push(KitHandle::indexed(rid, KitEvent::Select, *src));
                }
            }
            let mut plate = col(nid(&id, "list"), list, 0.0, Align::Stretch);
            plate.padding = Insets::all(4.0);
            set_style(
                &mut plate,
                Some(BoxStyle {
                    bg: Some(t.surface_0),
                    border: Some(t.border),
                    border_width: 1.0,
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
            );
            kids.push(plate);
        }
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `inline_edit` — a value that becomes its own editor.
///
/// View mode is one pressable row (`e` click); edit mode swaps in the input
/// (`in` change), a confirm (`ok` click) and a cancel (`cancel` dismiss). The
/// host owns `editing`, so a click is unambiguous: it means "start" in view
/// mode and "commit" in edit mode.
pub fn inline_edit(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let editing = p.bool_or("editing", false);
    let value = p.str("value").unwrap_or("");
    let placeholder = p.str("placeholder").unwrap_or("Empty");

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    if editing {
        let input_id = nid(&id, "in");
        let mut input = Node::new(
            input_id.clone(),
            NodeKind::Input {
                value: value.to_string(),
                placeholder: placeholder.to_string(),
                tone: Tone::Neutral,
                keyboard: KeyboardHint::Text,
                prefix_icon: None,
                clearable: false,
                error: None,
            },
        );
        input.width = SizeSpec::Fill(1.0);
        input.height = SizeSpec::Px(t.control_h());
        let ok = nid(&id, "ok");
        let cancel = nid(&id, "cancel");
        let row = row_fill(
            nid(&id, "row"),
            vec![
                input,
                icon_button(ok.clone(), "check", 15.0, t.text_1, t),
                icon_button(cancel.clone(), "close", 14.0, t.text_3, t),
            ],
            4.0,
            Align::Center,
        );
        kids.push(row);
        handles.push(KitHandle::new(input_id, KitEvent::Change));
        handles.push(KitHandle::new(ok, KitEvent::Click));
        handles.push(KitHandle::new(cancel, KitEvent::Dismiss));
    } else {
        let eid = nid(&id, "e");
        let shown = if value.is_empty() { placeholder } else { value };
        let line = vec![
            text(
                nid(&eid, "t"),
                shown,
                t.body,
                if value.is_empty() { t.text_4 } else { t.text_1 },
                false,
            ),
            spacer(nid(&eid, "sp")),
            crate::kit::compose::icon(nid(&eid, "i"), "edit", 12.0, t.text_4),
        ];
        let mut plate = row_fill(nid(&eid, "in"), line, 8.0, Align::Center);
        plate.min_height = t.control_h();
        plate.padding = Insets::xy(8.0, 0.0);
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: Some(t.surface_0),
                border: Some(t.border),
                border_width: 1.0,
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
        let mut btn = pressable(eid.clone(), plate, false);
        btn.min_height = t.control_h();
        kids.push(btn);
        handles.push(KitHandle::new(eid, KitEvent::Click));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `fieldset` — a legend, an optional description, a rule and the body.
///
/// Purely structural: no handles, no state.
pub fn fieldset(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let legend = p.str("legend").or_else(|| p.str("label")).unwrap_or("");
    let mut head = Vec::new();
    if !legend.is_empty() {
        head.push(text(nid(&id, "lg"), legend, t.label, t.text_1, false));
    }
    if let Some(desc) = p.str("description").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "d"), desc, t.caption, t.text_3, true));
    }
    let mut kids = Vec::new();
    if !head.is_empty() {
        kids.push(col(nid(&id, "head"), head, 2.0, Align::Start));
    }
    kids.push(crate::kit::compose::hairline(&nid(&id, "rule"), t.border));
    let body = body_children(p, "body", &id, t, 10.0)?;
    kids.push(col(nid(&id, "body"), body, 10.0, Align::Stretch));

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `masked_input` — a secret that is redacted before it reaches the tree.
///
/// Hidden (default): the value is masked except the last `visible` characters
/// and an eye button (`rv` click) asks the host to reveal it. Revealed: a real
/// input (`in` change) shows the value with an eye-off button. The full secret
/// is never placed in a text node while hidden.
pub fn masked_input(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("");
    let revealed = p.bool_or("revealed", false);
    let visible = int_prop(p, "visible", 2).clamp(0, 16) as usize;
    let mask = p.str("mask").unwrap_or("•");

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    let rv = nid(&id, "rv");
    if revealed {
        let inid = nid(&id, "in");
        let mut input = Node::new(
            inid.clone(),
            NodeKind::Input {
                value: value.to_string(),
                placeholder: p.str("placeholder").unwrap_or("").to_string(),
                tone: Tone::Neutral,
                keyboard: KeyboardHint::Text,
                prefix_icon: Some("lock".to_string()),
                clearable: false,
                error: None,
            },
        );
        input.width = SizeSpec::Fill(1.0);
        input.height = SizeSpec::Px(t.control_h());
        kids.push(row_fill(
            nid(&id, "row"),
            vec![input, icon_button(rv.clone(), "eye-off", 15.0, t.text_3, t)],
            4.0,
            Align::Center,
        ));
        handles.push(KitHandle::new(inid, KitEvent::Change));
    } else {
        let masked = mask_value(value, visible, mask);
        let line = vec![
            crate::kit::compose::icon(nid(&id, "i"), "lock", 11.0, t.text_4),
            text(nid(&id, "t"), &masked, t.body, t.text_2, false),
            spacer(nid(&id, "sp")),
            icon_button(rv.clone(), "eye", 15.0, t.text_3, t),
        ];
        let mut plate = row_fill(nid(&id, "row"), line, 8.0, Align::Center);
        plate.min_height = t.control_h();
        plate.padding = Insets::xy(8.0, 0.0);
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: Some(t.surface_0),
                border: Some(t.border),
                border_width: 1.0,
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
        kids.push(plate);
    }
    handles.push(KitHandle::new(rv, KitEvent::Click));

    if let Some(hint) = p.str("hint").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "hint"), hint, t.caption, t.text_3, true));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn mask_value(value: &str, visible: usize, mask: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let keep = visible.min(chars.len());
    let mut out = String::new();
    for _ in 0..chars.len() - keep {
        out.push_str(mask);
    }
    out.extend(&chars[chars.len() - keep..]);
    out
}

/// `form` — a body, a validation panel and a submit plate.
///
/// `errors` accepts strings or `{ message }`; `dirty` stamps the action row as
/// unsaved. Handles: `submit` click, `cancel` dismiss (when `cancel` is set).
pub fn form(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    let mut handles = Vec::new();

    let body = body_children(p, "body", &id, t, 10.0)?;
    if !body.is_empty() {
        kids.push(col(nid(&id, "body"), body, 10.0, Align::Stretch));
    }

    let mut lines = Vec::new();
    for (i, e) in p.array("errors").iter().enumerate() {
        let msg = e
            .as_str()
            .or_else(|| e.get("message").and_then(Value::as_str))
            .unwrap_or("");
        if msg.is_empty() {
            continue;
        }
        lines.push(text(
            nid(&id, &format!("e{i}")),
            msg,
            t.caption,
            t.danger,
            true,
        ));
    }
    if !lines.is_empty() {
        let mut panel = col(nid(&id, "errors"), lines, 4.0, Align::Stretch);
        panel.padding = Insets::all(8.0);
        set_style(
            &mut panel,
            Some(BoxStyle {
                bg: Some(t.surface_0),
                border: Some(t.danger),
                border_width: 1.0,
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
        kids.push(panel);
    }

    let sid = nid(&id, "submit");
    let mut plate = Node::new(
        nid(&sid, "p"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.ink_bg),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: vec![text(
                nid(&sid, "t"),
                p.str("submit").unwrap_or("Submit"),
                t.label,
                t.ink_fg,
                false,
            )],
        },
    );
    plate.min_height = t.control_h();
    plate.padding = Insets::xy(16.0, 0.0);
    let mut btn = pressable(sid.clone(), plate, false);
    btn.min_height = t.control_h();
    handles.push(KitHandle::new(sid, KitEvent::Click));

    let mut acts = vec![btn];
    if p.bool_or("dirty", false) {
        acts.push(crate::kit::compose::mono(
            nid(&id, "dirty"),
            "unsaved".to_string(),
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    if p.bool_or("cancel", false) {
        let cid = nid(&id, "cancel");
        let mut c = pressable(
            cid.clone(),
            text(nid(&cid, "t"), "Cancel", t.label, t.text_3, false),
            false,
        );
        c.min_height = t.control_h();
        acts.push(c);
        handles.push(KitHandle::new(cid, KitEvent::Dismiss));
    }
    kids.push(row_fill(nid(&id, "acts"), acts, 10.0, Align::Center));

    let mut n = col(id, kids, 12.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `transfer` — two panes either side of a seam, items moving across it.
///
/// `source`/`target` accept strings or `{ label, meta? }`; `selected` is a
/// list of labels that render checked; `max` caps each pane. On phones the
/// row folds into a column (the seam stays between the panes).
///
/// Handles are one flat sequence: row selects run **source first, then
/// target**, and the two seam buttons report `click` indices `0` (forward)
/// and `1` (back).
pub fn transfer(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 20).clamp(1, 100) as usize;
    let selected: Vec<&str> = p
        .array("selected")
        .iter()
        .filter_map(Value::as_str)
        .collect();

    let mut handles = Vec::new();
    let mut index = 0usize;

    let src = pane(
        &nid(&id, "src"),
        p.str("source_title").unwrap_or("Available"),
        p.array("source"),
        max,
        &selected,
        &mut index,
        &mut handles,
        t,
    );
    let tgt = pane(
        &nid(&id, "tgt"),
        p.str("target_title").unwrap_or("Chosen"),
        p.array("target"),
        max,
        &selected,
        &mut index,
        &mut handles,
        t,
    );

    let fwd = nid(&id, "fwd");
    let back = nid(&id, "back");
    let moves = col(
        nid(&id, "mv"),
        vec![
            icon_button(fwd.clone(), "chevron-right", 15.0, t.text_3, t),
            icon_button(back.clone(), "chevron-left", 15.0, t.text_3, t),
        ],
        4.0,
        Align::Center,
    );
    handles.push(KitHandle::indexed(fwd, KitEvent::Click, 0));
    handles.push(KitHandle::indexed(back, KitEvent::Click, 1));

    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Stretch,
            gap: 8.0,
            fold_width: Some(560.0),
            scrollable: false,
            interactive: false,
            style: None,
            children: vec![src, moves, tgt],
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

#[allow(clippy::too_many_arguments)]
fn pane(
    id: &str,
    title: &str,
    items: &[Value],
    max: usize,
    selected: &[&str],
    index: &mut usize,
    handles: &mut Vec<KitHandle>,
    t: &Tokens,
) -> Node {
    let shown: Vec<&Value> = items.iter().take(max).collect();
    let mut head = vec![text(nid(id, "h"), title, t.label, t.text_1, false)];
    head.push(spacer(nid(id, "sp")));
    head.push(crate::kit::compose::mono(
        nid(id, "n"),
        shown.len().to_string(),
        t.caption - 1.0,
        t.text_3,
        false,
    ));

    let mut rows = Vec::new();
    for (i, item) in shown.iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let rid = nid(id, &format!("i{i}"));
        let checked = selected.contains(&label);
        let mut line = vec![
            check_box(&nid(&rid, "c"), checked, t),
            text(nid(&rid, "t"), label, t.label, t.text_1, false),
        ];
        if let Some(meta) = item.get("meta").and_then(Value::as_str) {
            line.push(spacer(nid(&rid, "sp")));
            line.push(crate::kit::compose::mono(
                nid(&rid, "m"),
                meta.to_string(),
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        let mut plate = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
        plate.height = SizeSpec::Px(t.control_h());
        plate.padding = Insets::xy(6.0, 0.0);
        let mut btn = pressable(rid.clone(), plate, false);
        btn.min_height = t.control_h();
        rows.push(btn);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, *index));
        *index += 1;
    }
    if rows.is_empty() {
        rows.push(text(
            nid(id, "empty"),
            "No items",
            t.caption,
            t.text_4,
            false,
        ));
    }

    let mut kids = vec![
        row_fill(nid(id, "head"), head, 6.0, Align::Center),
        crate::kit::compose::hairline(&nid(id, "rule"), t.border),
        col(nid(id, "list"), rows, 0.0, Align::Stretch),
    ];
    kids.shrink_to_fit();
    let mut n = col(id.to_string(), kids, 6.0, Align::Stretch);
    n.padding = Insets::all(8.0);
    n.width = SizeSpec::Fill(1.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_card; 4],
            ..BoxStyle::default()
        }),
    );
    n
}

fn check_box(id: &str, checked: bool, t: &Tokens) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: checked.then_some(t.ink_bg),
                border: (!checked).then_some(t.border_strong),
                border_width: if checked { 0.0 } else { 1.5 },
                radius: [4.0; 4],
                ..BoxStyle::default()
            }),
            children: if checked {
                vec![crate::kit::compose::icon(
                    nid(id, "ck"),
                    "check",
                    10.0,
                    t.ink_fg,
                )]
            } else {
                vec![]
            },
        },
    );
    n.width = SizeSpec::Px(16.0);
    n.height = SizeSpec::Px(16.0);
    n
}

/// `cascader` — a path of narrowing columns: the path *is* the value.
///
/// `columns` is an array of option arrays (strings or
/// `{ label, meta?, disabled? }`); `selected` holds one index per column and
/// is clamped to each column's length. A column renders only when the previous
/// one has a selection, so a later column exists because an earlier choice did.
/// `max` caps rows per column.
///
/// Select handles are flat across the rendered columns, in order: column 0
/// rows, then column 1 rows, and so on.
pub fn cascader(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 8).clamp(1, 32) as usize;
    let cols = p.array("columns");
    let selected: Vec<usize> = p
        .array("selected")
        .iter()
        .map(|v| v.as_u64().unwrap_or(0) as usize)
        .collect();

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    // Resolve the path first: the breadcrumb and the columns share it.
    let mut path: Vec<&str> = Vec::new();
    let mut active = 0usize;
    for (c, column) in cols.iter().enumerate() {
        let Some(items) = column.as_array() else {
            break;
        };
        if items.is_empty() {
            break;
        }
        active = c;
        let idx = selected.get(c).copied().unwrap_or(0).min(items.len() - 1);
        let label = items[idx]
            .as_str()
            .or_else(|| items[idx].get("label").and_then(Value::as_str))
            .unwrap_or("");
        path.push(label);
        if selected.get(c).is_none() {
            break;
        }
    }
    let path_text = if path.is_empty() {
        p.str("placeholder")
            .unwrap_or("Nothing selected")
            .to_string()
    } else {
        path.join(" / ")
    };
    kids.push(crate::kit::compose::mono(
        nid(&id, "path"),
        path_text,
        t.caption,
        if path.is_empty() { t.text_4 } else { t.text_2 },
        false,
    ));

    let mut children: Vec<Node> = Vec::new();
    let mut flat = 0usize;
    for (c, column) in cols.iter().enumerate() {
        if c > active {
            break;
        }
        let Some(items) = column.as_array() else {
            continue;
        };
        if c > 0 {
            let mut seam = Node::new(
                nid(&id, &format!("seam{c}")),
                NodeKind::Surface {
                    style: BoxStyle {
                        bg: Some(t.border),
                        radius: [0.0; 4],
                        ..BoxStyle::default()
                    },
                    interactive: false,
                    child: None,
                },
            );
            seam.width = SizeSpec::Px(1.0);
            children.push(seam);
        }
        let sel = selected
            .get(c)
            .copied()
            .unwrap_or(0)
            .min(items.len().saturating_sub(1));
        let mut rows = Vec::new();
        for (r, item) in items.iter().take(max).enumerate() {
            let label = item
                .as_str()
                .or_else(|| item.get("label").and_then(Value::as_str))
                .unwrap_or("");
            if label.is_empty() {
                continue;
            }
            let disabled = item
                .get("disabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let rid = nid(&id, &format!("c{c}r{r}"));
            let mut line = vec![text(
                nid(&rid, "t"),
                label,
                t.label,
                if disabled { t.text_4 } else { t.text_1 },
                false,
            )];
            if let Some(meta) = item.get("meta").and_then(Value::as_str) {
                line.push(spacer(nid(&rid, "sp")));
                line.push(crate::kit::compose::mono(
                    nid(&rid, "m"),
                    meta.to_string(),
                    t.caption - 1.0,
                    t.text_4,
                    false,
                ));
            }
            if r == sel && c < path.len() {
                line.push(crate::kit::compose::icon(
                    nid(&rid, "ck"),
                    "check",
                    11.0,
                    t.text_1,
                ));
            }
            let mut plate = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
            plate.height = SizeSpec::Px(t.control_h());
            plate.padding = Insets::xy(8.0, 0.0);
            if r == sel {
                set_style(
                    &mut plate,
                    Some(BoxStyle {
                        bg: Some(t.surface_1),
                        radius: [t.radius_control; 4],
                        ..BoxStyle::default()
                    }),
                );
            }
            if disabled {
                rows.push(plate);
            } else {
                let mut btn = pressable(rid.clone(), plate, false);
                btn.min_height = t.control_h();
                rows.push(btn);
                handles.push(KitHandle::indexed(rid, KitEvent::Select, flat));
                flat += 1;
            }
        }
        if rows.is_empty() {
            rows.push(text(
                nid(&id, &format!("e{c}")),
                "No options",
                t.caption,
                t.text_4,
                false,
            ));
        }
        let mut pane = col(nid(&id, &format!("col{c}")), rows, 0.0, Align::Stretch);
        pane.width = SizeSpec::Fill(1.0);
        children.push(pane);
    }

    if !children.is_empty() {
        let mut row = Node::new(
            nid(&id, "cols"),
            NodeKind::Container {
                axis: Axis::Row,
                align: Align::Stretch,
                gap: 0.0,
                fold_width: Some(560.0),
                scrollable: false,
                interactive: false,
                style: None,
                children,
            },
        );
        row.width = SizeSpec::Fill(1.0);
        kids.push(row);
    }

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `stepper_field` — a clamped, snapped value shown as a position on a track.
///
/// `value` is clamped to `min..=max` and rounded to the nearest `step` in
/// Rust; `unit` is appended to the mono stamp. The two plates report `click`
/// indices `0` (minus) and `1` (plus). The track is a real `Progress` node, so
/// it draws on the GPU like every other meter.
pub fn stepper_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let min = int_prop(p, "min", 0);
    let max = int_prop(p, "max", 100);
    let (min, max) = if max <= min {
        (min, min + 1)
    } else {
        (min, max)
    };
    let step = int_prop(p, "step", 1).max(1);
    let value = snap(int_prop(p, "value", min), min, max, step);
    let unit = p.str("unit").unwrap_or("");
    let fraction = ((value - min) as f32 / (max - min) as f32).clamp(0.0, 1.0);

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    let mut head = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }
    head.push(spacer(nid(&id, "sp")));
    let stamp = if unit.is_empty() {
        value.to_string()
    } else {
        format!("{value} {unit}")
    };
    head.push(crate::kit::compose::mono(
        nid(&id, "v"),
        stamp,
        t.caption,
        t.text_2,
        true,
    ));
    kids.push(row_fill(nid(&id, "head"), head, 6.0, Align::Center));

    let minus = nid(&id, "minus");
    let plus = nid(&id, "plus");
    let mut meter = Node::new(
        nid(&id, "track"),
        NodeKind::Progress(ProgressData {
            value: fraction,
            variant: ProgressVariant::Linear,
            tone: Tone::Neutral,
            label: None,
            indeterminate: false,
        }),
    );
    meter.width = SizeSpec::Fill(1.0);
    meter.height = SizeSpec::Px(6.0);
    kids.push(row_fill(
        nid(&id, "row"),
        vec![
            icon_button(minus.clone(), "minus", 14.0, t.text_2, t),
            meter,
            icon_button(plus.clone(), "plus", 14.0, t.text_2, t),
        ],
        8.0,
        Align::Center,
    ));
    handles.push(KitHandle::indexed(minus, KitEvent::Click, 0));
    handles.push(KitHandle::indexed(plus, KitEvent::Click, 1));

    if let Some(hint) = p.str("hint").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "hint"), hint, t.caption, t.text_3, true));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn snap(v: i64, min: i64, max: i64, step: i64) -> i64 {
    let clamped = v.clamp(min, max);
    let offset = clamped - min;
    let snapped = ((offset + step / 2) / step) * step;
    (min + snapped).clamp(min, max)
}

/// `filter_group` — a wrapping row of chips where the count lives inside the
/// chip.
///
/// `options` accepts strings or `{ label, count?, disabled? }`; `selected` is a
/// list of labels that render as ink plates. `max` caps chips, `clearable`
/// adds a Clear action (a `click` handle; chips are `select`). Selected labels
/// that are not in `options` are counted in the header but not rendered.
pub fn filter_group(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let selected: Vec<&str> = p
        .array("selected")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let max = int_prop(p, "max", 32).clamp(1, 256) as usize;

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    let mut head = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }
    head.push(spacer(nid(&id, "sp")));
    head.push(crate::kit::compose::mono(
        nid(&id, "n"),
        format!("{}/{}", selected.len(), p.array("options").len()),
        t.caption - 1.0,
        t.text_3,
        false,
    ));
    if p.bool_or("clearable", false) && !selected.is_empty() {
        let cid = nid(&id, "clear");
        head.push(text_action(cid.clone(), "Clear", t.text_3, t));
        handles.push(KitHandle::new(cid, KitEvent::Click));
    }
    kids.push(row_fill(nid(&id, "head"), head, 8.0, Align::Center));

    let mut chips = Vec::new();
    for (src, item) in p.array("options").iter().take(max).enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let checked = selected.contains(&label);
        let disabled = item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let rid = nid(&id, &format!("f{src}"));
        let fg = if checked { t.ink_fg } else { t.text_2 };
        let mut line = vec![text(nid(&rid, "t"), label, t.caption, fg, false)];
        if let Some(count) = item.get("count").and_then(Value::as_u64) {
            line.push(crate::kit::compose::mono(
                nid(&rid, "c"),
                count.to_string(),
                t.caption - 1.0,
                if checked { t.ink_fg } else { t.text_4 },
                false,
            ));
        }
        let mut plate = row_fill(nid(&rid, "p"), line, 6.0, Align::Center);
        plate.padding = Insets::xy(10.0, 4.0);
        plate.min_height = 24.0;
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: Some(if checked { t.ink_bg } else { t.surface_0 }),
                border: Some(if checked { t.ink_bg } else { t.border }),
                border_width: 1.0,
                radius: [999.0; 4],
                ..BoxStyle::default()
            }),
        );
        let mut btn = pressable(rid.clone(), plate, false);
        btn.min_height = t.control_h();
        chips.push(btn);
        if !disabled {
            handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
        }
    }

    if chips.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "No filters",
            t.caption,
            t.text_4,
            false,
        ));
    } else {
        let mut grid = Node::new(
            nid(&id, "grid"),
            NodeKind::Grid {
                columns: 0,
                min_col_width: p.f32_or("min_col_width", 88.0).max(24.0),
                gap: 6.0,
                style: None,
                children: chips,
            },
        );
        grid.width = SizeSpec::Fill(1.0);
        kids.push(grid);
    }

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `currency_field` — a money input whose symbol is part of the value.
///
/// Minor units come from the currency (`JPY` 0, `USD`/`EUR`/`GBP`/`INR` 2,
/// `KWD` 3, others 2) and the amount is rounded to them before formatting.
/// `group`/`decimal` override the separators, `symbol` overrides the sign,
/// `accounting` renders negatives as `($1.00)`. Handles: `in` change.
pub fn currency_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let code = p.str("currency").unwrap_or("USD").to_uppercase();
    let (default_symbol, minor) = currency_parts(&code);
    let symbol = p.str("symbol").unwrap_or(default_symbol);
    let value = p
        .get("value")
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        })
        .unwrap_or(0.0);
    let group = p.str("group").and_then(|s| s.chars().next()).unwrap_or(',');
    let decimal = p
        .str("decimal")
        .and_then(|s| s.chars().next())
        .unwrap_or('.');
    let accounting = p.bool_or("accounting", false);
    let error = p.str("error").filter(|s| !s.is_empty());
    let formatted = format_money(value, symbol, minor, group, decimal, accounting);

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    let input_id = nid(&id, "in");
    let mut input = Node::new(
        input_id.clone(),
        NodeKind::Input {
            value: formatted,
            placeholder: p.str("placeholder").unwrap_or("0.00").to_string(),
            tone: if error.is_some() {
                Tone::Danger
            } else {
                Tone::Neutral
            },
            keyboard: KeyboardHint::Number,
            prefix_icon: None,
            clearable: false,
            error: error.map(str::to_string),
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    handles.push(KitHandle::new(input_id, KitEvent::Change));

    let mut stamp = Node::new(
        nid(&id, "code"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.surface_1),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: vec![crate::kit::compose::mono(
                nid(&id, "code_t"),
                code,
                t.caption - 1.0,
                t.text_3,
                true,
            )],
        },
    );
    stamp.min_height = t.control_h();
    stamp.padding = Insets::xy(8.0, 0.0);
    kids.push(row_fill(
        nid(&id, "row"),
        vec![input, stamp],
        6.0,
        Align::Center,
    ));

    if let Some(hint) = p.str("hint").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "hint"), hint, t.caption, t.text_3, true));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn currency_parts(code: &str) -> (&'static str, u32) {
    match code {
        "USD" => ("$", 2),
        "EUR" => ("€", 2),
        "GBP" => ("£", 2),
        "JPY" => ("¥", 0),
        "INR" => ("₹", 2),
        "KWD" => ("KD ", 3),
        _ => ("¤", 2),
    }
}

fn format_money(
    value: f64,
    symbol: &str,
    minor: u32,
    group: char,
    decimal: char,
    accounting: bool,
) -> String {
    let negative = value.is_sign_negative() && value != 0.0;
    let scale = 10u128.pow(minor);
    let units = (value.abs() * scale as f64).round() as u128;
    let whole = units / scale;
    let frac = units % scale;

    let digits = whole.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(group);
        }
        grouped.push(ch);
    }

    let mut body = String::new();
    body.push_str(symbol);
    body.push_str(&grouped);
    if minor > 0 {
        body.push(decimal);
        body.push_str(&format!("{frac:0width$}", width = minor as usize));
    }
    if negative {
        if accounting {
            format!("({body})")
        } else {
            format!("-{body}")
        }
    } else {
        body
    }
}

/// `phone_field` — the dial code is a control, the number is regrouped.
///
/// `value` is stripped to digits; a leading country code is dropped when the
/// rest is longer than 10 digits. Ten-digit numbers render as
/// `(415) 555-2671`, anything else groups in threes. The dial-code plate
/// reports a `cc` click (the host opens a picker); the input reports `in`.
pub fn phone_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let raw = p.str("value").unwrap_or("");
    let dial = p.str("dial").or_else(|| p.str("country")).unwrap_or("+1");
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    let country: String = dial.chars().filter(char::is_ascii_digit).collect();
    let national = if !country.is_empty() && digits.len() > 10 && digits.starts_with(&country) {
        digits[country.len()..].to_string()
    } else {
        digits
    };
    let formatted = format_phone(&national);

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    let cc = nid(&id, "cc");
    let mut cc_plate = Node::new(
        nid(&cc, "p"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.surface_1),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: vec![crate::kit::compose::mono(
                nid(&cc, "t"),
                dial.to_string(),
                t.caption,
                t.text_2,
                true,
            )],
        },
    );
    cc_plate.min_height = t.control_h();
    cc_plate.padding = Insets::xy(7.0, 0.0);
    let mut cc_btn = pressable(cc.clone(), cc_plate, false);
    cc_btn.min_height = t.control_h();
    handles.push(KitHandle::new(cc, KitEvent::Click));

    let input_id = nid(&id, "in");
    let mut input = Node::new(
        input_id.clone(),
        NodeKind::Input {
            value: formatted,
            placeholder: p.str("placeholder").unwrap_or("(555) 000-0000").to_string(),
            tone: Tone::Neutral,
            keyboard: KeyboardHint::Phone,
            prefix_icon: None,
            clearable: false,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    handles.push(KitHandle::new(input_id, KitEvent::Change));

    kids.push(row_fill(
        nid(&id, "row"),
        vec![cc_btn, input],
        6.0,
        Align::Center,
    ));
    if let Some(hint) = p.str("hint").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "hint"), hint, t.caption, t.text_3, true));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn format_phone(digits: &str) -> String {
    if digits.len() == 10 {
        format!("({}) {}-{}", &digits[..3], &digits[3..6], &digits[6..])
    } else {
        digits
            .as_bytes()
            .chunks(3)
            .map(|c| std::str::from_utf8(c).expect("ascii digits"))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// `url_field` — the scheme is a plate, the rest is the field.
///
/// `value` is split at `://`; without one the plate shows `https://` and the
/// input holds the raw text. A non-empty value also reports a `go` click for
/// the host to open it.
pub fn url_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let raw = p.str("value").unwrap_or("").trim();
    let (scheme, rest) = match raw.find("://") {
        Some(i) => (&raw[..i + 3], &raw[i + 3..]),
        None => ("https://", raw),
    };

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    let scheme_plate = Node::new(
        nid(&id, "scheme"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: None,
            children: vec![crate::kit::compose::mono(
                nid(&id, "scheme_t"),
                scheme.to_string(),
                t.caption,
                t.text_4,
                true,
            )],
        },
    );

    let input_id = nid(&id, "in");
    let mut input = Node::new(
        input_id.clone(),
        NodeKind::Input {
            value: rest.to_string(),
            placeholder: p.str("placeholder").unwrap_or("example.com").to_string(),
            tone: Tone::Neutral,
            keyboard: KeyboardHint::Url,
            prefix_icon: None,
            clearable: false,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    handles.push(KitHandle::new(input_id, KitEvent::Change));

    let mut row = vec![scheme_plate, input];
    if !raw.is_empty() {
        let gid = nid(&id, "go");
        row.push(icon_button(gid.clone(), "external-link", 14.0, t.text_3, t));
        handles.push(KitHandle::new(gid, KitEvent::Click));
    }
    kids.push(row_fill(nid(&id, "row"), row, 6.0, Align::Center));

    if let Some(hint) = p.str("hint").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "hint"), hint, t.caption, t.text_3, true));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `date_range_picker` — two endpoints and the band between them are one
/// object.
///
/// `start`/`end` clamp to the month and are ordered (a reversed pair is
/// swapped); `today` earns a ring only when it is not an endpoint, and days
/// strictly between the endpoints carry a connected band. `week_start`
/// rotates the header. Handles: each day reports `select` by day number; the
/// month arrows report `click` on `prev`/`next`.
pub fn date_range_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let year = int_prop(p, "year", 2026).clamp(1, 9999);
    let month = int_prop(p, "month", 12).clamp(1, 12);
    let days = days_in_month(year, month);
    let today = p.get("today").and_then(Value::as_i64);
    let week_start = int_prop(p, "week_start", 0).rem_euclid(2);
    let first = weekday(year, month, 1);
    let lead = ((first - week_start + 7) % 7) as usize;

    let raw_start = p
        .get("start")
        .and_then(Value::as_i64)
        .map(|d| d.clamp(1, days));
    let raw_end = p
        .get("end")
        .and_then(Value::as_i64)
        .map(|d| d.clamp(1, days));
    let (start, end) = match (raw_start, raw_end) {
        (Some(a), Some(b)) if a > b => (Some(b), Some(a)),
        (a, b) => (a, b),
    };

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    let pid = nid(&id, "prev");
    let nid_next = nid(&id, "next");
    let head = vec![
        icon_button(pid.clone(), "chevron-left", 15.0, t.text_3, t),
        spacer(nid(&id, "sp1")),
        crate::kit::compose::mono(
            nid(&id, "m"),
            format!("{} {year}", MONTHS[(month - 1) as usize]),
            t.caption,
            t.text_2,
            false,
        ),
        spacer(nid(&id, "sp2")),
        icon_button(nid_next.clone(), "chevron-right", 15.0, t.text_3, t),
    ];
    kids.push(row_fill(nid(&id, "head"), head, 4.0, Align::Center));
    handles.push(KitHandle::new(pid, KitEvent::Click));
    handles.push(KitHandle::new(nid_next, KitEvent::Click));

    let mut week = Vec::new();
    for i in 0..7 {
        let wd = ((week_start as usize + i) % 7) as usize;
        week.push(crate::kit::compose::mono(
            nid(&id, &format!("w{i}")),
            WEEKDAYS[wd].to_string(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    kids.push(grid(nid(&id, "week"), week, 7, 0.0, t));

    let mut cells: Vec<Node> = Vec::new();
    for i in 0..lead {
        cells.push(spacer(nid(&id, &format!("b{i}"))));
    }
    for d in 1..=days {
        let state = if Some(d) == start || Some(d) == end {
            RangeState::Endpoint
        } else if matches!((start, end), (Some(a), Some(b)) if d > a && d < b) {
            RangeState::Band
        } else if Some(d) == today {
            RangeState::Today
        } else {
            RangeState::Plain
        };
        let cid = nid(&id, &format!("d{d}"));
        let plate = range_day_plate(&cid, d, state, t);
        let mut btn = pressable(cid.clone(), plate, false);
        btn.min_width = t.control_h();
        btn.min_height = t.control_h();
        cells.push(btn);
        handles.push(KitHandle::indexed(cid, KitEvent::Select, d as usize));
    }
    kids.push(grid(nid(&id, "grid"), cells, 7, 2.0, t));

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RangeState {
    Plain,
    Today,
    Band,
    Endpoint,
}

fn range_day_plate(id: &str, day: i64, state: RangeState, t: &Tokens) -> Node {
    let (bg, fg, border, bw, radius, width) = match state {
        RangeState::Endpoint => (
            Some(t.ink_bg),
            t.ink_fg,
            None,
            0.0,
            [999.0; 4],
            SizeSpec::Px(28.0),
        ),
        RangeState::Band => (
            Some(t.surface_1),
            t.text_1,
            None,
            0.0,
            [0.0; 4],
            SizeSpec::Fill(1.0),
        ),
        RangeState::Today => (
            None,
            t.text_2,
            Some(t.ink_bg),
            1.5,
            [999.0; 4],
            SizeSpec::Px(28.0),
        ),
        RangeState::Plain => (None, t.text_2, None, 0.0, [999.0; 4], SizeSpec::Px(28.0)),
    };
    let mut plate = Node::new(
        nid(id, "p"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg,
                border,
                border_width: bw,
                radius,
                ..BoxStyle::default()
            }),
            children: vec![crate::kit::compose::mono(
                nid(id, "t"),
                day.to_string(),
                t.caption,
                fg,
                true,
            )],
        },
    );
    plate.width = width;
    plate.height = SizeSpec::Px(28.0);
    plate
}

/// `autosave_field` — the input carries its own save state.
///
/// `status` is `idle` (Draft), `saving`, `saved` (with optional `saved_at`) or
/// `error` (with `error` copy). A tone LED and one line sit under the field;
/// on error (or with `retry`) a Retry action reports a click. The input always
/// reports `in` change.
pub fn autosave_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let status = p.str("status").unwrap_or("idle");
    let (tone, label) = match status {
        "saving" => (Tone::Info, "Saving".to_string()),
        "saved" => (
            Tone::Ok,
            match p.str("saved_at").filter(|s| !s.is_empty()) {
                Some(at) => format!("Saved {at}"),
                None => "Saved".to_string(),
            },
        ),
        "error" => (
            Tone::Danger,
            p.str("error").unwrap_or("Not saved").to_string(),
        ),
        _ => (Tone::Neutral, "Draft".to_string()),
    };

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    if let Some(label_text) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label_text, t.label, t.text_2, false));
    }

    let input_id = nid(&id, "in");
    let mut input = Node::new(
        input_id.clone(),
        NodeKind::Input {
            value: p.str("value").unwrap_or("").to_string(),
            placeholder: p.str("placeholder").unwrap_or("").to_string(),
            tone: if status == "error" {
                Tone::Danger
            } else {
                Tone::Neutral
            },
            keyboard: KeyboardHint::Text,
            prefix_icon: None,
            clearable: false,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    kids.push(row_fill(nid(&id, "row"), vec![input], 0.0, Align::Center));
    handles.push(KitHandle::new(input_id, KitEvent::Change));

    let mut line = vec![
        crate::kit::compose::led(&nid(&id, "led"), tone, 6.0, t),
        text(nid(&id, "st"), label, t.caption, t.text_3, false),
        spacer(nid(&id, "sp")),
    ];
    if status == "error" || p.bool_or("retry", false) {
        let rid = nid(&id, "retry");
        line.push(text_action(rid.clone(), "Retry", t.text_1, t));
        handles.push(KitHandle::new(rid, KitEvent::Click));
    }
    kids.push(row_fill(nid(&id, "status"), line, 6.0, Align::Center));

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `multi_select` — a trigger that summarizes and a list that decides.
///
/// `selected` labels render as up to two chips plus a `+N` stamp on the
/// trigger; `open` reveals the option list with check boxes. `options` accepts
/// strings or `{ label, meta?, disabled? }`; `max` caps rows; `active`
/// highlights one. Handles: `tg` click (toggle), `o{i}` select (source index).
pub fn multi_select(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let open = p.bool_or("open", false);
    let selected: Vec<&str> = p
        .array("selected")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let max = int_prop(p, "max", 8).clamp(1, 32) as usize;
    let active = int_prop(p, "active", -1);

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    let mut summary: Vec<Node> = Vec::new();
    if selected.is_empty() {
        summary.push(text(
            nid(&id, "ph"),
            p.str("placeholder").unwrap_or("Choose"),
            t.label,
            t.text_4,
            false,
        ));
    } else {
        for (i, label) in selected.iter().take(2).enumerate() {
            summary.push(chip(
                &nid(&id, &format!("sel{i}")),
                label,
                Tone::Neutral,
                t,
                false,
            ));
        }
        if selected.len() > 2 {
            summary.push(crate::kit::compose::mono(
                nid(&id, "more"),
                format!("+{}", selected.len() - 2),
                t.caption - 1.0,
                t.text_3,
                false,
            ));
        }
    }
    summary.push(spacer(nid(&id, "sp")));
    summary.push(crate::kit::compose::icon(
        nid(&id, "ch"),
        if open { "chevron-up" } else { "chevron-down" },
        13.0,
        t.text_3,
    ));
    let mut plate = row_fill(nid(&id, "tp"), summary, 6.0, Align::Center);
    plate.min_height = t.control_h();
    plate.padding = Insets::xy(8.0, 0.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    let tg = nid(&id, "tg");
    let mut trigger = pressable(tg.clone(), plate, false);
    trigger.min_height = t.control_h();
    kids.push(trigger);
    handles.push(KitHandle::new(tg, KitEvent::Click));

    if open {
        let mut rows = Vec::new();
        for (src, item) in p.array("options").iter().take(max).enumerate() {
            let label = item
                .as_str()
                .or_else(|| item.get("label").and_then(Value::as_str))
                .unwrap_or("");
            if label.is_empty() {
                continue;
            }
            let disabled = item
                .get("disabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let checked = selected.contains(&label);
            let rid = nid(&id, &format!("o{src}"));
            let mut line = vec![
                check_box(&nid(&rid, "c"), checked, t),
                text(nid(&rid, "t"), label, t.label, t.text_1, false),
            ];
            if let Some(meta) = item.get("meta").and_then(Value::as_str) {
                line.push(spacer(nid(&rid, "sp")));
                line.push(crate::kit::compose::mono(
                    nid(&rid, "m"),
                    meta.to_string(),
                    t.caption - 1.0,
                    t.text_4,
                    false,
                ));
            }
            let mut row = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
            row.height = SizeSpec::Px(t.control_h());
            row.padding = Insets::xy(8.0, 0.0);
            if src as i64 == active {
                set_style(
                    &mut row,
                    Some(BoxStyle {
                        bg: Some(t.surface_1),
                        radius: [t.radius_control; 4],
                        ..BoxStyle::default()
                    }),
                );
            }
            if disabled {
                rows.push(row);
            } else {
                let mut btn = pressable(rid.clone(), row, false);
                btn.min_height = t.control_h();
                rows.push(btn);
                handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
            }
        }
        let mut list = col(nid(&id, "list"), rows, 0.0, Align::Stretch);
        list.padding = Insets::all(4.0);
        set_style(
            &mut list,
            Some(BoxStyle {
                bg: Some(t.surface_0),
                border: Some(t.border),
                border_width: 1.0,
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
        kids.push(list);
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `icon_picker` — a grid of glyphs where the plate, not the glyph, carries
/// the selection.
///
/// `icons` defaults to every built-in SDF icon; `query` filters by name
/// (case-insensitive) and `max` caps the grid. `value` marks one icon with an
/// ink plate. With `searchable`, a text field reports `in` change. Each shown
/// icon reports a `select` handle indexed by its **source** index, so
/// filtering never renumbers the choice.
pub fn icon_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("");
    let query = p.str("query").unwrap_or("").to_lowercase();
    let max = int_prop(p, "max", 48).clamp(1, 256) as usize;
    let columns = int_prop(p, "columns", 0).max(0) as usize;

    let custom: Vec<&str> = p.array("icons").iter().filter_map(Value::as_str).collect();
    let source: Vec<&str> = if custom.is_empty() {
        crate::icons::BUILTIN.iter().map(|(n, _)| *n).collect()
    } else {
        custom
    };
    let mut shown: Vec<(usize, &str)> = Vec::new();
    for (src, name) in source.iter().enumerate() {
        if !query.is_empty() && !name.to_lowercase().contains(&query) {
            continue;
        }
        shown.push((src, name));
        if shown.len() == max {
            break;
        }
    }

    let mut kids = Vec::new();
    let mut handles = Vec::new();

    let mut head = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }
    head.push(spacer(nid(&id, "sp")));
    head.push(crate::kit::compose::mono(
        nid(&id, "n"),
        shown.len().to_string(),
        t.caption - 1.0,
        t.text_3,
        false,
    ));
    kids.push(row_fill(nid(&id, "head"), head, 6.0, Align::Center));

    if p.bool_or("searchable", false) {
        let inid = nid(&id, "in");
        let mut input = Node::new(
            inid.clone(),
            NodeKind::Input {
                value: p.str("query").unwrap_or("").to_string(),
                placeholder: p.str("placeholder").unwrap_or("Search icons").to_string(),
                tone: Tone::Neutral,
                keyboard: KeyboardHint::Search,
                prefix_icon: Some("search".to_string()),
                clearable: false,
                error: None,
            },
        );
        input.width = SizeSpec::Fill(1.0);
        input.height = SizeSpec::Px(t.control_h());
        kids.push(input);
        handles.push(KitHandle::new(inid, KitEvent::Change));
    }

    let mut cells = Vec::new();
    for (src, name) in &shown {
        let rid = nid(&id, &format!("i{src}"));
        let selected = value == *name;
        let mut plate = Node::new(
            nid(&rid, "p"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: Some(if selected { t.ink_bg } else { t.surface_0 }),
                    border: (!selected).then_some(t.border),
                    border_width: if selected { 0.0 } else { 1.0 },
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
                children: vec![crate::kit::compose::icon(
                    nid(&rid, "i"),
                    *name,
                    18.0,
                    if selected { t.ink_fg } else { t.text_2 },
                )],
            },
        );
        plate.width = SizeSpec::Px(t.control_h());
        plate.height = SizeSpec::Px(t.control_h());
        let mut btn = pressable(rid.clone(), plate, false);
        btn.min_width = t.control_h();
        btn.min_height = t.control_h();
        cells.push(btn);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, *src));
    }

    if cells.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "No icons",
            t.caption,
            t.text_4,
            false,
        ));
    } else {
        let mut g = Node::new(
            nid(&id, "grid"),
            NodeKind::Grid {
                columns,
                min_col_width: t.control_h() + 4.0,
                gap: 4.0,
                style: None,
                children: cells,
            },
        );
        g.width = SizeSpec::Fill(1.0);
        kids.push(g);
    }

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `split_button` — one action plus its menu, joined by a notch.
///
/// The two halves are separate pressables with a 1px gap between them: the
/// seam is the surface showing through, never a drawn divider. Handles:
/// `main` click (index 0), `menu` click (index 1). Disabled renders a muted
/// plate with no handles.
pub fn split_button(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let disabled = p.bool_or("disabled", false);
    let (bg, fg) = if disabled {
        (t.surface_1, t.text_4)
    } else {
        (t.ink_bg, t.ink_fg)
    };

    let mut main_line = Vec::new();
    if let Some(icon) = p.str("icon").filter(|s| !s.is_empty()) {
        main_line.push(crate::kit::compose::icon(nid(&id, "ic"), icon, 13.0, fg));
    }
    main_line.push(text(
        nid(&id, "lt"),
        p.str("label").unwrap_or("Action"),
        t.label,
        fg,
        false,
    ));
    let main_id = nid(&id, "main");
    let mut main_plate = row_fill(nid(&main_id, "p"), main_line, 6.0, Align::Center);
    main_plate.min_height = t.control_h();
    main_plate.padding = Insets {
        top: 0.0,
        right: 12.0,
        bottom: 0.0,
        left: 12.0,
    };
    set_style(
        &mut main_plate,
        Some(BoxStyle {
            bg: Some(bg),
            radius: [t.radius_control, 0.0, 0.0, t.radius_control],
            ..BoxStyle::default()
        }),
    );
    let mut main = pressable(main_id.clone(), main_plate, false);
    main.min_height = t.control_h();

    let menu_id = nid(&id, "menu");
    let mut menu_plate = Node::new(
        nid(&menu_id, "p"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(bg),
                radius: [0.0, t.radius_control, t.radius_control, 0.0],
                ..BoxStyle::default()
            }),
            children: vec![crate::kit::compose::icon(
                nid(&menu_id, "i"),
                "chevron-down",
                13.0,
                fg,
            )],
        },
    );
    menu_plate.width = SizeSpec::Px(t.control_h());
    menu_plate.height = SizeSpec::Px(t.control_h());
    let mut menu = pressable(menu_id.clone(), menu_plate, false);
    menu.min_height = t.control_h();

    // The notch: a real 1px gap, so the parent surface shows through.
    let row = row_fill(id.clone(), vec![main, menu], 1.0, Align::Center);

    let mut handles = Vec::new();
    if !disabled {
        handles.push(KitHandle::indexed(main_id, KitEvent::Click, 0));
        handles.push(KitHandle::indexed(menu_id, KitEvent::Click, 1));
    }
    Ok(KitOutput::with_handles(row, handles))
}

/// `fab` — one plate, one action.
///
/// A circular ink plate with an icon (or an extended pill with a label).
/// Reports a plain `click` unless `disabled`.
pub fn fab(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let disabled = p.bool_or("disabled", false);
    let extended = p.bool_or("extended", false);
    let size = p.f32_or("size", 56.0).clamp(40.0, 96.0);
    let (bg, fg) = if disabled {
        (t.surface_2, t.text_4)
    } else {
        (t.ink_bg, t.ink_fg)
    };

    let mut line = vec![crate::kit::compose::icon(
        nid(&id, "i"),
        p.str("icon").unwrap_or("plus"),
        if extended { 18.0 } else { 22.0 },
        fg,
    )];
    if extended {
        line.push(text(
            nid(&id, "t"),
            p.str("label").unwrap_or("Create"),
            t.label,
            fg,
            false,
        ));
    }
    let mut plate = row_fill(nid(&id, "p"), line, 8.0, Align::Center);
    plate.min_height = size;
    plate.min_width = if extended { 0.0 } else { size };
    plate.padding = Insets::xy(if extended { 20.0 } else { 0.0 }, 0.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(bg),
            radius: [999.0; 4],
            ..BoxStyle::default()
        }),
    );
    let mut btn = pressable(id.clone(), plate, false);
    btn.min_height = size;
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Click)]
    };
    Ok(KitOutput::with_handles(btn, handles))
}

/// `tri_state_checkbox` — one box with three drawn states.
///
/// `indeterminate` wins over `checked` and draws a minus (not a faded check).
/// The row reports a `change` handle unless disabled.
pub fn tri_state_checkbox(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let state = if p.bool_or("indeterminate", false) {
        2
    } else if p.bool_or("checked", false) {
        1
    } else {
        0
    };
    let disabled = p.bool_or("disabled", false);

    let mut mark = Node::new(
        nid(&id, "m"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: (state > 0).then_some(t.ink_bg),
                border: (state == 0).then_some(t.border_strong),
                border_width: if state == 0 { 1.5 } else { 0.0 },
                radius: [4.0; 4],
                ..BoxStyle::default()
            }),
            children: match state {
                1 => vec![crate::kit::compose::icon(
                    nid(&id, "i"),
                    "check",
                    11.0,
                    t.ink_fg,
                )],
                2 => vec![crate::kit::compose::icon(
                    nid(&id, "i"),
                    "minus",
                    11.0,
                    t.ink_fg,
                )],
                _ => vec![],
            },
        },
    );
    mark.width = SizeSpec::Px(20.0);
    mark.height = SizeSpec::Px(20.0);

    let mut copy = vec![text(
        nid(&id, "t"),
        p.str("label").unwrap_or(""),
        t.label,
        if disabled { t.text_4 } else { t.text_1 },
        false,
    )];
    if let Some(desc) = p.str("description").filter(|s| !s.is_empty()) {
        copy.push(text(nid(&id, "d"), desc, t.caption, t.text_3, true));
    }

    let plate = row_fill(
        nid(&id, "in"),
        vec![mark, col(nid(&id, "c"), copy, 2.0, Align::Start)],
        10.0,
        Align::Center,
    );
    let mut btn = pressable(id.clone(), plate, false);
    btn.min_height = t.control_h();
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Change)]
    };
    Ok(KitOutput::with_handles(btn, handles))
}

/// `link` — inline navigation whose glyph says whether it leaves the app.
pub fn link(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let disabled = p.bool_or("disabled", false);
    let underline = p.bool_or("underline", true);
    let color = if disabled { t.text_4 } else { t.text_1 };

    let mut line = vec![text(
        nid(&id, "t"),
        p.str("label").or_else(|| p.str("text")).unwrap_or("Link"),
        t.body,
        color,
        false,
    )];
    if p.bool_or("external", false) {
        line.push(crate::kit::compose::icon(
            nid(&id, "i"),
            "external-link",
            11.0,
            if disabled { t.text_4 } else { t.text_3 },
        ));
    }
    let mut kids = vec![row(nid(&id, "in"), line, 4.0, Align::Center)];
    if underline {
        kids.push(crate::kit::compose::hairline(&nid(&id, "u"), color));
    }
    let mut btn = pressable(
        id.clone(),
        col(nid(&id, "c"), kids, 2.0, Align::Start),
        false,
    );
    btn.min_height = t.control_h();
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Click)]
    };
    Ok(KitOutput::with_handles(btn, handles))
}

/// `copy_button` — a copy affordance that reports its own confirmation.
///
/// `copied` swaps the glyph to a check and the label to `copied_label`, so the
/// host only has to flip one boolean. Reports a plain `click` unless disabled.
pub fn copy_button(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let disabled = p.bool_or("disabled", false);
    let copied = p.bool_or("copied", false);
    let fg = if disabled {
        t.text_4
    } else if copied {
        t.ok
    } else {
        t.text_2
    };

    let mut line = vec![crate::kit::compose::icon(
        nid(&id, "i"),
        if copied { "check" } else { "copy" },
        13.0,
        fg,
    )];
    let label = if copied {
        p.str("copied_label").unwrap_or("Copied")
    } else {
        p.str("label").unwrap_or("Copy")
    };
    if !label.is_empty() {
        line.push(text(nid(&id, "t"), label, t.caption, fg, false));
    }
    let mut plate = row_fill(nid(&id, "p"), line, 6.0, Align::Center);
    plate.min_height = t.control_h();
    plate.padding = Insets::xy(10.0, 0.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(if copied { t.ok } else { t.border }),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    let mut btn = pressable(id.clone(), plate, false);
    btn.min_height = t.control_h();
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Click)]
    };
    Ok(KitOutput::with_handles(btn, handles))
}

/// `skeleton_group` — a repeated loading placeholder with one shape per row.
///
/// `rows` repeats the block 1–8 times; `variant` picks the shape:
/// `list` (avatar + two lines), `card` (title, two lines, footer bar),
/// `media` (16:9 block over two lines) or `table` (header + three columns).
/// Every bar carries the shimmer effect and no block is interactive.
pub fn skeleton_group(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let rows = int_prop(p, "rows", 3).clamp(1, 8) as usize;
    let variant = p.str("variant").unwrap_or("list");

    let mut blocks = Vec::new();
    for r in 0..rows {
        let rid = nid(&id, &format!("r{r}"));
        let mut block = match variant {
            "card" => card_block(&rid, t),
            "media" => media_block(&rid, t),
            "table" => table_block(&rid, t),
            _ => list_block(&rid, t),
        };
        block.width = SizeSpec::Fill(1.0);
        blocks.push(block);
    }

    let mut n = col(id, blocks, 12.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

fn bar(id: String, t: &Tokens, w: SizeSpec, h: f32) -> Node {
    let mut n = Node::new(
        id,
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
    n.width = w;
    n.height = SizeSpec::Px(h);
    n.fx = vec![crate::fx::FxSpec::new(crate::fx::FxKind::Shimmer)];
    n
}

fn list_block(id: &str, t: &Tokens) -> Node {
    let lines = col(
        nid(id, "lines"),
        vec![
            bar(nid(id, "l0"), t, SizeSpec::Fill(1.0), 9.0),
            bar(nid(id, "l1"), t, SizeSpec::Fill(0.62), 9.0),
        ],
        8.0,
        Align::Stretch,
    );
    let mut disc = Node::new(
        nid(id, "av"),
        NodeKind::Surface {
            style: BoxStyle {
                bg: Some(t.surface_2),
                radius: [18.0; 4],
                ..BoxStyle::default()
            },
            interactive: false,
            child: None,
        },
    );
    disc.width = SizeSpec::Px(36.0);
    disc.height = SizeSpec::Px(36.0);
    disc.fx = vec![crate::fx::FxSpec::new(crate::fx::FxKind::Shimmer)];
    row_fill(nid(id, "top"), vec![disc, lines], 12.0, Align::Start)
}

fn card_block(id: &str, t: &Tokens) -> Node {
    let mut plate = col(
        nid(id, "p"),
        vec![
            bar(nid(id, "title"), t, SizeSpec::Fill(0.5), 12.0),
            bar(nid(id, "l0"), t, SizeSpec::Fill(1.0), 8.0),
            bar(nid(id, "l1"), t, SizeSpec::Fill(0.8), 8.0),
            bar(nid(id, "foot"), t, SizeSpec::Fill(0.3), 8.0),
        ],
        8.0,
        Align::Stretch,
    );
    plate.padding = Insets::all(12.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_card; 4],
            ..BoxStyle::default()
        }),
    );
    plate
}

fn media_block(id: &str, t: &Tokens) -> Node {
    let mut image = bar(nid(id, "media"), t, SizeSpec::Fill(1.0), 120.0);
    image.min_height = 120.0;
    col(
        nid(id, "p"),
        vec![
            image,
            bar(nid(id, "l0"), t, SizeSpec::Fill(0.9), 9.0),
            bar(nid(id, "l1"), t, SizeSpec::Fill(0.55), 9.0),
        ],
        8.0,
        Align::Stretch,
    )
}

fn table_block(id: &str, t: &Tokens) -> Node {
    let header = row(
        nid(id, "h"),
        vec![
            bar(nid(id, "h0"), t, SizeSpec::Fill(1.0), 8.0),
            bar(nid(id, "h1"), t, SizeSpec::Fill(1.0), 8.0),
            bar(nid(id, "h2"), t, SizeSpec::Fill(1.0), 8.0),
        ],
        8.0,
        Align::Center,
    );
    let mut row_node = row(
        nid(id, "row"),
        vec![
            bar(nid(id, "c0"), t, SizeSpec::Fill(1.0), 8.0),
            bar(nid(id, "c1"), t, SizeSpec::Fill(1.0), 8.0),
            bar(nid(id, "c2"), t, SizeSpec::Fill(1.0), 8.0),
        ],
        8.0,
        Align::Center,
    );
    row_node.min_height = 16.0;
    col(nid(id, "p"), vec![header, row_node], 10.0, Align::Stretch)
}

/// `popconfirm` — a question where the answer is the only exit.
///
/// A small plate anchored by the host: title, optional message, then a cancel
/// (dismiss) and a confirm action. `danger` renders the confirm in the danger
/// tone, `confirm_label`/`cancel_label` rename them. The confirm handle is
/// `ok` (`click`), cancel is `cancel` (`dismiss`); there is no third exit.
pub fn popconfirm(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let danger = p.bool_or("danger", false);

    let mut copy = vec![text(
        nid(&id, "title"),
        p.str("title").unwrap_or("Are you sure?"),
        t.label,
        t.text_1,
        true,
    )];
    if let Some(msg) = p
        .str("message")
        .or_else(|| p.str("text"))
        .filter(|s| !s.is_empty())
    {
        copy.push(text(nid(&id, "msg"), msg, t.caption, t.text_3, true));
    }

    let cancel_id = nid(&id, "cancel");
    let mut cancel = pressable(
        cancel_id.clone(),
        text(
            nid(&cancel_id, "t"),
            p.str("cancel_label").unwrap_or("Cancel"),
            t.label,
            t.text_3,
            false,
        ),
        false,
    );
    cancel.min_height = t.control_h();

    let ok_id = nid(&id, "ok");
    let tone = if danger { t.danger } else { t.ink_bg };
    let fg = if danger { t.ink_fg } else { t.ink_fg };
    let ok = pressable(
        ok_id.clone(),
        {
            let mut plate = Node::new(
                nid(&ok_id, "p"),
                NodeKind::Stack {
                    align: StackAlign::Center,
                    gap: 0.0,
                    style: Some(BoxStyle {
                        bg: Some(tone),
                        radius: [t.radius_control; 4],
                        ..BoxStyle::default()
                    }),
                    children: vec![text(
                        nid(&ok_id, "t"),
                        p.str("confirm_label").unwrap_or("Confirm"),
                        t.label,
                        fg,
                        false,
                    )],
                },
            );
            plate.min_height = t.control_h();
            plate.padding = Insets::xy(12.0, 0.0);
            plate
        },
        false,
    );

    let acts = row_fill(nid(&id, "acts"), vec![cancel, ok], 8.0, Align::End);
    let mut plate = col(
        id.clone(),
        vec![col(nid(&id, "copy"), copy, 4.0, Align::Start), acts],
        10.0,
        Align::Stretch,
    );
    plate.padding = Insets::all(12.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_card; 4],
            ..BoxStyle::default()
        }),
    );

    Ok(KitOutput::with_handles(
        plate,
        vec![
            KitHandle::new(ok_id, KitEvent::Click),
            KitHandle::new(cancel_id, KitEvent::Dismiss),
        ],
    ))
}

/// `inline_message` — one tone line that never pushes layout around.
///
/// A tone LED, the copy and an optional action on a single row; `dismiss`
/// adds a close button. Errors are announced in place, not in the action row.
pub fn inline_message(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = match p.str("tone") {
        Some("error") | Some("danger") => Tone::Danger,
        Some("warning") | Some("warn") => Tone::Warn,
        Some("success") | Some("ok") => Tone::Ok,
        Some("info") => Tone::Info,
        _ => Tone::Neutral,
    };
    let mut line = vec![
        crate::kit::compose::led(&nid(&id, "l"), tone, 6.0, t),
        text(
            nid(&id, "t"),
            p.str("text").or_else(|| p.str("label")).unwrap_or(""),
            t.caption,
            if tone == Tone::Neutral {
                t.text_2
            } else {
                t.tone(tone)
            },
            true,
        ),
        spacer(nid(&id, "sp")),
    ];
    let mut handles = Vec::new();
    if let Some(action) = p.str("action").filter(|s| !s.is_empty()) {
        let aid = nid(&id, "a");
        line.push(text_action(aid.clone(), action, t.text_1, t));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    if p.bool_or("dismiss", false) {
        let xid = nid(&id, "x");
        line.push(icon_button(xid.clone(), "close", 12.0, t.text_3, t));
        handles.push(KitHandle::new(xid, KitEvent::Dismiss));
    }
    let mut n = row_fill(id, line, 8.0, Align::Center);
    n.min_height = 24.0;
    Ok(KitOutput::with_handles(n, handles))
}

/// `rating_input` — a star row you can press, not just read.
///
/// `value` clamps to `0..=max` (default 5). Each star reports an indexed
/// `click` handle (0-based star index) unless `readonly`; filled stars use the
/// ink tone, empty ones the muted track. The label right of the row is mono
/// (`3/5`) unless `label` overrides it.
pub fn rating_input(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 5).clamp(1, 10) as usize;
    let value = int_prop(p, "value", 0).clamp(0, max as i64) as usize;
    let readonly = p.bool_or("readonly", false);

    let mut stars = Vec::new();
    let mut handles = Vec::new();
    for i in 0..max {
        let sid = nid(&id, &format!("s{i}"));
        let filled = i < value;
        let star = crate::kit::compose::icon(
            nid(&sid, "i"),
            "star",
            18.0,
            if filled { t.ink_bg } else { t.border_strong },
        );
        let mut btn = pressable(sid.clone(), star, false);
        btn.min_width = 32.0;
        btn.min_height = t.control_h();
        stars.push(btn);
        if !readonly {
            handles.push(KitHandle::indexed(sid, KitEvent::Click, i));
        }
    }

    let mut line = vec![row(nid(&id, "stars"), stars, 2.0, Align::Center)];
    line.push(spacer(nid(&id, "sp")));
    line.push(crate::kit::compose::mono(
        nid(&id, "v"),
        p.str("label")
            .map(str::to_string)
            .unwrap_or_else(|| format!("{value}/{max}")),
        t.caption,
        t.text_3,
        false,
    ));
    let mut kids = Vec::new();
    if let Some(label) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "title"), label, t.label, t.text_2, false));
    }
    kids.push(row_fill(nid(&id, "row"), line, 8.0, Align::Center));

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `file_list` — a column of files with their size in mono.
///
/// `files` accepts strings or `{ name, size?, kind? }`; `removable` adds a
/// close button per row (indexed `dismiss` handles). Rows are declarative
/// otherwise.
pub fn file_list(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let removable = p.bool_or("removable", false);
    let max = int_prop(p, "max", 20).clamp(1, 100) as usize;

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    let files: Vec<&Value> = p.array("files").iter().take(max).collect();
    if files.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            p.str("empty").unwrap_or("No files"),
            t.caption,
            t.text_4,
            false,
        ));
    }
    for (i, item) in files.iter().enumerate() {
        let name = item
            .as_str()
            .or_else(|| item.get("name").and_then(Value::as_str))
            .unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let rid = nid(&id, &format!("f{i}"));
        let mut line = vec![
            crate::kit::compose::icon(
                nid(&rid, "i"),
                item.get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("file-text"),
                13.0,
                t.text_3,
            ),
            text(nid(&rid, "t"), name, t.label, t.text_1, false),
            spacer(nid(&rid, "sp")),
        ];
        if let Some(size) = item.get("size").and_then(Value::as_str) {
            line.push(crate::kit::compose::mono(
                nid(&rid, "s"),
                size.to_string(),
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        if removable {
            let xid = nid(&rid, "x");
            line.push(icon_button(xid.clone(), "close", 11.0, t.text_3, t));
            handles.push(KitHandle::indexed(xid, KitEvent::Dismiss, i));
        }
        let mut row = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
        row.height = SizeSpec::Px(t.row_h());
        row.padding = Insets::xy(6.0, 0.0);
        kids.push(row);
        if i + 1 < files.len() {
            kids.push(crate::kit::compose::hairline(&nid(&rid, "rule"), t.border));
        }
    }

    let mut n = col(id, kids, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `center`: children centered on both axes.
///
/// `full` makes the box fill its parent (the usual "center in the viewport"
/// case); otherwise the height wraps the content.
pub fn center(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let kids = body_children(p, "body", &id, t, p.f32_or("gap", 0.0))?;
    let mut inner = col(nid(&id, "in"), kids, p.f32_or("gap", 0.0), Align::Center);
    inner.width = SizeSpec::Fill(1.0);
    if p.bool_or("full", false) {
        inner.height = SizeSpec::Fill(1.0);
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Center,
            gap: 0.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: p.color("bg").map(BoxStyle::flat),
            children: vec![inner],
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = if p.bool_or("full", false) {
        SizeSpec::Fill(1.0)
    } else {
        SizeSpec::Auto
    };
    Ok(KitOutput::new(n))
}

/// `cover`: fills the parent's height while keeping a minimum size.
///
/// `min_height` is a floor, `align` places the content (`start`, `center`,
/// `end`), and `bg` paints the field behind it.
pub fn cover(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let kids = body_children(p, "body", &id, t, 0.0)?;
    let align = match p.str("align") {
        Some("start") => Align::Start,
        Some("end") => Align::End,
        _ => Align::Center,
    };
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align,
            gap: 0.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: p.color("bg").map(BoxStyle::flat),
            children: kids,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Fill(1.0);
    n.min_height = p.f32_or("min_height", t.control_h()).max(0.0);
    Ok(KitOutput::new(n))
}

/// `log_viewer` — a mono line list where the level is a glyph, not a word.
///
/// `lines` accepts strings or `{ level, text, time? }` where `level` is
/// `info`/`warn`/`error`/`debug` (anything else renders as plain). Reading
/// direction is newest-last; `max` keeps the **last** N lines, because a log
/// without its tail is useless.
pub fn log_viewer(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 50).clamp(1, 500) as usize;
    let all = p.array("lines");
    let start = all.len().saturating_sub(max);

    let mut rows = Vec::new();
    for (i, item) in all.iter().enumerate().skip(start) {
        let (level, text_value, time) = match item {
            Value::String(v) => ("", v.as_str(), None),
            Value::Object(_) => (
                item.get("level").and_then(Value::as_str).unwrap_or(""),
                item.get("text").and_then(Value::as_str).unwrap_or(""),
                item.get("time").and_then(Value::as_str),
            ),
            _ => ("", "", None),
        };
        if text_value.is_empty() {
            continue;
        }
        let (tone, glyph) = match level {
            "error" => (Tone::Danger, Some("error")),
            "warn" | "warning" => (Tone::Warn, Some("info")),
            "info" => (Tone::Info, Some("check-circle")),
            "debug" => (Tone::Neutral, Some("braces")),
            _ => (Tone::Neutral, None),
        };
        let rid = nid(&id, &format!("l{i}"));
        let mut line = Vec::new();
        if let Some(g) = glyph {
            line.push(crate::kit::compose::icon(
                nid(&rid, "g"),
                g,
                10.0,
                t.tone(tone),
            ));
        }
        if let Some(ts) = time {
            line.push(crate::kit::compose::mono(
                nid(&rid, "ts"),
                ts.to_string(),
                t.caption - 2.0,
                t.text_4,
                false,
            ));
        }
        line.push(crate::kit::compose::mono(
            nid(&rid, "t"),
            text_value.to_string(),
            t.caption,
            if level == "error" { t.danger } else { t.text_2 },
            true,
        ));
        rows.push(row_fill(nid(&rid, "in"), line, 6.0, Align::Start));
    }

    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            p.str("empty").unwrap_or("No log lines"),
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 2.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `terminal` — a shell transcript with a prompt gutter.
///
/// `lines` accepts strings or `{ text, kind }` where `kind` is `cmd`
/// (prefixed with `prompt`, default `$`), `out` (plain) or `err` (danger
/// tone). A trailing caret line renders when `cursor` is true.
pub fn terminal(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let prompt = p.str("prompt").unwrap_or("$");
    let max = int_prop(p, "max", 100).clamp(1, 1000) as usize;
    let all = p.array("lines");
    let start = all.len().saturating_sub(max);

    let mut rows = Vec::new();
    for (i, item) in all.iter().enumerate().skip(start) {
        let (kind, line_text) = match item {
            Value::String(v) => ("out", v.as_str()),
            Value::Object(_) => (
                item.get("kind").and_then(Value::as_str).unwrap_or("out"),
                item.get("text").and_then(Value::as_str).unwrap_or(""),
            ),
            _ => ("out", ""),
        };
        let rid = nid(&id, &format!("l{i}"));
        let mut line = Vec::new();
        if kind == "cmd" {
            line.push(crate::kit::compose::mono(
                nid(&rid, "pr"),
                prompt.to_string(),
                t.caption,
                t.ok,
                false,
            ));
        }
        line.push(crate::kit::compose::mono(
            nid(&rid, "t"),
            line_text.to_string(),
            t.caption,
            match kind {
                "cmd" => t.text_1,
                "err" => t.danger,
                _ => t.text_3,
            },
            true,
        ));
        rows.push(row_fill(nid(&rid, "in"), line, 6.0, Align::Start));
    }

    if p.bool_or("cursor", true) {
        let mut caret = Node::new(
            nid(&id, "cursor"),
            NodeKind::Surface {
                style: BoxStyle::flat(t.text_2),
                interactive: false,
                child: None,
            },
        );
        caret.width = SizeSpec::Px(7.0);
        caret.height = SizeSpec::Px(13.0);
        caret.fx = vec![crate::fx::FxSpec::new(crate::fx::FxKind::CaretBlink)];
        rows.push(caret);
    }

    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            p.str("empty").unwrap_or("Empty session"),
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 3.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `json_viewer` — a JSON document as an indented mono ledger.
///
/// `value` accepts a JSON string or an object; `max_depth` collapses deeper
/// containers to a `{…}` / `[…]` summary with their item count, and `max_rows`
/// truncates the walk with a `+N more` line. Keys are muted, strings plain,
/// numbers and booleans mono, `null` faint.
pub fn json_viewer(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let (value, parse_error): (Value, Option<String>) = match p.get("value") {
        Some(Value::String(raw)) => match serde_json::from_str(raw) {
            Ok(v) => (v, None),
            Err(e) => (Value::Null, Some(e.to_string())),
        },
        Some(v) => (v.clone(), None),
        None => (Value::Null, None),
    };
    let max_depth = int_prop(p, "max_depth", 6).clamp(1, 32) as usize;
    let max_rows = int_prop(p, "max_rows", 200).clamp(1, 2000) as usize;

    let mut rows = Vec::new();
    walk_json(&value, "", 0, max_depth, &mut rows);
    let total = rows.len();
    let shown = total.min(max_rows);

    let mut kids = Vec::new();
    if let Some(err) = parse_error {
        kids.push(text(
            nid(&id, "err"),
            format!("Invalid JSON: {err}"),
            t.caption,
            t.danger,
            true,
        ));
    }
    for (i, (depth, key, text_value, tone)) in rows.into_iter().take(shown).enumerate() {
        let rid = nid(&id, &format!("r{i}"));
        let mut line = Vec::new();
        if !key.is_empty() {
            line.push(crate::kit::compose::mono(
                nid(&rid, "k"),
                key,
                t.caption,
                t.text_3,
                false,
            ));
        }
        line.push(crate::kit::compose::mono(
            nid(&rid, "v"),
            text_value,
            t.caption,
            match tone {
                JsonTone::Plain => t.text_1,
                JsonTone::Number => t.text_2,
                JsonTone::Null => t.text_4,
                JsonTone::Summary => t.text_4,
            },
            false,
        ));
        let mut row = row_fill(nid(&rid, "in"), line, 4.0, Align::Start);
        row.padding = Insets {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: (depth as f32) * 12.0,
        };
        kids.push(row);
    }
    if total > shown {
        kids.push(text(
            nid(&id, "more"),
            format!("+{} more", total - shown),
            t.caption,
            t.text_4,
            false,
        ));
    }
    if kids.is_empty() {
        kids.push(text(nid(&id, "empty"), "null", t.caption, t.text_4, false));
    }

    let mut n = col(id, kids, 2.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

#[derive(Clone, Copy, PartialEq)]
enum JsonTone {
    Plain,
    Number,
    Null,
    Summary,
}

type JsonRow = (usize, String, String, JsonTone);

fn walk_json(v: &Value, key: &str, depth: usize, max_depth: usize, out: &mut Vec<JsonRow>) {
    match v {
        Value::Object(map) => {
            if depth >= max_depth {
                out.push((
                    depth,
                    key.to_string(),
                    format!("{{…}} {} keys", map.len()),
                    JsonTone::Summary,
                ));
                return;
            }
            out.push((depth, key.to_string(), "{".to_string(), JsonTone::Summary));
            for (k, child) in map {
                walk_json(child, &format!("{k}:"), depth + 1, max_depth, out);
            }
            out.push((depth, String::new(), "}".to_string(), JsonTone::Summary));
        }
        Value::Array(items) => {
            if depth >= max_depth {
                out.push((
                    depth,
                    key.to_string(),
                    format!("[…] {} items", items.len()),
                    JsonTone::Summary,
                ));
                return;
            }
            out.push((depth, key.to_string(), "[".to_string(), JsonTone::Summary));
            for (i, child) in items.iter().enumerate() {
                walk_json(child, &format!("{i}:"), depth + 1, max_depth, out);
            }
            out.push((depth, String::new(), "]".to_string(), JsonTone::Summary));
        }
        Value::String(sv) => {
            let mut q = String::with_capacity(sv.len() + 2);
            q.push('"');
            q.push_str(sv);
            q.push('"');
            out.push((depth, key.to_string(), q, JsonTone::Plain));
        }
        Value::Number(nv) => out.push((depth, key.to_string(), nv.to_string(), JsonTone::Number)),
        Value::Bool(bv) => out.push((depth, key.to_string(), bv.to_string(), JsonTone::Number)),
        Value::Null => out.push((depth, key.to_string(), "null".to_string(), JsonTone::Null)),
    }
}

/// `comment` — an author stamp, a mono time and a body with a reply gutter.
///
/// `reactions` is a list of `{ emoji, count }` rendered as chips; `replies`
/// nests further rows under a 2px rail. Author is text-1, time and counts are
/// mono, nothing is an avatar.
pub fn comment(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    Ok(KitOutput::new(comment_body(&id, p, t)))
}

fn comment_body(id: &str, p: &Props, t: &Tokens) -> Node {
    let mut head = vec![
        text(
            nid(id, "au"),
            p.str("author").unwrap_or("Anonymous"),
            t.label,
            t.text_1,
            false,
        ),
        spacer(nid(id, "sp")),
        crate::kit::compose::mono(
            nid(id, "tm"),
            p.str("time").unwrap_or("").to_string(),
            t.caption - 1.0,
            t.text_4,
            false,
        ),
    ];
    if p.bool_or("edited", false) {
        head.push(crate::kit::compose::mono(
            nid(id, "ed"),
            "edited".to_string(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    let mut kids = vec![row_fill(nid(id, "head"), head, 6.0, Align::Center)];
    if let Some(txt) = p.str("text").or_else(|| p.str("body")) {
        kids.push(text(nid(id, "t"), txt, t.body, t.text_2, true));
    }

    let reactions = p.array("reactions");
    if !reactions.is_empty() {
        let mut chips = Vec::new();
        for (i, r) in reactions.iter().enumerate() {
            let emoji = r.get("emoji").and_then(Value::as_str).unwrap_or("+");
            let count = r.get("count").and_then(Value::as_u64).unwrap_or(1);
            chips.push(chip(
                &nid(id, &format!("rx{i}")),
                &format!("{emoji} {count}"),
                Tone::Neutral,
                t,
                true,
            ));
        }
        kids.push(row(nid(id, "rx"), chips, 6.0, Align::Center));
    }

    let replies = p.array("replies");
    if !replies.is_empty() {
        let rid = nid(id, "rail");
        let mut nested = Vec::new();
        for (i, r) in replies.iter().enumerate() {
            let cp = Props::new(r);
            nested.push(comment_body(&nid(&rid, &format!("c{i}")), &cp, t));
        }
        let interior = col(nid(&rid, "kids"), nested, 10.0, Align::Stretch);
        let mut rail = Node::new(
            nid(&rid, "line"),
            NodeKind::Surface {
                style: BoxStyle::flat(t.border),
                interactive: false,
                child: None,
            },
        );
        rail.width = SizeSpec::Px(2.0);
        kids.push(row_fill(
            nid(id, "nest"),
            vec![rail, interior],
            8.0,
            Align::Stretch,
        ));
    }

    let mut n = col(id.to_string(), kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    n
}

/// `markdown_view` — a structural Markdown reader, not an HTML renderer.
///
/// Supported blocks: ATX headings (`#`…`######`), fenced code (mono plate),
/// blockquotes (`>`), bullet and ordered lists, horizontal rules and
/// paragraphs. `max_lines` caps the source. Nothing is interpreted as HTML:
/// the input is text, and the output is nodes.
pub fn markdown_view(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let source = p
        .str("source")
        .or_else(|| p.str("text"))
        .or_else(|| p.str("body"))
        .unwrap_or("");
    let max_lines = int_prop(p, "max_lines", 500).clamp(1, 5000) as usize;

    let mut kids: Vec<Node> = Vec::new();
    let mut fence: Option<Vec<String>> = None;
    let mut list_run = 0usize;
    let mut para: Vec<String> = Vec::new();
    let mut block = 0usize;

    let flush_para = |para: &mut Vec<String>, kids: &mut Vec<Node>, block: &mut usize| {
        if para.is_empty() {
            return;
        }
        let joined = para.join(" ");
        let bid = nid(&id, &format!("b{block}"));
        *block += 1;
        kids.push(text(bid, joined, t.body, t.text_2, true));
        para.clear();
    };

    for line in source.lines().take(max_lines) {
        let trimmed = line.trim_end();

        if let Some(buf) = fence.as_mut() {
            if trimmed.trim_start().starts_with("```") {
                let bid = nid(&id, &format!("b{block}"));
                block += 1;
                let mut plate = col(
                    nid(&bid, "p"),
                    buf.iter()
                        .enumerate()
                        .map(|(i, l)| {
                            crate::kit::compose::mono(
                                nid(&bid, &format!("l{i}")),
                                l.clone(),
                                t.caption,
                                t.text_2,
                                false,
                            )
                        })
                        .collect(),
                    2.0,
                    Align::Stretch,
                );
                plate.padding = Insets::all(8.0);
                set_style(
                    &mut plate,
                    Some(BoxStyle {
                        bg: Some(t.surface_1),
                        radius: [t.radius_control; 4],
                        ..BoxStyle::default()
                    }),
                );
                kids.push(plate);
                fence = None;
            } else {
                buf.push(trimmed.to_string());
            }
            continue;
        }

        if trimmed.trim_start().starts_with("```") {
            flush_para(&mut para, &mut kids, &mut block);
            list_run = 0;
            fence = Some(Vec::new());
            continue;
        }
        if trimmed.trim().is_empty() {
            flush_para(&mut para, &mut kids, &mut block);
            list_run = 0;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("> ") {
            flush_para(&mut para, &mut kids, &mut block);
            list_run = 0;
            let bid = nid(&id, &format!("b{block}"));
            block += 1;
            let mut plate = col(
                nid(&bid, "p"),
                vec![text(nid(&bid, "t"), rest, t.body, t.text_3, true)],
                0.0,
                Align::Stretch,
            );
            plate.padding = Insets {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 10.0,
            };
            set_style(
                &mut plate,
                Some(BoxStyle {
                    border: Some(t.border_strong),
                    border_width: 2.0,
                    radius: [1.0; 4],
                    ..BoxStyle::default()
                }),
            );
            kids.push(plate);
            continue;
        }
        if trimmed.trim() == "---" || trimmed.trim() == "***" {
            flush_para(&mut para, &mut kids, &mut block);
            list_run = 0;
            kids.push(crate::kit::compose::hairline(
                &nid(&id, &format!("hr{block}")),
                t.border,
            ));
            block += 1;
            continue;
        }
        if let Some((level, rest)) = heading(trimmed) {
            flush_para(&mut para, &mut kids, &mut block);
            list_run = 0;
            let bid = nid(&id, &format!("b{block}"));
            block += 1;
            let size = match level {
                1 => t.heading,
                2 => t.title,
                3 => t.title,
                _ => t.body,
            };
            kids.push(text(bid, rest, size, t.text_1, true));
            continue;
        }
        if let Some(rest) = trimmed
            .trim_start()
            .strip_prefix("- ")
            .or_else(|| trimmed.trim_start().strip_prefix("* "))
        {
            flush_para(&mut para, &mut kids, &mut block);
            let bid = nid(&id, &format!("b{block}"));
            block += 1;
            kids.push(row_fill(
                nid(&bid, "r"),
                vec![
                    crate::kit::compose::icon(nid(&bid, "d"), "dot", 6.0, t.text_4),
                    text(nid(&bid, "t"), rest, t.body, t.text_2, true),
                ],
                8.0,
                Align::Start,
            ));
            continue;
        }
        if let Some(rest) = ordered_item(trimmed) {
            flush_para(&mut para, &mut kids, &mut block);
            let bid = nid(&id, &format!("b{block}"));
            block += 1;
            list_run += 1;
            kids.push(row_fill(
                nid(&bid, "r"),
                vec![
                    crate::kit::compose::mono(
                        nid(&bid, "n"),
                        format!("{list_run}."),
                        t.caption,
                        t.text_4,
                        false,
                    ),
                    text(nid(&bid, "t"), rest, t.body, t.text_2, true),
                ],
                8.0,
                Align::Start,
            ));
            continue;
        }
        para.push(trimmed.trim().to_string());
    }
    flush_para(&mut para, &mut kids, &mut block);
    if fence.is_some() {
        // Unclosed fence: still show the code rather than dropping it.
        if let Some(buf) = fence {
            kids.push(text(
                nid(&id, "unclosed"),
                buf.join("\n"),
                t.caption,
                t.text_2,
                true,
            ));
        }
    }
    if kids.is_empty() {
        kids.push(text(nid(&id, "empty"), "", t.caption, t.text_4, false));
    }

    let mut n = col(id, kids, 10.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = line[hashes..].strip_prefix(' ')?;
    Some((hashes, rest.trim()))
}

fn ordered_item(line: &str) -> Option<&str> {
    let s = line.trim_start();
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    s[digits..].strip_prefix(". ").map(str::trim)
}

/// `suggestion_chips` — the follow-up prompts under a transcript.
///
/// `suggestions` accepts strings or `{ label, icon? }`; each chip reports an
/// indexed `click` handle. `max` caps the row, `wrap` (default) uses the
/// wrapping grid, otherwise a single horizontal row.
pub fn suggestion_chips(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 6).clamp(1, 32) as usize;
    let wrap = p.bool_or("wrap", true);
    let mut chips = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("suggestions").iter().take(max).enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let cid = nid(&id, &format!("s{src}"));
        let mut line = Vec::new();
        if let Some(icon) = item.get("icon").and_then(Value::as_str) {
            line.push(crate::kit::compose::icon(
                nid(&cid, "i"),
                icon,
                11.0,
                t.text_3,
            ));
        }
        line.push(text(nid(&cid, "t"), label, t.caption, t.text_2, false));
        let mut plate = row_fill(nid(&cid, "p"), line, 6.0, Align::Center);
        plate.padding = Insets::xy(10.0, 4.0);
        plate.min_height = 28.0;
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: Some(t.surface_0),
                border: Some(t.border),
                border_width: 1.0,
                radius: [999.0; 4],
                ..BoxStyle::default()
            }),
        );
        let mut btn = pressable(cid.clone(), plate, false);
        btn.min_height = t.control_h();
        chips.push(btn);
        handles.push(KitHandle::indexed(cid, KitEvent::Click, src));
    }
    if chips.is_empty() {
        chips.push(text(nid(&id, "empty"), "", t.caption, t.text_4, false));
    }
    let n = if wrap {
        let mut g = Node::new(
            id,
            NodeKind::Grid {
                columns: 0,
                min_col_width: p.f32_or("min_col_width", 120.0).max(24.0),
                gap: 6.0,
                style: None,
                children: chips,
            },
        );
        g.width = SizeSpec::Fill(1.0);
        g
    } else {
        row_fill(id, chips, 6.0, Align::Center)
    };
    Ok(KitOutput::with_handles(n, handles))
}

/// `citation_inspector` — one source, opened or dismissed from its own plate.
///
/// Shows the bracket index, title, mono domain and a snippet with an `open`
/// click and `close` dismiss handles. `more` adds a `+n` stamp for the other
/// sources in the same answer.
pub fn citation_inspector(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let index = int_prop(p, "index", 1).clamp(1, 99);
    let more = int_prop(p, "more", 0).max(0);

    let mut kids = Vec::new();
    let mut head = vec![
        crate::kit::compose::mono(
            nid(&id, "ix"),
            format!("[{index}]"),
            t.caption - 1.0,
            t.text_4,
            false,
        ),
        text(
            nid(&id, "title"),
            p.str("title")
                .or_else(|| p.str("label"))
                .unwrap_or("Source"),
            t.label,
            t.text_1,
            false,
        ),
        spacer(nid(&id, "sp")),
    ];
    if more > 0 {
        head.push(crate::kit::compose::mono(
            nid(&id, "more"),
            format!("+{more}"),
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    let close_id = nid(&id, "close");
    head.push(icon_button(close_id.clone(), "close", 11.0, t.text_3, t));
    kids.push(row_fill(nid(&id, "head"), head, 6.0, Align::Center));

    if let Some(domain) = p.str("domain").filter(|s| !s.is_empty()) {
        kids.push(crate::kit::compose::mono(
            nid(&id, "dom"),
            domain.to_string(),
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    if let Some(snippet) = p.str("snippet").or_else(|| p.str("text")) {
        kids.push(text(nid(&id, "sn"), snippet, t.caption, t.text_2, true));
    }
    let open_id = nid(&id, "open");
    kids.push(text_action(open_id.clone(), "Open", t.text_1, t));

    let mut plate = col(id.clone(), kids, 6.0, Align::Stretch);
    plate.padding = Insets::all(10.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(
        plate,
        vec![
            KitHandle::new(open_id, KitEvent::Click),
            KitHandle::new(close_id, KitEvent::Dismiss),
        ],
    ))
}

/// `agent_trace`: the steps of a run as a status ledger.
///
/// `steps` accepts strings or `{ title, status?, detail?, ms? }` where
/// `status` is `done`/`active`/`pending`/`error`. The LED carries the status
/// (never the title), `ms` renders as a mono duration, and `max` keeps the
/// whole trace under a `+n more` line.
pub fn agent_trace(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 20).clamp(1, 200) as usize;
    let all = p.array("steps");
    let shown = all.len().min(max);

    let mut kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "title"), title, t.label, t.text_1, false));
    }
    for (i, item) in all.iter().take(shown).enumerate() {
        let (title, status, detail, ms) = match item {
            Value::String(v) => (v.as_str(), "done", None, None),
            Value::Object(_) => (
                item.get("title").and_then(Value::as_str).unwrap_or(""),
                item.get("status").and_then(Value::as_str).unwrap_or("done"),
                item.get("detail").and_then(Value::as_str),
                item.get("ms").and_then(Value::as_u64),
            ),
            _ => ("", "pending", None, None),
        };
        if title.is_empty() {
            continue;
        }
        let tone = match status {
            "active" => Tone::Info,
            "error" => Tone::Danger,
            "pending" => Tone::Neutral,
            _ => Tone::Ok,
        };
        let rid = nid(&id, &format!("s{i}"));
        let dot = Node::new(
            nid(&rid, "dot"),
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
        let mut dot = dot;
        dot.width = SizeSpec::Px(7.0);
        dot.height = SizeSpec::Px(7.0);

        let mut head = vec![text(
            nid(&rid, "t"),
            title,
            t.label,
            if status == "pending" {
                t.text_3
            } else {
                t.text_1
            },
            false,
        )];
        if let Some(ms) = ms {
            head.push(spacer(nid(&rid, "sp")));
            head.push(crate::kit::compose::mono(
                nid(&rid, "ms"),
                format_ms(ms),
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        let mut copy = vec![row_fill(nid(&rid, "h"), head, 8.0, Align::Center)];
        if let Some(detail) = detail {
            copy.push(text(nid(&rid, "d"), detail, t.caption, t.text_3, true));
        }
        kids.push(row_fill(
            nid(&rid, "in"),
            vec![dot, col(nid(&rid, "c"), copy, 3.0, Align::Stretch)],
            8.0,
            Align::Start,
        ));
    }
    if all.len() > shown {
        kids.push(text(
            nid(&id, "more"),
            format!("+{} more", all.len() - shown),
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

fn format_ms(ms: u64) -> String {
    if ms >= 1000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        format!("{ms}ms")
    }
}

/// `budget_meter`: spend against a limit, with the limit always visible.
///
/// `spent`/`limit` are f64; the fraction clamps to 0..=1 for the meter while
/// the mono stamp keeps the true numbers. Over budget turns the meter and
/// stamp to the danger tone and `warn_at` (default 0.8) tints it earlier.
pub fn budget_meter(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let spent = num_prop(p, "spent", 0.0).max(0.0);
    let limit = num_prop(p, "limit", 1.0).max(0.000_001);
    let warn_at = num_prop(p, "warn_at", 0.8).clamp(0.0, 1.0);
    let unit = p.str("unit").unwrap_or("");
    let frac = spent / limit;
    let tone = if frac > 1.0 {
        Tone::Danger
    } else if frac >= warn_at {
        Tone::Warn
    } else {
        Tone::Ok
    };

    let money = |v: f64| -> String {
        if unit.is_empty() {
            format!("{v:.2}")
        } else if unit
            .chars()
            .next()
            .is_some_and(|c| !c.is_ascii_alphanumeric())
        {
            format!("{unit}{v:.2}")
        } else {
            format!("{v:.2} {unit}")
        }
    };

    let mut meter = Node::new(
        nid(&id, "bar"),
        NodeKind::Progress(ProgressData {
            value: frac.clamp(0.0, 1.0) as f32,
            variant: ProgressVariant::Linear,
            tone,
            label: None,
            indeterminate: false,
        }),
    );
    meter.width = SizeSpec::Fill(1.0);
    meter.height = SizeSpec::Px(6.0);

    let head = row_fill(
        nid(&id, "head"),
        vec![
            text(
                nid(&id, "lab"),
                p.str("label").unwrap_or("Budget"),
                t.label,
                t.text_2,
                false,
            ),
            spacer(nid(&id, "sp")),
            crate::kit::compose::mono(
                nid(&id, "v"),
                format!("{} / {}", money(spent), money(limit)),
                t.caption,
                if tone == Tone::Danger {
                    t.danger
                } else {
                    t.text_3
                },
                false,
            ),
        ],
        8.0,
        Align::Center,
    );
    let mut n = col(id, vec![head, meter], 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

fn num_prop(p: &Props, key: &str, default: f64) -> f64 {
    p.get(key)
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        })
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

/// `model_picker`: one model at a time, with its context size in mono.
///
/// `models` accepts strings or `{ label, provider?, context?, disabled? }`.
/// `selected` marks exactly one row with a filled radio; every enabled row
/// reports an indexed `select` handle. `max` caps the list.
pub fn model_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let selected = p.str("selected").unwrap_or("");
    let max = int_prop(p, "max", 12).clamp(1, 64) as usize;

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }
    for (src, item) in p.array("models").iter().take(max).enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let disabled = item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let chosen = label == selected;
        let rid = nid(&id, &format!("m{src}"));

        let dot = Node::new(
            nid(&rid, "dot"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    border: Some(if chosen { t.ink_bg } else { t.border_strong }),
                    border_width: 1.5,
                    radius: [999.0; 4],
                    ..BoxStyle::default()
                }),
                children: if chosen {
                    vec![{
                        let mut inner = Node::new(
                            nid(&rid, "in_dot"),
                            NodeKind::Surface {
                                style: BoxStyle::flat(t.ink_bg),
                                interactive: false,
                                child: None,
                            },
                        );
                        inner.width = SizeSpec::Px(6.0);
                        inner.height = SizeSpec::Px(6.0);
                        inner
                    }]
                } else {
                    vec![]
                },
            },
        );
        let mut dot = dot;
        dot.width = SizeSpec::Px(14.0);
        dot.height = SizeSpec::Px(14.0);

        let mut line = vec![
            dot,
            text(
                nid(&rid, "t"),
                label,
                t.label,
                if disabled { t.text_4 } else { t.text_1 },
                false,
            ),
        ];
        if let Some(provider) = item.get("provider").and_then(Value::as_str) {
            line.push(crate::kit::compose::mono(
                nid(&rid, "p"),
                provider.to_string(),
                t.caption - 2.0,
                t.text_4,
                false,
            ));
        }
        line.push(spacer(nid(&rid, "sp")));
        if let Some(ctx) = item.get("context").and_then(Value::as_u64) {
            line.push(crate::kit::compose::mono(
                nid(&rid, "c"),
                format!("{ctx}k"),
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        let mut row = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
        row.height = SizeSpec::Px(t.control_h());
        row.padding = Insets::xy(6.0, 0.0);
        if chosen {
            set_style(
                &mut row,
                Some(BoxStyle {
                    bg: Some(t.surface_1),
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
            );
        }
        if disabled {
            kids.push(row);
        } else {
            let mut btn = pressable(rid.clone(), row, false);
            btn.min_height = t.control_h();
            kids.push(btn);
            handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
        }
    }
    let mut n = col(id, kids, 4.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `token_usage`: prompt and completion counts against the context window.
///
/// `prompt` + `completion` are token counts, `context` the window size. The
/// bar shows used/window (clamped), the mono stamp the exact numbers, and
/// `cost` optionally appends a price stamp.
pub fn token_usage(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let prompt = int_prop(p, "prompt", 0).max(0) as f64;
    let completion = int_prop(p, "completion", 0).max(0) as f64;
    let context = int_prop(p, "context", 128_000).max(1) as f64;
    let total = prompt + completion;
    let frac = (total / context).clamp(0.0, 1.0) as f32;
    let tone = if frac > 0.9 {
        Tone::Danger
    } else if frac > 0.7 {
        Tone::Warn
    } else {
        Tone::Neutral
    };

    let mut bar = Node::new(
        nid(&id, "bar"),
        NodeKind::Progress(ProgressData {
            value: frac,
            variant: ProgressVariant::Linear,
            tone,
            label: None,
            indeterminate: false,
        }),
    );
    bar.width = SizeSpec::Fill(1.0);
    bar.height = SizeSpec::Px(4.0);

    let mut head = vec![
        crate::kit::compose::mono(
            nid(&id, "in"),
            format!("{} in", prompt as u64),
            t.caption - 1.0,
            t.text_3,
            false,
        ),
        crate::kit::compose::mono(
            nid(&id, "out"),
            format!("{} out", completion as u64),
            t.caption - 1.0,
            t.text_3,
            false,
        ),
        spacer(nid(&id, "sp")),
        crate::kit::compose::mono(
            nid(&id, "pct"),
            format!("{:.0}%", frac * 100.0),
            t.caption - 1.0,
            t.text_4,
            false,
        ),
    ];
    if let Some(cost) = p.str("cost").filter(|s| !s.is_empty()) {
        head.push(crate::kit::compose::mono(
            nid(&id, "cost"),
            cost.to_string(),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let head = row_fill(nid(&id, "head"), head, 8.0, Align::Center);
    let mut n = col(id, vec![head, bar], 4.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `approval_card`: the two-button plate a risky action must pass through.
///
/// `args` lines render in a mono plate (truncated to `max_args`), the title
/// and summary above them, and the actions below: approve reports `click` on
/// `ok`, reject reports `dismiss` on `no`. `danger` tints the approve plate
/// with the danger tone; `disabled` removes both handles.
pub fn approval_card(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let danger = p.bool_or("danger", false);
    let disabled = p.bool_or("disabled", false);
    let max_args = int_prop(p, "max_args", 6).clamp(1, 50) as usize;

    let mut kids = Vec::new();
    let mut head = vec![text(
        nid(&id, "title"),
        p.str("title").unwrap_or("Approve action?"),
        t.label,
        t.text_1,
        true,
    )];
    if let Some(tool) = p.str("tool").filter(|s| !s.is_empty()) {
        head.push(spacer(nid(&id, "sp")));
        head.push(crate::kit::compose::mono(
            nid(&id, "tool"),
            tool.to_string(),
            t.caption - 1.0,
            t.text_4,
            true,
        ));
    }
    kids.push(row_fill(nid(&id, "head"), head, 6.0, Align::Center));
    if let Some(summary) = p.str("summary").or_else(|| p.str("text")) {
        kids.push(text(nid(&id, "sum"), summary, t.caption, t.text_2, true));
    }

    let args = p.array("args");
    if !args.is_empty() {
        let mut lines = Vec::new();
        for (i, a) in args.iter().take(max_args).enumerate() {
            let line = match a {
                Value::String(v) => v.clone(),
                Value::Object(_) => {
                    let k = a.get("key").and_then(Value::as_str).unwrap_or("");
                    let v = a.get("value").and_then(Value::as_str).unwrap_or("");
                    if k.is_empty() {
                        v.to_string()
                    } else {
                        format!("{k}: {v}")
                    }
                }
                other => other.to_string(),
            };
            lines.push(crate::kit::compose::mono(
                nid(&id, &format!("a{i}")),
                line,
                t.caption - 1.0,
                t.text_2,
                false,
            ));
        }
        if args.len() > max_args {
            lines.push(crate::kit::compose::mono(
                nid(&id, "a_more"),
                format!("+{} more", args.len() - max_args),
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        let mut plate = col(nid(&id, "args"), lines, 2.0, Align::Stretch);
        plate.padding = Insets::all(8.0);
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: Some(t.surface_1),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
        kids.push(plate);
    }

    let no = nid(&id, "no");
    let mut reject = pressable(
        no.clone(),
        text(
            nid(&no, "t"),
            p.str("reject_label").unwrap_or("Reject"),
            t.label,
            t.text_3,
            false,
        ),
        false,
    );
    reject.min_height = t.control_h();

    let ok = nid(&id, "ok");
    let mut plate = Node::new(
        nid(&ok, "p"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(if danger { t.danger } else { t.ink_bg }),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: vec![text(
                nid(&ok, "t"),
                p.str("approve_label").unwrap_or("Approve"),
                t.label,
                t.ink_fg,
                false,
            )],
        },
    );
    plate.min_height = t.control_h();
    plate.padding = Insets::xy(14.0, 0.0);
    let mut approve = pressable(ok.clone(), plate, false);
    approve.min_height = t.control_h();
    kids.push(row_fill(
        nid(&id, "acts"),
        vec![reject, approve],
        10.0,
        Align::End,
    ));

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.padding = Insets::all(10.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_card; 4],
            ..BoxStyle::default()
        }),
    );
    let handles = if disabled {
        Vec::new()
    } else {
        vec![
            KitHandle::new(ok, KitEvent::Click),
            KitHandle::new(no, KitEvent::Dismiss),
        ]
    };
    Ok(KitOutput::with_handles(n, handles))
}

/// `prompt_library`: saved prompts as selectable rows.
///
/// `prompts` accepts strings or `{ title, body?, tag? }`; `query` filters on
/// title and body (case-insensitive), `max` caps rows. Rows report `select`
/// indexed by source position, and the count in the header is post-filter.
pub fn prompt_library(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let query = p.str("query").unwrap_or("").to_lowercase();
    let max = int_prop(p, "max", 20).clamp(1, 200) as usize;

    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("prompts").iter().enumerate() {
        let (title, body, tag) = match item {
            Value::String(v) => (v.as_str(), None, None),
            Value::Object(_) => (
                item.get("title").and_then(Value::as_str).unwrap_or(""),
                item.get("body").and_then(Value::as_str),
                item.get("tag").and_then(Value::as_str),
            ),
            _ => ("", None, None),
        };
        if title.is_empty() {
            continue;
        }
        if !query.is_empty()
            && !title.to_lowercase().contains(&query)
            && !body.unwrap_or("").to_lowercase().contains(&query)
        {
            continue;
        }
        if rows.len() == max {
            break;
        }
        let rid = nid(&id, &format!("p{src}"));
        let mut line = vec![text(nid(&rid, "t"), title, t.label, t.text_1, false)];
        if let Some(tag) = tag {
            line.push(chip(&nid(&rid, "tag"), tag, Tone::Neutral, t, true));
        }
        let mut copy = vec![row_fill(nid(&rid, "h"), line, 8.0, Align::Center)];
        if let Some(body) = body {
            copy.push(text(nid(&rid, "b"), body, t.caption, t.text_3, false));
        }
        let mut plate = col(nid(&rid, "in"), copy, 2.0, Align::Stretch);
        plate.padding = Insets::xy(8.0, 6.0);
        plate.min_height = t.control_h();
        let mut btn = pressable(rid.clone(), plate, false);
        btn.min_height = t.control_h();
        rows.push(btn);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }

    let mut kids = Vec::new();
    let mut head = vec![
        text(
            nid(&id, "lab"),
            p.str("label").unwrap_or("Prompts"),
            t.label,
            t.text_2,
            false,
        ),
        spacer(nid(&id, "sp")),
        crate::kit::compose::mono(
            nid(&id, "n"),
            rows.len().to_string(),
            t.caption - 1.0,
            t.text_3,
            false,
        ),
    ];
    if p.bool_or("searchable", false) {
        let inid = nid(&id, "q");
        let mut input = Node::new(
            inid.clone(),
            NodeKind::Input {
                value: p.str("query").unwrap_or("").to_string(),
                placeholder: "Search prompts".to_string(),
                tone: Tone::Neutral,
                keyboard: KeyboardHint::Search,
                prefix_icon: Some("search".to_string()),
                clearable: false,
                error: None,
            },
        );
        input.width = SizeSpec::Fill(1.0);
        input.height = SizeSpec::Px(t.control_h());
        kids.push(input);
        handles.push(KitHandle::new(inid, KitEvent::Change));
    }
    kids.insert(0, row_fill(nid(&id, "head"), head, 6.0, Align::Center));
    if rows.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "No prompts",
            t.caption,
            t.text_4,
            false,
        ));
    } else {
        kids.push(col(nid(&id, "list"), rows, 0.0, Align::Stretch));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `key_value_editor`: editable pairs, one row per entry.
///
/// `entries` accepts `{ key, value }` objects or `"key=value"` strings. Each
/// row has two inputs (`k{i}` and `v{i}` change handles) and, with
/// `removable`, a close button (`x{i}` dismiss). `addable` appends an add plate
/// (`add` click). Row ids are source-indexed.
pub fn key_value_editor(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let removable = p.bool_or("removable", true);
    let addable = p.bool_or("addable", true);
    let max = int_prop(p, "max", 50).clamp(1, 500) as usize;

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("entries").iter().take(max).enumerate() {
        let (k, v) = match item {
            Value::String(line) => {
                let (k, v) = line.split_once('=').unwrap_or((line.as_str(), ""));
                (k.to_string(), v.to_string())
            }
            Value::Object(_) => (
                item.get("key")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                item.get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
            _ => continue,
        };
        let rid = nid(&id, &format!("r{i}"));
        let mut row_kids = vec![
            input_cell(&nid(&rid, "k"), &k, "Key", t, false),
            input_cell(&nid(&rid, "v"), &v, "Value", t, true),
        ];
        handles.push(KitHandle::new(nid(&rid, "k"), KitEvent::Change));
        handles.push(KitHandle::new(nid(&rid, "v"), KitEvent::Change));
        if removable {
            let xid = nid(&rid, "x");
            row_kids.push(icon_button(xid.clone(), "close", 11.0, t.text_3, t));
            handles.push(KitHandle::indexed(xid, KitEvent::Dismiss, i));
        }
        kids.push(row_fill(nid(&rid, "in"), row_kids, 6.0, Align::Center));
    }
    if addable {
        let aid = nid(&id, "add");
        kids.push(text_action(aid.clone(), "+ Add pair", t.text_3, t));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    if kids.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "No pairs",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn input_cell(id: &str, value: &str, placeholder: &str, t: &Tokens, mono: bool) -> Node {
    let text_widget = if mono {
        crate::kit::compose::mono(
            id.to_string(),
            value.to_string(),
            t.caption,
            t.text_1,
            false,
        )
    } else {
        text(id.to_string(), value, t.caption, t.text_1, false)
    };
    let mut plate = row_fill(nid(id, "p"), vec![text_widget], 0.0, Align::Center);
    plate.min_height = t.control_h();
    plate.padding = Insets::xy(8.0, 0.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    plate.width = SizeSpec::Fill(1.0);
    if value.is_empty() {
        let _ = placeholder;
    }
    plate
}

/// `copy_field`: a read-only value with its copy affordance attached.
///
/// The value is mono and selectable in the host; `copied` flips the button to
/// a check. Reports one `click` handle on `copy` unless disabled.
pub fn copy_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let disabled = p.bool_or("disabled", false);
    let copied = p.bool_or("copied", false);
    let value = p.str("value").unwrap_or("");

    let mut line = vec![crate::kit::compose::mono(
        nid(&id, "t"),
        value.to_string(),
        t.caption,
        t.text_2,
        false,
    )];
    line.push(spacer(nid(&id, "sp")));
    let cid = nid(&id, "copy");
    line.push(copy_button_inner(&cid, copied, t));

    let mut n = row_fill(id, line, 8.0, Align::Center);
    n.min_height = t.control_h();
    n.padding = Insets::xy(10.0, 0.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(cid, KitEvent::Click)]
    };
    Ok(KitOutput::with_handles(n, handles))
}

fn copy_button_inner(id: &str, copied: bool, t: &Tokens) -> Node {
    crate::kit::compose::icon(
        id.to_string(),
        if copied { "check" } else { "copy" },
        12.0,
        if copied { t.ok } else { t.text_3 },
    )
}

/// `coachmark`: one step of an onboarding tour, with both ways out.
///
/// `step`/`total` render as a mono counter plus a dot row, the title and body
/// above two actions: skip (`dismiss` on `skip`) and next (`click` on `next`).
/// `next_label` renames the action; a final step typically sets it to `Done`.
pub fn coachmark(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let step = int_prop(p, "step", 1).clamp(1, 99);
    let total = int_prop(p, "total", 3).clamp(step, 99);

    let mut head = vec![crate::kit::compose::mono(
        nid(&id, "n"),
        format!("{step}/{total}"),
        t.caption - 1.0,
        t.text_3,
        false,
    )];
    head.push(spacer(nid(&id, "sp")));
    for i in 0..total.min(8) {
        let mut dot = Node::new(
            nid(&id, &format!("d{i}")),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(if (i as i64) < step {
                        t.ink_bg
                    } else {
                        t.border
                    }),
                    radius: [3.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        dot.width = SizeSpec::Px(5.0);
        dot.height = SizeSpec::Px(5.0);
        head.push(dot);
    }

    let skip = nid(&id, "skip");
    let next = nid(&id, "next");
    let mut kids = vec![
        row_fill(nid(&id, "head"), head, 4.0, Align::Center),
        text(
            nid(&id, "title"),
            p.str("title").unwrap_or("Welcome"),
            t.label,
            t.text_1,
            false,
        ),
        text(
            nid(&id, "body"),
            p.str("body").or_else(|| p.str("text")).unwrap_or(""),
            t.caption,
            t.text_2,
            true,
        ),
        row_fill(
            nid(&id, "acts"),
            vec![
                {
                    let mut skip_btn = pressable(
                        skip.clone(),
                        text(nid(&skip, "t"), "Skip", t.caption, t.text_3, false),
                        false,
                    );
                    skip_btn.min_height = t.control_h();
                    skip_btn
                },
                {
                    let mut plate = Node::new(
                        nid(&next, "p"),
                        NodeKind::Stack {
                            align: StackAlign::Center,
                            gap: 0.0,
                            style: Some(BoxStyle {
                                bg: Some(t.ink_bg),
                                radius: [t.radius_control; 4],
                                ..BoxStyle::default()
                            }),
                            children: vec![text(
                                nid(&next, "t"),
                                p.str("next_label").unwrap_or("Next"),
                                t.caption,
                                t.ink_fg,
                                false,
                            )],
                        },
                    );
                    plate.min_height = t.control_h();
                    plate.padding = Insets::xy(14.0, 0.0);
                    let mut btn = pressable(next.clone(), plate, false);
                    btn.min_height = t.control_h();
                    btn
                },
            ],
            10.0,
            Align::End,
        ),
    ];
    kids.shrink_to_fit();

    let mut plate = col(id.clone(), kids, 8.0, Align::Stretch);
    plate.padding = Insets::all(12.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_card; 4],
            shadow_color: Some(t.shadow),
            shadow_blur: t.shadow_blur,
            shadow_offset_y: t.shadow_offset,
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(
        plate,
        vec![
            KitHandle::new(next, KitEvent::Click),
            KitHandle::new(skip, KitEvent::Dismiss),
        ],
    ))
}

/// `notification_center`: unread first, each row its own target.
///
/// `items` accepts `{ icon?, title, body?, time?, unread? }`. Unread rows get
/// an ink dot and the title in text-1; read rows are muted. Each row reports a
/// `select` handle, and `clearing` adds a Clear-all action (`click`).
pub fn notification_center(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 30).clamp(1, 200) as usize;
    let clearing = p.bool_or("clearing", true);

    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("items").iter().take(max).enumerate() {
        let title = item.get("title").and_then(Value::as_str).unwrap_or("");
        if title.is_empty() {
            continue;
        }
        let unread = item.get("unread").and_then(Value::as_bool).unwrap_or(false);
        let rid = nid(&id, &format!("n{src}"));
        let mut top = vec![text(
            nid(&rid, "t"),
            title,
            t.label,
            if unread { t.text_1 } else { t.text_3 },
            false,
        )];
        top.push(spacer(nid(&rid, "sp")));
        if let Some(time) = item.get("time").and_then(Value::as_str) {
            top.push(crate::kit::compose::mono(
                nid(&rid, "tm"),
                time.to_string(),
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        let mut copy = vec![row_fill(nid(&rid, "h"), top, 8.0, Align::Center)];
        if let Some(body) = item.get("body").and_then(Value::as_str) {
            copy.push(text(nid(&rid, "b"), body, t.caption, t.text_3, false));
        }
        let mut lead = Vec::new();
        if unread {
            let mut dot = Node::new(
                nid(&rid, "dot"),
                NodeKind::Surface {
                    style: BoxStyle::flat(t.ink_bg),
                    interactive: false,
                    child: None,
                },
            );
            dot.width = SizeSpec::Px(6.0);
            dot.height = SizeSpec::Px(6.0);
            lead.push(dot);
        }
        if let Some(icon) = item.get("icon").and_then(Value::as_str) {
            lead.push(crate::kit::compose::icon(
                nid(&rid, "i"),
                icon,
                13.0,
                t.text_3,
            ));
        }
        lead.push(col(nid(&rid, "c"), copy, 2.0, Align::Stretch));
        let mut row = row_fill(nid(&rid, "in"), lead, 8.0, Align::Start);
        row.padding = Insets::xy(8.0, 6.0);
        row.min_height = t.control_h();
        rows.push(row);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
        if src + 1 < p.array("items").len().min(max) {
            rows.push(crate::kit::compose::hairline(
                &nid(&id, &format!("rule{src}")),
                t.border,
            ));
        }
    }

    let mut head = vec![text(
        nid(&id, "title"),
        p.str("title").unwrap_or("Notifications"),
        t.label,
        t.text_1,
        false,
    )];
    head.push(spacer(nid(&id, "sp")));
    if clearing {
        let cid = nid(&id, "clear");
        head.push(text_action(cid.clone(), "Clear all", t.text_3, t));
        handles.push(KitHandle::new(cid, KitEvent::Click));
    }
    let mut kids = vec![row_fill(nid(&id, "head"), head, 8.0, Align::Center)];
    if rows.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "Nothing new",
            t.caption,
            t.text_4,
            false,
        ));
    } else {
        kids.extend(rows);
    }
    let mut n = col(id, kids, 4.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `settings_list`: grouped rows, one target each.
///
/// `items` accepts `{ label, description?, icon?, value?, kind?, danger? }`
/// where `kind` is `chevron` (navigates), `switch` (toggles) or `value`
/// (shows `value` in mono). Rows report `select` indexed by source position;
/// `danger` rows use the danger tone for their label and chevron.
pub fn settings_list(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 100).clamp(1, 500) as usize;
    let mut kids = Vec::new();
    let mut handles = Vec::new();

    let mut head = vec![];
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "title"), title, t.label, t.text_1, false));
    }
    if let Some(desc) = p.str("description").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "desc"), desc, t.caption, t.text_3, true));
    }
    if !head.is_empty() {
        kids.push(col(nid(&id, "head"), head, 2.0, Align::Start));
    }

    for (src, item) in p.array("items").iter().take(max).enumerate() {
        let label = item
            .get("label")
            .and_then(Value::as_str)
            .or_else(|| item.as_str())
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let danger = item.get("danger").and_then(Value::as_bool).unwrap_or(false);
        let kind = item
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("chevron");
        let rid = nid(&id, &format!("s{src}"));
        let mut line = vec![];
        if let Some(icon) = item.get("icon").and_then(Value::as_str) {
            line.push(crate::kit::compose::icon(
                nid(&rid, "i"),
                icon,
                14.0,
                if danger { t.danger } else { t.text_3 },
            ));
        }
        line.push(text(
            nid(&rid, "t"),
            label,
            t.label,
            if danger { t.danger } else { t.text_1 },
            false,
        ));
        line.push(spacer(nid(&rid, "sp")));
        match kind {
            "switch" => line.push({
                let on = item.get("on").and_then(Value::as_bool).unwrap_or(false);
                let mut sw = Node::new(
                    nid(&rid, "sw"),
                    NodeKind::Switch {
                        checked: on,
                        label: None,
                        tone: Tone::Neutral,
                    },
                );
                sw.width = SizeSpec::Px(40.0);
                sw.height = SizeSpec::Px(24.0);
                sw
            }),
            "value" => line.push(crate::kit::compose::mono(
                nid(&rid, "v"),
                item.get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                t.caption,
                t.text_3,
                false,
            )),
            _ => line.push(crate::kit::compose::icon(
                nid(&rid, "ch"),
                "chevron-right",
                13.0,
                if danger { t.danger } else { t.text_4 },
            )),
        }
        let mut row = row_fill(nid(&rid, "in"), line, 10.0, Align::Center);
        row.height = SizeSpec::Px(t.row_h());
        row.padding = Insets::xy(10.0, 0.0);
        if let Some(desc) = item.get("description").and_then(Value::as_str) {
            let top = row;
            let stacked = col(
                nid(&rid, "c"),
                vec![top, text(nid(&rid, "d"), desc, t.caption, t.text_3, true)],
                0.0,
                Align::Stretch,
            );
            kids.push(pressable(rid.clone(), stacked, false));
        } else {
            kids.push(pressable(rid.clone(), row, false));
        }
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }

    let mut n = col(id, kids, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `profile_card`: identity, then the numbers that describe it.
///
/// `name`, optional `handle` (mono, `@…`), `initials` in the plate and
/// `stats` as `[{ label, value }]` pairs. `actions` adds labels that each
/// report an indexed `click`; `primary` names the one drawn as the ink plate.
pub fn profile_card(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let name = p.str("name").unwrap_or("");
    let initials = p
        .str("initials")
        .map(str::to_string)
        .unwrap_or_else(|| initials_of(name));

    let mut av = Node::new(
        nid(&id, "av"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.surface_2),
                radius: [t.radius_card; 4],
                ..BoxStyle::default()
            }),
            children: vec![text(nid(&id, "init"), initials, t.title, t.text_1, false)],
        },
    );
    av.width = SizeSpec::Px(44.0);
    av.height = SizeSpec::Px(44.0);

    let mut who = vec![text(nid(&id, "n"), name, t.label, t.text_1, false)];
    if let Some(handle) = p.str("handle").filter(|s| !s.is_empty()) {
        who.push(crate::kit::compose::mono(
            nid(&id, "h"),
            format!("@{handle}"),
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    let mut kids = vec![row_fill(
        nid(&id, "top"),
        vec![av, col(nid(&id, "who"), who, 2.0, Align::Start)],
        10.0,
        Align::Center,
    )];

    let stats = p.array("stats");
    if !stats.is_empty() {
        let mut cells = Vec::new();
        for (i, st) in stats.iter().enumerate() {
            let value = st.get("value").and_then(Value::as_str).unwrap_or("0");
            let label = st.get("label").and_then(Value::as_str).unwrap_or("");
            cells.push(col(
                nid(&id, &format!("st{i}")),
                vec![
                    crate::kit::compose::mono(
                        nid(&id, &format!("st{i}v")),
                        value.to_string(),
                        t.caption,
                        t.text_1,
                        true,
                    ),
                    text(
                        nid(&id, &format!("st{i}l")),
                        label,
                        t.caption - 2.0,
                        t.text_4,
                        false,
                    ),
                ],
                1.0,
                Align::Start,
            ));
        }
        kids.push(row_fill(nid(&id, "stats"), cells, 16.0, Align::Center));
    }

    let mut handles = Vec::new();
    let actions = p.array("actions");
    if !actions.is_empty() {
        let primary = p.str("primary").unwrap_or("");
        let mut plates = Vec::new();
        for (i, action) in actions.iter().enumerate() {
            let label = action.as_str().unwrap_or("");
            if label.is_empty() {
                continue;
            }
            let aid = nid(&id, &format!("a{i}"));
            let is_primary = label == primary;
            let mut plate = Node::new(
                nid(&aid, "p"),
                NodeKind::Stack {
                    align: StackAlign::Center,
                    gap: 0.0,
                    style: Some(BoxStyle {
                        bg: is_primary.then_some(t.ink_bg),
                        border: (!is_primary).then_some(t.border),
                        border_width: if is_primary { 0.0 } else { 1.0 },
                        radius: [t.radius_control; 4],
                        ..BoxStyle::default()
                    }),
                    children: vec![text(
                        nid(&aid, "t"),
                        label,
                        t.caption,
                        if is_primary { t.ink_fg } else { t.text_1 },
                        false,
                    )],
                },
            );
            plate.min_height = 30.0;
            plate.padding = Insets::xy(10.0, 0.0);
            plates.push(plate);
            handles.push(KitHandle::indexed(aid, KitEvent::Click, i));
        }
        kids.push(row(nid(&id, "acts"), plates, 8.0, Align::Start));
    }

    let mut n = col(id, kids, 10.0, Align::Stretch);
    n.padding = Insets::all(4.0);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn initials_of(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

/// `offline_banner`: the bar that says the network is gone and offers one way back.
///
/// `retry` renders a Retry action (`click` on `retry`), `dismiss` a close
/// button (`dismiss` on `x`), and `queued` adds a mono "n changes queued"
/// stamp so offline edits are never silently lost.
pub fn offline_banner(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let queued = int_prop(p, "queued", 0).max(0);
    let mut line = vec![
        crate::kit::compose::icon(nid(&id, "i"), "cloud-rain", 13.0, t.warn),
        text(
            nid(&id, "t"),
            p.str("text").unwrap_or("You are offline"),
            t.caption,
            t.text_1,
            false,
        ),
    ];
    if queued > 0 {
        line.push(crate::kit::compose::mono(
            nid(&id, "q"),
            format!("{queued} queued"),
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    line.push(spacer(nid(&id, "sp")));
    let mut handles = Vec::new();
    if p.bool_or("retry", true) {
        let rid = nid(&id, "retry");
        line.push(text_action(rid.clone(), "Retry", t.text_1, t));
        handles.push(KitHandle::new(rid, KitEvent::Click));
    }
    if p.bool_or("dismiss", false) {
        let xid = nid(&id, "x");
        line.push(icon_button(xid.clone(), "close", 11.0, t.text_3, t));
        handles.push(KitHandle::new(xid, KitEvent::Dismiss));
    }
    let mut n = row_fill(id, line, 8.0, Align::Center);
    n.min_height = t.control_h();
    n.padding = Insets::xy(10.0, 0.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_1),
            border: Some(t.warn),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `sync_status`: compact "where is my data" row.
///
/// `state` is `synced`, `syncing`, `pending` or `error`; `pending` counts
/// queued changes and `ago` is a relative stamp. A Sync now action appears for
/// `pending`/`error`/`synced` (not while `syncing`) and reports a `click` on
/// `sync`.
pub fn sync_status(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let state = p.str("state").unwrap_or("synced");
    let pending = int_prop(p, "pending", 0).max(0);
    let (tone, label) = match state {
        "syncing" => (Tone::Info, "Syncing…".to_string()),
        "pending" => (Tone::Warn, format!("{pending} pending")),
        "error" => (
            Tone::Danger,
            p.str("error").unwrap_or("Sync failed").to_string(),
        ),
        _ => (
            Tone::Ok,
            match p.str("ago").filter(|s| !s.is_empty()) {
                Some(ago) => format!("Synced {ago}"),
                None => "Synced".to_string(),
            },
        ),
    };
    let mut line = vec![
        crate::kit::compose::led(&nid(&id, "l"), tone, 6.0, t),
        text(nid(&id, "t"), label, t.caption, t.text_2, false),
        spacer(nid(&id, "sp")),
    ];
    let mut handles = Vec::new();
    if state != "syncing" {
        let sid = nid(&id, "sync");
        line.push(text_action(sid.clone(), "Sync now", t.text_3, t));
        handles.push(KitHandle::new(sid, KitEvent::Click));
    }
    let mut n = row_fill(id, line, 6.0, Align::Center);
    n.min_height = 24.0;
    Ok(KitOutput::with_handles(n, handles))
}

/// `page_header`: the one masthead per screen.
///
/// `overline` is the mono path, `title` the display line, `subtitle` the
/// supporting sentence. `actions` accepts strings or `{ label, primary?,
/// disabled? }` and each enabled action reports an indexed `click`
/// (`primary` actions are the ink plate). `rule` draws a hairline under it.
pub fn page_header(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    let mut handles = Vec::new();

    if let Some(overline) = p.str("overline").filter(|s| !s.is_empty()) {
        kids.push(crate::kit::compose::mono(
            nid(&id, "ov"),
            overline.to_string(),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "title"), title, t.heading, t.text_1, true));
    }
    if let Some(sub) = p.str("subtitle").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "sub"), sub, t.body, t.text_3, true));
    }

    let actions = p.array("actions");
    if !actions.is_empty() {
        let mut plates = Vec::new();
        for (i, a) in actions.iter().enumerate() {
            let label = a
                .as_str()
                .or_else(|| a.get("label").and_then(Value::as_str))
                .unwrap_or("");
            if label.is_empty() {
                continue;
            }
            let primary = a.get("primary").and_then(Value::as_bool).unwrap_or(false);
            let disabled = a.get("disabled").and_then(Value::as_bool).unwrap_or(false);
            let aid = nid(&id, &format!("a{i}"));
            let mut plate = Node::new(
                nid(&aid, "p"),
                NodeKind::Stack {
                    align: StackAlign::Center,
                    gap: 0.0,
                    style: Some(BoxStyle {
                        bg: primary.then_some(t.ink_bg),
                        border: (!primary).then_some(t.border),
                        border_width: if primary { 0.0 } else { 1.0 },
                        radius: [t.radius_control; 4],
                        ..BoxStyle::default()
                    }),
                    children: vec![text(
                        nid(&aid, "t"),
                        label,
                        t.caption,
                        if disabled {
                            t.text_4
                        } else if primary {
                            t.ink_fg
                        } else {
                            t.text_1
                        },
                        false,
                    )],
                },
            );
            plate.min_height = 30.0;
            plate.padding = Insets::xy(12.0, 0.0);
            plates.push(plate);
            if !disabled {
                handles.push(KitHandle::indexed(aid, KitEvent::Click, i));
            }
        }
        kids.push(row(nid(&id, "acts"), plates, 8.0, Align::Start));
    }
    if p.bool_or("rule", false) {
        kids.push(crate::kit::compose::hairline(&nid(&id, "rule"), t.border));
    }

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `data_grid_toolbar`: everything above a table, in one row.
///
/// Search (`in` change), filter chips (`f{i}` select), sort (`sort` click),
/// density (`density` click) and columns (`columns` click). `query`,
/// `filters` (`[{ label, on? }]`) and `density` (`compact`/`default`/
/// `comfortable`) are host-owned.
pub fn data_grid_toolbar(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut handles = Vec::new();

    let inid = nid(&id, "in");
    let mut input = Node::new(
        inid.clone(),
        NodeKind::Input {
            value: p.str("query").unwrap_or("").to_string(),
            placeholder: p.str("placeholder").unwrap_or("Filter rows").to_string(),
            tone: Tone::Neutral,
            keyboard: KeyboardHint::Search,
            prefix_icon: Some("search".to_string()),
            clearable: true,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    handles.push(KitHandle::new(inid, KitEvent::Change));

    let sort = nid(&id, "sort");
    let columns = nid(&id, "columns");
    let density_id = nid(&id, "density");
    let controls = row(
        nid(&id, "ctl"),
        vec![
            icon_button(sort.clone(), "arrow-down", 13.0, t.text_3, t),
            icon_button(columns.clone(), "layout", 13.0, t.text_3, t),
            icon_button(density_id.clone(), "menu", 13.0, t.text_3, t),
        ],
        4.0,
        Align::Center,
    );
    handles.push(KitHandle::new(sort, KitEvent::Click));
    handles.push(KitHandle::new(columns, KitEvent::Click));
    handles.push(KitHandle::new(density_id, KitEvent::Click));
    let row_top = row_fill(nid(&id, "top"), vec![input, controls], 8.0, Align::Center);

    let mut chips = Vec::new();
    for (i, f) in p.array("filters").iter().enumerate() {
        let label = f
            .as_str()
            .or_else(|| f.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let on = f.get("on").and_then(Value::as_bool).unwrap_or(false);
        let fid = nid(&id, &format!("f{i}"));
        let mut plate = row_fill(
            nid(&fid, "p"),
            vec![text(
                nid(&fid, "t"),
                label,
                t.caption,
                if on { t.ink_fg } else { t.text_2 },
                false,
            )],
            0.0,
            Align::Center,
        );
        plate.padding = Insets::xy(8.0, 3.0);
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: Some(if on { t.ink_bg } else { t.surface_0 }),
                border: Some(if on { t.ink_bg } else { t.border }),
                border_width: 1.0,
                radius: [999.0; 4],
                ..BoxStyle::default()
            }),
        );
        chips.push(plate);
        handles.push(KitHandle::indexed(fid, KitEvent::Select, i));
    }
    let mut kids = vec![row_top];
    if !chips.is_empty() {
        kids.push(row(nid(&id, "chips"), chips, 6.0, Align::Center));
    }
    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `wizard`: one step visible, the rest counted.
///
/// `steps` accepts strings or `{ title, done? }`; `active` is the current index
/// (clamped) and only it gets a plate. `body` is the step content. The footer
/// has Back (`back` click, disabled on the first step unless `allow_first_back`)
/// and Next (`next` click, labelled `finish_label` on the last step). `totals`
/// renders a mono `n/total` stamp.
pub fn wizard(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let steps = p.array("steps");
    let total = steps.len().max(1);
    let active = int_prop(p, "active", 0).clamp(0, total as i64 - 1) as usize;
    let body = body_children(p, "body", &id, t, 10.0)?;

    let mut title = String::new();
    for (i, st) in steps.iter().enumerate() {
        if i != active {
            continue;
        }
        title = st
            .as_str()
            .or_else(|| st.get("title").and_then(Value::as_str))
            .unwrap_or("")
            .to_string();
    }

    let mut kids = Vec::new();
    let mut head = Vec::new();
    if p.bool_or("totals", true) {
        head.push(crate::kit::compose::mono(
            nid(&id, "n"),
            format!("{}/{total}", active + 1),
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    if !title.is_empty() {
        head.push(text(nid(&id, "title"), &title, t.label, t.text_1, false));
    }
    if !head.is_empty() {
        kids.push(row_fill(nid(&id, "head"), head, 8.0, Align::Center));
    }

    let mut dots = Vec::new();
    for i in 0..total.min(12) {
        let done = i < active;
        let mut bar = Node::new(
            nid(&id, &format!("d{i}")),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(if i == active {
                        t.ink_bg
                    } else if done {
                        t.text_3
                    } else {
                        t.border
                    }),
                    radius: [2.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        bar.width = SizeSpec::Fill(1.0);
        bar.height = SizeSpec::Px(3.0);
        dots.push(bar);
    }
    kids.push(row_fill(nid(&id, "dots"), dots, 4.0, Align::Center));
    kids.push(col(nid(&id, "body"), body, 10.0, Align::Stretch));

    let back_id = nid(&id, "back");
    let next_id = nid(&id, "next");
    let last = active + 1 == total;
    let mut handles = Vec::new();
    let mut footer = vec![];
    let back_enabled = active > 0 || p.bool_or("allow_first_back", false);
    let mut back = pressable(
        back_id.clone(),
        text(
            nid(&back_id, "t"),
            "Back",
            t.caption,
            if back_enabled { t.text_1 } else { t.text_4 },
            false,
        ),
        false,
    );
    back.min_height = t.control_h();
    if back_enabled {
        handles.push(KitHandle::new(back_id, KitEvent::Click));
    }
    footer.push(back);
    footer.push(spacer(nid(&id, "sp")));
    let mut plate = Node::new(
        nid(&next_id, "p"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.ink_bg),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: vec![text(
                nid(&next_id, "t"),
                if last {
                    p.str("finish_label").unwrap_or("Finish")
                } else {
                    p.str("next_label").unwrap_or("Next")
                },
                t.caption,
                t.ink_fg,
                false,
            )],
        },
    );
    plate.min_height = t.control_h();
    plate.padding = Insets::xy(14.0, 0.0);
    footer.push(plate);
    handles.push(KitHandle::new(next_id, KitEvent::Click));
    kids.push(row_fill(nid(&id, "foot"), footer, 8.0, Align::Center));

    let mut n = col(id, kids, 10.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `table_of_contents`: anchors as a mono-numbered list.
///
/// `headings` accepts strings or `{ label, level? }` (levels indent 1–3). The
/// row at `active` gets an ink rail; each row reports a `select` handle so the
/// host can scroll-spy or jump.
pub fn table_of_contents(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let active = int_prop(p, "active", -1);
    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (i, h) in p.array("headings").iter().enumerate() {
        let label = h
            .as_str()
            .or_else(|| h.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let level = h
            .get("level")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, 3) as f32;
        let rid = nid(&id, &format!("h{i}"));
        let on = i as i64 == active;
        let line = vec![
            crate::kit::compose::mono(
                nid(&rid, "n"),
                format!("{:02}", i + 1),
                t.caption - 2.0,
                t.text_4,
                false,
            ),
            text(
                nid(&rid, "t"),
                label,
                t.caption,
                if on { t.text_1 } else { t.text_3 },
                false,
            ),
        ];
        let mut row = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
        row.min_height = 24.0;
        row.padding = Insets {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 8.0 + (level - 1.0) * 12.0,
        };
        if on {
            set_style(
                &mut row,
                Some(BoxStyle {
                    border: Some(t.ink_bg),
                    border_width: 2.0,
                    radius: [1.0; 4],
                    ..BoxStyle::default()
                }),
            );
        }
        let mut btn = pressable(rid.clone(), row, false);
        btn.min_height = t.control_h().min(32.0);
        rows.push(btn);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, i));
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "No headings",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `help_panel`: keyboard shortcuts, grouped and keycapped.
///
/// `groups` accepts `{ title, items: [{ keys: ["⌘","K"], label }] }`; keys
/// render as mono keycaps and labels fill the rest of the row. `max` caps rows
/// per group. Purely declarative.
pub fn help_panel(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 50).clamp(1, 200) as usize;

    let mut kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "title"), title, t.label, t.text_1, false));
    }
    for (g, group) in p.array("groups").iter().enumerate() {
        let gid = nid(&id, &format!("g{g}"));
        if let Some(gt) = group.get("title").and_then(Value::as_str) {
            kids.push(crate::kit::compose::mono(
                nid(&gid, "t"),
                gt.to_uppercase(),
                t.caption - 2.0,
                t.text_4,
                false,
            ));
        }
        let items = group
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (i, item) in items.iter().take(max).enumerate() {
            let label = item.get("label").and_then(Value::as_str).unwrap_or("");
            if label.is_empty() {
                continue;
            }
            let keys: Vec<String> = item
                .get("keys")
                .and_then(Value::as_array)
                .map(|ks| {
                    ks.iter()
                        .filter_map(|k| k.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let mut caps = Vec::new();
            for (k, key) in keys.iter().enumerate() {
                let mut cap = Node::new(
                    nid(&gid, &format!("k{i}_{k}")),
                    NodeKind::Stack {
                        align: StackAlign::Center,
                        gap: 0.0,
                        style: Some(BoxStyle {
                            bg: Some(t.surface_1),
                            border: Some(t.border),
                            border_width: 1.0,
                            radius: [3.0; 4],
                            ..BoxStyle::default()
                        }),
                        children: vec![crate::kit::compose::mono(
                            nid(&gid, &format!("kt{i}_{k}")),
                            key.clone(),
                            t.caption - 1.0,
                            t.text_2,
                            false,
                        )],
                    },
                );
                cap.padding = Insets::xy(4.0, 1.0);
                caps.push(cap);
            }
            let mut line = caps;
            line.push(spacer(nid(&gid, &format!("sp{i}"))));
            line.push(text(
                nid(&gid, &format!("l{i}")),
                label,
                t.caption,
                t.text_2,
                false,
            ));
            kids.push(row_fill(
                nid(&gid, &format!("r{i}")),
                line,
                6.0,
                Align::Center,
            ));
        }
    }
    if kids.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "No shortcuts",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `error_boundary`: the failure plate with its evidence and a way out.
///
/// `code` is the mono error identifier, `message` the sentence, `details`
/// lines the (capped) trace. Retry (`retry` click) and dismiss (`x` dismiss)
/// are optional; nothing here is interactive when `disabled`.
pub fn error_boundary(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let disabled = p.bool_or("disabled", false);

    let mut kids = vec![row_fill(
        nid(&id, "head"),
        vec![
            crate::kit::compose::icon(nid(&id, "i"), "error", 15.0, t.danger),
            text(
                nid(&id, "title"),
                p.str("title").unwrap_or("Something went wrong"),
                t.label,
                t.text_1,
                true,
            ),
        ],
        8.0,
        Align::Center,
    )];
    if let Some(code) = p.str("code").filter(|s| !s.is_empty()) {
        kids.push(crate::kit::compose::mono(
            nid(&id, "code"),
            code.to_string(),
            t.caption - 1.0,
            t.danger,
            false,
        ));
    }
    if let Some(msg) = p.str("message").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "msg"), msg, t.caption, t.text_2, true));
    }
    let details = p.array("details");
    if !details.is_empty() {
        let max = int_prop(p, "max_details", 6).clamp(1, 50) as usize;
        let mut lines = Vec::new();
        for (i, d) in details.iter().take(max).enumerate() {
            lines.push(crate::kit::compose::mono(
                nid(&id, &format!("d{i}")),
                d.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| d.to_string()),
                t.caption - 2.0,
                t.text_3,
                false,
            ));
        }
        if details.len() > max {
            lines.push(crate::kit::compose::mono(
                nid(&id, "d_more"),
                format!("+{} more", details.len() - max),
                t.caption - 2.0,
                t.text_4,
                false,
            ));
        }
        let mut trace = col(nid(&id, "trace"), lines, 2.0, Align::Stretch);
        trace.padding = Insets::all(8.0);
        set_style(
            &mut trace,
            Some(BoxStyle {
                bg: Some(t.surface_1),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
        kids.push(trace);
    }

    let mut handles = Vec::new();
    let mut acts = vec![];
    if p.bool_or("retry", true) {
        let rid = nid(&id, "retry");
        let mut plate = Node::new(
            nid(&rid, "p"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: Some(t.ink_bg),
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
                children: vec![text(nid(&rid, "t"), "Retry", t.caption, t.ink_fg, false)],
            },
        );
        plate.min_height = t.control_h();
        plate.padding = Insets::xy(14.0, 0.0);
        acts.push(plate);
        if !disabled {
            handles.push(KitHandle::new(rid, KitEvent::Click));
        }
    }
    if p.bool_or("dismiss", false) {
        let xid = nid(&id, "x");
        acts.push(icon_button(xid.clone(), "close", 12.0, t.text_3, t));
        if !disabled {
            handles.push(KitHandle::new(xid, KitEvent::Dismiss));
        }
    }
    if !acts.is_empty() {
        kids.push(row(nid(&id, "acts"), acts, 10.0, Align::End));
    }

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.padding = Insets::all(12.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.danger),
            border_width: 1.0,
            radius: [t.radius_card; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `segmented_field`: one value, several named options.
///
/// `options` accepts strings or `{ label, disabled? }`; `value` selects one by
/// label and `active` overrides the choice by index (clamped). Each enabled
/// option reports a `select` handle indexed by source position. Unlike a tab
/// bar, the selection is a value the host owns, not a view the host switches.
pub fn segmented_field(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let options = p.array("options");
    let value = p.str("value").unwrap_or("");
    let chosen = match p.get("active").and_then(Value::as_u64) {
        Some(i) => (i as usize).min(options.len().saturating_sub(1)),
        None => options
            .iter()
            .position(|o| {
                o.as_str()
                    .or_else(|| o.get("label").and_then(Value::as_str))
                    .unwrap_or("")
                    == value
            })
            .unwrap_or(0),
    };

    let mut segs = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in options.iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let disabled = item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let seg_id = nid(&id, &format!("s{src}"));
        let on = src == chosen;
        let mut seg = Node::new(
            nid(&seg_id, "p"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: on.then_some(t.surface_0),
                    radius: [t.radius_control - 2.0; 4],
                    ..BoxStyle::default()
                }),
                children: vec![text(
                    nid(&seg_id, "t"),
                    label,
                    t.caption,
                    if disabled {
                        t.text_4
                    } else if on {
                        t.text_1
                    } else {
                        t.text_3
                    },
                    false,
                )],
            },
        );
        seg.width = SizeSpec::Fill(1.0);
        seg.min_height = t.control_h() - 4.0;
        let mut btn = pressable(seg_id.clone(), seg, false);
        btn.min_height = t.control_h() - 4.0;
        segs.push(btn);
        if !disabled {
            handles.push(KitHandle::indexed(seg_id, KitEvent::Select, src));
        }
    }

    let mut track = Node::new(
        id.clone(),
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Stretch,
            gap: 2.0,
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
            children: segs,
        },
    );
    track.width = SizeSpec::Fill(1.0);
    track.padding = Insets::all(2.0);
    Ok(KitOutput::with_handles(track, handles))
}

/// `empty_search`: a query field and the nothing-it-found state in one block.
///
/// `results` is the count the host already knows; when it is zero the empty copy
/// and `suggestions` (chips) render under the field. Handles: `in` change,
/// `clear` click when a query is set, and `g{i}` click per suggestion.
pub fn empty_search(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let query = p.str("query").unwrap_or("");
    let results = int_prop(p, "results", 0).max(0);

    let mut handles = Vec::new();
    let inid = nid(&id, "in");
    let mut input = Node::new(
        inid.clone(),
        NodeKind::Input {
            value: query.to_string(),
            placeholder: p.str("placeholder").unwrap_or("Search").to_string(),
            tone: Tone::Neutral,
            keyboard: KeyboardHint::Search,
            prefix_icon: Some("search".to_string()),
            clearable: false,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    handles.push(KitHandle::new(inid, KitEvent::Change));

    let mut field_row = vec![input];
    if !query.is_empty() {
        let cid = nid(&id, "clear");
        field_row.push(icon_button(cid.clone(), "close", 12.0, t.text_3, t));
        handles.push(KitHandle::new(cid, KitEvent::Click));
    }
    let mut kids = vec![row_fill(nid(&id, "row"), field_row, 6.0, Align::Center)];

    if results == 0 && !query.is_empty() {
        let mut glyph = Node::new(
            nid(&id, "g"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: None,
                children: vec![crate::kit::compose::icon(
                    nid(&id, "gi"),
                    "search",
                    22.0,
                    t.text_4,
                )],
            },
        );
        glyph.height = SizeSpec::Px(32.0);
        let empty = col(
            nid(&id, "empty"),
            vec![
                glyph,
                text(
                    nid(&id, "et"),
                    format!("No results for \"{query}\""),
                    t.caption,
                    t.text_2,
                    false,
                ),
            ],
            4.0,
            Align::Center,
        );
        let mut empty = empty;
        empty.padding = Insets::xy(0.0, 10.0);
        kids.push(empty);

        let chips: Vec<Node> = p
            .array("suggestions")
            .iter()
            .enumerate()
            .filter_map(|(i, sg)| {
                let label = sg.as_str()?;
                let gid = nid(&id, &format!("g{i}"));
                let mut btn = pressable(
                    gid.clone(),
                    chip(&nid(&gid, "c"), label, Tone::Neutral, t, false),
                    false,
                );
                btn.min_height = t.control_h();
                handles.push(KitHandle::indexed(gid, KitEvent::Click, i));
                Some(btn)
            })
            .collect();
        if !chips.is_empty() {
            kids.push(row_fill(nid(&id, "sg"), chips, 6.0, Align::Center));
        }
    } else if results > 0 {
        kids.push(text(
            nid(&id, "count"),
            format!("{results} results"),
            t.caption,
            t.text_3,
            false,
        ));
    }

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `column_picker`: which columns show, in which order.
///
/// `columns` accepts strings or `{ label, hidden? }`; each row has a drag grip,
/// a checkbox reflecting visibility, and reports a `select` handle. `removable`
/// adds a close button per row (`x{i}` dismiss). `max` caps rows.
pub fn column_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let removable = p.bool_or("removable", false);
    let max = int_prop(p, "max", 50).clamp(1, 200) as usize;

    let mut handles = Vec::new();
    let mut rows = Vec::new();
    for (src, item) in p.array("columns").iter().take(max).enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let hidden = item.get("hidden").and_then(Value::as_bool).unwrap_or(false);
        let rid = nid(&id, &format!("c{src}"));
        let mut line = vec![
            crate::kit::compose::icon(nid(&rid, "grip"), "grip-vertical", 11.0, t.text_4),
            check_box(&nid(&rid, "cb"), !hidden, t),
            text(
                nid(&rid, "t"),
                label,
                t.caption,
                if hidden { t.text_3 } else { t.text_1 },
                false,
            ),
        ];
        if removable {
            let xid = nid(&rid, "x");
            line.push(spacer(nid(&rid, "sp")));
            line.push(icon_button(xid.clone(), "close", 10.0, t.text_3, t));
            handles.push(KitHandle::indexed(xid, KitEvent::Dismiss, src));
        }
        let row = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
        rows.push(pressable(rid.clone(), row, false));
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "No columns",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 2.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `chat_thread`: the transcript as a ledger of [`agent_message`] rows.
///
/// `messages` is an array of `agent_message` props (each needs its own `id`);
/// ids are re-prefixed under this component so two messages with the same
/// inner id cannot collide. `max` keeps the **newest** messages, because a
/// transcript without its tail is useless. All child handles are re-indexed
/// into one flat sequence by message order.
///
/// [`agent_message`]: crate::kit::ai::agent_message
pub fn chat_thread(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 200).clamp(1, 1000) as usize;
    let all = p.array("messages");
    let start = all.len().saturating_sub(max);

    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (i, m) in all.iter().enumerate().skip(start) {
        let mut props = m.clone();
        if let Value::Object(map) = &mut props {
            let inner = map
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("m")
                .to_string();
            map.insert(
                "id".into(),
                Value::String(nid(&id, &format!("{i}_{inner}"))),
            );
        }
        let out = crate::kit::ai::agent_message(&Props::new(&props), t)?;
        let base = handles.len();
        for mut h in out.handles {
            if let Some(ix) = h.index.as_mut() {
                *ix += base;
            }
            handles.push(h);
        }
        rows.push(out.node);
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "No messages",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 14.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `approval_queue`: many approval cards, each namespaced and counted.
///
/// `requests` are `approval_card` props. Card ids are re-prefixed by position
/// (`q0__ok`, `q1__no`, …) so two cards can never share a handle id; the header
/// counts the queue and an empty queue says so. `max` caps the cards.
pub fn approval_queue(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let max = int_prop(p, "max", 20).clamp(1, 100) as usize;
    let requests = p.array("requests");
    let shown = requests.len().min(max);

    let mut kids = vec![row_fill(
        nid(&id, "head"),
        vec![
            text(
                nid(&id, "title"),
                p.str("title").unwrap_or("Pending approvals"),
                t.label,
                t.text_1,
                false,
            ),
            spacer(nid(&id, "sp")),
            crate::kit::compose::mono(
                nid(&id, "n"),
                shown.to_string(),
                t.caption - 1.0,
                if shown > 0 { t.warn } else { t.text_4 },
                false,
            ),
        ],
        8.0,
        Align::Center,
    )];

    let mut handles = Vec::new();
    for (i, req) in requests.iter().take(max).enumerate() {
        let mut props = req.clone();
        if let Value::Object(map) = &mut props {
            map.insert("id".into(), Value::String(nid(&id, &format!("q{i}"))));
        }
        let out = approval_card(&Props::new(&props), t)?;
        handles.extend(out.handles);
        kids.push(out.node);
    }
    if shown == 0 {
        kids.push(text(
            nid(&id, "empty"),
            p.str("empty").unwrap_or("Nothing waiting"),
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, kids, 10.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `diff_stat`: the size of a change before you read it.
///
/// `files` accepts `{ name, add, del }`; each row shows the file, `+n`/`-n` in
/// mono and a proportional bar. Totals live in the header.
pub fn diff_stat(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let files = p.array("files");
    let mut total_add = 0u64;
    let mut total_del = 0u64;
    let mut rows = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let name = f.get("name").and_then(Value::as_str).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let add = f.get("add").and_then(Value::as_u64).unwrap_or(0);
        let del = f.get("del").and_then(Value::as_u64).unwrap_or(0);
        total_add += add;
        total_del += del;
        let sum = (add + del).max(1);
        let rid = nid(&id, &format!("f{i}"));
        let mut bar_children = vec![];
        let mut add_bar = Node::new(
            nid(&rid, "add"),
            NodeKind::Surface {
                style: BoxStyle::flat(t.ok),
                interactive: false,
                child: None,
            },
        );
        add_bar.width = SizeSpec::Fill(add as f32 / sum as f32);
        add_bar.height = SizeSpec::Px(4.0);
        bar_children.push(add_bar);
        let mut del_bar = Node::new(
            nid(&rid, "del"),
            NodeKind::Surface {
                style: BoxStyle::flat(t.danger),
                interactive: false,
                child: None,
            },
        );
        del_bar.width = SizeSpec::Fill(del as f32 / sum as f32);
        del_bar.height = SizeSpec::Px(4.0);
        bar_children.push(del_bar);
        let bar = row_fill(nid(&rid, "bar"), bar_children, 0.0, Align::Center);
        rows.push(col(
            nid(&rid, "row"),
            vec![
                row_fill(
                    nid(&rid, "top"),
                    vec![
                        text(nid(&rid, "n"), name, t.caption, t.text_1, false),
                        spacer(nid(&rid, "sp")),
                        crate::kit::compose::mono(
                            nid(&rid, "a"),
                            format!("+{add}"),
                            t.caption - 1.0,
                            t.ok,
                            false,
                        ),
                        crate::kit::compose::mono(
                            nid(&rid, "d"),
                            format!("-{del}"),
                            t.caption - 1.0,
                            t.danger,
                            false,
                        ),
                    ],
                    6.0,
                    Align::Center,
                ),
                bar,
            ],
            3.0,
            Align::Stretch,
        ));
    }
    let mut head = vec![text(
        nid(&id, "title"),
        p.str("title").unwrap_or("Changes"),
        t.label,
        t.text_1,
        false,
    )];
    head.push(spacer(nid(&id, "sp")));
    head.push(crate::kit::compose::mono(
        nid(&id, "totals"),
        format!("+{total_add} -{total_del}"),
        t.caption - 1.0,
        t.text_3,
        false,
    ));
    let mut kids = vec![row_fill(nid(&id, "head"), head, 8.0, Align::Center)];
    if rows.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "No changes",
            t.caption,
            t.text_4,
            false,
        ));
    } else {
        kids.extend(rows);
    }
    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `chat_controls`: the row under an answer (feedback, regenerate, stop).
///
/// `value` marks `up` or `down` as chosen (an inverted plate). `feedback`
/// (default true), `regenerate` (default true) and `stop` (default false)
/// decide which controls exist; each reports a plain click handle with its own
/// id (`up`, `down`, `regen`, `stop`). `disabled` removes all handles.
pub fn chat_controls(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let disabled = p.bool_or("disabled", false);
    let value = p.str("value").unwrap_or("");
    let mut controls = Vec::new();
    let mut handles = Vec::new();

    let mut add = |name: &str, icon: &str, chosen: bool, danger: bool, t: &Tokens| {
        let cid = nid(&id, name);
        let mut glyph = Node::new(
            nid(&cid, "p"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: chosen.then(|| BoxStyle {
                    bg: Some(t.surface_1),
                    radius: [t.radius_control - 2.0; 4],
                    ..BoxStyle::default()
                }),
                children: vec![crate::kit::compose::icon(
                    nid(&cid, "i"),
                    icon,
                    13.0,
                    if danger {
                        t.danger
                    } else if chosen {
                        t.text_1
                    } else {
                        t.text_3
                    },
                )],
            },
        );
        glyph.min_width = t.control_h().min(32.0);
        glyph.min_height = t.control_h().min(32.0);
        let btn = pressable(cid.clone(), glyph, false);
        controls.push(btn);
        if !disabled {
            handles.push(KitHandle::new(cid, KitEvent::Click));
        }
    };

    if p.bool_or("feedback", true) {
        add("up", "check-circle", value == "up", false, t);
        add("down", "error", value == "down", false, t);
    }
    if p.bool_or("regenerate", true) {
        add("regen", "refresh", false, false, t);
    }
    if p.bool_or("stop", false) {
        add("stop", "pause", false, true, t);
    }

    let mut n = row_fill(id, controls, 2.0, Align::Center);
    n.min_height = 28.0;
    Ok(KitOutput::with_handles(n, handles))
}

/// `table_footer`: the row under a table that says where you are.
///
/// `page` clamps to `1..=pages` where `pages = ceil(total / page_size)`, and
/// the range stamp is mono (`21–40 of 340`). Prev/next report `click` handles
/// only when that direction exists; `sizes` adds a select handle per page size
/// (`sz{i}`), with the current one inverted.
pub fn table_footer(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let total = int_prop(p, "total", 0).max(0) as usize;
    let page_size = int_prop(p, "page_size", 20).clamp(1, 1000) as usize;
    let pages = total.div_ceil(page_size).max(1);
    let page = (int_prop(p, "page", 1).clamp(1, pages as i64)) as usize;
    let start = if total == 0 {
        0
    } else {
        (page - 1) * page_size + 1
    };
    let end = (page * page_size).min(total);

    let mut handles = Vec::new();
    let mut line = vec![crate::kit::compose::mono(
        nid(&id, "range"),
        if total == 0 {
            "0 of 0".to_string()
        } else {
            format!("{start}–{end} of {total}")
        },
        t.caption - 1.0,
        t.text_3,
        false,
    )];
    line.push(spacer(nid(&id, "sp")));

    let prev = nid(&id, "prev");
    let next = nid(&id, "next");
    line.push(icon_button(prev.clone(), "chevron-left", 12.0, t.text_3, t));
    line.push(crate::kit::compose::mono(
        nid(&id, "page"),
        format!("{page}/{pages}"),
        t.caption - 1.0,
        t.text_2,
        true,
    ));
    line.push(icon_button(
        next.clone(),
        "chevron-right",
        12.0,
        t.text_3,
        t,
    ));
    if page > 1 {
        handles.push(KitHandle::new(prev, KitEvent::Click));
    }
    if page < pages {
        handles.push(KitHandle::new(next, KitEvent::Click));
    }

    for (i, size) in p.array("sizes").iter().enumerate() {
        let Some(sz) = size.as_u64() else { continue };
        let sid = nid(&id, &format!("sz{i}"));
        let on = sz as usize == page_size;
        let mut plate = row_fill(
            nid(&sid, "p"),
            vec![crate::kit::compose::mono(
                nid(&sid, "t"),
                sz.to_string(),
                t.caption - 2.0,
                if on { t.ink_fg } else { t.text_3 },
                false,
            )],
            0.0,
            Align::Center,
        );
        plate.padding = Insets::xy(5.0, 2.0);
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: on.then_some(t.ink_bg),
                radius: [3.0; 4],
                ..BoxStyle::default()
            }),
        );
        line.push(plate);
        handles.push(KitHandle::indexed(sid, KitEvent::Select, i));
    }

    let mut n = row_fill(id, line, 4.0, Align::Center);
    n.min_height = t.control_h();
    Ok(KitOutput::with_handles(n, handles))
}

/// `code_header`: the bar above a code block.
///
/// Mono filename, a language stamp, the line count and a copy affordance
/// (`copied` flips it to a check). `dismiss` adds a close button. Handles:
/// `copy` click, `x` dismiss.
pub fn code_header(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let copied = p.bool_or("copied", false);
    let lines = int_prop(p, "lines", 0).max(0);

    let mut line = vec![crate::kit::compose::icon(
        nid(&id, "i"),
        "code",
        11.0,
        t.text_4,
    )];
    if let Some(name) = p.str("filename").filter(|s| !s.is_empty()) {
        line.push(crate::kit::compose::mono(
            nid(&id, "f"),
            name.to_string(),
            t.caption,
            t.text_1,
            false,
        ));
    }
    if let Some(lang) = p.str("language").filter(|s| !s.is_empty()) {
        line.push(crate::kit::compose::mono(
            nid(&id, "lang"),
            lang.to_uppercase(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    line.push(spacer(nid(&id, "sp")));
    if lines > 0 {
        line.push(crate::kit::compose::mono(
            nid(&id, "n"),
            format!("{lines} ln"),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    let copy = nid(&id, "copy");
    line.push(icon_button(
        copy.clone(),
        if copied { "check" } else { "copy" },
        11.0,
        if copied { t.ok } else { t.text_3 },
        t,
    ));
    let mut handles = vec![KitHandle::new(copy, KitEvent::Click)];
    if p.bool_or("dismiss", false) {
        let x = nid(&id, "x");
        line.push(icon_button(x.clone(), "close", 11.0, t.text_3, t));
        handles.push(KitHandle::new(x, KitEvent::Dismiss));
    }

    let mut n = row_fill(id, line, 8.0, Align::Center);
    n.min_height = 30.0;
    n.padding = Insets::xy(8.0, 0.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_1),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control, t.radius_control, 0.0, 0.0],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `action_sheet`: the menu that rises from the bottom, with one way out.
///
/// `actions` accepts strings or `{ label, icon?, danger?, disabled? }`. Each
/// enabled action reports an indexed `click` (`a{i}`); `cancel` reports a
/// `dismiss` on `cancel` (rendered last, always). A `title`/`message` pair sits
/// above the list.
pub fn action_sheet(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut handles = Vec::new();
    let mut kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "title"), title, t.label, t.text_1, false));
    }
    if let Some(msg) = p.str("message").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "msg"), msg, t.caption, t.text_3, true));
    }

    for (i, a) in p.array("actions").iter().enumerate() {
        let label = a
            .as_str()
            .or_else(|| a.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let danger = a.get("danger").and_then(Value::as_bool).unwrap_or(false);
        let disabled = a.get("disabled").and_then(Value::as_bool).unwrap_or(false);
        let aid = nid(&id, &format!("a{i}"));
        let mut line = Vec::new();
        if let Some(icon) = a.get("icon").and_then(Value::as_str) {
            line.push(crate::kit::compose::icon(
                nid(&aid, "i"),
                icon,
                14.0,
                if danger { t.danger } else { t.text_3 },
            ));
        }
        line.push(text(
            nid(&aid, "t"),
            label,
            t.body,
            if disabled {
                t.text_4
            } else if danger {
                t.danger
            } else {
                t.text_1
            },
            false,
        ));
        let mut plate = row_fill(nid(&aid, "p"), line, 10.0, Align::Center);
        plate.min_height = t.control_h();
        plate.padding = Insets::xy(12.0, 0.0);
        kids.push(plate);
        if !disabled {
            handles.push(KitHandle::indexed(aid, KitEvent::Click, i));
        }
    }

    kids.push(crate::kit::compose::hairline(&nid(&id, "rule"), t.border));
    let cancel = nid(&id, "cancel");
    let mut cancel_plate = row_fill(
        nid(&cancel, "p"),
        vec![text(nid(&cancel, "t"), "Cancel", t.body, t.text_2, false)],
        0.0,
        Align::Center,
    );
    cancel_plate.min_height = t.control_h();
    kids.push(cancel_plate);
    handles.push(KitHandle::new(cancel, KitEvent::Dismiss));

    let mut n = col(id, kids, 2.0, Align::Stretch);
    n.padding = Insets::all(10.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_card, t.radius_card, 0.0, 0.0],
            shadow_color: Some(t.shadow),
            shadow_blur: t.shadow_blur,
            shadow_offset_y: t.shadow_offset,
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `metric_tile`: one number, one label, one context line.
///
/// `value` is displayed large and mono, `label` is the overline above it and
/// `caption` (or `delta`) the line under it. `delta` is signed: positive uses
/// the ok tone, negative the danger tone, zero stays muted. `bar` (0..=1) adds
/// a hairline progress under the number.
pub fn metric_tile(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(crate::kit::compose::mono(
            nid(&id, "lab"),
            label.to_uppercase(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    kids.push(crate::kit::compose::mono(
        nid(&id, "v"),
        p.str("value").unwrap_or("0"),
        t.heading,
        t.text_1,
        true,
    ));

    let mut foot = Vec::new();
    if let Some(delta) = p.get("delta").and_then(Value::as_f64) {
        let tone = if delta > 0.0 {
            t.ok
        } else if delta < 0.0 {
            t.danger
        } else {
            t.text_4
        };
        foot.push(crate::kit::compose::mono(
            nid(&id, "d"),
            format!("{delta:+.1}"),
            t.caption - 1.0,
            tone,
            false,
        ));
    }
    if let Some(caption) = p.str("caption").filter(|s| !s.is_empty()) {
        foot.push(text(
            nid(&id, "cap"),
            caption,
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    if !foot.is_empty() {
        kids.push(row_fill(nid(&id, "foot"), foot, 6.0, Align::Center));
    }
    if let Some(bar) = p.get("bar").and_then(Value::as_f64) {
        let mut meter = Node::new(
            nid(&id, "bar"),
            NodeKind::Progress(ProgressData {
                value: (bar as f32).clamp(0.0, 1.0),
                variant: ProgressVariant::Linear,
                tone: Tone::Neutral,
                label: None,
                indeterminate: false,
            }),
        );
        meter.width = SizeSpec::Fill(1.0);
        meter.height = SizeSpec::Px(3.0);
        kids.push(meter);
    }

    let mut n = col(id, kids, 4.0, Align::Stretch);
    n.padding = Insets::all(10.0);
    n.height = SizeSpec::Auto;
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_card; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::new(n))
}

/// `emoji_picker`: a grid of glyphs where the plate marks the choice.
///
/// `emojis` is the list to show (strings); `query` filters by substring,
/// `max` caps cells and `columns` fixes the grid width. Each shown glyph
/// reports a `select` handle indexed by its **source** position, so filtering
/// never renumbers it. The chosen glyph sits on an ink plate.
pub fn emoji_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("");
    let query = p.str("query").unwrap_or("");
    let max = int_prop(p, "max", 64).clamp(1, 512) as usize;
    let columns = int_prop(p, "columns", 0).max(0) as usize;
    let cell = p.f32_or("cell", 32.0).clamp(24.0, 56.0);

    let mut cells = Vec::new();
    let mut handles = Vec::new();
    let mut shown = 0usize;
    for (src, item) in p.array("emojis").iter().enumerate() {
        let glyph = item.as_str().unwrap_or("");
        if glyph.is_empty() || (!query.is_empty() && !glyph.contains(query)) {
            continue;
        }
        let rid = nid(&id, &format!("e{src}"));
        let chosen = glyph == value;
        let mut plate = Node::new(
            nid(&rid, "p"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: chosen.then_some(t.ink_bg),
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
                children: vec![text(
                    nid(&rid, "t"),
                    glyph,
                    16.0,
                    if chosen { t.ink_fg } else { t.text_1 },
                    false,
                )],
            },
        );
        plate.width = SizeSpec::Px(cell);
        plate.height = SizeSpec::Px(cell);
        let mut btn = pressable(rid.clone(), plate, false);
        btn.min_width = cell;
        btn.min_height = cell;
        cells.push(btn);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
        shown += 1;
        if shown == max {
            break;
        }
    }
    if cells.is_empty() {
        cells.push(text(
            nid(&id, "empty"),
            "No matches",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut g = Node::new(
        id,
        NodeKind::Grid {
            columns,
            min_col_width: cell + 2.0,
            gap: 2.0,
            style: None,
            children: cells,
        },
    );
    g.width = SizeSpec::Fill(1.0);
    Ok(KitOutput::with_handles(g, handles))
}

/// `font_size_picker`: the size ladder as A's, with the number in mono.
///
/// `sizes` defaults to `[12, 14, 16, 20, 24]`; `value` marks one (clamped to
/// the list). Each size reports a `select` handle by index; the chosen cell
/// inverts. Heights follow the size so the ladder is legible, not decorative.
pub fn font_size_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let sizes: Vec<f32> = {
        let v: Vec<f32> = p
            .array("sizes")
            .iter()
            .filter_map(Value::as_f64)
            .map(|x| (x as f32).clamp(8.0, 72.0))
            .collect();
        if v.is_empty() {
            vec![12.0, 14.0, 16.0, 20.0, 24.0]
        } else {
            v
        }
    };
    let value = p.f32_or("value", sizes[0]);

    let mut cells = Vec::new();
    let mut handles = Vec::new();
    for (i, size) in sizes.iter().enumerate() {
        let rid = nid(&id, &format!("s{i}"));
        let chosen = (size - value).abs() < 0.01;
        let mut cell = Node::new(
            nid(&rid, "p"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 1.0,
                style: Some(BoxStyle {
                    bg: chosen.then_some(t.ink_bg),
                    border: (!chosen).then_some(t.border),
                    border_width: if chosen { 0.0 } else { 1.0 },
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
                children: vec![
                    text(
                        nid(&rid, "a"),
                        "A",
                        *size,
                        if chosen { t.ink_fg } else { t.text_1 },
                        false,
                    ),
                    crate::kit::compose::mono(
                        nid(&rid, "n"),
                        format!("{size:.0}"),
                        t.caption - 3.0,
                        if chosen { t.ink_fg } else { t.text_4 },
                        false,
                    ),
                ],
            },
        );
        cell.min_width = 36.0;
        cell.min_height = 44.0;
        let btn = pressable(rid.clone(), cell, false);
        cells.push(btn);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, i));
    }
    let mut n = row(id, cells, 6.0, Align::Center);
    n.min_height = 48.0;
    Ok(KitOutput::with_handles(n, handles))
}

/// `country_picker`: a dial-code list with the code as a plate.
///
/// `countries` accepts `{ code, name, dial }` objects or `"IN|India|+91"`
/// strings; `value` is an ISO code or a dial code. `query` filters on name,
/// code and dial. Each row reports `select` by source index, and the chosen
/// row carries a check.
pub fn country_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("");
    let query = p.str("query").unwrap_or("").to_lowercase();
    let max = int_prop(p, "max", 50).clamp(1, 300) as usize;

    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("countries").iter().enumerate() {
        let (code, name, dial) = match item {
            Value::String(line) => {
                let mut it = line.split('|');
                (
                    it.next().unwrap_or("").to_string(),
                    it.next().unwrap_or("").to_string(),
                    it.next().unwrap_or("").to_string(),
                )
            }
            Value::Object(_) => (
                item.get("code")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                item.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                item.get("dial")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
            _ => continue,
        };
        if name.is_empty() {
            continue;
        }
        if !query.is_empty()
            && !name.to_lowercase().contains(&query)
            && !code.to_lowercase().contains(&query)
            && !dial.contains(&query)
        {
            continue;
        }
        if rows.len() == max {
            break;
        }
        let rid = nid(&id, &format!("c{src}"));
        let chosen = !value.is_empty() && (value == code || value == dial);
        let mut line = vec![
            crate::kit::compose::mono(
                nid(&rid, "code"),
                code.clone(),
                t.caption - 1.0,
                t.text_3,
                true,
            ),
            text(nid(&rid, "t"), name, t.label, t.text_1, false),
        ];
        if chosen {
            line.push(crate::kit::compose::icon(
                nid(&rid, "ck"),
                "check",
                11.0,
                t.text_1,
            ));
        }
        line.push(spacer(nid(&rid, "sp")));
        line.push(crate::kit::compose::mono(
            nid(&rid, "d"),
            dial,
            t.caption,
            t.text_2,
            true,
        ));
        let mut row = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
        row.height = SizeSpec::Px(t.control_h());
        row.padding = Insets::xy(8.0, 0.0);
        if chosen {
            set_style(
                &mut row,
                Some(BoxStyle {
                    bg: Some(t.surface_1),
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
            );
        }
        rows.push(row);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "No countries",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `timezone_picker`: zones ordered by their offset stamp.
///
/// `zones` accepts `{ name, offset, label? }` or `"Asia/Kolkata|+05:30"`
/// strings. Rows show the mono offset, the city name and the optional label;
/// the chosen zone (by name) carries a check. `query` filters, `max` caps.
pub fn timezone_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("");
    let query = p.str("query").unwrap_or("").to_lowercase();
    let max = int_prop(p, "max", 60).clamp(1, 400) as usize;

    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("zones").iter().enumerate() {
        let (name, offset, label) = match item {
            Value::String(line) => {
                let (n, o) = line.split_once('|').unwrap_or((line.as_str(), ""));
                (n.to_string(), o.to_string(), None)
            }
            Value::Object(_) => (
                item.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                item.get("offset")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                item.get("label").and_then(Value::as_str),
            ),
            _ => continue,
        };
        if name.is_empty() {
            continue;
        }
        if !query.is_empty() && !name.to_lowercase().contains(&query) {
            continue;
        }
        if rows.len() == max {
            break;
        }
        let rid = nid(&id, &format!("z{src}"));
        let chosen = name == value;
        let mut line = vec![crate::kit::compose::mono(
            nid(&rid, "o"),
            offset,
            t.caption - 1.0,
            t.text_3,
            true,
        )];
        line.push(text(nid(&rid, "t"), name, t.label, t.text_1, false));
        if let Some(label) = label {
            line.push(text(
                nid(&rid, "l"),
                label,
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        if chosen {
            line.push(crate::kit::compose::icon(
                nid(&rid, "ck"),
                "check",
                11.0,
                t.text_1,
            ));
        }
        let mut row = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
        row.height = SizeSpec::Px(t.control_h());
        row.padding = Insets::xy(8.0, 0.0);
        if chosen {
            set_style(
                &mut row,
                Some(BoxStyle {
                    bg: Some(t.surface_1),
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
            );
        }
        rows.push(row);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "No zones",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `avatar_picker`: people as plates, one chosen.
///
/// `people` accepts strings (names) or `{ name, initials? }`; `value` is the
/// chosen name and gets an ink ring. Initials are derived (first letters of up
/// to two words) when not given. Each cell reports `select` by source index;
/// `max` caps the grid.
pub fn avatar_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("");
    let max = int_prop(p, "max", 24).clamp(1, 100) as usize;
    let size = p.f32_or("size", 40.0).clamp(32.0, 64.0);

    let mut cells = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("people").iter().take(max).enumerate() {
        let name = item
            .as_str()
            .or_else(|| item.get("name").and_then(Value::as_str))
            .unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let initials = item
            .get("initials")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| initials_of(name));
        let chosen = name == value;
        let rid = nid(&id, &format!("p{src}"));
        let mut cell = Node::new(
            rid.clone(),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: Some(if chosen { t.ink_bg } else { t.surface_2 }),
                    border: Some(if chosen { t.ink_bg } else { t.border }),
                    border_width: 2.0,
                    radius: [size / 2.0; 4],
                    ..BoxStyle::default()
                }),
                children: vec![text(
                    nid(&rid, "t"),
                    initials,
                    t.caption,
                    if chosen { t.ink_fg } else { t.text_2 },
                    true,
                )],
            },
        );
        cell.width = SizeSpec::Px(size);
        cell.height = SizeSpec::Px(size);
        cells.push(cell);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }
    if cells.is_empty() {
        cells.push(text(
            nid(&id, "empty"),
            "No people",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut g = Node::new(
        id,
        NodeKind::Grid {
            columns: 0,
            min_col_width: size + 8.0,
            gap: 8.0,
            style: None,
            children: cells,
        },
    );
    g.width = SizeSpec::Fill(1.0);
    Ok(KitOutput::with_handles(g, handles))
}

/// `file_picker`: a location line over selectable file rows.
///
/// `path` is rendered as a mono breadcrumb (`sofuu / src / kit`). `files`
/// accepts `{ name, size?, dir? }` objects; folders use a folder glyph and a
/// chevron. Each row reports `select` by source index; `max` caps rows.
pub fn file_picker(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let path = p.str("path").unwrap_or("");
    let max = int_prop(p, "max", 100).clamp(1, 500) as usize;

    let mut kids = Vec::new();
    if !path.is_empty() {
        kids.push(row_fill(
            nid(&id, "path"),
            vec![
                crate::kit::compose::icon(nid(&id, "pi"), "folder-open", 12.0, t.text_3),
                crate::kit::compose::mono(
                    nid(&id, "pt"),
                    path.split('/')
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" / "),
                    t.caption - 1.0,
                    t.text_2,
                    false,
                ),
            ],
            6.0,
            Align::Center,
        ));
    }

    let mut handles = Vec::new();
    let mut rows = 0usize;
    for (src, item) in p.array("files").iter().take(max).enumerate() {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let dir = item.get("dir").and_then(Value::as_bool).unwrap_or(false);
        let size = item.get("size").and_then(Value::as_str);
        let rid = nid(&id, &format!("f{src}"));
        let mut line = vec![
            crate::kit::compose::icon(
                nid(&rid, "i"),
                if dir { "folder" } else { "file-text" },
                12.0,
                t.text_3,
            ),
            text(nid(&rid, "t"), name, t.label, t.text_1, false),
        ];
        if let Some(size) = size {
            line.push(spacer(nid(&rid, "sp")));
            line.push(crate::kit::compose::mono(
                nid(&rid, "s"),
                size.to_string(),
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        if dir {
            line.push(crate::kit::compose::icon(
                nid(&rid, "ch"),
                "chevron-right",
                11.0,
                t.text_4,
            ));
        }
        let mut row = row_fill(nid(&rid, "in"), line, 8.0, Align::Center);
        row.height = SizeSpec::Px(t.control_h());
        row.padding = Insets::xy(8.0, 0.0);
        kids.push(row);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
        rows += 1;
    }
    if rows == 0 {
        kids.push(text(
            nid(&id, "empty"),
            "Empty folder",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, kids, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `focus_ring`: the keyboard indicator as a wrapper, not a state of the child.
///
/// `focused` draws a 2px rail in the `focus_ring` token around `body`, offset
/// by `offset` (default 2px). `pointer` (default false) keeps the rail visible
/// for mouse focus too; by default it is keyboard-only, which is the craft
/// rule. `invalid` swaps the rail to the danger tone. Purely presentational:
/// the host reports focus through a `focus` click handle on the wrapper.
pub fn focus_ring(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let focused = p.bool_or("focused", false);
    let invalid = p.bool_or("invalid", false);
    let offset = p.f32_or("offset", 2.0).clamp(0.0, 8.0);
    let kids = body_children(p, "body", &id, t, 0.0)?;

    let mut inner = col(nid(&id, "in"), kids, 0.0, Align::Stretch);
    inner.width = SizeSpec::Fill(1.0);
    let mut n = Node::new(
        id.clone(),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 0.0,
            fold_width: None,
            scrollable: false,
            interactive: !focused,
            style: focused.then_some(BoxStyle {
                bg: None,
                border: Some(if invalid { t.danger } else { t.focus_ring }),
                border_width: 2.0,
                radius: [t.radius_control + offset; 4],
                ..BoxStyle::default()
            }),
            children: vec![inner],
        },
    );
    n.padding = Insets::all(offset);
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Auto;
    let handles = if focused {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Click)]
    };
    Ok(KitOutput::with_handles(n, handles))
}

/// `skip_link`: the first tab stop, invisible until it is.
///
/// Collapsed it is a quiet 1-line link; `focused` (the keyboard reached it)
/// turns it into an ink plate. Reports a `click` handle whose target the host
/// reads from `href`/`target`.
pub fn skip_link(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let focused = p.bool_or("focused", false);
    let label = p.str("label").unwrap_or("Skip to content");

    let mut plate = Node::new(
        id.clone(),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: if focused { Some(t.ink_bg) } else { None },
                border: (!focused).then_some(t.border),
                border_width: if focused { 0.0 } else { 1.0 },
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: vec![text(
                nid(&id, "t"),
                label,
                if focused { t.label } else { t.caption },
                if focused { t.ink_fg } else { t.text_3 },
                false,
            )],
        },
    );
    plate.padding = Insets::xy(10.0, 4.0);
    plate.min_height = 28.0;
    let mut n = plate;
    n.width = SizeSpec::Auto;
    let out = KitOutput::with_handles(n.clone(), vec![KitHandle::new(id.clone(), KitEvent::Click)]);
    // Anchor to the content target when the host gave one.
    if let Some(target) = p.str("href").or_else(|| p.str("target")) {
        let mut n = out.node;
        n.design_key = Some(target.to_string());
        return Ok(KitOutput::with_handles(n, out.handles));
    }
    Ok(out)
}

/// `code_block`: the header, a mono body and an optional line gutter.
///
/// `source` is a string (split on newlines) or an array of lines; `max_lines`
/// truncates with a `+n lines` stamp. `line_numbers` adds a right-aligned
/// gutter, `wrap` decides whether long lines wrap or clip, and the header is
/// the same [`code_header`] used standalone (`<id>__hdr__*`).
pub fn code_block(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut lines: Vec<String> = match p.get("source") {
        Some(Value::String(src)) => src.lines().map(str::to_string).collect(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| v.to_string())
            })
            .collect(),
        _ => Vec::new(),
    };
    let max_lines = int_prop(p, "max_lines", 500).clamp(1, 5000) as usize;
    let total = lines.len();
    lines.truncate(max_lines);
    let numbered = p.bool_or("line_numbers", false);
    let wrap = p.bool_or("wrap", false);
    let hdr = nid(&id, "hdr");

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    let header = code_header(
        &Props::new(&serde_json::json!({
            "id": hdr,
            "filename": p.str("filename").unwrap_or(""),
            "language": p.str("language").unwrap_or(""),
            "lines": total,
            "copied": p.bool_or("copied", false),
            "dismiss": p.bool_or("dismiss", false),
        })),
        t,
    )?;
    handles.extend(header.handles);
    kids.push(header.node);

    let mut rows = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let rid = nid(&id, &format!("l{i}"));
        let mut row_kids = Vec::new();
        if numbered {
            row_kids.push(crate::kit::compose::mono(
                nid(&rid, "n"),
                format!("{:>3}", i + 1),
                t.caption - 2.0,
                t.text_4,
                false,
            ));
        }
        row_kids.push(crate::kit::compose::mono(
            nid(&rid, "c"),
            line.clone(),
            t.caption,
            t.text_2,
            wrap,
        ));
        rows.push(row_fill(nid(&rid, "r"), row_kids, 8.0, Align::Start));
    }
    if total > max_lines {
        rows.push(crate::kit::compose::mono(
            nid(&id, "more"),
            format!("+{} lines", total - max_lines),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    let mut body = col(nid(&id, "body"), rows, 1.0, Align::Stretch);
    body.padding = Insets::all(8.0);
    set_style(
        &mut body,
        Some(BoxStyle {
            bg: Some(t.surface_1),
            radius: [0.0, 0.0, t.radius_control, t.radius_control],
            ..BoxStyle::default()
        }),
    );
    kids.push(body);

    let mut n = col(id, kids, 0.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `breadcrumb_overflow`: a path that keeps its ends.
///
/// When `items` exceeds `max`, the middle collapses to an `…` pressable: the
/// first item, the ellipsis, then the last `max - 2` items. The ellipsis
/// reports a `select` handle indexed by the first hidden item when `expandable`
/// is false it is plain text instead. Every rendered item reports `select` by
/// its source index; the last item is the current page (ink, not a target).
pub fn breadcrumb_overflow(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let items = p.array("items");
    let max = int_prop(p, "max", 4).clamp(2, 20) as usize;
    let sep = p.str("separator").unwrap_or("/");
    let expandable = p.bool_or("expandable", true);

    let mut shown: Vec<usize> = (0..items.len()).collect();
    if items.len() > max {
        shown = vec![0];
        shown.extend((items.len() - (max - 2))..items.len());
    }

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (pos, &src) in shown.iter().enumerate() {
        if pos > 0 {
            if pos == 1 && items.len() > max {
                let eid = nid(&id, "ellipsis");
                if expandable {
                    let mut e = pressable(
                        eid.clone(),
                        text(nid(&eid, "t"), "…", t.caption, t.text_3, false),
                        false,
                    );
                    e.min_height = 24.0;
                    kids.push(e);
                    handles.push(KitHandle::indexed(eid, KitEvent::Select, 1));
                } else {
                    kids.push(text(nid(&eid, "t"), "…", t.caption, t.text_3, false));
                }
            }
            kids.push(crate::kit::compose::mono(
                nid(&id, &format!("sep{src}")),
                sep.to_string(),
                t.caption,
                t.text_4,
                false,
            ));
        }
        let label = items[src]
            .as_str()
            .or_else(|| items[src].get("label").and_then(Value::as_str))
            .unwrap_or("");
        let last = src + 1 == items.len();
        let bid = nid(&id, &format!("b{src}"));
        if last {
            kids.push(text(nid(&bid, "t"), label, t.caption, t.text_1, false));
        } else {
            let mut b = pressable(
                bid.clone(),
                text(nid(&bid, "t"), label, t.caption, t.text_3, false),
                false,
            );
            b.min_height = 24.0;
            kids.push(b);
            handles.push(KitHandle::indexed(bid, KitEvent::Select, src));
        }
    }
    let mut n = row_fill(id, kids, 6.0, Align::Center);
    n.min_height = 24.0;
    Ok(KitOutput::with_handles(n, handles))
}

/// `input_chip`: a chip that carries a value you can remove.
///
/// `label` is the value, `icon` an optional leading glyph. The chip reports a
/// `click` handle; `removable` adds a close button reporting `dismiss` on
/// `x`. `pressed` inverts the plate (used for filter-style chips).
pub fn input_chip(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let pressed = p.bool_or("pressed", false);
    let disabled = p.bool_or("disabled", false);
    let removable = p.bool_or("removable", true);

    let mut line = Vec::new();
    if let Some(icon) = p.str("icon").filter(|s| !s.is_empty()) {
        line.push(crate::kit::compose::icon(
            nid(&id, "i"),
            icon,
            11.0,
            if pressed { t.ink_fg } else { t.text_3 },
        ));
    }
    line.push(text(
        nid(&id, "t"),
        p.str("label").unwrap_or(""),
        t.caption,
        if disabled {
            t.text_4
        } else if pressed {
            t.ink_fg
        } else {
            t.text_2
        },
        false,
    ));
    let mut handles = Vec::new();
    let mut kids = vec![crate::kit::compose::row(
        nid(&id, "in"),
        line,
        5.0,
        Align::Center,
    )];
    if removable {
        let x = nid(&id, "x");
        kids.push(icon_button(
            x.clone(),
            "close",
            9.0,
            if pressed { t.ink_fg } else { t.text_3 },
            t,
        ));
        if !disabled {
            handles.push(KitHandle::new(x, KitEvent::Dismiss));
        }
    }
    let mut plate = row_fill(nid(&id, "p"), kids, 4.0, Align::Center);
    plate.padding = Insets::xy(9.0, 3.0);
    plate.min_height = 26.0;
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(if pressed { t.ink_bg } else { t.surface_0 }),
            border: Some(if pressed { t.ink_bg } else { t.border }),
            border_width: 1.0,
            radius: [999.0; 4],
            ..BoxStyle::default()
        }),
    );
    let out = pressable(id.clone(), plate, false);
    if !disabled {
        handles.insert(0, KitHandle::new(id, KitEvent::Click));
    }
    Ok(KitOutput::with_handles(out, handles))
}

/// `toggle_button`: a button that remembers whether it is on.
///
/// `pressed` inverts the plate to ink; `label` is optional for an icon-only
/// form. Reports a `click` handle unless disabled.
pub fn toggle_button(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let pressed = p.bool_or("pressed", false);
    let disabled = p.bool_or("disabled", false);
    let fg = if disabled {
        t.text_4
    } else if pressed {
        t.ink_fg
    } else {
        t.text_1
    };

    let mut line = Vec::new();
    if let Some(icon) = p.str("icon").filter(|s| !s.is_empty()) {
        line.push(crate::kit::compose::icon(nid(&id, "i"), icon, 13.0, fg));
    }
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        line.push(text(nid(&id, "t"), label, t.caption, fg, false));
    }
    let mut plate = row_fill(nid(&id, "p"), line, 6.0, Align::Center);
    plate.padding = Insets::xy(10.0, 0.0);
    plate.min_height = t.control_h();
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(if pressed { t.ink_bg } else { t.surface_0 }),
            border: Some(if pressed { t.ink_bg } else { t.border }),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    let mut btn = pressable(id.clone(), plate, false);
    btn.min_height = t.control_h();
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Click)]
    };
    Ok(KitOutput::with_handles(btn, handles))
}

/// `nav_rail`: the narrow icon spine of a desktop app.
///
/// `items` accepts `{ icon, label?, badge? }`; the active row gets an ink rail
/// on its leading edge and text-1, the others stay muted. Each row reports a
/// `select` handle by source index; `badge` (a number or short string) renders
/// as a mono stamp.
pub fn nav_rail(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let active = int_prop(p, "active", 0);
    let expanded = p.bool_or("expanded", false);

    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("items").iter().enumerate() {
        let icon = item.get("icon").and_then(Value::as_str).unwrap_or("circle");
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let badge = item.get("badge").map(|b| match b {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        });
        let on = src as i64 == active;
        let rid = nid(&id, &format!("n{src}"));

        let mut line = vec![crate::kit::compose::icon(
            nid(&rid, "i"),
            icon,
            16.0,
            if on { t.text_1 } else { t.text_3 },
        )];
        if expanded && !label.is_empty() {
            line.push(text(
                nid(&rid, "t"),
                label,
                t.caption,
                if on { t.text_1 } else { t.text_3 },
                false,
            ));
        }
        line.push(spacer(nid(&rid, "sp")));
        if let Some(badge) = badge {
            line.push(crate::kit::compose::mono(
                nid(&rid, "b"),
                badge,
                t.caption - 2.0,
                t.text_2,
                false,
            ));
        }
        let mut plate = row_fill(nid(&rid, "p"), line, 8.0, Align::Center);
        plate.padding = Insets::xy(10.0, 0.0);
        plate.min_height = t.control_h();
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: on.then_some(t.surface_1),
                border: on.then_some(t.ink_bg),
                border_width: if on { 2.0 } else { 0.0 },
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
        let mut btn = pressable(rid.clone(), plate, false);
        btn.min_height = t.control_h();
        rows.push(btn);
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "No destinations",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 2.0, Align::Stretch);
    n.padding = Insets::all(6.0);
    n.width = if expanded {
        SizeSpec::Fill(1.0)
    } else {
        SizeSpec::Px(t.control_h() + 34.0)
    };
    n.height = SizeSpec::Fill(1.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [0.0; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `tab_strip`: one row of views, the active one underlined.
///
/// `items` accepts strings or `{ label, count? }`; `active` is the open view.
/// The underline is a 2px ink rule under the active tab only; counts are mono.
/// Each tab reports a `select` handle by index.
pub fn tab_strip(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let active = int_prop(p, "active", 0);
    let mut cells = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("items").iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let on = src as i64 == active;
        let tid = nid(&id, &format!("t{src}"));
        let mut line = vec![text(
            nid(&tid, "l"),
            label,
            t.caption,
            if on { t.text_1 } else { t.text_3 },
            false,
        )];
        if let Some(count) = item.get("count").and_then(Value::as_u64) {
            line.push(crate::kit::compose::mono(
                nid(&tid, "c"),
                count.to_string(),
                t.caption - 2.0,
                if on { t.text_2 } else { t.text_4 },
                false,
            ));
        }
        let mut cell = col(
            nid(&tid, "p"),
            vec![
                row(nid(&tid, "r"), line, 5.0, Align::Center),
                if on {
                    crate::kit::compose::hairline(&nid(&tid, "u"), t.ink_bg)
                } else {
                    spacer(nid(&tid, "u"))
                },
            ],
            4.0,
            Align::Center,
        );
        cell.padding = Insets::xy(10.0, 0.0);
        cell.min_height = t.control_h();
        cells.push(cell);
        handles.push(KitHandle::indexed(tid, KitEvent::Select, src));
    }
    let mut n = row_fill(id, cells, 0.0, Align::Center);
    n.min_height = t.control_h();
    Ok(KitOutput::with_handles(n, handles))
}

/// `meta_strip`: the mono metadata line under a title.
///
/// `items` are joined by `separator` (default `·`) and then truncated to
/// `max` entries with a `+n` stamp. Purely declarative.
pub fn meta_strip(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let sep = p.str("separator").unwrap_or("·");
    let max = int_prop(p, "max", 6).clamp(1, 32) as usize;
    let items = p.array("items");
    let shown = items.len().min(max);

    let mut kids = Vec::new();
    for (i, item) in items.iter().take(shown).enumerate() {
        if i > 0 {
            kids.push(crate::kit::compose::mono(
                nid(&id, &format!("s{i}")),
                sep.to_string(),
                t.caption - 2.0,
                t.text_4,
                false,
            ));
        }
        let label = item
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| item.to_string());
        kids.push(crate::kit::compose::mono(
            nid(&id, &format!("m{i}")),
            label,
            t.caption - 1.0,
            p.str("tone").map(|_| t.text_2).unwrap_or(t.text_3),
            false,
        ));
    }
    if items.len() > shown {
        kids.push(crate::kit::compose::mono(
            nid(&id, "more"),
            format!("+{}", items.len() - shown),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let mut n = row_fill(id, kids, 6.0, Align::Center);
    n.min_height = 20.0;
    Ok(KitOutput::new(n))
}

/// `avatar_label`: a person, their handle and their presence.
///
/// `presence` is `online` / `away` / `busy` / `offline` (LED tone), `size`
/// scales the initials plate (28–48), and `action` adds a trailing label that
/// reports a `click` handle.
pub fn avatar_label(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let name = p.str("name").unwrap_or("");
    let size = p.f32_or("size", 32.0).clamp(28.0, 48.0);
    let initials = p
        .str("initials")
        .map(str::to_string)
        .unwrap_or_else(|| initials_of(name));

    let mut plate = Node::new(
        nid(&id, "av"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.surface_2),
                radius: [size / 2.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![text(nid(&id, "init"), initials, t.caption, t.text_1, true)],
        },
    );
    plate.width = SizeSpec::Px(size);
    plate.height = SizeSpec::Px(size);

    let mut copy = vec![text(nid(&id, "n"), name, t.label, t.text_1, false)];
    let mut sub = Vec::new();
    if let Some(presence) = p.str("presence") {
        let tone = match presence {
            "online" => Tone::Ok,
            "away" => Tone::Warn,
            "busy" => Tone::Danger,
            _ => Tone::Neutral,
        };
        sub.push(crate::kit::compose::led(&nid(&id, "led"), tone, 5.0, t));
        sub.push(text(
            nid(&id, "pl"),
            match presence {
                "online" => "online",
                "away" => "away",
                "busy" => "busy",
                _ => "offline",
            },
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    if let Some(handle) = p.str("handle").filter(|s| !s.is_empty()) {
        sub.push(crate::kit::compose::mono(
            nid(&id, "h"),
            format!("@{handle}"),
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    if !sub.is_empty() {
        copy.push(row_fill(nid(&id, "sub"), sub, 6.0, Align::Center));
    }

    let mut kids = vec![plate, col(nid(&id, "c"), copy, 2.0, Align::Start)];
    let mut handles = Vec::new();
    if let Some(action) = p.str("action").filter(|s| !s.is_empty()) {
        let aid = nid(&id, "a");
        kids.push(spacer(nid(&id, "sp")));
        kids.push(text_action(aid.clone(), action, t.text_1, t));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    let mut n = row_fill(id, kids, 10.0, Align::Center);
    n.min_height = t.control_h();
    Ok(KitOutput::with_handles(n, handles))
}

/// `kanban_card`: one work item, with its stamps on one line.
///
/// `title` is the only required field; `stamp` is a mono id, `tags` become
/// chips, `assignee` renders initials, and `meta` (e.g. `3/5 · 2h`) is mono.
/// The card reports a plain `click` unless `disabled`.
pub fn kanban_card(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let disabled = p.bool_or("disabled", false);

    let mut head = vec![text(
        nid(&id, "t"),
        p.str("title").unwrap_or(""),
        t.label,
        t.text_1,
        true,
    )];
    if let Some(stamp) = p.str("stamp").filter(|s| !s.is_empty()) {
        head.push(spacer(nid(&id, "sp0")));
        head.push(crate::kit::compose::mono(
            nid(&id, "s"),
            stamp.to_string(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }

    let mut kids = vec![row_fill(nid(&id, "head"), head, 6.0, Align::Start)];
    let tags = p.array("tags");
    if !tags.is_empty() {
        let chips: Vec<Node> = tags
            .iter()
            .enumerate()
            .filter_map(|(i, tag)| {
                let label = tag.as_str()?;
                Some(chip(
                    &nid(&id, &format!("tag{i}")),
                    label,
                    Tone::Neutral,
                    t,
                    false,
                ))
            })
            .collect();
        if !chips.is_empty() {
            kids.push(row(nid(&id, "tags"), chips, 4.0, Align::Center));
        }
    }

    let mut foot = Vec::new();
    if let Some(meta) = p.str("meta").filter(|s| !s.is_empty()) {
        foot.push(crate::kit::compose::mono(
            nid(&id, "m"),
            meta.to_string(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    foot.push(spacer(nid(&id, "sp1")));
    if let Some(who) = p.str("assignee").filter(|s| !s.is_empty()) {
        let mut plate = Node::new(
            nid(&id, "as"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: Some(t.surface_2),
                    radius: [9.0; 4],
                    ..BoxStyle::default()
                }),
                children: vec![text(
                    nid(&id, "ast"),
                    initials_of(who),
                    t.caption - 2.0,
                    t.text_2,
                    true,
                )],
            },
        );
        plate.width = SizeSpec::Px(18.0);
        plate.height = SizeSpec::Px(18.0);
        foot.push(plate);
    }
    if foot.len() > 1 {
        kids.push(row_fill(nid(&id, "foot"), foot, 6.0, Align::Center));
    }

    let mut plate = col(nid(&id, "p"), kids, 6.0, Align::Stretch);
    plate.padding = Insets::all(9.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            shadow_color: Some(t.shadow),
            shadow_blur: t.shadow_blur / 2.0,
            shadow_offset_y: 1.0,
            ..BoxStyle::default()
        }),
    );
    let mut btn = pressable(id.clone(), plate, false);
    btn.min_height = 44.0;
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Click)]
    };
    Ok(KitOutput::with_handles(btn, handles))
}

/// `kanban_column`: a titled lane of [`kanban_card`]s.
///
/// `cards` are `kanban_card` props; ids are namespaced by position so card
/// handles stay unique inside the column. `addable` appends a dashed add plate
/// reporting a `click` on `add`; `max` caps cards and a `+n` stamp notes the
/// rest.
pub fn kanban_column(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let cards = p.array("cards");
    let max = int_prop(p, "max", 50).clamp(1, 200) as usize;
    let tone = match p.str("tone") {
        Some("ok") => Tone::Ok,
        Some("warn") => Tone::Warn,
        Some("danger") => Tone::Danger,
        Some("info") => Tone::Info,
        _ => Tone::Neutral,
    };

    let mut kids = vec![row_fill(
        nid(&id, "head"),
        vec![
            crate::kit::compose::led(&nid(&id, "l"), tone, 6.0, t),
            text(
                nid(&id, "t"),
                p.str("title").unwrap_or(""),
                t.label,
                t.text_1,
                false,
            ),
            spacer(nid(&id, "sp")),
            crate::kit::compose::mono(
                nid(&id, "n"),
                cards.len().to_string(),
                t.caption - 1.0,
                t.text_3,
                false,
            ),
        ],
        8.0,
        Align::Center,
    )];

    let mut handles = Vec::new();
    for (i, card) in cards.iter().take(max).enumerate() {
        let mut props = card.clone();
        if let Value::Object(map) = &mut props {
            map.insert("id".into(), Value::String(nid(&id, &format!("c{i}"))));
        }
        let out = kanban_card(&Props::new(&props), t)?;
        handles.extend(out.handles);
        kids.push(out.node);
    }
    if cards.len() > max {
        kids.push(crate::kit::compose::mono(
            nid(&id, "more"),
            format!("+{}", cards.len() - max),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    if p.bool_or("addable", true) {
        let aid = nid(&id, "add");
        let mut add = pressable(
            aid.clone(),
            row_fill(
                nid(&aid, "p"),
                vec![
                    crate::kit::compose::icon(nid(&aid, "i"), "plus", 11.0, t.text_3),
                    text(nid(&aid, "t"), "Add", t.caption, t.text_3, false),
                ],
                6.0,
                Align::Center,
            ),
            false,
        );
        add.min_height = 32.0;
        kids.push(add);
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }

    let mut n = col(id, kids, 8.0, Align::Stretch);
    n.padding = Insets::all(8.0);
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Auto;
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_1),
            radius: [t.radius_card; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `heatmap_row`: intensity as a grid of cells, one tone.
///
/// `values` are numbers (counts or 0..=1 fractions); each cell's alpha is its
/// value over the maximum, so the scale adapts to the data instead of a fixed
/// cap. `columns` fixes the grid width, `cell` the square size, and `legend`
/// adds a mono `min · max` line.
pub fn heatmap_row(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let values: Vec<f64> = p
        .array("values")
        .iter()
        .filter_map(Value::as_f64)
        .map(|v| v.max(0.0))
        .collect();
    let maxv = values
        .iter()
        .cloned()
        .fold(0.0f64, f64::max)
        .max(f64::MIN_POSITIVE);
    let columns = int_prop(p, "columns", 0).max(0) as usize;
    let cell = p.f32_or("cell", 10.0).clamp(6.0, 24.0);
    let rgb = t.ink_bg & 0xffff_ff00;

    let mut cells = Vec::new();
    for (i, v) in values.iter().enumerate() {
        let frac = (v / maxv).clamp(0.0, 1.0);
        let alpha = (28.0 + 227.0 * frac).round() as u32;
        let mut c = Node::new(
            nid(&id, &format!("c{i}")),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(rgb | alpha),
                    radius: [2.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        c.width = SizeSpec::Px(cell);
        c.height = SizeSpec::Px(cell);
        cells.push(c);
    }
    if cells.is_empty() {
        cells.push(text(
            nid(&id, "empty"),
            "No data",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut g = Node::new(
        id,
        NodeKind::Grid {
            columns,
            min_col_width: cell + 2.0,
            gap: 2.0,
            style: None,
            children: cells,
        },
    );
    g.width = SizeSpec::Fill(1.0);
    Ok(KitOutput::new(g))
}

/// `progress_segments`: several shares of one total, each on its own line.
///
/// `segments` accepts `{ label, value, tone? }`; the bar fraction is the
/// segment's share of the sum, and the mono stamp is the raw value. `max`
/// caps the rows.
pub fn progress_segments(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let segs = p.array("segments");
    let max = int_prop(p, "max", 12).clamp(1, 64) as usize;
    let sum: f64 = segs
        .iter()
        .filter_map(|s| s.get("value").and_then(Value::as_f64))
        .sum::<f64>()
        .max(f64::MIN_POSITIVE);

    let mut rows = Vec::new();
    for (i, seg) in segs.iter().take(max).enumerate() {
        let label = seg.get("label").and_then(Value::as_str).unwrap_or("");
        let value = seg.get("value").and_then(Value::as_f64).unwrap_or(0.0);
        let tone = match seg.get("tone").and_then(Value::as_str) {
            Some("ok") => Tone::Ok,
            Some("warn") => Tone::Warn,
            Some("danger") => Tone::Danger,
            Some("info") => Tone::Info,
            _ => Tone::Neutral,
        };
        let rid = nid(&id, &format!("s{i}"));
        let head = row_fill(
            nid(&rid, "h"),
            vec![
                text(nid(&rid, "l"), label, t.caption, t.text_2, false),
                spacer(nid(&rid, "sp")),
                crate::kit::compose::mono(
                    nid(&rid, "v"),
                    format!("{value:.0}"),
                    t.caption - 1.0,
                    t.text_3,
                    true,
                ),
            ],
            6.0,
            Align::Center,
        );
        let mut bar = Node::new(
            nid(&rid, "b"),
            NodeKind::Progress(ProgressData {
                value: (value / sum).clamp(0.0, 1.0) as f32,
                variant: ProgressVariant::Linear,
                tone,
                label: None,
                indeterminate: false,
            }),
        );
        bar.width = SizeSpec::Fill(1.0);
        bar.height = SizeSpec::Px(5.0);
        rows.push(col(nid(&rid, "r"), vec![head, bar], 3.0, Align::Stretch));
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "Nothing to show",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 8.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `diff_line`: one line of a unified diff with both gutters.
///
/// `kind` is `add`, `del` or `ctx`; `old`/`new` are the line numbers and
/// `code` the content. The sign column is fixed so the code aligns across
/// kinds, and the tint is the tone at low alpha, never a saturated fill.
pub fn diff_line(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let kind = p.str("kind").unwrap_or("ctx");
    let code = p.str("code").unwrap_or("");
    let old = p.get("old").and_then(Value::as_u64);
    let new = p.get("new").and_then(Value::as_u64);

    let (sign, fg, tint) = match kind {
        "add" => ("+", t.ok, Some(with_alpha(t.ok, 26))),
        "del" => ("-", t.danger, Some(with_alpha(t.danger, 26))),
        _ => (" ", t.text_3, None),
    };

    let gutter = |v: Option<u64>| -> String {
        match v {
            Some(n) => format!("{n:>4}"),
            None => "    ".to_string(),
        }
    };
    let row = vec![
        crate::kit::compose::mono(nid(&id, "o"), gutter(old), t.caption - 2.0, t.text_4, false),
        crate::kit::compose::mono(nid(&id, "n"), gutter(new), t.caption - 2.0, t.text_4, false),
        crate::kit::compose::mono(nid(&id, "s"), sign.to_string(), t.caption, fg, false),
        crate::kit::compose::mono(
            nid(&id, "c"),
            code.to_string(),
            t.caption,
            if kind == "ctx" { t.text_2 } else { fg },
            false,
        ),
    ];
    let mut n = row_fill(id, row, 4.0, Align::Center);
    n.min_height = 18.0;
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: tint,
            radius: [2.0; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::new(n))
}

fn with_alpha(color: u32, alpha: u32) -> u32 {
    (color & 0xffff_ff00) | alpha.min(255)
}

/// `signal_bars`: connection strength as five steps.
///
/// `strength` is `0..=4` (clamped); bars at or below it are ink, the rest are
/// the border tone, and the heights rise left to right. `label` appends a
/// caption (`strong`, `weak`, `off`, …) when `show_label` is set.
pub fn signal_bars(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let strength = int_prop(p, "strength", 4).clamp(0, 4);
    let mut kids = Vec::new();
    for i in 0..5u32 {
        let mut b = Node::new(
            nid(&id, &format!("b{i}")),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: Some(if (i as i64) < strength {
                        t.ink_bg
                    } else {
                        t.border
                    }),
                    radius: [1.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        b.width = SizeSpec::Px(3.0);
        b.height = SizeSpec::Px(4.0 + i as f32 * 3.0);
        kids.push(b);
    }
    if p.bool_or("show_label", false) {
        let label = match strength {
            0 => "off",
            1 => "weak",
            2 => "fair",
            3 => "good",
            _ => "strong",
        };
        kids.push(text(nid(&id, "l"), label, t.caption, t.text_3, false));
    }
    let mut n = row_fill(id, kids, 2.0, Align::End);
    n.min_height = 16.0;
    Ok(KitOutput::new(n))
}

/// `sparkline`: the smallest honest chart, drawn by the real plot node.
///
/// `values` are numbers (or `{ x, y }` points); the series is a line, or an
/// area when `area` is true. Grid, legend and crosshair are off, so the result
/// is one quiet shape. `height` defaults to 32px.
pub fn sparkline(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    use crate::components::plot::{PlotData, PlotPoint, PlotSeries, PlotSeriesKind};
    let id = require_id(p)?;
    let points: Vec<PlotPoint> = p
        .array("values")
        .iter()
        .enumerate()
        .filter_map(|(i, v)| match v {
            Value::Number(n) => Some(PlotPoint {
                x: i as f64,
                y: n.as_f64().unwrap_or(0.0),
                y2: None,
                label: None,
            }),
            Value::Object(_) => Some(PlotPoint {
                x: v.get("x").and_then(Value::as_f64).unwrap_or(i as f64),
                y: v.get("y").and_then(Value::as_f64).unwrap_or(0.0),
                y2: None,
                label: None,
            }),
            _ => None,
        })
        .collect();
    let height = p.f32_or("height", 32.0).clamp(16.0, 160.0);

    let mut n = Node::new(
        id.clone(),
        NodeKind::Plot(PlotData {
            title: None,
            subtitle: None,
            series: vec![PlotSeries {
                id: nid(&id, "series"),
                name: String::new(),
                kind: if p.bool_or("area", false) {
                    PlotSeriesKind::Area
                } else {
                    PlotSeriesKind::Line
                },
                color: Some(if p.bool_or("muted", false) {
                    t.text_3
                } else {
                    t.ink_bg
                }),
                secondary_color: None,
                visible: true,
                dashed: false,
                stroke_width: Some(1.5),
                points,
                candles: Vec::new(),
            }],
            panes: Vec::new(),
            thresholds: Vec::new(),
            show_grid: false,
            show_legend: false,
            crosshair: false,
            readout_mode: Default::default(),
            ..PlotData::default()
        }),
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Px(height);
    Ok(KitOutput::new(n))
}

/// `gauge`: one fraction, a ring and the number it stands for.
///
/// The ring is the engine's `Circular` progress node; `value` is clamped to
/// `0..=1`, `label` overrides the mono percentage, and `tone` accepts
/// `ok`/`warn`/`danger`/`info`. `caption` sits under the ring.
pub fn gauge(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let value = p.f32_or("value", 0.0).clamp(0.0, 1.0);
    let size = p.f32_or("size", 64.0).clamp(32.0, 160.0);
    let tone = match p.str("tone") {
        Some("ok") => Tone::Ok,
        Some("warn") => Tone::Warn,
        Some("danger") => Tone::Danger,
        Some("info") => Tone::Info,
        _ => Tone::Neutral,
    };

    let mut ring = Node::new(
        nid(&id, "ring"),
        NodeKind::Progress(ProgressData {
            value,
            variant: ProgressVariant::Circular,
            tone,
            label: None,
            indeterminate: false,
        }),
    );
    ring.width = SizeSpec::Px(size);
    ring.height = SizeSpec::Px(size);

    let label = p
        .str("label")
        .map(str::to_string)
        .unwrap_or_else(|| format!("{:.0}%", value * 100.0));
    let mut center = Node::new(
        nid(&id, "center"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: None,
            children: vec![
                ring,
                crate::kit::compose::mono(nid(&id, "v"), label, t.caption, t.text_1, true),
            ],
        },
    );
    center.width = SizeSpec::Px(size);
    center.height = SizeSpec::Px(size);

    let mut kids = vec![center];
    if let Some(caption) = p.str("caption").filter(|s| !s.is_empty()) {
        kids.push(text(
            nid(&id, "c"),
            caption,
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    let mut n = col(id, kids, 4.0, Align::Center);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `bar_row`: a compact histogram on the real plot node.
///
/// `values` are bar heights; `labels` (optional) become the point labels and
/// `height` the row height. Grid, legend and crosshair are off like the
/// sparkline, so the bars are the only mark.
pub fn bar_row(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    use crate::components::plot::{PlotData, PlotPoint, PlotSeries, PlotSeriesKind};
    let id = require_id(p)?;
    let labels = p.array("labels");
    let points: Vec<PlotPoint> = p
        .array("values")
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            v.as_f64().map(|y| PlotPoint {
                x: i as f64,
                y,
                y2: None,
                label: labels.get(i).and_then(|l| l.as_str()).map(str::to_string),
            })
        })
        .collect();
    let height = p.f32_or("height", 48.0).clamp(24.0, 240.0);
    let mut n = Node::new(
        id.clone(),
        NodeKind::Plot(PlotData {
            series: vec![PlotSeries {
                id: nid(&id, "series"),
                name: String::new(),
                kind: PlotSeriesKind::Histogram,
                color: Some(if p.bool_or("muted", false) {
                    t.text_3
                } else {
                    t.ink_bg
                }),
                secondary_color: None,
                visible: true,
                dashed: false,
                stroke_width: None,
                points,
                candles: Vec::new(),
            }],
            show_grid: false,
            show_legend: false,
            crosshair: false,
            ..PlotData::default()
        }),
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Px(height);
    Ok(KitOutput::new(n))
}

/// `legend_row`: the key for whatever is drawn nearby.
///
/// `items` accepts `{ label, tone?, dashed? }`; the dot carries the tone and a
/// dashed item draws a hairline instead of a dot. Purely declarative.
pub fn legend_row(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let tone = match item.get("tone").and_then(Value::as_str) {
            Some("ok") => Tone::Ok,
            Some("warn") => Tone::Warn,
            Some("danger") => Tone::Danger,
            Some("info") => Tone::Info,
            _ => Tone::Neutral,
        };
        if item.get("dashed").and_then(Value::as_bool).unwrap_or(false) {
            let mut rule = Node::new(
                nid(&id, &format!("r{i}")),
                NodeKind::Surface {
                    style: BoxStyle::flat(t.tone(tone)),
                    interactive: false,
                    child: None,
                },
            );
            rule.width = SizeSpec::Px(12.0);
            rule.height = SizeSpec::Px(2.0);
            kids.push(rule);
        } else {
            kids.push(crate::kit::compose::led(
                &nid(&id, &format!("d{i}")),
                tone,
                6.0,
                t,
            ));
        }
        kids.push(text(
            nid(&id, &format!("l{i}")),
            label,
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    if kids.is_empty() {
        kids.push(text(nid(&id, "empty"), "", t.caption, t.text_4, false));
    }
    let mut n = row_fill(id, kids, 6.0, Align::Center);
    n.min_height = 18.0;
    Ok(KitOutput::new(n))
}

/// `sheet_header`: the grabber, the title and the way out.
///
/// Three hairlines form the grabber (a drag hint the host may make real), the
/// title is text-1 with an optional mono subtitle, and the close button reports
/// `dismiss` on `x`.
pub fn sheet_header(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut grab = Vec::new();
    for i in 0..3 {
        let mut l = Node::new(
            nid(&id, &format!("g{i}")),
            NodeKind::Surface {
                style: BoxStyle::flat(t.border_strong),
                interactive: false,
                child: None,
            },
        );
        l.width = SizeSpec::Px(if i == 1 { 18.0 } else { 22.0 });
        l.height = SizeSpec::Px(1.0);
        grab.push(l);
    }
    let x = nid(&id, "x");
    let mut head = vec![
        text(
            nid(&id, "t"),
            p.str("title").unwrap_or(""),
            t.label,
            t.text_1,
            false,
        ),
        spacer(nid(&id, "sp")),
        icon_button(x.clone(), "close", 12.0, t.text_3, t),
    ];
    if let Some(sub) = p.str("subtitle").filter(|s| !s.is_empty()) {
        head.insert(
            1,
            crate::kit::compose::mono(
                nid(&id, "s"),
                sub.to_string(),
                t.caption - 1.0,
                t.text_3,
                false,
            ),
        );
    }
    let mut kids = vec![
        col(nid(&id, "grab"), grab, 2.0, Align::Center),
        row_fill(nid(&id, "head"), head, 6.0, Align::Center),
    ];
    kids.shrink_to_fit();
    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(
        n,
        vec![KitHandle::new(x, KitEvent::Dismiss)],
    ))
}

/// `dialog_footer`: the action row, aligned like every other footer.
///
/// `actions` accepts strings or `{ label, primary?, danger?, disabled? }` and
/// renders right-aligned in order; `note` is quiet text on the left. Primary
/// actions are ink plates, danger ones oxide, and disabled actions report no
/// handle. Each enabled action reports a click handle indexed by position.
pub fn dialog_footer(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut plates = Vec::new();
    let mut handles = Vec::new();
    for (i, a) in p.array("actions").iter().enumerate() {
        let label = a
            .as_str()
            .or_else(|| a.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let primary = a.get("primary").and_then(Value::as_bool).unwrap_or(false);
        let danger = a.get("danger").and_then(Value::as_bool).unwrap_or(false);
        let disabled = a.get("disabled").and_then(Value::as_bool).unwrap_or(false);
        let aid = nid(&id, &format!("a{i}"));
        let (bg, fg) = if disabled {
            (None, t.text_4)
        } else if danger {
            (Some(t.danger), t.ink_fg)
        } else if primary {
            (Some(t.ink_bg), t.ink_fg)
        } else {
            (None, t.text_1)
        };
        let mut plate = Node::new(
            nid(&aid, "p"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg,
                    border: (!primary && !danger).then_some(t.border),
                    border_width: if primary || danger { 0.0 } else { 1.0 },
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
                children: vec![text(nid(&aid, "t"), label, t.caption, fg, false)],
            },
        );
        plate.min_height = t.control_h();
        plate.padding = Insets::xy(12.0, 0.0);
        plates.push(plate);
        if !disabled {
            handles.push(KitHandle::indexed(aid, KitEvent::Click, i));
        }
    }
    let mut line = Vec::new();
    if let Some(note) = p.str("note").filter(|s| !s.is_empty()) {
        line.push(text(nid(&id, "n"), note, t.caption - 1.0, t.text_4, true));
        line.push(spacer(nid(&id, "sp")));
    }
    let acts = row(nid(&id, "acts"), plates, 8.0, Align::Center);
    line.push(acts);
    let mut n = row_fill(id, line, 8.0, Align::Center);
    n.min_height = t.control_h();
    Ok(KitOutput::with_handles(n, handles))
}

/// `prompt_editor`: a template you write and variables you insert.
///
/// `value` is the template text; `variables` accepts names or
/// `{ name, default? }` and renders as insert chips (`v{i}` select handles).
/// The textarea reports `in` change, the mono counter reads
/// `len/max_len` (the limit is also passed to the textarea), and `error`
/// switches the field to the danger tone.
pub fn prompt_editor(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    use crate::ir::TextAreaData;
    let id = require_id(p)?;
    let value = p.str("value").unwrap_or("");
    let max_len = int_prop(p, "max_len", 4000).clamp(1, 100_000) as usize;
    let error = p.str("error").filter(|s| !s.is_empty());
    let len = value.chars().count();

    let mut kids = Vec::new();
    let mut handles = Vec::new();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "lab"), label, t.label, t.text_2, false));
    }

    let inid = nid(&id, "in");
    let mut area = Node::new(
        inid.clone(),
        NodeKind::TextArea(TextAreaData {
            value: value.to_string(),
            placeholder: p
                .str("placeholder")
                .unwrap_or("Write a prompt…")
                .to_string(),
            rows: int_prop(p, "rows", 3).clamp(1, 24) as u32,
            tone: if error.is_some() {
                Tone::Danger
            } else {
                Tone::Neutral
            },
            secure: false,
            max_len,
            keyboard: KeyboardHint::Text,
        }),
    );
    area.width = SizeSpec::Fill(1.0);
    area.height = SizeSpec::Auto;
    kids.push(area);
    handles.push(KitHandle::new(inid, KitEvent::Change));

    let vars = p.array("variables");
    if !vars.is_empty() {
        let mut chips = Vec::new();
        for (i, v) in vars.iter().enumerate() {
            let name = v
                .as_str()
                .or_else(|| v.get("name").and_then(Value::as_str))
                .unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let vid = nid(&id, &format!("v{i}"));
            let label = format!("{{{name}}}");
            let mut btn = pressable(
                vid.clone(),
                chip(&nid(&vid, "c"), &label, Tone::Neutral, t, true),
                false,
            );
            btn.min_height = t.control_h();
            chips.push(btn);
            handles.push(KitHandle::indexed(vid, KitEvent::Select, i));
        }
        kids.push(row_fill(nid(&id, "vars"), chips, 6.0, Align::Center));
    }

    let mut foot = Vec::new();
    if let Some(e) = error {
        foot.push(text(nid(&id, "err"), e, t.caption, t.danger, true));
    }
    foot.push(spacer(nid(&id, "sp")));
    foot.push(crate::kit::compose::mono(
        nid(&id, "n"),
        format!("{len}/{max_len}"),
        t.caption - 1.0,
        if len > max_len { t.danger } else { t.text_4 },
        false,
    ));
    kids.push(row_fill(nid(&id, "foot"), foot, 6.0, Align::Center));

    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `context_badges`: the model, the window and the price in one strip.
///
/// Each present field renders as a mono pill: `model`, `context` (e.g.
/// `128k`), `cost`. Purely declarative.
pub fn context_badges(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    for (i, (key, fallback)) in [("model", ""), ("context", ""), ("cost", "")]
        .iter()
        .enumerate()
    {
        let Some(v) = p.str(key).filter(|s| !s.is_empty()) else {
            continue;
        };
        let _ = fallback;
        let bid = nid(&id, &format!("b{i}"));
        let mut pill = Node::new(
            bid.clone(),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: Some(t.surface_1),
                    border: Some(t.border),
                    border_width: 1.0,
                    radius: [999.0; 4],
                    ..BoxStyle::default()
                }),
                children: vec![crate::kit::compose::mono(
                    nid(&bid, "t"),
                    v.to_string(),
                    t.caption - 2.0,
                    t.text_3,
                    false,
                )],
            },
        );
        pill.padding = Insets::xy(7.0, 2.0);
        pill.min_height = 18.0;
        kids.push(pill);
    }
    if kids.is_empty() {
        kids.push(text(nid(&id, "empty"), "", t.caption, t.text_4, false));
    }
    let mut n = row_fill(id, kids, 6.0, Align::Center);
    n.min_height = 20.0;
    Ok(KitOutput::new(n))
}

/// `tool_result`: what a tool returned, next to how it went.
///
/// `tool` is the mono path, `status` is `ok`/`error`/`running`, `ms` the
/// duration. Structured `output` is handed to [`json_viewer`]; text output is
/// shown as mono lines. On `error`, `retry` (default true) adds a Retry action
/// reporting a click.
pub fn tool_result(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let status = p.str("status").unwrap_or("ok");
    let (tone, stamp) = match status {
        "error" => (Tone::Danger, "failed"),
        "running" => (Tone::Info, "running"),
        _ => (Tone::Ok, "ok"),
    };
    let mut handles = Vec::new();

    let mut head = vec![
        crate::kit::compose::icon(nid(&id, "i"), "box", 11.0, t.text_4),
        crate::kit::compose::mono(
            nid(&id, "tool"),
            p.str("tool").unwrap_or("tool").to_string(),
            t.caption - 1.0,
            t.text_2,
            false,
        ),
        crate::kit::compose::mono(
            nid(&id, "st"),
            stamp.to_string(),
            t.caption - 1.0,
            t.tone(tone),
            false,
        ),
        spacer(nid(&id, "sp")),
    ];
    if let Some(ms) = p.get("ms").and_then(Value::as_u64) {
        head.push(crate::kit::compose::mono(
            nid(&id, "ms"),
            format_ms(ms),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    let mut kids = vec![row_fill(nid(&id, "head"), head, 6.0, Align::Center)];

    match p.get("output") {
        Some(v @ (Value::Object(_) | Value::Array(_))) => {
            let out = json_viewer(
                &Props::new(&serde_json::json!({
                    "id": nid(&id, "out"),
                    "value": v,
                    "max_rows": 40,
                })),
                t,
            )?;
            handles.extend(out.handles);
            kids.push(out.node);
        }
        Some(Value::String(sv)) if !sv.is_empty() => {
            for (i, line) in sv.lines().enumerate() {
                kids.push(crate::kit::compose::mono(
                    nid(&id, &format!("l{i}")),
                    line.to_string(),
                    t.caption - 1.0,
                    t.text_2,
                    false,
                ));
            }
        }
        _ => {}
    }

    if status == "error" && p.bool_or("retry", true) {
        let rid = nid(&id, "retry");
        kids.push(text_action(rid.clone(), "Retry", t.text_1, t));
        handles.push(KitHandle::new(rid, KitEvent::Click));
    }

    let mut n = col(id, kids, 4.0, Align::Stretch);
    n.padding = Insets::all(8.0);
    n.height = SizeSpec::Auto;
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_1),
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `agent_plan`: the numbered plan, with the done ones struck through.
///
/// `steps` accepts strings or `{ title, status }` where `status` is `done`,
/// `active`, `pending` (default) or `blocked`. Done rows get a check and a
/// struck title, the active row an ink dot, blocked rows the danger tone. Each
/// row reports a `select` handle so a host can jump to it.
pub fn agent_plan(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut rows = Vec::new();
    let mut handles = Vec::new();
    let mut done = 0usize;
    for (i, item) in p.array("steps").iter().enumerate() {
        let (title, status) = match item {
            Value::String(v) => (v.as_str(), "pending"),
            Value::Object(_) => (
                item.get("title").and_then(Value::as_str).unwrap_or(""),
                item.get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("pending"),
            ),
            _ => ("", "pending"),
        };
        if title.is_empty() {
            continue;
        }
        let rid = nid(&id, &format!("s{i}"));
        let is_done = status == "done";
        done += is_done as usize;
        let (glyph, color) = match status {
            "done" => ("check", t.ok),
            "active" => ("dot", t.text_1),
            "blocked" => ("error", t.danger),
            _ => ("circle", t.text_4),
        };
        let line = vec![
            crate::kit::compose::icon(nid(&rid, "g"), glyph, 11.0, color),
            text(
                nid(&rid, "t"),
                title,
                t.body,
                if is_done {
                    t.text_3
                } else if status == "blocked" {
                    t.danger
                } else {
                    t.text_1
                },
                true,
            ),
        ];
        let row = row_fill(nid(&rid, "in"), line, 8.0, Align::Start);
        rows.push(pressable(rid.clone(), row, false));
        handles.push(KitHandle::indexed(rid, KitEvent::Select, i));
    }
    let total = handles.len();
    let mut kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "title"), title, t.label, t.text_1, false));
    }
    if rows.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "No plan",
            t.caption,
            t.text_4,
            false,
        ));
    } else {
        kids.extend(rows);
        kids.push(crate::kit::compose::mono(
            nid(&id, "n"),
            format!("{done}/{total} done"),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `mention_input`: a composer field where `@` opens a filtered list.
///
/// `mentions` accepts strings or `{ label, meta? }`; `query` filters them
/// (case-insensitive) and `max` caps rows. The input reports `in` change;
/// each row reports `m{i}` select indexed by source position.
pub fn mention_input(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let query = p.str("query").unwrap_or("").to_lowercase();
    let max = int_prop(p, "max", 6).clamp(1, 32) as usize;

    let inid = nid(&id, "in");
    let mut input = Node::new(
        inid.clone(),
        NodeKind::Input {
            value: p.str("value").unwrap_or("").to_string(),
            placeholder: p
                .str("placeholder")
                .unwrap_or("Type @ to mention")
                .to_string(),
            tone: Tone::Neutral,
            keyboard: KeyboardHint::Text,
            prefix_icon: None,
            clearable: false,
            error: None,
        },
    );
    input.width = SizeSpec::Fill(1.0);
    input.height = SizeSpec::Px(t.control_h());
    let mut handles = vec![KitHandle::new(inid, KitEvent::Change)];
    let mut kids = vec![row_fill(nid(&id, "row"), vec![input], 0.0, Align::Center)];

    let mut rows = Vec::new();
    for (src, item) in p.array("mentions").iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() || (!query.is_empty() && !label.to_lowercase().contains(&query)) {
            continue;
        }
        if rows.len() == max {
            break;
        }
        let rid = nid(&id, &format!("m{src}"));
        let mut line = vec![
            crate::kit::compose::mono(nid(&rid, "at"), "@".to_string(), t.caption, t.text_4, false),
            text(nid(&rid, "t"), label, t.label, t.text_1, false),
        ];
        if let Some(meta) = item.get("meta").and_then(Value::as_str) {
            line.push(spacer(nid(&rid, "sp")));
            line.push(crate::kit::compose::mono(
                nid(&rid, "m"),
                meta.to_string(),
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        rows.push(row_fill(nid(&rid, "in"), line, 6.0, Align::Center));
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }
    if rows.is_empty() {
        kids.push(text(
            nid(&id, "empty"),
            "No matches",
            t.caption,
            t.text_4,
            false,
        ));
    } else {
        kids.push(col(nid(&id, "list"), rows, 2.0, Align::Stretch));
    }

    let mut n = col(id, kids, 4.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `chat_attachment`: a file riding along with a message.
///
/// `name` is required; `size` and `kind` (`image`, `code`, `file`) are stamps,
/// `progress` (`0..=1`) renders an upload bar and `removable` adds a close
/// button reporting `dismiss` on `x`.
pub fn chat_attachment(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let kind = p.str("kind").unwrap_or("file");
    let icon = match kind {
        "image" => "image",
        "code" => "code",
        _ => "file-text",
    };
    let mut kids = vec![row_fill(
        nid(&id, "row"),
        vec![
            crate::kit::compose::icon(nid(&id, "i"), icon, 13.0, t.text_3),
            text(
                nid(&id, "t"),
                p.str("name").unwrap_or(""),
                t.label,
                t.text_1,
                false,
            ),
            spacer(nid(&id, "sp")),
            crate::kit::compose::mono(
                nid(&id, "s"),
                p.str("size").unwrap_or("").to_string(),
                t.caption - 1.0,
                t.text_4,
                false,
            ),
        ],
        8.0,
        Align::Center,
    )];
    if let Some(progress) = p.get("progress").and_then(Value::as_f64) {
        let mut bar = Node::new(
            nid(&id, "bar"),
            NodeKind::Progress(ProgressData {
                value: (progress as f32).clamp(0.0, 1.0),
                variant: ProgressVariant::Linear,
                tone: Tone::Neutral,
                label: None,
                indeterminate: false,
            }),
        );
        bar.width = SizeSpec::Fill(1.0);
        bar.height = SizeSpec::Px(3.0);
        kids.push(bar);
    }

    let mut handles = Vec::new();
    let mut line = kids;
    if p.bool_or("removable", false) {
        let xid = nid(&id, "x");
        line.push(icon_button(xid.clone(), "close", 10.0, t.text_3, t));
        handles.push(KitHandle::new(xid, KitEvent::Dismiss));
    }
    let mut n = col(id, line, 4.0, Align::Stretch);
    n.padding = Insets::all(6.0);
    n.height = SizeSpec::Auto;
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `sort_header`: a table column title that shows its sort state.
///
/// `direction` is `asc`, `desc` or absent (unsorted). The caret only exists
/// when sorted, and the whole header reports a `click` unless disabled.
pub fn sort_header(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let direction = p.str("direction").unwrap_or("");
    let disabled = p.bool_or("disabled", false);

    let mut line = vec![text(
        nid(&id, "t"),
        p.str("label").unwrap_or(""),
        t.caption,
        if disabled { t.text_4 } else { t.text_2 },
        false,
    )];
    match direction {
        "asc" => line.push(crate::kit::compose::icon(
            nid(&id, "c"),
            "chevron-up",
            9.0,
            t.text_1,
        )),
        "desc" => line.push(crate::kit::compose::icon(
            nid(&id, "c"),
            "chevron-down",
            9.0,
            t.text_1,
        )),
        _ => line.push(crate::kit::compose::mono(
            nid(&id, "n"),
            p.str("type").unwrap_or("").to_string(),
            t.caption - 2.0,
            t.text_4,
            false,
        )),
    }
    let mut n = row_fill(id.clone(), line, 4.0, Align::Center);
    n.min_height = 28.0;
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Click)]
    };
    Ok(KitOutput::with_handles(n, handles))
}

/// `bulk_action_bar`: what you can do to what you selected.
///
/// `count` is the selection size (0 hides the bar's actions but keeps a
/// count of zero visible), `actions` accepts strings or
/// `{ label, danger?, disabled? }` and each enabled one reports a click by
/// index; `clear` reports a dismiss on `clear`.
pub fn bulk_action_bar(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let count = int_prop(p, "count", 0).max(0);
    let mut handles = Vec::new();

    let mut line = vec![crate::kit::compose::mono(
        nid(&id, "n"),
        format!("{count} selected"),
        t.caption,
        if count > 0 { t.text_1 } else { t.text_4 },
        true,
    )];
    line.push(spacer(nid(&id, "sp")));
    if count > 0 {
        for (i, a) in p.array("actions").iter().enumerate() {
            let label = a
                .as_str()
                .or_else(|| a.get("label").and_then(Value::as_str))
                .unwrap_or("");
            if label.is_empty() {
                continue;
            }
            let danger = a.get("danger").and_then(Value::as_bool).unwrap_or(false);
            let disabled = a.get("disabled").and_then(Value::as_bool).unwrap_or(false);
            let aid = nid(&id, &format!("a{i}"));
            let mut plate = Node::new(
                nid(&aid, "p"),
                NodeKind::Stack {
                    align: StackAlign::Center,
                    gap: 0.0,
                    style: Some(BoxStyle {
                        bg: danger.then_some(t.danger),
                        border: (!danger).then_some(t.border),
                        border_width: if danger { 0.0 } else { 1.0 },
                        radius: [t.radius_control; 4],
                        ..BoxStyle::default()
                    }),
                    children: vec![text(
                        nid(&aid, "t"),
                        label,
                        t.caption,
                        if disabled {
                            t.text_4
                        } else if danger {
                            t.ink_fg
                        } else {
                            t.text_1
                        },
                        false,
                    )],
                },
            );
            plate.min_height = 30.0;
            plate.padding = Insets::xy(10.0, 0.0);
            line.push(plate);
            if !disabled {
                handles.push(KitHandle::indexed(aid, KitEvent::Click, i));
            }
        }
        let cid = nid(&id, "clear");
        line.push(icon_button(cid.clone(), "close", 11.0, t.text_3, t));
        handles.push(KitHandle::new(cid, KitEvent::Dismiss));
    }

    let mut n = row_fill(id, line, 8.0, Align::Center);
    n.min_height = t.control_h();
    n.padding = Insets::xy(10.0, 0.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_1),
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `checkbox_card`: a checkbox whose whole card is the target.
///
/// `checked` fills the box and gives the card an ink border; `description` and
/// `meta` add a second line and a mono stamp. Reports a `change` handle on the
/// card unless disabled — there is no separate small checkbox target.
pub fn checkbox_card(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let checked = p.bool_or("checked", false);
    let disabled = p.bool_or("disabled", false);

    let mut copy = vec![text(
        nid(&id, "t"),
        p.str("label").unwrap_or(""),
        t.label,
        if disabled { t.text_4 } else { t.text_1 },
        false,
    )];
    if let Some(desc) = p.str("description").filter(|s| !s.is_empty()) {
        copy.push(text(nid(&id, "d"), desc, t.caption, t.text_3, true));
    }
    let mut line = vec![
        check_box(&nid(&id, "c"), checked, t),
        col(nid(&id, "c2"), copy, 2.0, Align::Stretch),
    ];
    if let Some(meta) = p.str("meta").filter(|s| !s.is_empty()) {
        line.push(spacer(nid(&id, "sp")));
        line.push(crate::kit::compose::mono(
            nid(&id, "m"),
            meta.to_string(),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let mut plate = row_fill(nid(&id, "p"), line, 10.0, Align::Center);
    plate.padding = Insets::all(10.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(if checked { t.ink_bg } else { t.border }),
            border_width: if checked { 1.5 } else { 1.0 },
            radius: [t.radius_card; 4],
            ..BoxStyle::default()
        }),
    );
    let mut card = pressable(id.clone(), plate, false);
    card.min_height = t.control_h();
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Change)]
    };
    Ok(KitOutput::with_handles(card, handles))
}

/// `notice_bar`: a full-width tone bar with one message and its exits.
///
/// `tone` is `info`/`success`/`warning`/`error` (or `neutral`); the LED and the
/// left border carry it, the plate stays a surface. `action` reports a click,
/// `dismiss` a dismiss on `x`.
pub fn notice_bar(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let (tone, led_tone) = match p.str("tone") {
        Some("success") | Some("ok") => (Tone::Ok, Tone::Ok),
        Some("warning") | Some("warn") => (Tone::Warn, Tone::Warn),
        Some("error") | Some("danger") => (Tone::Danger, Tone::Danger),
        Some("info") => (Tone::Info, Tone::Info),
        _ => (Tone::Neutral, Tone::Neutral),
    };
    let mut line = vec![
        crate::kit::compose::led(&nid(&id, "l"), led_tone, 6.0, t),
        text(
            nid(&id, "t"),
            p.str("text").or_else(|| p.str("label")).unwrap_or(""),
            t.caption,
            t.text_2,
            true,
        ),
        spacer(nid(&id, "sp")),
    ];
    let mut handles = Vec::new();
    if let Some(action) = p.str("action").filter(|s| !s.is_empty()) {
        let aid = nid(&id, "a");
        line.push(text_action(aid.clone(), action, t.text_1, t));
        handles.push(KitHandle::new(aid, KitEvent::Click));
    }
    if p.bool_or("dismiss", false) {
        let xid = nid(&id, "x");
        line.push(icon_button(xid.clone(), "close", 11.0, t.text_3, t));
        handles.push(KitHandle::new(xid, KitEvent::Dismiss));
    }
    let mut n = row_fill(id, line, 8.0, Align::Center);
    n.min_height = t.control_h();
    n.padding = Insets::xy(10.0, 0.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_1),
            border: Some(t.tone(tone)),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `run_header`: the identity of one agent run.
///
/// Shows the mono run id, a status LED with its word (`running`, `done`,
/// `failed`, `cancelled`), the elapsed time and the model stamp. `actions`
/// accepts strings or `{ label, primary? }` and each reports a click by index.
pub fn run_header(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let status = p.str("status").unwrap_or("running");
    let (tone, word) = match status {
        "done" | "ok" => (Tone::Ok, "done"),
        "failed" | "error" => (Tone::Danger, "failed"),
        "cancelled" => (Tone::Neutral, "cancelled"),
        _ => (Tone::Info, "running"),
    };
    let mut line = vec![
        crate::kit::compose::led(&nid(&id, "l"), tone, 6.0, t),
        crate::kit::compose::mono(
            nid(&id, "id"),
            p.str("run").unwrap_or("run").to_string(),
            t.caption,
            t.text_1,
            true,
        ),
        text(nid(&id, "st"), word, t.caption - 1.0, t.text_3, false),
    ];
    if let Some(ms) = p.get("ms").and_then(Value::as_u64) {
        line.push(crate::kit::compose::mono(
            nid(&id, "ms"),
            format_ms(ms),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    if let Some(model) = p.str("model").filter(|s| !s.is_empty()) {
        line.push(crate::kit::compose::mono(
            nid(&id, "m"),
            model.to_string(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    line.push(spacer(nid(&id, "sp")));
    let mut handles = Vec::new();
    for (i, a) in p.array("actions").iter().enumerate() {
        let label = a
            .as_str()
            .or_else(|| a.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let primary = a.get("primary").and_then(Value::as_bool).unwrap_or(false);
        let aid = nid(&id, &format!("a{i}"));
        let mut plate = Node::new(
            nid(&aid, "p"),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: primary.then_some(t.ink_bg),
                    border: (!primary).then_some(t.border),
                    border_width: if primary { 0.0 } else { 1.0 },
                    radius: [t.radius_control; 4],
                    ..BoxStyle::default()
                }),
                children: vec![text(
                    nid(&aid, "t"),
                    label,
                    t.caption,
                    if primary { t.ink_fg } else { t.text_1 },
                    false,
                )],
            },
        );
        plate.min_height = 26.0;
        plate.padding = Insets::xy(10.0, 0.0);
        line.push(plate);
        handles.push(KitHandle::indexed(aid, KitEvent::Click, i));
    }
    let mut n = row_fill(id, line, 8.0, Align::Center);
    n.min_height = t.control_h();
    n.padding = Insets::xy(10.0, 0.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    Ok(KitOutput::with_handles(n, handles))
}

/// `agent_team`: who is in the run, and what each one is doing.
///
/// `members` accepts `{ name, role?, status? }`; `status` is
/// `active`/`idle`/`done`/`error`, carried by an LED and a word. Each row
/// reports a `select` handle by source index.
pub fn agent_team(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut rows = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("members").iter().enumerate() {
        let name = item
            .as_str()
            .or_else(|| item.get("name").and_then(Value::as_str))
            .unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let role = item.get("role").and_then(Value::as_str);
        let status = item.get("status").and_then(Value::as_str).unwrap_or("idle");
        let (tone, word) = match status {
            "active" => (Tone::Info, "active"),
            "done" => (Tone::Ok, "done"),
            "error" => (Tone::Danger, "error"),
            _ => (Tone::Neutral, "idle"),
        };
        let rid = nid(&id, &format!("m{src}"));
        let mut line = vec![text(nid(&rid, "t"), name, t.label, t.text_1, false)];
        if let Some(role) = role {
            line.push(crate::kit::compose::mono(
                nid(&rid, "r"),
                role.to_string(),
                t.caption - 2.0,
                t.text_4,
                false,
            ));
        }
        line.push(spacer(nid(&rid, "sp")));
        line.push(crate::kit::compose::led(&nid(&rid, "l"), tone, 5.0, t));
        line.push(text(nid(&rid, "s"), word, t.caption - 1.0, t.text_3, false));
        rows.push(row_fill(nid(&rid, "in"), line, 8.0, Align::Center));
        handles.push(KitHandle::indexed(rid, KitEvent::Select, src));
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "No agents",
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut n = col(id, rows, 4.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `toggle_group`: a row of independent toggles sharing one plate.
///
/// `options` accepts `{ label, icon?, pressed?, disabled? }`; each enabled
/// option reports a `click` handle by source index. `multi` (default true)
/// only documents intent: pressed states are host-owned either way.
pub fn toggle_group(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut cells = Vec::new();
    let mut handles = Vec::new();
    for (src, item) in p.array("options").iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        if label.is_empty() {
            continue;
        }
        let pressed = item
            .get("pressed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let disabled = item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let oid = nid(&id, &format!("o{src}"));
        let mut line = Vec::new();
        if let Some(icon) = item.get("icon").and_then(Value::as_str) {
            line.push(crate::kit::compose::icon(
                nid(&oid, "i"),
                icon,
                12.0,
                if pressed { t.ink_fg } else { t.text_2 },
            ));
        }
        line.push(text(
            nid(&oid, "t"),
            label,
            t.caption,
            if disabled {
                t.text_4
            } else if pressed {
                t.ink_fg
            } else {
                t.text_2
            },
            false,
        ));
        let mut plate = row_fill(nid(&oid, "p"), line, 5.0, Align::Center);
        plate.padding = Insets::xy(9.0, 0.0);
        plate.min_height = t.control_h() - 4.0;
        set_style(
            &mut plate,
            Some(BoxStyle {
                bg: pressed.then_some(t.ink_bg),
                radius: [t.radius_control - 2.0; 4],
                ..BoxStyle::default()
            }),
        );
        let mut btn = pressable(oid.clone(), plate, false);
        btn.min_height = t.control_h() - 4.0;
        cells.push(btn);
        if !disabled {
            handles.push(KitHandle::indexed(oid, KitEvent::Click, src));
        }
    }
    let mut n = row_fill(id, cells, 2.0, Align::Center);
    n.padding = Insets::all(2.0);
    n.min_height = t.control_h();
    set_style(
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

/// `tour_steps`: the whole onboarding tour, not just the current card.
///
/// `steps` accepts `{ title, body? }`; `active` clamps. The active row shows its
/// body and an ink rail, other rows collapse to their title. `next` click and
/// `skip` dismiss are always offered; `finish_label` renames the last action.
pub fn tour_steps(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let steps = p.array("steps");
    let total = steps.len().max(1);
    let active = int_prop(p, "active", 0).clamp(0, total as i64 - 1) as usize;

    let mut rows = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        let title = step.get("title").and_then(Value::as_str).unwrap_or("");
        if title.is_empty() {
            continue;
        }
        let on = i == active;
        let rid = nid(&id, &format!("s{i}"));
        let mut line = vec![
            crate::kit::compose::mono(
                nid(&rid, "n"),
                format!("{:02}", i + 1),
                t.caption - 2.0,
                if on { t.text_1 } else { t.text_4 },
                false,
            ),
            text(
                nid(&rid, "t"),
                title,
                t.label,
                if on { t.text_1 } else { t.text_3 },
                false,
            ),
        ];
        if on {
            if let Some(body) = step.get("body").and_then(Value::as_str) {
                line.push(spacer(nid(&rid, "sp")));
                line.push(text(nid(&rid, "b"), body, t.caption, t.text_3, true));
            }
        }
        let mut row = col(
            nid(&rid, "in"),
            vec![row_fill(nid(&rid, "h"), line, 8.0, Align::Center)],
            0.0,
            Align::Stretch,
        );
        if on {
            row = col(nid(&rid, "in"), vec![row], 0.0, Align::Stretch);
            set_style(
                &mut row,
                Some(BoxStyle {
                    border: Some(t.ink_bg),
                    border_width: 2.0,
                    radius: [1.0; 4],
                    ..BoxStyle::default()
                }),
            );
        }
        rows.push(row);
    }

    let next = nid(&id, "next");
    let skip = nid(&id, "skip");
    let actions = row_fill(
        nid(&id, "acts"),
        vec![
            text_action(skip.clone(), "Skip", t.text_3, t),
            text_action(
                next.clone(),
                if active + 1 == total {
                    p.str("finish_label").unwrap_or("Finish")
                } else {
                    "Next"
                },
                t.text_1,
                t,
            ),
        ],
        12.0,
        Align::End,
    );
    rows.push(actions);

    let mut n = col(id, rows, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(
        n,
        vec![
            KitHandle::new(next, KitEvent::Click),
            KitHandle::new(skip, KitEvent::Dismiss),
        ],
    ))
}

/// `command_item`: one row of a command palette.
///
/// `icon` (optional), `label`, optional `subtitle`, a right-aligned mono
/// `shortcut` list rendered as keycaps, and an `active` state that lifts the
/// row onto `surface_1` with an ink rail. Reports a `select` handle unless
/// `disabled`.
pub fn command_item(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let active = p.bool_or("active", false);
    let disabled = p.bool_or("disabled", false);

    let mut line = Vec::new();
    if let Some(icon) = p.str("icon").filter(|s| !s.is_empty()) {
        line.push(crate::kit::compose::icon(
            nid(&id, "i"),
            icon,
            13.0,
            if disabled { t.text_4 } else { t.text_3 },
        ));
    }
    line.push(text(
        nid(&id, "t"),
        p.str("label").unwrap_or(""),
        t.label,
        if disabled { t.text_4 } else { t.text_1 },
        false,
    ));
    if let Some(sub) = p.str("subtitle").filter(|s| !s.is_empty()) {
        line.push(crate::kit::compose::mono(
            nid(&id, "sub"),
            sub.to_string(),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    line.push(spacer(nid(&id, "sp")));
    let keys: Vec<Node> = p
        .array("shortcut")
        .iter()
        .enumerate()
        .filter_map(|(i, k)| {
            let label = k.as_str()?;
            Some(keycap(&nid(&id, &format!("k{i}")), label, t))
        })
        .collect();
    line.extend(keys);

    let mut row = row_fill(nid(&id, "p"), line, 8.0, Align::Center);
    row.height = SizeSpec::Px(t.control_h());
    row.padding = Insets::xy(10.0, 0.0);
    if active {
        set_style(
            &mut row,
            Some(BoxStyle {
                bg: Some(t.surface_1),
                border: Some(t.ink_bg),
                border_width: 2.0,
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
    }
    let out = if disabled {
        row
    } else {
        pressable(id.clone(), row, false)
    };
    let handles = if disabled {
        Vec::new()
    } else {
        vec![KitHandle::new(id, KitEvent::Select)]
    };
    Ok(KitOutput::with_handles(out, handles))
}

fn keycap(id: &str, label: &str, t: &Tokens) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.surface_2),
                border: Some(t.border),
                border_width: 1.0,
                radius: [3.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![crate::kit::compose::mono(
                nid(id, "t"),
                label.to_string(),
                t.caption - 2.0,
                t.text_2,
                false,
            )],
        },
    );
    n.padding = Insets::xy(4.0, 1.0);
    n
}

/// `kbd_combo`: a shortcut as a row of keycaps, with an action name.
///
/// `keys` is a list of strings (`["⌘", "K"]`); `label` describes the action in
/// plain text after the caps.
pub fn kbd_combo(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids: Vec<Node> = p
        .array("keys")
        .iter()
        .enumerate()
        .filter_map(|(i, k)| {
            k.as_str()
                .map(|label| keycap(&nid(&id, &format!("k{i}")), label, t))
        })
        .collect();
    if let Some(label) = p.str("label").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "l"), label, t.caption, t.text_3, false));
    }
    if kids.is_empty() {
        kids.push(text(nid(&id, "empty"), "", t.caption, t.text_4, false));
    }
    let mut n = row_fill(id, kids, 5.0, Align::Center);
    n.min_height = 18.0;
    Ok(KitOutput::new(n))
}

/// `timeline_scrubber`: a slider with a mono playhead and tick labels.
///
/// `value` clamps into `min..=max` and the playhead stamp formats with
/// `format` (`time` → `m:ss`, `percent` → `n%`, else the raw number). The
/// slider is the engine's own `Slider` node; `ticks` renders mono labels under
/// it and `marks` draws small hairlines at those fractions.
pub fn timeline_scrubber(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let min = p.f32_or("min", 0.0);
    let max = p.f32_or("max", 100.0);
    let (min, max) = if max <= min {
        (min, min + 1.0)
    } else {
        (min, max)
    };
    let value = p.f32_or("value", min).clamp(min, max);
    let format = p.str("format").unwrap_or("number");
    let stamp = match format {
        "time" => {
            let secs = value.max(0.0) as u64;
            format!("{}:{:02}", secs / 60, secs % 60)
        }
        "percent" => format!("{:.0}%", (value - min) / (max - min) * 100.0),
        _ => format!("{value:.0}"),
    };

    let mut slider = Node::new(
        nid(&id, "sl"),
        NodeKind::Slider(SliderData {
            value,
            min,
            max,
            step: p.f32_or("step", 0.0),
            tone: Tone::Neutral,
            label: None,
            show_value: false,
        }),
    );
    slider.width = SizeSpec::Fill(1.0);
    slider.height = SizeSpec::Px(t.control_h());

    let mut kids = vec![row_fill(
        nid(&id, "head"),
        vec![
            crate::kit::compose::mono(nid(&id, "v"), stamp, t.caption, t.text_1, true),
            spacer(nid(&id, "sp")),
            crate::kit::compose::mono(
                nid(&id, "r"),
                format!("{min:.0}–{max:.0}"),
                t.caption - 2.0,
                t.text_4,
                false,
            ),
        ],
        8.0,
        Align::Center,
    )];

    let marks = p.array("marks");
    if !marks.is_empty() {
        let mut cols = Vec::new();
        for (i, m) in marks.iter().enumerate() {
            let frac = m
                .get("at")
                .and_then(Value::as_f64)
                .or_else(|| m.as_f64())
                .unwrap_or(0.0)
                .clamp(0.0, 1.0) as f32;
            let mut tick = Node::new(
                nid(&id, &format!("mk{i}")),
                NodeKind::Surface {
                    style: BoxStyle::flat(if frac <= (value - min) / (max - min) {
                        t.text_3
                    } else {
                        t.border
                    }),
                    interactive: false,
                    child: None,
                },
            );
            tick.width = SizeSpec::Fill(frac);
            tick.height = SizeSpec::Px(3.0);
            cols.push(tick);
            let mut rest = Node::new(nid(&id, &format!("mr{i}")), NodeKind::Spacer);
            rest.width = SizeSpec::Fill(1.0 - frac);
            cols.push(rest);
        }
        kids.push(row_fill(nid(&id, "marks"), cols, 0.0, Align::Center));
    }

    kids.push(slider);

    let ticks = p.array("ticks");
    if !ticks.is_empty() {
        let labels: Vec<Node> = ticks
            .iter()
            .enumerate()
            .map(|(i, tk)| {
                let mut l = col(
                    nid(&id, &format!("tk{i}")),
                    vec![crate::kit::compose::mono(
                        nid(&id, &format!("tk{i}_t")),
                        tk.as_str().unwrap_or("").to_string(),
                        t.caption - 2.0,
                        t.text_4,
                        false,
                    )],
                    0.0,
                    Align::Center,
                );
                l.width = SizeSpec::Fill(1.0);
                l
            })
            .collect();
        kids.push(row_fill(nid(&id, "ticks"), labels, 0.0, Align::Center));
    }

    let mut n = col(id, kids, 4.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `rule_builder`: conditions joined by one operator.
///
/// `conditions` accept `{ field, op, value }`; `fields` and `ops` are the
/// option lists (strings or `{ label }`). Each row exposes `f{i}` (field
/// select), `o{i}` (operator select), `v{i}` (value change) and `x{i}`
/// (remove dismiss). The joiner toggles between `AND`/`OR` (`joiner` click)
/// and `add` appends a row. `max` caps rows.
pub fn rule_builder(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let fields: Vec<&str> = p.array("fields").iter().filter_map(label_of).collect();
    let ops: Vec<&str> = p.array("ops").iter().filter_map(label_of).collect();
    let joiner = if p.str("joiner").unwrap_or("AND") == "OR" {
        "OR"
    } else {
        "AND"
    };
    let max = int_prop(p, "max", 8).clamp(1, 32) as usize;
    let mut handles = Vec::new();

    let jid = nid(&id, "joiner");
    let mut joiner_plate = Node::new(
        nid(&jid, "p"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: Some(t.surface_1),
                border: Some(t.border),
                border_width: 1.0,
                radius: [999.0; 4],
                ..BoxStyle::default()
            }),
            children: vec![crate::kit::compose::mono(
                nid(&jid, "t"),
                joiner.to_string(),
                t.caption - 2.0,
                t.text_2,
                true,
            )],
        },
    );
    joiner_plate.padding = Insets::xy(8.0, 3.0);
    joiner_plate.min_width = 40.0;
    let mut joiner_btn = pressable(jid.clone(), joiner_plate, false);
    joiner_btn.min_height = 24.0;
    handles.push(KitHandle::new(jid, KitEvent::Click));

    let mut rows = Vec::new();
    for (i, cond) in p.array("conditions").iter().take(max).enumerate() {
        let field = cond
            .get("field")
            .and_then(label_of)
            .unwrap_or_else(|| fields.first().copied().unwrap_or(""));
        let op = cond
            .get("op")
            .and_then(label_of)
            .unwrap_or_else(|| ops.first().copied().unwrap_or(""));
        let value = cond.get("value").and_then(Value::as_str).unwrap_or("");
        let rid = nid(&id, &format!("r{i}"));
        let mut line = vec![
            select_cell(&nid(&rid, "f"), field, t),
            select_cell(&nid(&rid, "o"), op, t),
            input_cell(&nid(&rid, "v"), value, "Value", t, false),
            icon_button(nid(&rid, "x"), "close", 10.0, t.text_3, t),
        ];
        line.shrink_to_fit();
        rows.push(row_fill(nid(&rid, "in"), line, 6.0, Align::Center));
        handles.push(KitHandle::indexed(nid(&rid, "f"), KitEvent::Select, i));
        handles.push(KitHandle::indexed(nid(&rid, "o"), KitEvent::Select, i));
        handles.push(KitHandle::new(nid(&rid, "v"), KitEvent::Change));
        handles.push(KitHandle::indexed(nid(&rid, "x"), KitEvent::Dismiss, i));
    }
    if rows.is_empty() {
        rows.push(text(
            nid(&id, "empty"),
            "No conditions",
            t.caption,
            t.text_4,
            false,
        ));
    }

    let aid = nid(&id, "add");
    let mut add = pressable(
        aid.clone(),
        row_fill(
            nid(&aid, "p"),
            vec![
                crate::kit::compose::icon(nid(&aid, "i"), "plus", 10.0, t.text_3),
                text(nid(&aid, "t"), "Add condition", t.caption, t.text_3, false),
            ],
            5.0,
            Align::Center,
        ),
        false,
    );
    add.min_height = 28.0;
    handles.push(KitHandle::new(aid, KitEvent::Click));

    let row_id = nid(&id, "jrow");
    let rows_id = nid(&id, "rows");
    let arow_id = nid(&id, "arow");
    let mut n = col(
        id,
        vec![
            row_fill(row_id, vec![joiner_btn], 0.0, Align::Start),
            col(rows_id, rows, 4.0, Align::Stretch),
            row_fill(arow_id, vec![add], 0.0, Align::Start),
        ],
        6.0,
        Align::Stretch,
    );
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

fn label_of(v: &Value) -> Option<&str> {
    v.as_str()
        .or_else(|| v.get("label").and_then(Value::as_str))
}

fn select_cell(id: &str, value: &str, t: &Tokens) -> Node {
    let mut n = row_fill(
        nid(id, "p"),
        vec![
            text(nid(id, "t"), value, t.caption, t.text_1, false),
            crate::kit::compose::icon(nid(id, "c"), "chevron-down", 8.0, t.text_4),
        ],
        3.0,
        Align::Center,
    );
    n.padding = Insets::xy(7.0, 0.0);
    n.min_height = 28.0;
    n.width = SizeSpec::Fill(1.0);
    set_style(
        &mut n,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    n
}

/// `clip_badge`: short evidence for why an answer exists.
///
/// `index` is the bracket number, `source` the site or document, `snippet`
/// the quoted text (truncated to `max_chars` with an ellipsis), and `score`
/// an optional mono relevance stamp. Reports an `open` click.
pub fn clip_badge(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let index = int_prop(p, "index", 1).clamp(1, 99);
    let max_chars = int_prop(p, "max_chars", 120).clamp(4, 1000) as usize;
    let raw = p.str("snippet").or_else(|| p.str("text")).unwrap_or("");
    let snippet: String = if raw.chars().count() > max_chars {
        let mut out: String = raw.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    } else {
        raw.to_string()
    };

    let mut head = vec![crate::kit::compose::mono(
        nid(&id, "ix"),
        format!("[{index}]"),
        t.caption - 1.0,
        t.text_4,
        false,
    )];
    if let Some(source) = p.str("source").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "src"), source, t.caption, t.text_2, false));
    }
    head.push(spacer(nid(&id, "sp")));
    if let Some(score) = p.get("score").and_then(Value::as_f64) {
        head.push(crate::kit::compose::mono(
            nid(&id, "sc"),
            format!("{score:.2}"),
            t.caption - 2.0,
            t.text_4,
            false,
        ));
    }
    let mut kids = vec![row_fill(nid(&id, "head"), head, 6.0, Align::Center)];
    if !snippet.is_empty() {
        kids.push(text(nid(&id, "sn"), snippet, t.caption, t.text_3, true));
    }

    let open = nid(&id, "open");
    let mut plate = col(nid(&id, "p"), kids, 4.0, Align::Stretch);
    plate.padding = Insets::all(8.0);
    set_style(
        &mut plate,
        Some(BoxStyle {
            bg: Some(t.surface_0),
            border: Some(t.border),
            border_width: 1.0,
            radius: [t.radius_control; 4],
            ..BoxStyle::default()
        }),
    );
    let mut btn = pressable(open.clone(), plate, false);
    btn.min_height = t.control_h();
    // The root is the component; the pressable inside carries the handle.
    let mut root = col(id.clone(), vec![btn], 0.0, Align::Stretch);
    root.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(
        root,
        vec![KitHandle::new(open, KitEvent::Click)],
    ))
}

/// `eval_score`: one row of an eval table.
///
/// `score` is a fraction (0..=1) rendered as a percent; `delta` is signed and
/// toned (ok when positive, danger when negative). `bar` draws the fraction on
/// a GPU progress node. Long case names wrap; nothing here is clickable.
pub fn eval_score(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let score = p.f32_or("score", 0.0).clamp(0.0, 1.0);
    let delta = p.get("delta").and_then(Value::as_f64);

    let mut head = vec![text(
        nid(&id, "n"),
        p.str("name").unwrap_or(""),
        t.label,
        t.text_1,
        true,
    )];
    head.push(spacer(nid(&id, "sp")));
    head.push(crate::kit::compose::mono(
        nid(&id, "s"),
        format!("{:.0}%", score * 100.0),
        t.caption,
        t.text_2,
        true,
    ));
    if let Some(delta) = delta {
        head.push(crate::kit::compose::mono(
            nid(&id, "d"),
            format!("{delta:+.1}"),
            t.caption - 1.0,
            if delta > 0.0 {
                t.ok
            } else if delta < 0.0 {
                t.danger
            } else {
                t.text_4
            },
            false,
        ));
    }

    let mut bar = Node::new(
        nid(&id, "bar"),
        NodeKind::Progress(ProgressData {
            value: score,
            variant: ProgressVariant::Linear,
            tone: if score >= 0.8 {
                Tone::Ok
            } else if score >= 0.5 {
                Tone::Warn
            } else {
                Tone::Danger
            },
            label: None,
            indeterminate: false,
        }),
    );
    bar.width = SizeSpec::Fill(1.0);
    bar.height = SizeSpec::Px(4.0);

    let head_id = nid(&id, "head");
    let mut n = col(
        id,
        vec![row_fill(head_id, head, 8.0, Align::Center), bar],
        4.0,
        Align::Stretch,
    );
    n.padding = Insets::xy(0.0, 6.0);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeMode;
    use serde_json::json;

    fn build_ok(props: serde_json::Value) -> KitOutput {
        build_named("tag_input", props)
    }

    fn build_color(props: serde_json::Value) -> KitOutput {
        build_named("color_picker", props)
    }

    fn build_named(widget: &str, props: serde_json::Value) -> KitOutput {
        crate::kit::widgets::build(widget, &props, ThemeMode::Light).expect("builds")
    }

    #[test]
    fn renders_chips_input_and_add() {
        let out = build_ok(json!({
            "id": "tags",
            "label": "Labels",
            "tags": ["alpha", "beta"],
            "value": "gam",
        }));
        assert_eq!(out.node.id, "tags");
        assert!(!out.handles.is_empty());
        let names: Vec<_> = out.handles.iter().map(|h| h.id.as_str()).collect();
        assert!(names.contains(&"tags__t0"));
        assert!(names.contains(&"tags__t1"));
        assert!(names.contains(&"tags__in"));
        assert!(names.contains(&"tags__add"));
    }

    #[test]
    fn max_clamps_rendered_tags_and_handles() {
        let out = build_ok(json!({
            "id": "tags",
            "max": 1,
            "tags": ["a", "b", "c"],
        }));
        let removes: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click && h.id.starts_with("tags__t"))
            .collect();
        assert_eq!(removes.len(), 1, "only the first tag renders");
    }

    #[test]
    fn empty_tags_still_render_the_entry() {
        let out = build_ok(json!({ "id": "tags" }));
        assert_eq!(out.handles.len(), 2, "input change + add click");
    }

    #[test]
    fn ids_are_unique_with_many_tags() {
        let out = build_ok(json!({ "id": "tags", "tags": ["a", "b", "c", "d", "e"] }));
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    fn collect(n: &Node, out: &mut Vec<String>) {
        out.push(n.id.clone());
        match &n.kind {
            NodeKind::Container { children, .. } | NodeKind::Grid { children, .. } => {
                for c in children {
                    collect(c, out);
                }
            }
            NodeKind::Pressable { child, .. } => {
                if let Some(c) = child {
                    collect(c, out);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn color_picker_parses_and_marks_selection() {
        let out = build_color(json!({
            "id": "cp",
            "label": "Accent",
            "value": "#ff0000",
            "colors": ["#ff0000", 0x00ff00ffu32, "not-a-color"],
        }));
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(clicks.len(), 2, "invalid colors are dropped");
        assert_eq!(clicks[0].index, Some(0));
        assert_eq!(clicks[1].index, Some(1));

        let ring = find(&out.node, "cp__s0__r").expect("first swatch");
        match &ring.kind {
            NodeKind::Stack { style, .. } => {
                let style = style.expect("selected swatch has a ring");
                assert_eq!(style.border_width, 2.0);
                assert!(style.bg.is_none(), "the ring never replaces the fill");
            }
            other => panic!("unexpected {other:?}"),
        }
        let unselected = find(&out.node, "cp__s1__r").expect("second swatch");
        match &unselected.kind {
            NodeKind::Stack { style, .. } => assert!(style.is_none()),
            other => panic!("unexpected {other:?}"),
        }

        let label = find(&out.node, "cp__v").expect("value stamp");
        match &label.kind {
            NodeKind::Text { content, .. } => assert_eq!(content, "#ff0000"),
            other => panic!("unexpected {other:?}"),
        }

        let button = find(&out.node, "cp__s0").expect("press target");
        assert!(button.min_width >= 28.0 && button.min_height >= 28.0);
    }

    #[test]
    fn color_picker_ids_are_unique() {
        let out = build_color(json!({
            "id": "cp",
            "colors": ["#000000", "#111111", "#222222", "#333333"],
        }));
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    fn find<'a>(n: &'a Node, id: &str) -> Option<&'a Node> {
        if n.id == id {
            return Some(n);
        }
        match &n.kind {
            NodeKind::Container { children, .. }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children, .. } => children.iter().find_map(|c| find(c, id)),
            NodeKind::Pressable { child, .. } | NodeKind::Surface { child, .. } => {
                child.as_ref().and_then(|c| find(c, id))
            }
            _ => None,
        }
    }

    #[test]
    fn time_picker_normalizes_and_renders() {
        let out = build_named(
            "time_picker",
            json!({ "id": "tp", "hour": 13, "minute": 37, "step": 15, "label": "Meeting" }),
        );
        // 13:37 -> 01 PM, minute snaps down to 30.
        assert_eq!(text_of(&out.node, "tp__v"), "01:30 PM");
        assert_eq!(text_of(&out.node, "tp__h__t"), "01");
        assert_eq!(text_of(&out.node, "tp__m__t"), "30");
        assert_eq!(text_of(&out.node, "tp__p__t"), "PM");
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(clicks.len(), 3);
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)]
        );
    }

    #[test]
    fn time_picker_clamps_and_24h_drops_the_period() {
        let out = build_named(
            "time_picker",
            json!({ "id": "tp", "hour": 99, "minute": -5, "hour24": true }),
        );
        assert_eq!(text_of(&out.node, "tp__v"), "23:00");
        assert!(find(&out.node, "tp__p").is_none());
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Click)
                .count(),
            2
        );
        let out = build_named("time_picker", json!({ "id": "tp2", "hour": 0 }));
        assert_eq!(text_of(&out.node, "tp2__v"), "12:41 AM");
        assert_eq!(text_of(&out.node, "tp2__h__t"), "12");
    }

    fn text_of(n: &Node, id: &str) -> String {
        match &find(n, id).unwrap_or_else(|| panic!("missing {id}")).kind {
            NodeKind::Text { content, .. } => content.clone(),
            other => panic!("{id} is {other:?}"),
        }
    }

    #[test]
    fn date_picker_renders_month_grid_and_handles() {
        let out = build_named(
            "date_picker",
            json!({ "id": "dp", "year": 2026, "month": 12, "day": 15, "today": 15 }),
        );
        assert_eq!(text_of(&out.node, "dp__m"), "December 2026");
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 31, "December has 31 days");
        assert_eq!(selects[0].index, Some(1));
        assert_eq!(selects[30].index, Some(31));
        assert_eq!(out.handles.len(), 33, "31 days + prev + next");

        let selected = find(&out.node, "dp__d15__p").expect("day plate");
        match &selected.kind {
            NodeKind::Stack { style, .. } => {
                let style = style.expect("selected day has a plate");
                assert!(style.bg.is_some(), "selected day is an ink plate");
            }
            other => panic!("unexpected {other:?}"),
        }
        let plain = find(&out.node, "dp__d14__p").expect("day plate");
        match &plain.kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_none()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn date_picker_leap_year_and_week_start() {
        let feb28 = build_named(
            "date_picker",
            json!({ "id": "dp", "year": 2027, "month": 2 }),
        );
        let feb29 = build_named(
            "date_picker",
            json!({ "id": "dp", "year": 2028, "month": 2 }),
        );
        let count = |out: &KitOutput| {
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count()
        };
        assert_eq!(count(&feb28), 28);
        assert_eq!(count(&feb29), 29, "2028 is a leap year");

        // 2026-12-01 is a Tuesday.
        let sun = build_named(
            "date_picker",
            json!({ "id": "dp", "year": 2026, "month": 12 }),
        );
        assert!(find(&sun.node, "dp__b0").is_some() && find(&sun.node, "dp__b1").is_some());
        assert!(find(&sun.node, "dp__b2").is_none());
        let mon = build_named(
            "date_picker",
            json!({ "id": "dp", "year": 2026, "month": 12, "week_start": 1 }),
        );
        assert!(find(&mon.node, "dp__b0").is_some());
        assert!(find(&mon.node, "dp__b1").is_none());
    }

    #[test]
    fn date_picker_min_max_disable_handles() {
        let out = build_named(
            "date_picker",
            json!({ "id": "dp", "year": 2026, "month": 12, "min": 10, "max": 20 }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 11, "days 10..=20");
        assert_eq!(selects[0].index, Some(10));
        assert_eq!(selects[10].index, Some(20));
        // Disabled days still render, they just cannot be chosen.
        assert!(find(&out.node, "dp__d5__p").is_some());
    }

    #[test]
    fn date_picker_ids_are_unique() {
        let out = build_named(
            "date_picker",
            json!({ "id": "dp", "year": 2028, "month": 2 }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn autocomplete_filters_without_renumbering() {
        let out = build_named(
            "autocomplete",
            json!({ "id": "ac", "value": "et", "suggestions": ["Alpha", "Beta", "Gamma"] }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 1);
        assert_eq!(selects[0].index, Some(1), "source index survives filtering");
        assert_eq!(text_of(&out.node, "ac__s1__t"), "Beta");
        assert!(find(&out.node, "ac__s0").is_none());
    }

    #[test]
    fn autocomplete_disabled_rows_render_without_handles() {
        let out = build_named(
            "autocomplete",
            json!({
                "id": "ac",
                "suggestions": [
                    { "label": "One", "meta": "1", "disabled": true },
                    { "label": "Two", "meta": "2" }
                ]
            }),
        );
        assert!(
            find(&out.node, "ac__s0__in").is_some(),
            "disabled row renders"
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 1);
        assert_eq!(selects[0].index, Some(1));
    }

    #[test]
    fn autocomplete_max_and_empty_state() {
        let many: Vec<String> = (0..10).map(|i| format!("Item {i}")).collect();
        let out = build_named(
            "autocomplete",
            json!({ "id": "ac", "max": 3, "suggestions": many }),
        );
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            3
        );
        let empty = build_named("autocomplete", json!({ "id": "ac2", "suggestions": [] }));
        assert_eq!(text_of(&empty.node, "ac2__empty"), "No matches");
    }

    #[test]
    fn autocomplete_ids_are_unique() {
        let out = build_named(
            "autocomplete",
            json!({ "id": "ac", "suggestions": ["a", "b", "c", "d"] }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn combobox_closed_hides_the_list() {
        let out = build_named(
            "combobox",
            json!({ "id": "cb", "value": "Two", "options": ["One", "Two", "Three"] }),
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "cb__tg" && h.event == KitEvent::Click));
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "cb__in" && h.event == KitEvent::Change));
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            0
        );
        assert!(find(&out.node, "cb__list").is_none());
    }

    #[test]
    fn combobox_open_marks_selection_and_skips_disabled() {
        let out = build_named(
            "combobox",
            json!({
                "id": "cb",
                "open": true,
                "value": "Two",
                "active": 2,
                "options": [
                    { "label": "One" },
                    { "label": "Two" },
                    { "label": "Three", "disabled": true }
                ]
            }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 2, "disabled option has no handle");
        assert_eq!(selects[0].index, Some(0));
        assert_eq!(selects[1].index, Some(1));
        assert!(
            find(&out.node, "cb__o1__ck").is_some(),
            "selected row has a check"
        );
        assert!(
            find(&out.node, "cb__o2__in").is_some(),
            "disabled row renders"
        );
        let active = find(&out.node, "cb__o2__in").expect("row");
        match &active.kind {
            NodeKind::Container { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn combobox_max_and_empty() {
        let many: Vec<String> = (0..10).map(|i| format!("Item {i}")).collect();
        let out = build_named(
            "combobox",
            json!({ "id": "cb", "open": true, "max": 3, "options": many }),
        );
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            3
        );
        let empty = build_named(
            "combobox",
            json!({ "id": "cb2", "open": true, "options": [] }),
        );
        assert_eq!(text_of(&empty.node, "cb2__empty"), "No options");
    }

    #[test]
    fn combobox_ids_are_unique() {
        let out = build_named(
            "combobox",
            json!({ "id": "cb", "open": true, "options": ["a", "b", "c"] }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn inline_edit_switches_surfaces() {
        let view = build_named("inline_edit", json!({ "id": "ie", "value": "Ada" }));
        assert!(view
            .handles
            .iter()
            .any(|h| h.id == "ie__e" && h.event == KitEvent::Click));
        assert!(find(&view.node, "ie__in").is_none());
        assert_eq!(text_of(&view.node, "ie__e__t"), "Ada");

        let edit = build_named(
            "inline_edit",
            json!({ "id": "ie", "editing": true, "value": "Ada" }),
        );
        let events: Vec<_> = edit
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("ie__in", KitEvent::Change)));
        assert!(events.contains(&("ie__ok", KitEvent::Click)));
        assert!(events.contains(&("ie__cancel", KitEvent::Dismiss)));
        assert!(find(&edit.node, "ie__e").is_none());
    }

    #[test]
    fn inline_edit_shows_placeholder_when_empty() {
        let out = build_named("inline_edit", json!({ "id": "ie", "placeholder": "Name" }));
        assert_eq!(text_of(&out.node, "ie__e__t"), "Name");
    }

    #[test]
    fn fieldset_renders_legend_rule_and_body() {
        let out = build_named(
            "fieldset",
            json!({ "id": "fs", "legend": "Billing", "description": "Where the invoice goes",
                    "body": ["hello"] }),
        );
        assert_eq!(text_of(&out.node, "fs__lg"), "Billing");
        assert_eq!(text_of(&out.node, "fs__d"), "Where the invoice goes");
        assert!(find(&out.node, "fs__rule").is_some());
        assert!(find(&out.node, "fs__p0").is_some());
        assert!(out.handles.is_empty());
    }

    #[test]
    fn inline_and_fieldset_ids_are_unique() {
        for out in [
            build_named(
                "inline_edit",
                json!({ "id": "a", "editing": true, "value": "v" }),
            ),
            build_named(
                "fieldset",
                json!({ "id": "b", "legend": "L", "body": ["x"] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn masked_input_hides_the_secret() {
        let out = build_named("masked_input", json!({ "id": "mk", "value": "12345678" }));
        assert_eq!(text_of(&out.node, "mk__t"), "••••••78");
        let mut ids = Vec::new();
        collect_texts(&out.node, &mut ids);
        assert!(
            !ids.iter().any(|s| s.contains("12345678")),
            "the full secret must never reach a text node: {ids:?}"
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "mk__rv" && h.event == KitEvent::Click));
        assert!(!out.handles.iter().any(|h| h.event == KitEvent::Change));
    }

    #[test]
    fn masked_input_reveals_with_an_input() {
        let out = build_named(
            "masked_input",
            json!({ "id": "mk", "value": "hunter2", "revealed": true, "visible": 0 }),
        );
        assert!(find(&out.node, "mk__t").is_none());
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "mk__in" && h.event == KitEvent::Change));
    }

    #[test]
    fn masked_input_edge_cases() {
        let out = build_named(
            "masked_input",
            json!({ "id": "mk", "value": "abc", "visible": 10, "mask": "*" }),
        );
        assert_eq!(text_of(&out.node, "mk__t"), "abc");
        let empty = build_named("masked_input", json!({ "id": "mk2" }));
        assert_eq!(text_of(&empty.node, "mk2__t"), "");
    }

    #[test]
    fn form_renders_body_errors_and_actions() {
        let out = build_named(
            "form",
            json!({
                "id": "f",
                "dirty": true,
                "cancel": true,
                "submit": "Save",
                "errors": ["Email is required", { "message": "Password too short" }],
                "body": ["line one"]
            }),
        );
        assert!(find(&out.node, "f__body").is_some());
        assert_eq!(text_of(&out.node, "f__e0"), "Email is required");
        assert_eq!(text_of(&out.node, "f__e1"), "Password too short");
        assert_eq!(text_of(&out.node, "f__submit__t"), "Save");
        assert_eq!(text_of(&out.node, "f__dirty"), "unsaved");
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "f__submit" && h.event == KitEvent::Click));
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "f__cancel" && h.event == KitEvent::Dismiss));
    }

    #[test]
    fn form_without_cancel_or_errors() {
        let out = build_named("form", json!({ "id": "f", "body": [] }));
        assert!(find(&out.node, "f__errors").is_none());
        assert!(find(&out.node, "f__cancel").is_none());
        assert_eq!(out.handles.len(), 1, "submit only");
    }

    fn collect_texts(n: &Node, out: &mut Vec<String>) {
        if let NodeKind::Text { content, .. } = &n.kind {
            out.push(content.clone());
        }
        match &n.kind {
            NodeKind::Container { children, .. }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children, .. } => {
                for c in children {
                    collect_texts(c, out);
                }
            }
            NodeKind::Pressable { child, .. } | NodeKind::Surface { child, .. } => {
                if let Some(c) = child {
                    collect_texts(c, out);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn transfer_lists_both_panes_with_flat_indices() {
        let out = build_named(
            "transfer",
            json!({
                "id": "tr",
                "source": ["a", "b"],
                "target": [{ "label": "c", "meta": "x" }]
            }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            selects.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)],
            "source runs first, then target"
        );
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)],
            "forward then back"
        );
    }

    #[test]
    fn transfer_marks_selected_and_shows_empty_panes() {
        let out = build_named(
            "transfer",
            json!({ "id": "tr", "source": ["a"], "selected": ["a"] }),
        );
        assert!(find(&out.node, "tr__src__i0__c__ck").is_some());
        assert_eq!(text_of(&out.node, "tr__tgt__empty"), "No items");

        let plain = build_named("transfer", json!({ "id": "tr2", "source": ["a"] }));
        assert!(find(&plain.node, "tr2__src__i0__c__ck").is_none());
    }

    #[test]
    fn transfer_max_caps_rows() {
        let many: Vec<String> = (0..10).map(|i| format!("i{i}")).collect();
        let out = build_named("transfer", json!({ "id": "tr", "max": 3, "source": many }));
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            3
        );
    }

    #[test]
    fn transfer_folds_at_phone_width() {
        use crate::layout::LayoutMap;
        use crate::text::GlyphAtlas;
        let out = build_named(
            "transfer",
            json!({ "id": "tr", "source": ["a"], "target": ["b"] }),
        );
        let mut phone = LayoutMap::default();
        phone.solve(&out.node, [360.0, 800.0], &GlyphAtlas::builtin());
        let s = phone.get("tr__src").expect("source");
        let t = phone.get("tr__tgt").expect("target");
        assert!(t.y > s.y, "panes stack on a phone");

        let mut desktop = LayoutMap::default();
        desktop.solve(&out.node, [800.0, 800.0], &GlyphAtlas::builtin());
        let s = desktop.get("tr__src").expect("source");
        let t = desktop.get("tr__tgt").expect("target");
        assert!((s.y - t.y).abs() < 0.5, "same row on desktop");
        assert!(t.x > s.x);
    }

    #[test]
    fn transfer_ids_are_unique() {
        let out = build_named(
            "transfer",
            json!({ "id": "tr", "source": ["a", "b"], "target": ["c"], "selected": ["b"] }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn cascader_flat_indices_and_path() {
        let out = build_named(
            "cascader",
            json!({
                "id": "ca",
                "columns": [["One", "Two"], ["Red", "Green", "Blue"]],
                "selected": [1, 2]
            }),
        );
        assert_eq!(text_of(&out.node, "ca__path"), "Two / Blue");
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            selects.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2), Some(3), Some(4)],
            "column 0 rows, then column 1 rows"
        );
    }

    #[test]
    fn cascader_only_opens_a_column_after_a_choice() {
        let out = build_named(
            "cascader",
            json!({ "id": "ca", "columns": [["A", "B"], ["X", "Y"]] }),
        );
        // No `selected` entry for column 0: column 1 does not render.
        assert!(find(&out.node, "ca__col1").is_none());
        assert_eq!(text_of(&out.node, "ca__path"), "A");
    }

    #[test]
    fn cascader_skips_disabled_and_clamps() {
        let out = build_named(
            "cascader",
            json!({
                "id": "ca",
                "columns": [[{ "label": "A", "disabled": true }, "B"], ["X"]],
                "selected": [9, 9]
            }),
        );
        // Column 0 has one enabled handle (B), column 1 one (X).
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 2);
        assert_eq!(text_of(&out.node, "ca__path"), "B / X");
    }

    #[test]
    fn cascader_empty_and_max() {
        let empty = build_named("cascader", json!({ "id": "ca", "columns": [] }));
        assert_eq!(text_of(&empty.node, "ca__path"), "Nothing selected");
        assert!(find(&empty.node, "ca__cols").is_none());

        let many: Vec<String> = (0..10).map(|i| format!("i{i}")).collect();
        let out = build_named(
            "cascader",
            json!({ "id": "ca", "max": 3, "columns": [many] }),
        );
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            3
        );
    }

    #[test]
    fn cascader_ids_are_unique() {
        let out = build_named(
            "cascader",
            json!({ "id": "ca", "columns": [["a", "b"], ["c", "d"]], "selected": [0, 1] }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn stepper_field_clamps_and_snaps() {
        let over = build_named(
            "stepper_field",
            json!({ "id": "st", "value": 150, "max": 100 }),
        );
        assert_eq!(text_of(&over.node, "st__v"), "100");
        let under = build_named("stepper_field", json!({ "id": "st", "value": -5 }));
        assert_eq!(text_of(&under.node, "st__v"), "0");
        let down = build_named(
            "stepper_field",
            json!({ "id": "st", "value": 34, "step": 10, "unit": "kg" }),
        );
        assert_eq!(text_of(&down.node, "st__v"), "30 kg");
        let up = build_named(
            "stepper_field",
            json!({ "id": "st", "value": 35, "step": 10 }),
        );
        assert_eq!(text_of(&up.node, "st__v"), "40");
    }

    #[test]
    fn stepper_field_track_reflects_the_value() {
        let out = build_named(
            "stepper_field",
            json!({ "id": "st", "min": 0, "max": 200, "value": 50 }),
        );
        let track = find(&out.node, "st__track").expect("track");
        match &track.kind {
            NodeKind::Progress(d) => assert!((d.value - 0.25).abs() < 1e-6),
            other => panic!("unexpected {other:?}"),
        }
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
    }

    #[test]
    fn stepper_field_handles_a_degenerate_range() {
        let out = build_named(
            "stepper_field",
            json!({ "id": "st", "min": 5, "max": 3, "value": 5 }),
        );
        assert_eq!(text_of(&out.node, "st__v"), "5");
        let track = find(&out.node, "st__track").expect("track");
        match &track.kind {
            NodeKind::Progress(d) => assert_eq!(d.value, 0.0),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn stepper_field_ids_are_unique() {
        let out = build_named("stepper_field", json!({ "id": "st", "label": "Count" }));
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn filter_group_marks_selected_and_reports_indices() {
        let out = build_named(
            "filter_group",
            json!({
                "id": "fg",
                "options": ["Open", "Closed", { "label": "Mine", "count": 3 }],
                "selected": ["Closed"]
            }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            selects.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)]
        );
        assert_eq!(text_of(&out.node, "fg__n"), "1/3");
        assert_eq!(text_of(&out.node, "fg__f2__c"), "3");

        let selected = find(&out.node, "fg__f1__p").expect("selected plate");
        let plain = find(&out.node, "fg__f0__p").expect("plain plate");
        let bg = |n: &Node| match &n.kind {
            NodeKind::Container { style, .. } => style.unwrap().bg,
            other => panic!("unexpected {other:?}"),
        };
        assert!(bg(selected).is_some());
        assert_ne!(bg(selected), bg(plain), "selection inverts the plate");
    }

    #[test]
    fn filter_group_clear_is_a_click_and_needs_a_selection() {
        let out = build_named(
            "filter_group",
            json!({ "id": "fg", "clearable": true, "options": ["A"], "selected": ["A"] }),
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "fg__clear" && h.event == KitEvent::Click));
        let none = build_named(
            "filter_group",
            json!({ "id": "fg", "clearable": true, "options": ["A"] }),
        );
        assert!(!none.handles.iter().any(|h| h.id == "fg__clear"));
    }

    #[test]
    fn filter_group_skips_disabled_and_caps() {
        let out = build_named(
            "filter_group",
            json!({
                "id": "fg",
                "max": 2,
                "options": [{ "label": "A", "disabled": true }, "B", "C", "D"]
            }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 1, "one enabled chip within max=2");
        assert!(find(&out.node, "fg__f2").is_none(), "max caps rendering");
    }

    #[test]
    fn filter_group_empty() {
        let out = build_named("filter_group", json!({ "id": "fg" }));
        assert_eq!(text_of(&out.node, "fg__empty"), "No filters");
        assert!(out.handles.is_empty());
    }

    #[test]
    fn filter_group_ids_are_unique() {
        let out = build_named(
            "filter_group",
            json!({ "id": "fg", "options": ["a", "b", "c"], "selected": ["b"], "clearable": true }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn currency_field_formats_by_minor_units() {
        let usd = build_named("currency_field", json!({ "id": "cf", "value": 1234.56 }));
        assert_eq!(input_value(&usd.node, "cf__in"), "$1,234.56");
        let jpy = build_named(
            "currency_field",
            json!({ "id": "cf", "value": 1234.4, "currency": "jpy" }),
        );
        assert_eq!(input_value(&jpy.node, "cf__in"), "¥1,234");
        let kwd = build_named(
            "currency_field",
            json!({ "id": "cf", "value": 1.5, "currency": "KWD" }),
        );
        assert_eq!(input_value(&kwd.node, "cf__in"), "KD 1.500");
    }

    #[test]
    fn currency_field_negatives_and_separators() {
        let plain = build_named("currency_field", json!({ "id": "cf", "value": -1234.5 }));
        assert_eq!(input_value(&plain.node, "cf__in"), "-$1,234.50");
        let acct = build_named(
            "currency_field",
            json!({ "id": "cf", "value": -1234.5, "accounting": true }),
        );
        assert_eq!(input_value(&acct.node, "cf__in"), "($1,234.50)");
        let eu = build_named(
            "currency_field",
            json!({ "id": "cf", "value": 1234.5, "currency": "EUR",
                    "group": ".", "decimal": ",", "symbol": "€" }),
        );
        assert_eq!(input_value(&eu.node, "cf__in"), "€1.234,50");
        let str_value = build_named("currency_field", json!({ "id": "cf", "value": "42.005" }));
        assert_eq!(input_value(&str_value.node, "cf__in"), "$42.01");
    }

    #[test]
    fn currency_field_carries_error_and_change() {
        let out = build_named(
            "currency_field",
            json!({ "id": "cf", "value": 1, "error": "Amount too small", "label": "Invoice" }),
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "cf__in" && h.event == KitEvent::Change));
        match &find(&out.node, "cf__in").unwrap().kind {
            NodeKind::Input { error, tone, .. } => {
                assert_eq!(error.as_deref(), Some("Amount too small"));
                assert_eq!(*tone, Tone::Danger);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn currency_field_ids_are_unique() {
        let out = build_named("currency_field", json!({ "id": "cf", "value": 9.99 }));
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    fn input_value(n: &Node, id: &str) -> String {
        match &find(n, id).unwrap_or_else(|| panic!("missing {id}")).kind {
            NodeKind::Input { value, .. } => value.clone(),
            other => panic!("{id} is {other:?}"),
        }
    }

    #[test]
    fn phone_field_regroups_and_strips_country() {
        let us = build_named(
            "phone_field",
            json!({ "id": "ph", "value": "+1 (415) 555-2671" }),
        );
        assert_eq!(input_value(&us.node, "ph__in"), "(415) 555-2671");
        assert_eq!(text_of(&us.node, "ph__cc__t"), "+1");
        assert!(us
            .handles
            .iter()
            .any(|h| h.id == "ph__cc" && h.event == KitEvent::Click));
        assert!(us
            .handles
            .iter()
            .any(|h| h.id == "ph__in" && h.event == KitEvent::Change));

        let short = build_named("phone_field", json!({ "id": "ph", "value": "4155" }));
        assert_eq!(input_value(&short.node, "ph__in"), "415 5");
        let long = build_named(
            "phone_field",
            json!({ "id": "ph", "value": "987654321012" }),
        );
        assert_eq!(input_value(&long.node, "ph__in"), "987 654 321 012");
        let other = build_named(
            "phone_field",
            json!({ "id": "ph", "value": "4155552671", "dial": "+44" }),
        );
        assert_eq!(input_value(&other.node, "ph__in"), "(415) 555-2671");
        assert_eq!(text_of(&other.node, "ph__cc__t"), "+44");
    }

    #[test]
    fn url_field_splits_scheme() {
        let bare = build_named("url_field", json!({ "id": "u", "value": "example.com" }));
        assert_eq!(text_of(&bare.node, "u__scheme_t"), "https://");
        assert_eq!(input_value(&bare.node, "u__in"), "example.com");
        assert!(bare
            .handles
            .iter()
            .any(|h| h.id == "u__go" && h.event == KitEvent::Click));

        let full = build_named("url_field", json!({ "id": "u", "value": "http://x.io/a" }));
        assert_eq!(text_of(&full.node, "u__scheme_t"), "http://");
        assert_eq!(input_value(&full.node, "u__in"), "x.io/a");

        let empty = build_named("url_field", json!({ "id": "u" }));
        assert!(!empty.handles.iter().any(|h| h.id == "u__go"));
        assert!(empty.handles.iter().any(|h| h.id == "u__in"));
    }

    #[test]
    fn phone_and_url_ids_are_unique() {
        for out in [
            build_named(
                "phone_field",
                json!({ "id": "a", "value": "1234567890", "label": "Phone" }),
            ),
            build_named(
                "url_field",
                json!({ "id": "b", "value": "https://x.y", "label": "URL" }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn date_range_picker_marks_endpoints_and_band() {
        let out = build_named(
            "date_range_picker",
            json!({ "id": "dr", "year": 2026, "month": 12, "start": 5, "end": 10, "today": 7 }),
        );
        let style = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Stack { style, .. } => style.unwrap(),
            other => panic!("unexpected {other:?}"),
        };
        let a = style("dr__d5__p");
        let b = style("dr__d10__p");
        assert!(a.bg.is_some());
        assert_eq!(a.bg, b.bg, "both endpoints share the ink plate");
        let band = style("dr__d7__p");
        assert!(band.bg.is_some());
        assert_ne!(band.bg, a.bg, "the band is not the endpoint");
        assert!(style("dr__d4__p").bg.is_none());
    }

    #[test]
    fn date_range_picker_orders_and_clamps() {
        let out = build_named(
            "date_range_picker",
            json!({ "id": "dr", "year": 2026, "month": 12, "start": 10, "end": 5 }),
        );
        let bg = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Stack { style, .. } => style.unwrap().bg,
            other => panic!("unexpected {other:?}"),
        };
        assert!(bg("dr__d5__p").is_some(), "endpoints are ordered");
        assert!(bg("dr__d10__p").is_some());
        assert!(bg("dr__d7__p").is_some(), "band lies between");

        let clamped = build_named(
            "date_range_picker",
            json!({ "id": "dr", "year": 2026, "month": 12, "start": 40 }),
        );
        match &find(&clamped.node, "dr__d31__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn date_range_picker_today_ring_only_outside_the_range() {
        let out = build_named(
            "date_range_picker",
            json!({ "id": "dr", "year": 2026, "month": 12, "start": 5, "end": 10, "today": 20 }),
        );
        match &find(&out.node, "dr__d20__p").unwrap().kind {
            NodeKind::Stack { style, .. } => {
                let s = style.unwrap();
                assert!(s.bg.is_none());
                assert_eq!(s.border_width, 1.5);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn date_range_picker_reports_every_day() {
        let out = build_named(
            "date_range_picker",
            json!({ "id": "dr", "year": 2026, "month": 12 }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 31);
        assert_eq!(selects[0].index, Some(1));
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "dr__prev" && h.event == KitEvent::Click));
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "dr__next" && h.event == KitEvent::Click));
    }

    #[test]
    fn date_range_picker_ids_are_unique() {
        let out = build_named(
            "date_range_picker",
            json!({ "id": "dr", "year": 2028, "month": 2, "start": 3, "end": 20, "today": 9 }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn autosave_field_reports_state_in_place() {
        let saved = build_named(
            "autosave_field",
            json!({ "id": "as", "status": "saved", "saved_at": "09:41", "value": "hello" }),
        );
        assert_eq!(text_of(&saved.node, "as__st"), "Saved 09:41");
        assert!(!saved.handles.iter().any(|h| h.id == "as__retry"));
        assert!(saved
            .handles
            .iter()
            .any(|h| h.id == "as__in" && h.event == KitEvent::Change));

        let saving = build_named("autosave_field", json!({ "id": "as", "status": "saving" }));
        assert_eq!(text_of(&saving.node, "as__st"), "Saving");
        let idle = build_named("autosave_field", json!({ "id": "as" }));
        assert_eq!(text_of(&idle.node, "as__st"), "Draft");
    }

    #[test]
    fn autosave_field_error_offers_retry() {
        let out = build_named(
            "autosave_field",
            json!({ "id": "as", "status": "error", "error": "Offline" }),
        );
        assert_eq!(text_of(&out.node, "as__st"), "Offline");
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "as__retry" && h.event == KitEvent::Click));
        match &find(&out.node, "as__in").unwrap().kind {
            NodeKind::Input { tone, .. } => assert_eq!(*tone, Tone::Danger),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn autosave_field_ids_are_unique() {
        let out = build_named(
            "autosave_field",
            json!({ "id": "as", "label": "Name", "status": "error", "error": "x" }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn multi_select_summarizes_the_selection() {
        let out = build_named(
            "multi_select",
            json!({ "id": "ms", "selected": ["a", "b", "c", "d"] }),
        );
        assert!(find(&out.node, "ms__sel0").is_some());
        assert!(find(&out.node, "ms__sel1").is_some());
        assert!(find(&out.node, "ms__sel2").is_none());
        assert_eq!(text_of(&out.node, "ms__more"), "+2");
        let empty = build_named(
            "multi_select",
            json!({ "id": "ms2", "placeholder": "Pick" }),
        );
        assert_eq!(text_of(&empty.node, "ms2__ph"), "Pick");
    }

    #[test]
    fn multi_select_open_list_checks_and_skips_disabled() {
        let out = build_named(
            "multi_select",
            json!({
                "id": "ms",
                "open": true,
                "selected": ["Two"],
                "options": [
                    { "label": "One" },
                    { "label": "Two" },
                    { "label": "Three", "disabled": true }
                ]
            }),
        );
        assert!(find(&out.node, "ms__o1__c__ck").is_some(), "checked row");
        assert!(find(&out.node, "ms__o0__c__ck").is_none());
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 2, "disabled option has no handle");
        assert_eq!(
            selects.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "ms__tg" && h.event == KitEvent::Click));
    }

    #[test]
    fn multi_select_closed_hides_the_list() {
        let out = build_named("multi_select", json!({ "id": "ms", "options": ["a"] }));
        assert!(find(&out.node, "ms__list").is_none());
        assert_eq!(out.handles.len(), 1, "only the trigger");
    }

    #[test]
    fn multi_select_ids_are_unique() {
        let out = build_named(
            "multi_select",
            json!({ "id": "ms", "open": true, "selected": ["b"], "options": ["a", "b", "c"] }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn icon_picker_filters_without_renumbering() {
        let all = build_named(
            "icon_picker",
            json!({ "id": "ip", "icons": ["home", "user", "search"], "max": 3 }),
        );
        assert_eq!(
            all.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            3
        );
        let filtered = build_named(
            "icon_picker",
            json!({ "id": "ip", "icons": ["home", "user", "search"], "query": "arch" }),
        );
        let selects: Vec<_> = filtered
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 1);
        assert_eq!(selects[0].index, Some(2), "source index survives filtering");
        assert!(find(&filtered.node, "ip__i2__p").is_some());
        assert!(find(&filtered.node, "ip__i0__p").is_none());
    }

    #[test]
    fn icon_picker_defaults_to_the_builtin_set() {
        let out = build_named("icon_picker", json!({ "id": "ip", "max": 5 }));
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            5
        );
    }

    #[test]
    fn icon_picker_marks_the_value() {
        let out = build_named(
            "icon_picker",
            json!({ "id": "ip", "icons": ["home", "user"], "value": "user" }),
        );
        let bg = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Stack { style, .. } => style.unwrap().bg,
            other => panic!("unexpected {other:?}"),
        };
        assert!(bg("ip__i1__p").is_some());
        assert_ne!(bg("ip__i1__p"), bg("ip__i0__p"));
    }

    #[test]
    fn icon_picker_searchable_reports_input() {
        let out = build_named(
            "icon_picker",
            json!({ "id": "ip", "searchable": true, "icons": ["home"] }),
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "ip__in" && h.event == KitEvent::Change));
    }

    #[test]
    fn icon_picker_empty_query_result() {
        let out = build_named(
            "icon_picker",
            json!({ "id": "ip", "icons": ["home"], "query": "zzz" }),
        );
        assert_eq!(text_of(&out.node, "ip__empty"), "No icons");
        assert!(out.handles.is_empty());
    }

    #[test]
    fn icon_picker_ids_are_unique() {
        let out = build_named(
            "icon_picker",
            json!({ "id": "ip", "icons": ["home", "user", "search"], "value": "user" }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn split_button_has_two_halves_and_a_notch() {
        let out = build_named(
            "split_button",
            json!({ "id": "sb", "label": "Deploy", "icon": "play" }),
        );
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        assert_eq!(text_of(&out.node, "sb__lt"), "Deploy");
        match &find(&out.node, "sb").unwrap().kind {
            NodeKind::Container { gap, .. } => assert_eq!(*gap, 1.0, "the notch is a gap"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn split_button_disabled_has_no_handles() {
        let out = build_named("split_button", json!({ "id": "sb", "disabled": true }));
        assert!(out.handles.is_empty());
    }

    #[test]
    fn fab_reports_one_click() {
        let out = build_named("fab", json!({ "id": "fab", "icon": "plus" }));
        assert_eq!(out.handles.len(), 1);
        assert_eq!(out.handles[0].id, "fab");
        let disabled = build_named("fab", json!({ "id": "fab", "disabled": true }));
        assert!(disabled.handles.is_empty());
    }

    #[test]
    fn fab_extended_shows_the_label() {
        let out = build_named(
            "fab",
            json!({ "id": "fab", "extended": true, "label": "New chat", "icon": "message" }),
        );
        assert_eq!(text_of(&out.node, "fab__t"), "New chat");
        let compact = build_named("fab", json!({ "id": "fab2" }));
        assert!(find(&compact.node, "fab2__t").is_none());
    }

    #[test]
    fn split_button_and_fab_ids_are_unique() {
        for out in [
            build_named("split_button", json!({ "id": "a", "label": "Go" })),
            build_named("fab", json!({ "id": "b", "extended": true })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn tri_state_checkbox_draws_three_states() {
        let states = [
            json!({ "id": "cb", "checked": true }),
            json!({ "id": "cb", "checked": false }),
            json!({ "id": "cb", "indeterminate": true }),
        ];
        let mut glyphs = Vec::new();
        for props in states {
            let out = build_named("tri_state_checkbox", props);
            glyphs.push(find(&out.node, "cb__i").map(|n| match &n.kind {
                NodeKind::Icon { name, .. } => name.clone(),
                other => panic!("unexpected {other:?}"),
            }));
            assert!(out.handles.iter().any(|h| h.event == KitEvent::Change));
        }
        assert_eq!(
            glyphs,
            vec![Some("check".into()), None, Some("minus".into())]
        );
    }

    #[test]
    fn tri_state_checkbox_disabled_and_text() {
        let out = build_named(
            "tri_state_checkbox",
            json!({ "id": "cb", "checked": true, "disabled": true,
                    "label": "Select all", "description": "Applies to every row" }),
        );
        assert!(out.handles.is_empty());
        assert_eq!(text_of(&out.node, "cb__t"), "Select all");
        assert_eq!(text_of(&out.node, "cb__d"), "Applies to every row");
    }

    #[test]
    fn link_reports_click_and_glyph() {
        let out = build_named(
            "link",
            json!({ "id": "lk", "label": "Docs", "external": true }),
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "lk" && h.event == KitEvent::Click));
        assert!(find(&out.node, "lk__i").is_some());
        assert!(find(&out.node, "lk__u").is_some(), "underlined by default");

        let plain = build_named(
            "link",
            json!({ "id": "lk2", "label": "Docs", "underline": false }),
        );
        assert!(find(&plain.node, "lk2__u").is_none());
        assert!(
            find(&plain.node, "lk2__i").is_none(),
            "no glyph for internal links"
        );

        let off = build_named("link", json!({ "id": "lk3", "disabled": true }));
        assert!(off.handles.is_empty());
    }

    #[test]
    fn tri_state_and_link_ids_are_unique() {
        for out in [
            build_named("tri_state_checkbox", json!({ "id": "a", "label": "L" })),
            build_named("link", json!({ "id": "b", "external": true })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn copy_button_reports_click_and_confirmation() {
        let idle = build_named("copy_button", json!({ "id": "cp" }));
        assert!(idle
            .handles
            .iter()
            .any(|h| h.id == "cp" && h.event == KitEvent::Click));
        assert_eq!(text_of(&idle.node, "cp__t"), "Copy");
        match &find(&idle.node, "cp__i").unwrap().kind {
            NodeKind::Icon { name, .. } => assert_eq!(name, "copy"),
            other => panic!("unexpected {other:?}"),
        }

        let done = build_named(
            "copy_button",
            json!({ "id": "cp", "copied": true, "copied_label": "In clipboard" }),
        );
        assert_eq!(text_of(&done.node, "cp__t"), "In clipboard");
        match &find(&done.node, "cp__i").unwrap().kind {
            NodeKind::Icon { name, .. } => assert_eq!(name, "check"),
            other => panic!("unexpected {other:?}"),
        }

        let off = build_named("copy_button", json!({ "id": "cp", "disabled": true }));
        assert!(off.handles.is_empty());
    }

    #[test]
    fn skeleton_group_repeats_with_shimmer() {
        let out = build_named(
            "skeleton_group",
            json!({ "id": "sk", "rows": 2, "variant": "card" }),
        );
        assert!(find(&out.node, "sk__r0__p").is_some());
        assert!(find(&out.node, "sk__r1__p").is_some());
        assert!(find(&out.node, "sk__r2__p").is_none());
        assert!(out.handles.is_empty());
        let title = find(&out.node, "sk__r1__title").expect("second card title");
        assert_eq!(title.fx.len(), 1, "bars carry the shimmer effect");
    }

    #[test]
    fn skeleton_group_variants_have_distinct_structures() {
        let list = build_named("skeleton_group", json!({ "id": "a", "rows": 1 }));
        let media = build_named(
            "skeleton_group",
            json!({ "id": "b", "rows": 1, "variant": "media" }),
        );
        let table = build_named(
            "skeleton_group",
            json!({ "id": "c", "rows": 1, "variant": "table" }),
        );
        assert!(find(&list.node, "a__r0__av").is_some());
        assert!(find(&media.node, "b__r0__media").is_some());
        assert!(find(&table.node, "c__r0__h").is_some());
    }

    #[test]
    fn copy_button_and_skeleton_group_ids_are_unique() {
        for out in [
            build_named("copy_button", json!({ "id": "a" })),
            build_named(
                "skeleton_group",
                json!({ "id": "b", "rows": 3, "variant": "table" }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn popconfirm_offers_two_exits() {
        let out = build_named(
            "popconfirm",
            json!({ "id": "pc", "title": "Delete file?", "message": "This cannot be undone",
                    "confirm_label": "Delete", "danger": true }),
        );
        assert_eq!(text_of(&out.node, "pc__title"), "Delete file?");
        assert_eq!(text_of(&out.node, "pc__msg"), "This cannot be undone");
        assert_eq!(text_of(&out.node, "pc__ok__t"), "Delete");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("pc__ok", KitEvent::Click)));
        assert!(events.contains(&("pc__cancel", KitEvent::Dismiss)));
        assert_eq!(events.len(), 2, "no third exit");
    }

    #[test]
    fn inline_message_tones_and_actions() {
        let err = build_named(
            "inline_message",
            json!({ "id": "im", "tone": "error", "text": "Upload failed", "action": "Retry",
                    "dismiss": true }),
        );
        assert_eq!(text_of(&err.node, "im__t"), "Upload failed");
        assert!(err
            .handles
            .iter()
            .any(|h| h.id == "im__a" && h.event == KitEvent::Click));
        assert!(err
            .handles
            .iter()
            .any(|h| h.id == "im__x" && h.event == KitEvent::Dismiss));

        let plain = build_named("inline_message", json!({ "id": "im2", "text": "Saved" }));
        assert!(plain.handles.is_empty());
    }

    #[test]
    fn popconfirm_and_inline_message_ids_are_unique() {
        for out in [
            build_named("popconfirm", json!({ "id": "a" })),
            build_named(
                "inline_message",
                json!({ "id": "b", "text": "x", "action": "Go",
                                                 "dismiss": true }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn rating_input_reports_each_star() {
        let out = build_named("rating_input", json!({ "id": "rt", "value": 3, "max": 5 }));
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2), Some(3), Some(4)]
        );
        assert_eq!(text_of(&out.node, "rt__v"), "3/5");
        let filled = find(&out.node, "rt__s2__i").unwrap();
        let empty = find(&out.node, "rt__s3__i").unwrap();
        match (&filled.kind, &empty.kind) {
            (NodeKind::Icon { color: a, .. }, NodeKind::Icon { color: b, .. }) => {
                assert_ne!(a, b, "filled and empty stars differ")
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn rating_input_readonly_and_clamped() {
        let out = build_named(
            "rating_input",
            json!({ "id": "rt", "value": 99, "max": 5, "readonly": true, "label": "Best" }),
        );
        assert!(out.handles.is_empty());
        assert_eq!(text_of(&out.node, "rt__v"), "Best");
        let low = build_named("rating_input", json!({ "id": "rt", "value": -4 }));
        assert_eq!(text_of(&low.node, "rt__v"), "0/5");
    }

    #[test]
    fn file_list_renders_rows_and_removal() {
        let out = build_named(
            "file_list",
            json!({ "id": "fl", "removable": true,
                    "files": [{ "name": "a.png", "size": "12 KB" }, "b.txt"] }),
        );
        assert_eq!(text_of(&out.node, "fl__f0__t"), "a.png");
        assert_eq!(text_of(&out.node, "fl__f0__s"), "12 KB");
        assert!(find(&out.node, "fl__f0__rule").is_some());
        assert!(
            find(&out.node, "fl__f1__rule").is_none(),
            "no trailing rule"
        );
        let dismiss: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Dismiss)
            .collect();
        assert_eq!(dismiss.len(), 2);
        assert_eq!(dismiss[1].index, Some(1));
    }

    #[test]
    fn file_list_empty_and_capped() {
        let out = build_named("file_list", json!({ "id": "fl" }));
        assert_eq!(text_of(&out.node, "fl__empty"), "No files");
        let many: Vec<String> = (0..10).map(|i| format!("f{i}")).collect();
        let capped = build_named("file_list", json!({ "id": "fl", "max": 3, "files": many }));
        let mut ids = Vec::new();
        collect(&capped.node, &mut ids);
        assert!(ids.iter().any(|id| id == "fl__f2__in"));
        assert!(!ids.iter().any(|id| id == "fl__f3__in"));
    }

    #[test]
    fn rating_input_and_file_list_ids_are_unique() {
        for out in [
            build_named("rating_input", json!({ "id": "a", "value": 2 })),
            build_named(
                "file_list",
                json!({ "id": "b", "removable": true, "files": ["x", "y"] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn center_centers_children() {
        use crate::layout::LayoutMap;
        use crate::text::GlyphAtlas;
        let out = build_named(
            "center",
            json!({ "id": "ce", "full": true, "body": ["hi"] }),
        );
        assert_eq!(out.node.height, SizeSpec::Fill(1.0));
        let mut map = LayoutMap::default();
        map.solve(&out.node, [300.0, 200.0], &GlyphAtlas::builtin());
        let r = map.get("ce__p0").expect("text laid out");
        assert!(
            (r.x + r.w / 2.0 - 150.0).abs() < 1.0,
            "centered on x: {r:?}"
        );

        let auto = build_named("center", json!({ "id": "ce2", "body": ["hi"] }));
        assert_eq!(auto.node.height, SizeSpec::Auto);
    }

    #[test]
    fn cover_fills_and_respects_the_floor() {
        let out = build_named(
            "cover",
            json!({ "id": "cv", "min_height": 240, "bg": 0x112233ffu32, "body": ["x"] }),
        );
        assert_eq!(out.node.height, SizeSpec::Fill(1.0));
        assert_eq!(out.node.min_height, 240.0);
        match &out.node.kind {
            NodeKind::Container { style, .. } => assert!(style.and_then(|s| s.bg).is_some()),
            other => panic!("unexpected {other:?}"),
        }

        let end = build_named("cover", json!({ "id": "cv2", "align": "end" }));
        match &end.node.kind {
            NodeKind::Container { align, .. } => assert_eq!(*align, Align::End),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn center_and_cover_ids_are_unique() {
        for out in [
            build_named("center", json!({ "id": "a", "body": ["x"] })),
            build_named("cover", json!({ "id": "b", "body": ["y"] })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn log_viewer_keeps_the_tail_and_levels() {
        let lines: Vec<serde_json::Value> = (0..10)
            .map(|i| json!({ "level": if i == 9 { "error" } else { "info" }, "text": format!("line {i}"), "time": "12:00" }))
            .collect();
        let out = build_named(
            "log_viewer",
            json!({ "id": "lg", "max": 3, "lines": lines }),
        );
        assert!(find(&out.node, "lg__l7__t").is_some(), "last three kept");
        assert!(find(&out.node, "lg__l6__t").is_none());
        assert_eq!(text_of(&out.node, "lg__l9__t"), "line 9");
        assert_eq!(text_of(&out.node, "lg__l9__ts"), "12:00");
        let color = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Text { color, .. } => *color,
            other => panic!("unexpected {other:?}"),
        };
        assert_ne!(
            color("lg__l9__t"),
            color("lg__l8__t"),
            "error lines are toned"
        );

        let plain = build_named("log_viewer", json!({ "id": "lg2", "lines": ["raw"] }));
        assert_eq!(text_of(&plain.node, "lg2__l0__t"), "raw");
        assert!(
            find(&plain.node, "lg2__l0__g").is_none(),
            "plain lines have no glyph"
        );

        let empty = build_named("log_viewer", json!({ "id": "lg3" }));
        assert_eq!(text_of(&empty.node, "lg3__empty"), "No log lines");
    }

    #[test]
    fn terminal_prompts_commands_and_blinks() {
        let out = build_named(
            "terminal",
            json!({ "id": "tm", "lines": [
                { "kind": "cmd", "text": "cargo test" },
                { "kind": "out", "text": "ok" },
                { "kind": "err", "text": "boom" }
            ] }),
        );
        assert_eq!(text_of(&out.node, "tm__l0__pr"), "$");
        assert_eq!(text_of(&out.node, "tm__l0__t"), "cargo test");
        assert!(find(&out.node, "tm__l1__pr").is_none());
        let caret = find(&out.node, "tm__cursor").expect("caret");
        assert_eq!(caret.fx.len(), 1);

        let quiet = build_named(
            "terminal",
            json!({ "id": "tm2", "cursor": false, "lines": ["ls"] }),
        );
        assert!(find(&quiet.node, "tm2__cursor").is_none());
    }

    #[test]
    fn log_viewer_and_terminal_ids_are_unique() {
        for out in [
            build_named(
                "log_viewer",
                json!({ "id": "a", "lines": ["x", { "level": "warn", "text": "y" }] }),
            ),
            build_named(
                "terminal",
                json!({ "id": "b", "lines": [{ "kind": "cmd", "text": "pwd" }] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn json_viewer_walks_and_summarizes() {
        let out = build_named(
            "json_viewer",
            json!({ "id": "jv", "value": { "a": 1, "b": ["x", true], "c": null } }),
        );
        assert_eq!(text_of(&out.node, "jv__r0__v"), "{");
        let mut texts = Vec::new();
        collect_texts(&out.node, &mut texts);
        assert!(texts.iter().any(|x| x == "\"x\""));
        assert!(texts.iter().any(|x| x == "true"));
        assert!(texts.iter().any(|x| x == "null"));
        assert!(texts.iter().any(|x| x == "a:"));

        let collapsed = build_named(
            "json_viewer",
            json!({ "id": "jv", "max_depth": 1, "value": { "a": { "b": 1 } } }),
        );
        let mut texts = Vec::new();
        collect_texts(&collapsed.node, &mut texts);
        assert!(texts.iter().any(|x| x.contains("{…} 1 keys")), "{texts:?}");
    }

    #[test]
    fn json_viewer_accepts_a_string_and_truncates() {
        let out = build_named(
            "json_viewer",
            json!({ "id": "jv", "value": "{\"a\":1}", "max_rows": 1 }),
        );
        let mut texts = Vec::new();
        collect_texts(&out.node, &mut texts);
        assert!(texts.iter().any(|x| x.starts_with("+")));

        let bad = build_named("json_viewer", json!({ "id": "jv2", "value": "not json" }));
        assert!(text_of(&bad.node, "jv2__err").starts_with("Invalid JSON:"));
    }

    #[test]
    fn comment_nests_with_reacts() {
        let out = build_named(
            "comment",
            json!({
                "id": "cm",
                "author": "Ada",
                "time": "09:41",
                "text": "Looks good",
                "reactions": [{ "emoji": "+1", "count": 2 }],
                "replies": [{ "author": "Bo", "text": "Agreed" }]
            }),
        );
        assert_eq!(text_of(&out.node, "cm__au"), "Ada");
        assert_eq!(text_of(&out.node, "cm__tm"), "09:41");
        assert_eq!(text_of(&out.node, "cm__t"), "Looks good");
        assert_eq!(text_of(&out.node, "cm__rx0__t"), "+1 2");
        assert_eq!(text_of(&out.node, "cm__rail__c0__au"), "Bo");
        assert!(find(&out.node, "cm__rail__line").is_some());
    }

    #[test]
    fn json_viewer_and_comment_ids_are_unique() {
        for out in [
            build_named(
                "json_viewer",
                json!({ "id": "a", "value": [1, { "b": [2] }] }),
            ),
            build_named(
                "comment",
                json!({ "id": "b", "replies": [{ "author": "x", "replies": [{ "author": "y" }] }] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn markdown_view_renders_blocks() {
        let src = "# Title\n\nSome **copy** here.\n\n- one\n- two\n\n1. first\n2. second\n\n> quoted\n\n---\n\n```\nlet x = 1;\n```\n";
        let out = build_named("markdown_view", json!({ "id": "md", "source": src }));
        let mut texts = Vec::new();
        collect_texts(&out.node, &mut texts);
        assert!(texts.contains(&"Title".to_string()));
        assert!(texts.contains(&"Some **copy** here.".to_string()));
        assert!(texts.contains(&"one".to_string()));
        assert!(texts.contains(&"quoted".to_string()));
        assert!(texts.contains(&"let x = 1;".to_string()));
        assert!(texts.contains(&"1.".to_string()));
        assert!(texts.contains(&"2.".to_string()));
        assert!(find(&out.node, "md__hr3").is_some() || texts.iter().any(|t| t == "quoted"));
        assert!(out.handles.is_empty());
    }

    #[test]
    fn markdown_view_handles_fences_and_caps() {
        let out = build_named(
            "markdown_view",
            json!({ "id": "md", "source": "```\nunclosed\n", "max_lines": 10 }),
        );
        let mut texts = Vec::new();
        collect_texts(&out.node, &mut texts);
        assert!(texts.iter().any(|t| t.contains("unclosed")));

        let capped = build_named(
            "markdown_view",
            json!({ "id": "md2", "source": "a\nb\nc\nd", "max_lines": 2 }),
        );
        let mut texts = Vec::new();
        collect_texts(&capped.node, &mut texts);
        assert_eq!(texts, vec!["a b".to_string()]);
    }

    #[test]
    fn markdown_view_ids_are_unique() {
        let src = "# A\n\npara\n\n- x\n\n```\ncode\n```\n\n> q\n\n---\n";
        let out = build_named("markdown_view", json!({ "id": "md", "source": src }));
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn suggestion_chips_report_each_chip() {
        let out = build_named(
            "suggestion_chips",
            json!({ "id": "sg", "suggestions": ["Explain", { "label": "Cite", "icon": "link" }, "Next"] }),
        );
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)]
        );
        assert_eq!(text_of(&out.node, "sg__s1__t"), "Cite");
        assert!(find(&out.node, "sg__s1__i").is_some());
        assert!(find(&out.node, "sg__s0__i").is_none());

        let row = build_named(
            "suggestion_chips",
            json!({ "id": "sg", "wrap": false, "suggestions": ["a", "b"] }),
        );
        match &row.node.kind {
            NodeKind::Container {
                axis: Axis::Row, ..
            } => {}
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn citation_inspector_opens_and_dismisses() {
        let out = build_named(
            "citation_inspector",
            json!({ "id": "ci", "index": 3, "title": "FIPS 204", "domain": "csrc.nist.gov",
                    "snippet": "ML-DSA standard", "more": 4 }),
        );
        assert_eq!(text_of(&out.node, "ci__ix"), "[3]");
        assert_eq!(text_of(&out.node, "ci__title"), "FIPS 204");
        assert_eq!(text_of(&out.node, "ci__dom"), "csrc.nist.gov");
        assert_eq!(text_of(&out.node, "ci__sn"), "ML-DSA standard");
        assert_eq!(text_of(&out.node, "ci__more"), "+4");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("ci__open", KitEvent::Click)));
        assert!(events.contains(&("ci__close", KitEvent::Dismiss)));
    }

    #[test]
    fn suggestion_chips_and_citation_inspector_ids_are_unique() {
        for out in [
            build_named(
                "suggestion_chips",
                json!({ "id": "a", "suggestions": ["x", "y"] }),
            ),
            build_named(
                "citation_inspector",
                json!({ "id": "b", "title": "T", "domain": "d" }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn agent_trace_statuses_and_durations() {
        let out = build_named(
            "agent_trace",
            json!({ "id": "at", "title": "Run", "steps": [
                { "title": "plan", "status": "done", "ms": 20 },
                { "title": "search", "status": "active", "ms": 1500, "detail": "3 sources" },
                { "title": "answer", "status": "pending" }
            ] }),
        );
        assert_eq!(text_of(&out.node, "at__title"), "Run");
        assert_eq!(text_of(&out.node, "at__s0__ms"), "20ms");
        assert_eq!(text_of(&out.node, "at__s1__ms"), "1.5s");
        assert_eq!(text_of(&out.node, "at__s1__d"), "3 sources");
        assert!(find(&out.node, "at__s2__ms").is_none());
        assert!(out.handles.is_empty());
    }

    #[test]
    fn agent_trace_truncates() {
        let steps: Vec<String> = (0..6).map(|i| format!("step {i}")).collect();
        let out = build_named(
            "agent_trace",
            json!({ "id": "at", "max": 2, "steps": steps }),
        );
        assert_eq!(text_of(&out.node, "at__more"), "+4 more");
        assert!(find(&out.node, "at__s1__t").is_some());
        assert!(find(&out.node, "at__s2__t").is_none());
    }

    #[test]
    fn budget_meter_tone_follows_spend() {
        let ok = build_named(
            "budget_meter",
            json!({ "id": "bm", "spent": 10, "limit": 100, "unit": "$" }),
        );
        assert_eq!(text_of(&ok.node, "bm__v"), "$10.00 / $100.00");
        let warn = build_named(
            "budget_meter",
            json!({ "id": "bm", "spent": 85, "limit": 100 }),
        );
        match &find(&warn.node, "bm__bar").unwrap().kind {
            NodeKind::Progress(d) => assert_eq!(d.tone, Tone::Warn),
            other => panic!("unexpected {other:?}"),
        }
        let over = build_named(
            "budget_meter",
            json!({ "id": "bm", "spent": 150, "limit": 100 }),
        );
        match &find(&over.node, "bm__bar").unwrap().kind {
            NodeKind::Progress(d) => {
                assert_eq!(d.tone, Tone::Danger);
                assert_eq!(d.value, 1.0, "bar clamps at full");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(text_of(&over.node, "bm__v"), "150.00 / 100.00");
    }

    #[test]
    fn agent_trace_and_budget_meter_ids_are_unique() {
        for out in [
            build_named(
                "agent_trace",
                json!({ "id": "a", "steps": ["x", { "title": "y", "status": "error" }] }),
            ),
            build_named("budget_meter", json!({ "id": "b", "spent": 1, "limit": 2 })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn model_picker_marks_one_and_reports_rows() {
        let out = build_named(
            "model_picker",
            json!({ "id": "mp", "selected": "B",
                    "models": [{ "label": "A", "provider": "x", "context": 128 },
                               { "label": "B", "context": 32 },
                               { "label": "C", "disabled": true }] }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            selects.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)],
            "disabled model has no handle"
        );
        assert!(find(&out.node, "mp__m1__in_dot").is_some());
        assert!(find(&out.node, "mp__m0__in_dot").is_none());
        assert_eq!(text_of(&out.node, "mp__m0__p"), "x");
        assert_eq!(text_of(&out.node, "mp__m1__c"), "32k");
    }

    #[test]
    fn token_usage_math_and_tone() {
        let out = build_named(
            "token_usage",
            json!({ "id": "tu", "prompt": 1000, "completion": 250, "context": 5000, "cost": "$0.01" }),
        );
        assert_eq!(text_of(&out.node, "tu__in"), "1000 in");
        assert_eq!(text_of(&out.node, "tu__out"), "250 out");
        assert_eq!(text_of(&out.node, "tu__pct"), "25%");
        assert_eq!(text_of(&out.node, "tu__cost"), "$0.01");
        match &find(&out.node, "tu__bar").unwrap().kind {
            NodeKind::Progress(d) => assert!((d.value - 0.25).abs() < 1e-6),
            other => panic!("unexpected {other:?}"),
        }
        let hot = build_named(
            "token_usage",
            json!({ "id": "tu", "prompt": 95, "context": 100 }),
        );
        match &find(&hot.node, "tu__bar").unwrap().kind {
            NodeKind::Progress(d) => assert_eq!(d.tone, Tone::Danger),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn model_picker_and_token_usage_ids_are_unique() {
        for out in [
            build_named("model_picker", json!({ "id": "a", "models": ["x", "y"] })),
            build_named(
                "token_usage",
                json!({ "id": "b", "prompt": 1, "completion": 2 }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn approval_card_wires_both_exits() {
        let out = build_named(
            "approval_card",
            json!({ "id": "ap", "title": "Run shell?", "tool": "shell.exec", "danger": true,
                    "args": [{ "key": "cmd", "value": "rm -rf build" }, "cwd=/tmp"] }),
        );
        assert_eq!(text_of(&out.node, "ap__title"), "Run shell?");
        assert_eq!(text_of(&out.node, "ap__tool"), "shell.exec");
        assert_eq!(text_of(&out.node, "ap__a0"), "cmd: rm -rf build");
        assert_eq!(text_of(&out.node, "ap__a1"), "cwd=/tmp");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("ap__ok", KitEvent::Click)));
        assert!(events.contains(&("ap__no", KitEvent::Dismiss)));

        let off = build_named("approval_card", json!({ "id": "ap", "disabled": true }));
        assert!(off.handles.is_empty());
    }

    #[test]
    fn approval_card_caps_args() {
        let args: Vec<String> = (0..10).map(|i| format!("arg{i}")).collect();
        let out = build_named(
            "approval_card",
            json!({ "id": "ap", "max_args": 2, "args": args }),
        );
        assert!(find(&out.node, "ap__a1").is_some());
        assert!(find(&out.node, "ap__a2").is_none());
        assert_eq!(text_of(&out.node, "ap__a_more"), "+8 more");
    }

    #[test]
    fn prompt_library_filters_and_keeps_source_indices() {
        let out = build_named(
            "prompt_library",
            json!({ "id": "pl", "query": "ticket",
                    "prompts": ["Summarize", { "title": "Ticket reply", "body": "Support tone", "tag": "support" },
                                { "title": "Other", "body": "nothing here" }] }),
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 1);
        assert_eq!(selects[0].index, Some(1), "source index survives filtering");
        assert_eq!(text_of(&out.node, "pl__p1__t"), "Ticket reply");
        assert_eq!(text_of(&out.node, "pl__p1__tag__t"), "support");
    }

    #[test]
    fn prompt_library_searchable_and_empty() {
        let out = build_named("prompt_library", json!({ "id": "pl", "searchable": true }));
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "pl__q" && h.event == KitEvent::Change));
        assert_eq!(text_of(&out.node, "pl__empty"), "No prompts");
    }

    #[test]
    fn approval_card_and_prompt_library_ids_are_unique() {
        for out in [
            build_named("approval_card", json!({ "id": "a", "args": ["x"] })),
            build_named(
                "prompt_library",
                json!({ "id": "b", "prompts": ["p", { "title": "q", "tag": "t" }] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn key_value_editor_rows_and_handles() {
        let out = build_named(
            "key_value_editor",
            json!({ "id": "kv", "entries": [{ "key": "a", "value": "1" }, "b=2"] }),
        );
        assert_eq!(text_of(&out.node, "kv__r0__k"), "a");
        assert_eq!(text_of(&out.node, "kv__r0__v"), "1");
        assert_eq!(text_of(&out.node, "kv__r1__k"), "b");
        assert_eq!(text_of(&out.node, "kv__r1__v"), "2");
        let changes: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Change)
            .collect();
        assert_eq!(changes.len(), 4);
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "kv__add" && h.event == KitEvent::Click));
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "kv__r1__x" && h.event == KitEvent::Dismiss));
    }

    #[test]
    fn key_value_editor_flags() {
        let out = build_named(
            "key_value_editor",
            json!({ "id": "kv", "entries": ["a=1"], "removable": false, "addable": false }),
        );
        assert!(out.handles.iter().all(|h| h.event == KitEvent::Change));
        let empty = build_named("key_value_editor", json!({ "id": "kv", "addable": false }));
        assert_eq!(text_of(&empty.node, "kv__empty"), "No pairs");
    }

    #[test]
    fn copy_field_reports_copy() {
        let out = build_named("copy_field", json!({ "id": "cf", "value": "sk-123" }));
        assert_eq!(text_of(&out.node, "cf__t"), "sk-123");
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "cf__copy" && h.event == KitEvent::Click));
        let copied = build_named("copy_field", json!({ "id": "cf", "copied": true }));
        match &find(&copied.node, "cf__copy").unwrap().kind {
            NodeKind::Icon { name, .. } => assert_eq!(name, "check"),
            other => panic!("unexpected {other:?}"),
        }
        let off = build_named("copy_field", json!({ "id": "cf", "disabled": true }));
        assert!(off.handles.is_empty());
    }

    #[test]
    fn key_value_editor_and_copy_field_ids_are_unique() {
        for out in [
            build_named(
                "key_value_editor",
                json!({ "id": "a", "entries": ["x=1", "y=2"] }),
            ),
            build_named("copy_field", json!({ "id": "b", "value": "v" })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn coachmark_wires_next_and_skip() {
        let out = build_named(
            "coachmark",
            json!({ "id": "cm", "step": 2, "total": 3, "title": "Find anything", "body": "Press /",
                    "next_label": "Got it" }),
        );
        assert_eq!(text_of(&out.node, "cm__n"), "2/3");
        assert_eq!(text_of(&out.node, "cm__title"), "Find anything");
        assert_eq!(text_of(&out.node, "cm__next__t"), "Got it");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("cm__next", KitEvent::Click)));
        assert!(events.contains(&("cm__skip", KitEvent::Dismiss)));
        assert_eq!(out.handles.len(), 2);
    }

    #[test]
    fn coachmark_clamps_the_counter() {
        let out = build_named("coachmark", json!({ "id": "cm", "step": 5, "total": 2 }));
        assert_eq!(text_of(&out.node, "cm__n"), "5/5");
    }

    #[test]
    fn notification_center_rows_and_clear() {
        let out = build_named(
            "notification_center",
            json!({ "id": "nc", "items": [
                { "title": "Build finished", "body": "2m", "time": "09:41", "unread": true, "icon": "check-circle" },
                { "title": "Old note", "unread": false }
            ] }),
        );
        assert_eq!(text_of(&out.node, "nc__n0__t"), "Build finished");
        assert!(find(&out.node, "nc__n0__dot").is_some());
        assert!(find(&out.node, "nc__n1__dot").is_none());
        assert!(find(&out.node, "nc__rule0").is_some());
        assert!(
            find(&out.node, "nc__rule1").is_none(),
            "no rule after the last row"
        );
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 2);
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "nc__clear" && h.event == KitEvent::Click));
    }

    #[test]
    fn notification_center_empty_and_no_clear() {
        let out = build_named(
            "notification_center",
            json!({ "id": "nc", "clearing": false }),
        );
        assert_eq!(text_of(&out.node, "nc__empty"), "Nothing new");
        assert!(!out.handles.iter().any(|h| h.id == "nc__clear"));
    }

    #[test]
    fn coachmark_and_notification_center_ids_are_unique() {
        for out in [
            build_named("coachmark", json!({ "id": "a" })),
            build_named(
                "notification_center",
                json!({ "id": "b", "items": [{ "title": "x" }, { "title": "y" }] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn settings_list_rows_and_trailing_controls() {
        let out = build_named(
            "settings_list",
            json!({ "id": "sl", "title": "Account", "items": [
                { "label": "Profile", "icon": "user" },
                { "label": "Notifications", "kind": "switch", "on": true },
                { "label": "Plan", "kind": "value", "value": "Pro" },
                { "label": "Delete", "danger": true }
            ] }),
        );
        assert_eq!(text_of(&out.node, "sl__title"), "Account");
        assert!(find(&out.node, "sl__s0__ch").is_some());
        match &find(&out.node, "sl__s1__sw").unwrap().kind {
            NodeKind::Switch { checked, .. } => assert!(*checked),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(text_of(&out.node, "sl__s2__v"), "Pro");
        assert!(find(&out.node, "sl__s2__ch").is_none());
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(selects.len(), 4);
    }

    #[test]
    fn settings_list_stacks_descriptions() {
        let out = build_named(
            "settings_list",
            json!({ "id": "sl", "items": [{ "label": "Sync", "description": "Across devices" }] }),
        );
        assert_eq!(text_of(&out.node, "sl__s0__d"), "Across devices");
        assert!(find(&out.node, "sl__s0__in").is_some());
    }

    #[test]
    fn profile_card_identity_stats_actions() {
        let out = build_named(
            "profile_card",
            json!({ "id": "pc", "name": "Ada Lovelace", "handle": "ada",
                    "stats": [{ "label": "Repos", "value": "12" }, { "label": "Stars", "value": "3.4k" }],
                    "actions": ["Follow", "Message"], "primary": "Follow" }),
        );
        assert_eq!(text_of(&out.node, "pc__init"), "AL");
        assert_eq!(text_of(&out.node, "pc__h"), "@ada");
        assert_eq!(text_of(&out.node, "pc__st0v"), "12");
        assert_eq!(text_of(&out.node, "pc__st1l"), "Stars");
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        match &find(&out.node, "pc__a0__p").unwrap().kind {
            NodeKind::Stack { style, .. } => {
                assert!(style.unwrap().bg.is_some(), "primary has a plate")
            }
            other => panic!("unexpected {other:?}"),
        }
        match &find(&out.node, "pc__a1__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_none()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn profile_card_without_stats_or_actions() {
        let out = build_named("profile_card", json!({ "id": "pc", "name": "Bo" }));
        assert_eq!(text_of(&out.node, "pc__init"), "B");
        assert!(find(&out.node, "pc__stats").is_none());
        assert!(find(&out.node, "pc__acts").is_none());
        assert!(out.handles.is_empty());
    }

    #[test]
    fn settings_list_and_profile_card_ids_are_unique() {
        for out in [
            build_named(
                "settings_list",
                json!({ "id": "a", "items": [{ "label": "x", "description": "d" }, { "label": "y", "kind": "switch" }] }),
            ),
            build_named(
                "profile_card",
                json!({ "id": "b", "name": "A B", "stats": [{ "label": "l", "value": "1" }], "actions": ["Go"] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn offline_banner_actions_and_queue() {
        let out = build_named(
            "offline_banner",
            json!({ "id": "ob", "queued": 3, "dismiss": true }),
        );
        assert_eq!(text_of(&out.node, "ob__t"), "You are offline");
        assert_eq!(text_of(&out.node, "ob__q"), "3 queued");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("ob__retry", KitEvent::Click)));
        assert!(events.contains(&("ob__x", KitEvent::Dismiss)));
        let quiet = build_named("offline_banner", json!({ "id": "ob", "retry": false }));
        assert!(quiet.handles.is_empty());
        assert!(find(&quiet.node, "ob__q").is_none());
    }

    #[test]
    fn sync_status_states() {
        let cases = [
            (
                json!({ "id": "ss", "state": "synced", "ago": "2m" }),
                "Synced 2m",
                true,
            ),
            (json!({ "id": "ss", "state": "syncing" }), "Syncing…", false),
            (
                json!({ "id": "ss", "state": "pending", "pending": 4 }),
                "4 pending",
                true,
            ),
            (json!({ "id": "ss", "state": "error" }), "Sync failed", true),
        ];
        for (props, label, has_action) in cases {
            let out = build_named("sync_status", props);
            assert_eq!(text_of(&out.node, "ss__t"), label);
            assert_eq!(
                out.handles.iter().any(|h| h.id == "ss__sync"),
                has_action,
                "{label}"
            );
        }
    }

    #[test]
    fn offline_banner_and_sync_status_ids_are_unique() {
        for out in [
            build_named("offline_banner", json!({ "id": "a", "dismiss": true })),
            build_named(
                "sync_status",
                json!({ "id": "b", "state": "error", "error": "e" }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn page_header_renders_masthead_and_actions() {
        let out = build_named(
            "page_header",
            json!({ "id": "ph", "overline": "Workspace / Billing", "title": "Invoices",
                    "subtitle": "All charges", "rule": true,
                    "actions": ["Export", { "label": "New", "primary": true },
                                { "label": "Archive", "disabled": true }] }),
        );
        assert_eq!(text_of(&out.node, "ph__ov"), "Workspace / Billing");
        assert_eq!(text_of(&out.node, "ph__title"), "Invoices");
        assert_eq!(text_of(&out.node, "ph__sub"), "All charges");
        assert!(find(&out.node, "ph__rule").is_some());
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)],
            "disabled action has no handle"
        );
        match &find(&out.node, "ph__a1__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn data_grid_toolbar_wires_search_filters_and_controls() {
        let out = build_named(
            "data_grid_toolbar",
            json!({ "id": "dg", "query": "acme",
                    "filters": [{ "label": "Open", "on": true }, "Mine"] }),
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "dg__in" && h.event == KitEvent::Change));
        for c in ["dg__sort", "dg__columns", "dg__density"] {
            assert!(
                out.handles
                    .iter()
                    .any(|h| h.id == c && h.event == KitEvent::Click),
                "{c}"
            );
        }
        let filters: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            filters.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        match &find(&out.node, "dg__f0__p").unwrap().kind {
            NodeKind::Container { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn page_header_and_data_grid_toolbar_ids_are_unique() {
        for out in [
            build_named("page_header", json!({ "id": "a", "actions": ["Go"] })),
            build_named("data_grid_toolbar", json!({ "id": "b", "filters": ["x"] })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn wizard_steps_and_footer() {
        let out = build_named(
            "wizard",
            json!({ "id": "wz", "active": 1, "steps": ["Account", "Billing", "Done"],
                    "body": ["Pick a plan"] }),
        );
        assert_eq!(text_of(&out.node, "wz__n"), "2/3");
        assert_eq!(text_of(&out.node, "wz__title"), "Billing");
        assert_eq!(text_of(&out.node, "wz__next__t"), "Next");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("wz__back", KitEvent::Click)));
        assert!(events.contains(&("wz__next", KitEvent::Click)));

        let first = build_named("wizard", json!({ "id": "wz", "steps": ["A", "B"] }));
        assert!(
            !first.handles.iter().any(|h| h.id == "wz__back"),
            "no back on step 0"
        );
        let last = build_named(
            "wizard",
            json!({ "id": "wz", "active": 1, "steps": ["A", "B"] }),
        );
        assert_eq!(text_of(&last.node, "wz__next__t"), "Finish");
    }

    #[test]
    fn wizard_clamps_active() {
        let out = build_named(
            "wizard",
            json!({ "id": "wz", "active": 9, "steps": ["A", "B"] }),
        );
        assert_eq!(text_of(&out.node, "wz__n"), "2/2");
    }

    #[test]
    fn toc_indents_and_marks_active() {
        let out = build_named(
            "table_of_contents",
            json!({ "id": "toc", "active": 1,
                    "headings": ["Intro", { "label": "Setup", "level": 2 }, { "label": "Deep", "level": 3 }] }),
        );
        assert_eq!(text_of(&out.node, "toc__h0__n"), "01");
        assert_eq!(text_of(&out.node, "toc__h1__t"), "Setup");
        let pad = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Container { children: _, .. } => out.node.find(id).unwrap().padding.left,
            _ => unreachable!(),
        };
        assert_eq!(pad("toc__h0__in"), 8.0);
        assert_eq!(pad("toc__h2__in"), 32.0);
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            3
        );
    }

    #[test]
    fn wizard_and_table_of_contents_ids_are_unique() {
        for out in [
            build_named(
                "wizard",
                json!({ "id": "a", "steps": ["x", "y"], "body": ["b"] }),
            ),
            build_named(
                "table_of_contents",
                json!({ "id": "b", "headings": ["x", "y"] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn help_panel_groups_and_keycaps() {
        let out = build_named(
            "help_panel",
            json!({ "id": "hp", "title": "Shortcuts", "groups": [
                { "title": "global", "items": [
                    { "keys": ["⌘", "K"], "label": "Command palette" },
                    { "keys": ["/"], "label": "Search" }
                ] }
            ] }),
        );
        assert_eq!(text_of(&out.node, "hp__title"), "Shortcuts");
        assert_eq!(text_of(&out.node, "hp__g0__t"), "GLOBAL");
        assert_eq!(text_of(&out.node, "hp__g0__kt0_0"), "⌘");
        assert_eq!(text_of(&out.node, "hp__g0__l0"), "Command palette");
        assert_eq!(text_of(&out.node, "hp__g0__kt1_0"), "/");
        assert!(out.handles.is_empty());
    }

    #[test]
    fn error_boundary_wires_and_caps() {
        let details: Vec<String> = (0..10).map(|i| format!("at frame {i}")).collect();
        let out = build_named(
            "error_boundary",
            json!({ "id": "eb", "code": "E_BOOM", "message": "Exploded",
                    "details": details, "max_details": 2, "dismiss": true }),
        );
        assert_eq!(text_of(&out.node, "eb__code"), "E_BOOM");
        assert_eq!(text_of(&out.node, "eb__msg"), "Exploded");
        assert_eq!(text_of(&out.node, "eb__d0"), "at frame 0");
        assert!(find(&out.node, "eb__d1").is_some());
        assert!(find(&out.node, "eb__d2").is_none());
        assert_eq!(text_of(&out.node, "eb__d_more"), "+8 more");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("eb__retry", KitEvent::Click)));
        assert!(events.contains(&("eb__x", KitEvent::Dismiss)));

        let off = build_named(
            "error_boundary",
            json!({ "id": "eb", "disabled": true, "dismiss": true }),
        );
        assert!(off.handles.is_empty());
    }

    #[test]
    fn help_panel_and_error_boundary_ids_are_unique() {
        for out in [
            build_named(
                "help_panel",
                json!({ "id": "a", "groups": [{ "items": [{ "keys": ["a"], "label": "x" }] }] }),
            ),
            build_named(
                "error_boundary",
                json!({ "id": "b", "details": ["x"], "dismiss": true }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn segmented_field_selects_by_value_or_index() {
        let by_value = build_named(
            "segmented_field",
            json!({ "id": "sf", "value": "Week", "options": ["Day", "Week", "Month"] }),
        );
        let sel: Vec<_> = by_value
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            sel.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)]
        );
        match &find(&by_value.node, "sf__s1__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        match &find(&by_value.node, "sf__s0__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_none()),
            other => panic!("unexpected {other:?}"),
        }

        let by_index = build_named(
            "segmented_field",
            json!({ "id": "sf", "active": 9, "options": ["A", "B"] }),
        );
        match &find(&by_index.node, "sf__s1__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn segmented_field_skips_disabled() {
        let out = build_named(
            "segmented_field",
            json!({ "id": "sf", "options": [{ "label": "A", "disabled": true }, "B"] }),
        );
        let sel: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(sel.len(), 1);
        assert_eq!(sel[0].index, Some(1));
    }

    #[test]
    fn segmented_field_ids_are_unique() {
        let out = build_named(
            "segmented_field",
            json!({ "id": "sf", "options": ["a", "b", "c"] }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn empty_search_shows_the_nothing_state() {
        let out = build_named(
            "empty_search",
            json!({ "id": "es", "query": "zzz", "results": 0, "suggestions": ["Try zed", "Clear filters"] }),
        );
        assert_eq!(text_of(&out.node, "es__et"), "No results for \"zzz\"");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("es__in", KitEvent::Change)));
        assert!(events.contains(&("es__clear", KitEvent::Click)));
        assert!(events.contains(&("es__g0", KitEvent::Click)));

        let hits = build_named(
            "empty_search",
            json!({ "id": "es2", "query": "a", "results": 3 }),
        );
        assert_eq!(text_of(&hits.node, "es2__count"), "3 results");
        assert!(find(&hits.node, "es2__empty").is_none());
        let idle = build_named("empty_search", json!({ "id": "es3" }));
        assert!(
            !idle.handles.iter().any(|h| h.id == "es3__clear"),
            "no clear without a query"
        );
    }

    #[test]
    fn column_picker_rows_and_flags() {
        let out = build_named(
            "column_picker",
            json!({ "id": "cp", "removable": true,
                    "columns": [{ "label": "Name" }, { "label": "Secret", "hidden": true }] }),
        );
        assert_eq!(text_of(&out.node, "cp__c0__t"), "Name");
        match &find(&out.node, "cp__c0__cb").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        match &find(&out.node, "cp__c1__cb").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_none()),
            other => panic!("unexpected {other:?}"),
        }
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "cp__c1__x" && h.event == KitEvent::Dismiss));
        assert_eq!(
            out.handles
                .iter()
                .filter(|h| h.event == KitEvent::Select)
                .count(),
            2
        );
    }

    #[test]
    fn empty_search_and_column_picker_ids_are_unique() {
        for out in [
            build_named(
                "empty_search",
                json!({ "id": "a", "query": "q", "suggestions": ["x"] }),
            ),
            build_named(
                "column_picker",
                json!({ "id": "b", "removable": true, "columns": ["x", "y"] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn chat_thread_namespaces_and_keeps_the_tail() {
        let messages: Vec<serde_json::Value> = (0..5)
            .map(|i| json!({ "id": "m", "role": "agent", "text": format!("msg {i}") }))
            .collect();
        let out = build_named(
            "chat_thread",
            json!({ "id": "ct", "max": 2, "messages": messages }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        assert!(
            ids.iter()
                .any(|x| x == "ct__3_m__row" || x.starts_with("ct__3_m")),
            "{ids:?}"
        );
        assert!(ids.iter().any(|x| x.starts_with("ct__4_m")), "{ids:?}");
        assert!(
            !ids.iter().any(|x| x.starts_with("ct__2_m")),
            "older messages are dropped"
        );
    }

    #[test]
    fn chat_thread_flattens_child_handles() {
        let out = build_named(
            "chat_thread",
            json!({ "id": "ct", "messages": [
                { "id": "a", "role": "agent", "text": "one", "actions": [{ "label": "Copy" }] },
                { "id": "b", "role": "agent", "text": "two", "actions": [{ "label": "Copy" }] }
            ] }),
        );
        let idx: Vec<_> = out.handles.iter().filter_map(|h| h.index).collect();
        assert_eq!(idx, vec![0, 1], "one flat sequence across messages");
        let empty = build_named("chat_thread", json!({ "id": "ct2" }));
        assert_eq!(text_of(&empty.node, "ct2__empty"), "No messages");
    }

    #[test]
    fn chat_thread_ids_are_unique_even_with_repeated_inner_ids() {
        let out = build_named(
            "chat_thread",
            json!({ "id": "ct", "messages": [
                { "id": "same", "role": "user", "text": "hi" },
                { "id": "same", "role": "agent", "text": "hello" }
            ] }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn approval_queue_namespaces_each_card() {
        let out = build_named(
            "approval_queue",
            json!({ "id": "aq", "requests": [
                { "title": "Run build", "tool": "shell", "args": ["cargo build"] },
                { "title": "Push", "tool": "git", "danger": true }
            ] }),
        );
        assert_eq!(text_of(&out.node, "aq__n"), "2");
        let ids: Vec<_> = out.handles.iter().map(|h| h.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["aq__q0__ok", "aq__q0__no", "aq__q1__ok", "aq__q1__no"]
        );
        let empty = build_named("approval_queue", json!({ "id": "aq2" }));
        assert_eq!(text_of(&empty.node, "aq2__empty"), "Nothing waiting");
        assert_eq!(text_of(&empty.node, "aq2__n"), "0");
    }

    #[test]
    fn diff_stat_totals_and_bars() {
        let out = build_named(
            "diff_stat",
            json!({ "id": "ds", "files": [
                { "name": "a.rs", "add": 30, "del": 10 },
                { "name": "b.rs", "add": 5, "del": 5 }
            ] }),
        );
        assert_eq!(text_of(&out.node, "ds__f0__a"), "+30");
        assert_eq!(text_of(&out.node, "ds__f0__d"), "-10");
        assert_eq!(text_of(&out.node, "ds__totals"), "+35 -15");
        assert_eq!(out.handles.len(), 0);
        let empty = build_named("diff_stat", json!({ "id": "ds2" }));
        assert_eq!(text_of(&empty.node, "ds2__empty"), "No changes");
    }

    #[test]
    fn approval_queue_and_diff_stat_ids_are_unique() {
        for out in [
            build_named(
                "approval_queue",
                json!({ "id": "a", "requests": [{ "title": "x", "args": ["y"] }, { "title": "z" }] }),
            ),
            build_named(
                "diff_stat",
                json!({ "id": "b", "files": [{ "name": "f", "add": 1, "del": 2 }] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn chat_controls_default_row() {
        let out = build_named("chat_controls", json!({ "id": "cc", "value": "up" }));
        let ids: Vec<_> = out.handles.iter().map(|h| h.id.as_str()).collect();
        assert_eq!(ids, vec!["cc__up", "cc__down", "cc__regen"]);
        match &find(&out.node, "cc__up__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        match &find(&out.node, "cc__down__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.is_none()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn chat_controls_flags() {
        let out = build_named(
            "chat_controls",
            json!({ "id": "cc", "feedback": false, "regenerate": false, "stop": true }),
        );
        let ids: Vec<_> = out.handles.iter().map(|h| h.id.as_str()).collect();
        assert_eq!(ids, vec!["cc__stop"]);
        let off = build_named(
            "chat_controls",
            json!({ "id": "cc", "stop": true, "disabled": true }),
        );
        assert!(off.handles.is_empty());
        assert!(find(&off.node, "cc__stop__i").is_some(), "still renders");
    }

    #[test]
    fn chat_controls_ids_are_unique() {
        let out = build_named(
            "chat_controls",
            json!({ "id": "cc", "stop": true, "value": "down" }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn table_footer_range_and_edges() {
        let mid = build_named(
            "table_footer",
            json!({ "id": "tf", "page": 2, "page_size": 20, "total": 340 }),
        );
        assert_eq!(text_of(&mid.node, "tf__range"), "21–40 of 340");
        assert_eq!(text_of(&mid.node, "tf__page"), "2/17");
        let ids: Vec<_> = mid.handles.iter().map(|h| h.id.as_str()).collect();
        assert_eq!(ids, vec!["tf__prev", "tf__next"]);

        let first = build_named(
            "table_footer",
            json!({ "id": "tf", "page": 1, "total": 340 }),
        );
        assert!(
            !first.handles.iter().any(|h| h.id == "tf__prev"),
            "no prev on page 1"
        );
        let last = build_named(
            "table_footer",
            json!({ "id": "tf", "page": 999, "total": 340 }),
        );
        assert_eq!(text_of(&last.node, "tf__page"), "17/17", "page clamps");
        assert!(!last.handles.iter().any(|h| h.id == "tf__next"));

        let none = build_named("table_footer", json!({ "id": "tf", "total": 0 }));
        assert_eq!(text_of(&none.node, "tf__range"), "0 of 0");
    }

    #[test]
    fn table_footer_size_options() {
        let out = build_named(
            "table_footer",
            json!({ "id": "tf", "page_size": 50, "total": 100, "sizes": [20, 50, 100] }),
        );
        let sizes: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            sizes.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)]
        );
        match &find(&out.node, "tf__sz1__p").unwrap().kind {
            NodeKind::Container { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        match &find(&out.node, "tf__sz0__p").unwrap().kind {
            NodeKind::Container { style, .. } => assert!(style.unwrap().bg.is_none()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn code_header_stamps_and_copy() {
        let out = build_named(
            "code_header",
            json!({ "id": "ch", "filename": "lib.rs", "language": "rust", "lines": 42, "copied": true, "dismiss": true }),
        );
        assert_eq!(text_of(&out.node, "ch__f"), "lib.rs");
        assert_eq!(text_of(&out.node, "ch__lang"), "RUST");
        assert_eq!(text_of(&out.node, "ch__n"), "42 ln");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("ch__copy", KitEvent::Click)));
        assert!(events.contains(&("ch__x", KitEvent::Dismiss)));
    }

    #[test]
    fn table_footer_and_code_header_ids_are_unique() {
        for out in [
            build_named(
                "table_footer",
                json!({ "id": "a", "total": 30, "sizes": [10, 20] }),
            ),
            build_named(
                "code_header",
                json!({ "id": "b", "filename": "x", "dismiss": true }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn action_sheet_lists_actions_and_cancel() {
        let out = build_named(
            "action_sheet",
            json!({ "id": "as", "title": "Photo", "message": "Pick one",
                    "actions": [{ "label": "Share", "icon": "share" },
                                { "label": "Delete", "danger": true },
                                { "label": "Locked", "disabled": true }] }),
        );
        assert_eq!(text_of(&out.node, "as__title"), "Photo");
        assert_eq!(text_of(&out.node, "as__msg"), "Pick one");
        assert_eq!(text_of(&out.node, "as__a1__t"), "Delete");
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)],
            "disabled action has no handle"
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "as__cancel" && h.event == KitEvent::Dismiss));
    }

    #[test]
    fn metric_tile_value_delta_and_bar() {
        let out = build_named(
            "metric_tile",
            json!({ "id": "mt", "label": "requests", "value": "12.4k",
                    "delta": -3.2, "caption": "vs last hour", "bar": 0.4 }),
        );
        assert_eq!(text_of(&out.node, "mt__lab"), "REQUESTS");
        assert_eq!(text_of(&out.node, "mt__v"), "12.4k");
        assert_eq!(text_of(&out.node, "mt__d"), "-3.2");
        assert_eq!(text_of(&out.node, "mt__cap"), "vs last hour");
        match &find(&out.node, "mt__bar").unwrap().kind {
            NodeKind::Progress(d) => assert!((d.value - 0.4).abs() < 1e-6),
            other => panic!("unexpected {other:?}"),
        }
        let plain = build_named("metric_tile", json!({ "id": "mt2", "value": "3" }));
        assert!(find(&plain.node, "mt2__foot").is_none());
        assert!(find(&plain.node, "mt2__bar").is_none());
    }

    #[test]
    fn action_sheet_and_metric_tile_ids_are_unique() {
        for out in [
            build_named(
                "action_sheet",
                json!({ "id": "a", "actions": ["x", { "label": "y", "icon": "share" }] }),
            ),
            build_named(
                "metric_tile",
                json!({ "id": "b", "label": "l", "value": "v", "delta": 1.0, "caption": "c", "bar": 0.5 }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn emoji_picker_filters_without_renumbering() {
        let out = build_named(
            "emoji_picker",
            json!({ "id": "ep", "emojis": ["😀", "🎉", "🚀"], "query": "🚀", "value": "🚀" }),
        );
        let sel: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(sel.len(), 1);
        assert_eq!(sel[0].index, Some(2), "source index survives filtering");
        match &find(&out.node, "ep__e2__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        let empty = build_named(
            "emoji_picker",
            json!({ "id": "ep2", "emojis": ["😀"], "query": "zz" }),
        );
        assert_eq!(text_of(&empty.node, "ep2__empty"), "No matches");
    }

    #[test]
    fn font_size_picker_ladder() {
        let out = build_named(
            "font_size_picker",
            json!({ "id": "fs", "value": 16, "sizes": [12, 16, 20] }),
        );
        let sel: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            sel.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)]
        );
        match &find(&out.node, "fs__s1__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        match &find(&out.node, "fs__s0__p").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_none()),
            other => panic!("unexpected {other:?}"),
        }
        let defaults = build_named("font_size_picker", json!({ "id": "fs2" }));
        assert_eq!(defaults.handles.len(), 5);
    }

    #[test]
    fn emoji_picker_and_font_size_picker_ids_are_unique() {
        for out in [
            build_named(
                "emoji_picker",
                json!({ "id": "a", "emojis": ["😀", "🎉"], "value": "🎉" }),
            ),
            build_named("font_size_picker", json!({ "id": "b", "value": 12 })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn country_picker_filters_and_marks() {
        let out = build_named(
            "country_picker",
            json!({ "id": "cp", "value": "+91",
                    "countries": [{ "code": "US", "name": "United States", "dial": "+1" },
                                  "IN|India|+91", { "code": "JP", "name": "Japan", "dial": "+81" }] }),
        );
        let sel: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            sel.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)]
        );
        assert!(
            find(&out.node, "cp__c1__ck").is_some(),
            "dial match marks the row"
        );
        assert!(find(&out.node, "cp__c0__ck").is_none());

        let filtered = build_named(
            "country_picker",
            json!({ "id": "cp", "query": "ind",
                    "countries": ["US|United States|+1", "IN|India|+91"] }),
        );
        let sel: Vec<_> = filtered
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(sel.len(), 1);
        assert_eq!(sel[0].index, Some(1), "source index survives filtering");
    }

    #[test]
    fn timezone_picker_offsets_and_selection() {
        let out = build_named(
            "timezone_picker",
            json!({ "id": "tz", "value": "Asia/Kolkata",
                    "zones": [{ "name": "UTC", "offset": "+00:00" },
                              "Asia/Kolkata|+05:30",
                              { "name": "America/New_York", "offset": "-05:00", "label": "EST" }] }),
        );
        assert_eq!(text_of(&out.node, "tz__z1__o"), "+05:30");
        assert_eq!(text_of(&out.node, "tz__z2__l"), "EST");
        assert!(find(&out.node, "tz__z1__ck").is_some());
        assert!(find(&out.node, "tz__z0__ck").is_none());
        assert_eq!(out.handles.len(), 3);
    }

    #[test]
    fn country_and_timezone_picker_ids_are_unique() {
        for out in [
            build_named(
                "country_picker",
                json!({ "id": "a", "countries": ["US|United States|+1"] }),
            ),
            build_named(
                "timezone_picker",
                json!({ "id": "b", "zones": ["UTC|+00:00"] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn avatar_picker_marks_and_derives_initials() {
        let out = build_named(
            "avatar_picker",
            json!({ "id": "ap", "value": "Ada Lovelace",
                    "people": ["Ada Lovelace", { "name": "Bo Chen", "initials": "BC" }] }),
        );
        assert_eq!(text_of(&out.node, "ap__p0__t"), "AL");
        assert_eq!(text_of(&out.node, "ap__p1__t"), "BC");
        match &find(&out.node, "ap__p0").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(out.handles.len(), 2);
    }

    #[test]
    fn file_picker_breadcrumb_and_rows() {
        let out = build_named(
            "file_picker",
            json!({ "id": "fp", "path": "/Users/me/sofuu",
                    "files": [{ "name": "src", "dir": true },
                              { "name": "lib.rs", "size": "12 KB" }] }),
        );
        assert_eq!(text_of(&out.node, "fp__pt"), "Users / me / sofuu");
        assert_eq!(text_of(&out.node, "fp__f1__s"), "12 KB");
        assert!(
            find(&out.node, "fp__f0__ch").is_some(),
            "folders get a chevron"
        );
        assert!(find(&out.node, "fp__f1__ch").is_none());
        assert_eq!(out.handles.len(), 2);

        let empty = build_named("file_picker", json!({ "id": "fp2", "path": "/x" }));
        assert_eq!(text_of(&empty.node, "fp2__empty"), "Empty folder");
    }

    #[test]
    fn avatar_picker_and_file_picker_ids_are_unique() {
        for out in [
            build_named(
                "avatar_picker",
                json!({ "id": "a", "people": ["A B", "C D"] }),
            ),
            build_named(
                "file_picker",
                json!({ "id": "b", "files": [{ "name": "x" }] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn focus_ring_toggles_the_rail() {
        let out = build_named(
            "focus_ring",
            json!({ "id": "fr", "focused": true, "body": ["x"] }),
        );
        match &out.node.kind {
            NodeKind::Container {
                style, interactive, ..
            } => {
                let style = style.expect("focused rail");
                assert_eq!(style.border_width, 2.0);
                assert!(!interactive, "a focused wrapper is not a target");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(out.handles.is_empty());

        let idle = build_named("focus_ring", json!({ "id": "fr", "body": ["x"] }));
        match &idle.node.kind {
            NodeKind::Container {
                style, interactive, ..
            } => {
                assert!(style.is_none());
                assert!(*interactive, "unfocused wrapper is the focus target");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(idle.handles.len(), 1);
    }

    #[test]
    fn focus_ring_invalid_and_offset() {
        let out = build_named(
            "focus_ring",
            json!({ "id": "fr", "focused": true, "invalid": true, "offset": 4 }),
        );
        assert_eq!(out.node.padding.top, 4.0);
        match &out.node.kind {
            NodeKind::Container { style, .. } => {
                let style = style.unwrap();
                let tokens = crate::kit::tokens::resolve(crate::theme::ThemeMode::Light, None);
                assert_eq!(style.border, Some(tokens.danger));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn skip_link_focus_state() {
        let idle = build_named("skip_link", json!({ "id": "sl" }));
        assert_eq!(text_of(&idle.node, "sl__t"), "Skip to content");
        match &find(&idle.node, "sl").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_none()),
            other => panic!("unexpected {other:?}"),
        }
        let on = build_named(
            "skip_link",
            json!({ "id": "sl", "focused": true, "href": "#main" }),
        );
        match &find(&on.node, "sl").unwrap().kind {
            NodeKind::Stack { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(on.node.design_key.as_deref(), Some("#main"));
        assert!(on
            .handles
            .iter()
            .any(|h| h.id == "sl" && h.event == KitEvent::Click));
    }

    #[test]
    fn focus_ring_and_skip_link_ids_are_unique() {
        for out in [
            build_named(
                "focus_ring",
                json!({ "id": "a", "focused": true, "body": ["x"] }),
            ),
            build_named("skip_link", json!({ "id": "b" })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn code_block_header_body_and_gutter() {
        let out = build_named(
            "code_block",
            json!({ "id": "cb", "filename": "lib.rs", "language": "rust",
                  "line_numbers": true, "source": "fn a() {}\nfn b() {}" }),
        );
        assert_eq!(text_of(&out.node, "cb__hdr__f"), "lib.rs");
        assert_eq!(text_of(&out.node, "cb__hdr__n"), "2 ln");
        assert_eq!(text_of(&out.node, "cb__l0__n"), "  1");
        assert_eq!(text_of(&out.node, "cb__l1__c"), "fn b() {}");
        assert!(out.handles.iter().any(|h| h.id == "cb__hdr__copy"));
    }

    #[test]
    fn code_block_truncates() {
        let src: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();
        let out = build_named(
            "code_block",
            json!({ "id": "cb", "max_lines": 3, "source": src }),
        );
        assert!(find(&out.node, "cb__l2__c").is_some());
        assert!(find(&out.node, "cb__l3__c").is_none());
        assert_eq!(text_of(&out.node, "cb__more"), "+7 lines");
    }

    #[test]
    fn breadcrumb_overflow_keeps_ends() {
        let out = build_named(
            "breadcrumb_overflow",
            json!({ "id": "bc", "max": 3, "items": ["a", "b", "c", "d", "e"] }),
        );
        assert!(find(&out.node, "bc__b0__t").is_some());
        assert!(find(&out.node, "bc__ellipsis").is_some());
        assert!(find(&out.node, "bc__b4__t").is_some());
        assert!(find(&out.node, "bc__b1__t").is_none());
        let selects: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        // a, then the ellipsis opening at the first hidden item (b);
        // e is the current page and has no handle.
        assert_eq!(
            selects.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
    }

    #[test]
    fn breadcrumb_overflow_short_and_static() {
        let short = build_named(
            "breadcrumb_overflow",
            json!({ "id": "bc", "items": ["x", "y"] }),
        );
        assert!(find(&short.node, "bc__ellipsis__t").is_none());
        assert_eq!(short.handles.len(), 1, "only x is a target");
        let fixed = build_named(
            "breadcrumb_overflow",
            json!({ "id": "bc", "expandable": false, "max": 2, "items": ["a", "b", "c"] }),
        );
        assert!(fixed.handles.iter().all(|h| h.id != "bc__ellipsis"));
    }

    #[test]
    fn code_block_and_breadcrumb_overflow_ids_are_unique() {
        for out in [
            build_named(
                "code_block",
                json!({ "id": "a", "line_numbers": true, "source": ["x", "y"] }),
            ),
            build_named(
                "breadcrumb_overflow",
                json!({ "id": "b", "max": 2, "items": ["a", "b", "c"] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn input_chip_wires_click_and_dismiss() {
        let out = build_named(
            "input_chip",
            json!({ "id": "ic", "label": "Rust", "icon": "code" }),
        );
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("ic", KitEvent::Click)));
        assert!(events.contains(&("ic__x", KitEvent::Dismiss)));
        assert!(find(&out.node, "ic__i").is_some());
        let fixed = build_named(
            "input_chip",
            json!({ "id": "ic", "label": "Rust", "removable": false, "pressed": true }),
        );
        assert!(!fixed.handles.iter().any(|h| h.id == "ic__x"));
        let off = build_named(
            "input_chip",
            json!({ "id": "ic", "label": "Rust", "disabled": true }),
        );
        assert!(off.handles.is_empty());
    }

    #[test]
    fn toggle_button_states() {
        let on = build_named(
            "toggle_button",
            json!({ "id": "tb", "label": "Bold", "icon": "bold", "pressed": true }),
        );
        assert_eq!(out_click(&on), vec!["tb"]);
        match &find(&on.node, "tb__p").unwrap().kind {
            NodeKind::Container { style, .. } => assert!(style.unwrap().bg.is_some()),
            other => panic!("unexpected {other:?}"),
        }
        let off = build_named("toggle_button", json!({ "id": "tb", "label": "Bold" }));
        match &find(&off.node, "tb__p").unwrap().kind {
            NodeKind::Container { style, .. } => {
                assert!(style.unwrap().bg.is_some() && style.unwrap().border.is_some())
            }
            other => panic!("unexpected {other:?}"),
        }
        let disabled = build_named("toggle_button", json!({ "id": "tb", "disabled": true }));
        assert!(disabled.handles.is_empty());
    }

    fn out_click(out: &KitOutput) -> Vec<&str> {
        out.handles.iter().map(|h| h.id.as_str()).collect()
    }

    #[test]
    fn input_chip_and_toggle_button_ids_are_unique() {
        for out in [
            build_named("input_chip", json!({ "id": "a", "label": "x" })),
            build_named("toggle_button", json!({ "id": "b", "icon": "bold" })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn nav_rail_marks_the_active_row() {
        let out = build_named(
            "nav_rail",
            json!({ "id": "nr", "active": 1, "expanded": true,
                    "items": [{ "icon": "home", "label": "Home" },
                              { "icon": "mail", "label": "Inbox", "badge": 3 }] }),
        );
        assert_eq!(text_of(&out.node, "nr__n1__t"), "Inbox");
        assert_eq!(text_of(&out.node, "nr__n1__b"), "3");
        match &find(&out.node, "nr__n1__p").unwrap().kind {
            NodeKind::Container { style, .. } => assert_eq!(style.unwrap().border_width, 2.0),
            other => panic!("unexpected {other:?}"),
        }
        match &find(&out.node, "nr__n0__p").unwrap().kind {
            NodeKind::Container { style, .. } => assert_eq!(style.unwrap().border_width, 0.0),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(out.handles.len(), 2);
        let collapsed = build_named(
            "nav_rail",
            json!({ "id": "nr2", "items": [{ "icon": "home", "label": "Home" }] }),
        );
        assert!(
            find(&collapsed.node, "nr2__n0__t").is_none(),
            "labels need expanded"
        );
        let tokens = crate::kit::tokens::resolve(crate::theme::ThemeMode::Light, None);
        assert_eq!(
            collapsed.node.width,
            SizeSpec::Px(tokens.control_h() + 34.0)
        );
    }

    #[test]
    fn tab_strip_underlines_only_the_active_tab() {
        let out = build_named(
            "tab_strip",
            json!({ "id": "ts", "active": 1,
                    "items": [{ "label": "Open", "count": 4 }, "Closed", "All"] }),
        );
        let is_rule = |id: &str| {
            matches!(
                find(&out.node, id).map(|n| &n.kind),
                Some(NodeKind::Rule { .. })
            )
        };
        assert!(is_rule("ts__t1__u"), "active tab is underlined");
        assert!(
            !is_rule("ts__t0__u"),
            "inactive tabs reserve the slot, not the rule"
        );
        assert_eq!(text_of(&out.node, "ts__t0__c"), "4");
        let sel: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            sel.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)]
        );
    }

    #[test]
    fn nav_rail_and_tab_strip_ids_are_unique() {
        for out in [
            build_named(
                "nav_rail",
                json!({ "id": "a", "items": [{ "icon": "home", "badge": 2 }] }),
            ),
            build_named(
                "tab_strip",
                json!({ "id": "b", "items": ["x", { "label": "y", "count": 1 }] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn meta_strip_joins_and_truncates() {
        let out = build_named(
            "meta_strip",
            json!({ "id": "ms", "items": ["09:14", "812 tok", "1.8s", "gpt-5", "x", "y", "z"] }),
        );
        assert_eq!(text_of(&out.node, "ms__m0"), "09:14");
        assert_eq!(text_of(&out.node, "ms__s1"), "·");
        assert_eq!(text_of(&out.node, "ms__more"), "+1");
        assert!(find(&out.node, "ms__m6").is_none());
        let sep = build_named(
            "meta_strip",
            json!({ "id": "ms2", "separator": "|", "items": ["a", "b"] }),
        );
        assert_eq!(text_of(&sep.node, "ms2__s1"), "|");
    }

    #[test]
    fn avatar_label_person_presence_action() {
        let out = build_named(
            "avatar_label",
            json!({ "id": "av", "name": "Ada Lovelace", "handle": "ada", "presence": "away", "action": "View" }),
        );
        assert_eq!(text_of(&out.node, "av__init"), "AL");
        assert_eq!(text_of(&out.node, "av__h"), "@ada");
        assert_eq!(text_of(&out.node, "av__pl"), "away");
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "av__a" && h.event == KitEvent::Click));
        let bare = build_named("avatar_label", json!({ "id": "al2", "name": "Bo" }));
        assert_eq!(text_of(&bare.node, "al2__init"), "B");
        assert!(find(&bare.node, "al2__sub").is_none());
        assert!(bare.handles.is_empty());
    }

    #[test]
    fn meta_strip_and_avatar_label_ids_are_unique() {
        for out in [
            build_named("meta_strip", json!({ "id": "a", "items": ["x", "y"] })),
            build_named(
                "avatar_label",
                json!({ "id": "b", "name": "A B", "presence": "online", "action": "Go" }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn kanban_card_stamps_and_tags() {
        let out = build_named(
            "kanban_card",
            json!({ "id": "kc", "title": "Fix login", "stamp": "SF-12",
                    "tags": ["bug", "ui"], "meta": "3/5 · 2h", "assignee": "Ada Lovelace" }),
        );
        assert_eq!(text_of(&out.node, "kc__t"), "Fix login");
        assert_eq!(text_of(&out.node, "kc__s"), "SF-12");
        assert_eq!(text_of(&out.node, "kc__m"), "3/5 · 2h");
        assert_eq!(text_of(&out.node, "kc__ast"), "AL");
        assert!(find(&out.node, "kc__tag0__t").is_some());
        assert_eq!(out.handles.len(), 1);
        let off = build_named(
            "kanban_card",
            json!({ "id": "kc", "title": "x", "disabled": true }),
        );
        assert!(off.handles.is_empty());
    }

    #[test]
    fn kanban_column_namespaces_cards_and_adds() {
        let out = build_named(
            "kanban_column",
            json!({ "id": "kl", "title": "In progress", "tone": "warn",
                    "cards": [{ "title": "A" }, { "title": "B", "tags": ["x"] }] }),
        );
        assert_eq!(text_of(&out.node, "kl__t"), "In progress");
        assert_eq!(text_of(&out.node, "kl__n"), "2");
        let ids: Vec<_> = out.handles.iter().map(|h| h.id.as_str()).collect();
        assert_eq!(ids, vec!["kl__c0", "kl__c1", "kl__add"]);
        let no_add = build_named(
            "kanban_column",
            json!({ "id": "kl", "addable": false, "cards": [] }),
        );
        assert!(no_add.handles.is_empty());
    }

    #[test]
    fn kanban_caps_cards() {
        let cards: Vec<serde_json::Value> = (0..5)
            .map(|i| json!({ "title": format!("c{i}") }))
            .collect();
        let out = build_named(
            "kanban_column",
            json!({ "id": "kl", "max": 2, "cards": cards }),
        );
        assert_eq!(text_of(&out.node, "kl__more"), "+3");
        assert!(find(&out.node, "kl__c1").is_some());
        assert!(find(&out.node, "kl__c2").is_none());
    }

    #[test]
    fn kanban_ids_are_unique() {
        let out = build_named(
            "kanban_column",
            json!({ "id": "kl", "title": "T",
                    "cards": [{ "title": "A", "tags": ["x"], "assignee": "A B" },
                              { "title": "B", "tags": ["y"], "assignee": "C D" }] }),
        );
        let mut ids = Vec::new();
        collect(&out.node, &mut ids);
        let mut seen = std::collections::HashSet::new();
        for id in ids {
            assert!(seen.insert(id.clone()), "duplicate node id {id}");
        }
    }

    #[test]
    fn heatmap_scales_to_the_data() {
        let out = build_named("heatmap_row", json!({ "id": "hm", "values": [1, 4, 0] }));
        let alpha = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Surface { style, .. } => style.bg.unwrap() & 0xff,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(alpha("hm__c1"), 255, "max value is full alpha");
        assert_eq!(alpha("hm__c2"), 28, "zero is the floor");
        assert!(alpha("hm__c0") > 28 && alpha("hm__c0") < 255);
    }

    #[test]
    fn heatmap_empty_and_cap() {
        let empty = build_named("heatmap_row", json!({ "id": "hm" }));
        assert_eq!(text_of(&empty.node, "hm__empty"), "No data");
        let many: Vec<u32> = (0..10).collect();
        let out = build_named(
            "heatmap_row",
            json!({ "id": "hm", "values": many, "cell": 8 }),
        );
        match &out.node.kind {
            NodeKind::Grid { children, gap, .. } => {
                assert_eq!(children.len(), 10);
                assert_eq!(*gap, 2.0);
                assert_eq!(children[0].width, SizeSpec::Px(8.0));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn progress_segments_share_the_total() {
        let out = build_named(
            "progress_segments",
            json!({ "id": "ps", "segments": [
                { "label": "used", "value": 30, "tone": "warn" },
                { "label": "free", "value": 70 }
            ] }),
        );
        assert_eq!(text_of(&out.node, "ps__s0__v"), "30");
        match &find(&out.node, "ps__s0__b").unwrap().kind {
            NodeKind::Progress(d) => {
                assert!((d.value - 0.3).abs() < 1e-6);
                assert_eq!(d.tone, Tone::Warn);
            }
            other => panic!("unexpected {other:?}"),
        }
        match &find(&out.node, "ps__s1__b").unwrap().kind {
            NodeKind::Progress(d) => assert!((d.value - 0.7).abs() < 1e-6),
            other => panic!("unexpected {other:?}"),
        }
        let empty = build_named("progress_segments", json!({ "id": "ps2" }));
        assert_eq!(text_of(&empty.node, "ps2__empty"), "Nothing to show");
    }

    #[test]
    fn heatmap_and_progress_segments_ids_are_unique() {
        for out in [
            build_named("heatmap_row", json!({ "id": "a", "values": [1, 2, 3] })),
            build_named(
                "progress_segments",
                json!({ "id": "b", "segments": [{ "label": "x", "value": 1 }] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn diff_line_aligns_and_tints() {
        let add = build_named(
            "diff_line",
            json!({ "id": "dl", "kind": "add", "old": 10, "new": 11, "code": "let x = 1;" }),
        );
        assert_eq!(text_of(&add.node, "dl__o"), "  10");
        assert_eq!(text_of(&add.node, "dl__n"), "  11");
        assert_eq!(text_of(&add.node, "dl__s"), "+");
        match &add.node.kind {
            NodeKind::Container { style, .. } => {
                let bg = style.expect("add is tinted").bg.expect("bg");
                assert_eq!(bg & 0xff, 26, "tint is low alpha");
            }
            other => panic!("unexpected {other:?}"),
        }
        let ctx = build_named("diff_line", json!({ "id": "dl", "code": "same" }));
        assert_eq!(text_of(&ctx.node, "dl__s"), " ");
        assert_eq!(text_of(&ctx.node, "dl__o"), "    ");
        match &ctx.node.kind {
            NodeKind::Container { style, .. } => assert!(style.unwrap().bg.is_none()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn signal_bars_strength() {
        let out = build_named(
            "signal_bars",
            json!({ "id": "sg", "strength": 2, "show_label": true }),
        );
        let on = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Surface { style, .. } => style.bg,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(on("sg__b1"), on("sg__b0"), "filled bars share the ink tone");
        assert_ne!(
            on("sg__b2"),
            on("sg__b0"),
            "the third bar is empty at strength 2"
        );
        assert_eq!(text_of(&out.node, "sg__l"), "fair");
        let clamped = build_named(
            "signal_bars",
            json!({ "id": "sg", "strength": 99, "show_label": true }),
        );
        assert_eq!(text_of(&clamped.node, "sg__l"), "strong");
        let off = build_named(
            "signal_bars",
            json!({ "id": "sg", "strength": 0, "show_label": true }),
        );
        assert_eq!(text_of(&off.node, "sg__l"), "off");
    }

    #[test]
    fn diff_line_and_signal_bars_ids_are_unique() {
        for out in [
            build_named(
                "diff_line",
                json!({ "id": "a", "kind": "del", "code": "x" }),
            ),
            build_named("signal_bars", json!({ "id": "b", "show_label": true })),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn sparkline_is_a_quiet_plot() {
        let out = build_named(
            "sparkline",
            json!({ "id": "sl", "values": [1, 3, 2, 5], "height": 40 }),
        );
        match &out.node.kind {
            NodeKind::Plot(d) => {
                assert!(!d.show_grid && !d.show_legend && !d.crosshair);
                assert_eq!(d.series.len(), 1);
                assert_eq!(d.series[0].points.len(), 4);
                assert_eq!(d.series[0].points[2].y, 2.0);
                assert!(matches!(
                    d.series[0].kind,
                    crate::components::plot::PlotSeriesKind::Line
                ));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(out.node.height, SizeSpec::Px(40.0));

        let area = build_named(
            "sparkline",
            json!({ "id": "sl", "area": true, "values": [{ "x": 0, "y": 2 }] }),
        );
        match &area.node.kind {
            NodeKind::Plot(d) => assert!(matches!(
                d.series[0].kind,
                crate::components::plot::PlotSeriesKind::Area
            )),
            other => panic!("unexpected {other:?}"),
        }
        assert!(out.handles.is_empty());
    }

    #[test]
    fn gauge_clamps_and_labels() {
        let out = build_named(
            "gauge",
            json!({ "id": "ga", "value": 0.42, "caption": "Storage" }),
        );
        match &find(&out.node, "ga__ring").unwrap().kind {
            NodeKind::Progress(d) => {
                assert!((d.value - 0.42).abs() < 1e-6);
                assert_eq!(d.variant, ProgressVariant::Circular);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(text_of(&out.node, "ga__v"), "42%");
        assert_eq!(text_of(&out.node, "ga__c"), "Storage");
        let over = build_named(
            "gauge",
            json!({ "id": "ga", "value": 9.0, "label": "full", "tone": "danger" }),
        );
        match &find(&over.node, "ga__ring").unwrap().kind {
            NodeKind::Progress(d) => {
                assert_eq!(d.value, 1.0);
                assert_eq!(d.tone, Tone::Danger);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(text_of(&over.node, "ga__v"), "full");
    }

    #[test]
    fn bar_row_is_a_histogram() {
        let out = build_named(
            "bar_row",
            json!({ "id": "br", "values": [3, 1, 4], "labels": ["a", "b", "c"], "height": 64 }),
        );
        match &out.node.kind {
            NodeKind::Plot(d) => {
                assert!(matches!(
                    d.series[0].kind,
                    crate::components::plot::PlotSeriesKind::Histogram
                ));
                assert_eq!(d.series[0].points.len(), 3);
                assert_eq!(d.series[0].points[2].label.as_deref(), Some("c"));
                assert!(!d.show_grid);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(out.node.height, SizeSpec::Px(64.0));
    }

    #[test]
    fn legend_row_tones_and_dashes() {
        let out = build_named(
            "legend_row",
            json!({ "id": "lg", "items": [
                { "label": "Used", "tone": "warn" },
                { "label": "Budget", "dashed": true },
                { "label": "" }
            ] }),
        );
        assert!(find(&out.node, "lg__d0").is_some());
        assert!(
            find(&out.node, "lg__r1").is_some(),
            "dashed items draw a rule"
        );
        assert!(find(&out.node, "lg__d1").is_none());
        assert_eq!(text_of(&out.node, "lg__l0"), "Used");
        assert!(
            find(&out.node, "lg__l2").is_none(),
            "empty labels are skipped"
        );
    }

    #[test]
    fn sheet_header_grabber_and_dismiss() {
        let out = build_named(
            "sheet_header",
            json!({ "id": "sh", "title": "Filters", "subtitle": "3 active" }),
        );
        assert_eq!(text_of(&out.node, "sh__t"), "Filters");
        assert_eq!(text_of(&out.node, "sh__s"), "3 active");
        assert!(find(&out.node, "sh__g0").is_some());
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "sh__x" && h.event == KitEvent::Dismiss));
    }

    #[test]
    fn dialog_footer_actions() {
        let out = build_named(
            "dialog_footer",
            json!({ "id": "df", "note": "Saved locally",
                    "actions": ["Cancel", { "label": "Delete", "danger": true },
                                { "label": "Save", "primary": true },
                                { "label": "Locked", "disabled": true }] }),
        );
        assert_eq!(text_of(&out.node, "df__n"), "Saved locally");
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1), Some(2)],
            "disabled action has no handle"
        );
        let bg = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Stack { style, .. } => style.unwrap().bg,
            other => panic!("unexpected {other:?}"),
        };
        assert!(bg("df__a2__p").is_some(), "primary is plated");
        assert!(bg("df__a0__p").is_none(), "secondary is outlined");
        assert_eq!(find(&out.node, "df__a1__p").is_some(), true);
    }

    #[test]
    fn sheet_header_and_dialog_footer_ids_are_unique() {
        for out in [
            build_named("sheet_header", json!({ "id": "a", "title": "x" })),
            build_named(
                "dialog_footer",
                json!({ "id": "b", "actions": ["Go", "Back"] }),
            ),
        ] {
            let mut ids = Vec::new();
            collect(&out.node, &mut ids);
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                assert!(seen.insert(id.clone()), "duplicate node id {id}");
            }
        }
    }

    #[test]
    fn prompt_editor_counts_and_lists_variables() {
        let out = build_named(
            "prompt_editor",
            json!({ "id": "pe", "value": "Hello {name}", "max_len": 100,
                    "variables": ["name", { "name": "city", "default": "Paris" }] }),
        );
        assert_eq!(text_of(&out.node, "pe__n"), "12/100");
        match &find(&out.node, "pe__in").unwrap().kind {
            NodeKind::TextArea(d) => {
                assert_eq!(d.value, "Hello {name}");
                assert_eq!(d.max_len, 100);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(text_of(&out.node, "pe__v0__c__t"), "{name}");
        assert_eq!(text_of(&out.node, "pe__v1__c__t"), "{city}");
        let sel: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            sel.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "pe__in" && h.event == KitEvent::Change));
    }

    #[test]
    fn prompt_editor_error_and_overflow() {
        let out = build_named(
            "prompt_editor",
            json!({ "id": "pe", "value": "abcdef", "max_len": 3, "error": "Too long" }),
        );
        assert_eq!(text_of(&out.node, "pe__err"), "Too long");
        assert_eq!(text_of(&out.node, "pe__n"), "6/3");
        match &find(&out.node, "pe__in").unwrap().kind {
            NodeKind::TextArea(d) => assert_eq!(d.tone, Tone::Danger),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn context_badges_render_present_fields() {
        let out = build_named(
            "context_badges",
            json!({ "id": "cb", "model": "savant-1.4", "context": "128k", "cost": "$0.02" }),
        );
        assert_eq!(text_of(&out.node, "cb__b0__t"), "savant-1.4");
        assert_eq!(text_of(&out.node, "cb__b2__t"), "$0.02");
        let one = build_named("context_badges", json!({ "id": "cb", "context": "8k" }));
        assert_eq!(text_of(&one.node, "cb__b1__t"), "8k");
        assert!(find(&one.node, "cb__b0").is_none());
    }

    #[test]
    fn tool_result_structured_and_text() {
        let json_out = build_named(
            "tool_result",
            json!({ "id": "tr", "tool": "shell.exec", "status": "ok", "ms": 1500,
                    "output": { "exit": 0, "stdout": "hi" } }),
        );
        assert_eq!(text_of(&json_out.node, "tr__tool"), "shell.exec");
        assert_eq!(text_of(&json_out.node, "tr__st"), "ok");
        assert_eq!(text_of(&json_out.node, "tr__ms"), "1.5s");
        assert!(
            find(&json_out.node, "tr__out__r0__v").is_some(),
            "json_viewer body"
        );

        let text_out = build_named(
            "tool_result",
            json!({ "id": "tr", "status": "error", "output": "line a\nline b" }),
        );
        assert_eq!(text_of(&text_out.node, "tr__l0"), "line a");
        assert_eq!(text_of(&text_out.node, "tr__l1"), "line b");
        assert!(text_out
            .handles
            .iter()
            .any(|h| h.id == "tr__retry" && h.event == KitEvent::Click));
        let quiet = build_named(
            "tool_result",
            json!({ "id": "tr", "status": "error", "retry": false }),
        );
        assert!(!quiet.handles.iter().any(|h| h.id == "tr__retry"));
    }

    #[test]
    fn agent_plan_marks_statuses() {
        let out = build_named(
            "agent_plan",
            json!({ "id": "ap", "title": "Plan",
                    "steps": [{ "title": "Read", "status": "done" },
                              { "title": "Write", "status": "active" },
                              { "title": "Verify", "status": "blocked" },
                              "Ship"] }),
        );
        assert_eq!(text_of(&out.node, "ap__title"), "Plan");
        assert_eq!(text_of(&out.node, "ap__s0__t"), "Read");
        assert_eq!(text_of(&out.node, "ap__n"), "1/4 done");
        let glyph = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Icon { name, .. } => name.clone(),
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(glyph("ap__s0__g"), "check");
        assert_eq!(glyph("ap__s1__g"), "dot");
        assert_eq!(glyph("ap__s2__g"), "error");
        assert_eq!(glyph("ap__s3__g"), "circle");
    }

    #[test]
    fn mention_input_filters_and_reports() {
        let out = build_named(
            "mention_input",
            json!({ "id": "mi", "value": "hi @", "query": "bo",
                    "mentions": ["Bob", { "label": "bonnie", "meta": "agent" }, "Ada"] }),
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "mi__in" && h.event == KitEvent::Change));
        let sel: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Select)
            .collect();
        assert_eq!(
            sel.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        assert_eq!(text_of(&out.node, "mi__m1__m"), "agent");
        let none = build_named(
            "mention_input",
            json!({ "id": "mi2", "query": "zzz", "mentions": ["Bob"] }),
        );
        assert_eq!(text_of(&none.node, "mi2__empty"), "No matches");
    }

    #[test]
    fn chat_attachment_stamps_and_progress() {
        let out = build_named(
            "chat_attachment",
            json!({ "id": "ca", "name": "shot.png", "size": "240 KB", "kind": "image",
                    "progress": 0.5, "removable": true }),
        );
        assert_eq!(text_of(&out.node, "ca__t"), "shot.png");
        assert_eq!(text_of(&out.node, "ca__s"), "240 KB");
        match &find(&out.node, "ca__i").unwrap().kind {
            NodeKind::Icon { name, .. } => assert_eq!(name, "image"),
            other => panic!("unexpected {other:?}"),
        }
        match &find(&out.node, "ca__bar").unwrap().kind {
            NodeKind::Progress(d) => assert!((d.value - 0.5).abs() < 1e-6),
            other => panic!("unexpected {other:?}"),
        }
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "ca__x" && h.event == KitEvent::Dismiss));
        let plain = build_named("chat_attachment", json!({ "id": "ca", "name": "a.txt" }));
        assert!(plain.handles.is_empty());
        assert!(find(&plain.node, "ca__bar").is_none());
    }

    #[test]
    fn sort_header_states() {
        let sorted = build_named(
            "sort_header",
            json!({ "id": "sh", "label": "Name", "direction": "asc" }),
        );
        assert_eq!(text_of(&sorted.node, "sh__t"), "Name");
        assert!(find(&sorted.node, "sh__c").is_some());
        assert_eq!(sorted.handles.len(), 1);
        let unsorted = build_named(
            "sort_header",
            json!({ "id": "sh", "label": "Age", "type": "num" }),
        );
        assert!(find(&unsorted.node, "sh__c").is_none());
        assert_eq!(text_of(&unsorted.node, "sh__n"), "num");
        let off = build_named(
            "sort_header",
            json!({ "id": "sh", "label": "X", "disabled": true }),
        );
        assert!(off.handles.is_empty());
    }

    #[test]
    fn bulk_action_bar_selection() {
        let out = build_named(
            "bulk_action_bar",
            json!({ "id": "bb", "count": 3,
                    "actions": ["Archive", { "label": "Delete", "danger": true },
                                { "label": "Lock", "disabled": true }] }),
        );
        assert_eq!(text_of(&out.node, "bb__n"), "3 selected");
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "bb__clear" && h.event == KitEvent::Dismiss));

        let none = build_named(
            "bulk_action_bar",
            json!({ "id": "bb", "actions": ["Archive"] }),
        );
        assert_eq!(text_of(&none.node, "bb__n"), "0 selected");
        assert!(
            none.handles.is_empty(),
            "no actions or clear without a selection"
        );
    }

    #[test]
    fn checkbox_card_whole_card_is_the_target() {
        let on = build_named(
            "checkbox_card",
            json!({ "id": "cc", "label": "Use cache", "description": "Faster builds",
                    "checked": true, "meta": "12 MB" }),
        );
        assert_eq!(text_of(&on.node, "cc__t"), "Use cache");
        assert_eq!(text_of(&on.node, "cc__d"), "Faster builds");
        assert_eq!(text_of(&on.node, "cc__m"), "12 MB");
        assert_eq!(on.handles.len(), 1);
        assert_eq!(on.handles[0].id, "cc");
        assert_eq!(on.handles[0].event, KitEvent::Change);
        match &find(&on.node, "cc__p").unwrap().kind {
            NodeKind::Container { style, .. } => assert_eq!(style.unwrap().border_width, 1.5),
            other => panic!("unexpected {other:?}"),
        }
        let off = build_named(
            "checkbox_card",
            json!({ "id": "cc", "label": "x", "disabled": true }),
        );
        assert!(off.handles.is_empty());
    }

    #[test]
    fn notice_bar_tones_and_exits() {
        let out = build_named(
            "notice_bar",
            json!({ "id": "nb", "tone": "warning", "text": "Storage almost full",
                    "action": "Manage", "dismiss": true }),
        );
        assert_eq!(text_of(&out.node, "nb__t"), "Storage almost full");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("nb__a", KitEvent::Click)));
        assert!(events.contains(&("nb__x", KitEvent::Dismiss)));
        match &find(&out.node, "nb__l").unwrap().kind {
            NodeKind::Surface { style, .. } => {
                let tokens = crate::kit::tokens::resolve(crate::theme::ThemeMode::Light, None);
                assert_eq!(style.bg, Some(tokens.warn));
            }
            other => panic!("unexpected {other:?}"),
        }
        let plain = build_named("notice_bar", json!({ "id": "nb", "text": "Saved" }));
        assert!(plain.handles.is_empty());
    }

    #[test]
    fn run_header_status_and_actions() {
        let out = build_named(
            "run_header",
            json!({ "id": "rh", "run": "run_42", "status": "done", "ms": 1500,
                    "model": "savant-1.4", "actions": ["Open", { "label": "Replay", "primary": true }] }),
        );
        assert_eq!(text_of(&out.node, "rh__id"), "run_42");
        assert_eq!(text_of(&out.node, "rh__st"), "done");
        assert_eq!(text_of(&out.node, "rh__ms"), "1.5s");
        assert_eq!(text_of(&out.node, "rh__m"), "savant-1.4");
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        let failed = build_named("run_header", json!({ "id": "rh", "status": "failed" }));
        assert_eq!(text_of(&failed.node, "rh__st"), "failed");
    }

    #[test]
    fn agent_team_rows_and_statuses() {
        let out = build_named(
            "agent_team",
            json!({ "id": "at", "members": [
                { "name": "Planner", "role": "lead", "status": "active" },
                { "name": "Coder", "status": "done" },
                { "name": "Reviewer", "status": "error" }
            ] }),
        );
        assert_eq!(text_of(&out.node, "at__m0__t"), "Planner");
        assert_eq!(text_of(&out.node, "at__m0__r"), "lead");
        assert_eq!(text_of(&out.node, "at__m0__s"), "active");
        assert_eq!(text_of(&out.node, "at__m1__s"), "done");
        assert_eq!(text_of(&out.node, "at__m2__s"), "error");
        assert_eq!(out.handles.len(), 3);
        let empty = build_named("agent_team", json!({ "id": "at2" }));
        assert_eq!(text_of(&empty.node, "at2__empty"), "No agents");
    }

    #[test]
    fn toggle_group_reports_and_marks() {
        let out = build_named(
            "toggle_group",
            json!({ "id": "tg", "options": [
                { "label": "Bold", "icon": "bold", "pressed": true },
                { "label": "Italic" },
                { "label": "Locked", "disabled": true }
            ] }),
        );
        let clicks: Vec<_> = out
            .handles
            .iter()
            .filter(|h| h.event == KitEvent::Click)
            .collect();
        assert_eq!(
            clicks.iter().map(|h| h.index).collect::<Vec<_>>(),
            vec![Some(0), Some(1)]
        );
        let pressed = find(&out.node, "tg__o0__p").unwrap();
        let plain = find(&out.node, "tg__o1__p").unwrap();
        match (&pressed.kind, &plain.kind) {
            (NodeKind::Container { style: a, .. }, NodeKind::Container { style: b, .. }) => {
                assert!(a.unwrap().bg.is_some());
                assert!(b.unwrap().bg.is_none());
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn tour_steps_active_expands() {
        let out = build_named(
            "tour_steps",
            json!({ "id": "tt", "active": 1, "steps": [
                { "title": "Pick a repo", "body": "Start here" },
                { "title": "Run a command", "body": "Then here" },
                { "title": "Ship it" }
            ] }),
        );
        assert_eq!(text_of(&out.node, "tt__s1__n"), "02");
        assert_eq!(text_of(&out.node, "tt__s1__b"), "Then here");
        assert_eq!(text_of(&out.node, "tt__next__t"), "Next");
        let events: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(events.contains(&("tt__next", KitEvent::Click)));
        assert!(events.contains(&("tt__skip", KitEvent::Dismiss)));
        let last = build_named(
            "tour_steps",
            json!({ "id": "tt", "active": 2, "steps": [{ "title": "A" }, { "title": "B" }, { "title": "C" }] }),
        );
        assert_eq!(text_of(&last.node, "tt__next__t"), "Finish");
    }

    #[test]
    fn command_item_active_and_shortcut() {
        let out = build_named(
            "command_item",
            json!({ "id": "ci", "icon": "search", "label": "Find file",
                    "subtitle": "workspace", "shortcut": ["⌘", "P"], "active": true }),
        );
        assert_eq!(text_of(&out.node, "ci__t"), "Find file");
        assert_eq!(text_of(&out.node, "ci__sub"), "workspace");
        assert_eq!(text_of(&out.node, "ci__k0__t"), "⌘");
        assert_eq!(text_of(&out.node, "ci__k1__t"), "P");
        match &find(&out.node, "ci__p").unwrap().kind {
            NodeKind::Container { style, .. } => assert_eq!(style.unwrap().border_width, 2.0),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(out.handles.len(), 1);
        assert_eq!(out.handles[0].event, KitEvent::Select);
        let off = build_named(
            "command_item",
            json!({ "id": "ci", "label": "x", "disabled": true }),
        );
        assert!(off.handles.is_empty());
    }

    #[test]
    fn kbd_combo_renders_caps_and_label() {
        let out = build_named(
            "kbd_combo",
            json!({ "id": "kb", "keys": ["⌘", "⇧", "K"], "label": "Palette" }),
        );
        assert_eq!(text_of(&out.node, "kb__k2__t"), "K");
        assert_eq!(text_of(&out.node, "kb__l"), "Palette");
        assert!(out.handles.is_empty());
        let bare = build_named("kbd_combo", json!({ "id": "kb2" }));
        assert!(find(&bare.node, "kb2__l").is_none());
    }

    #[test]
    fn timeline_scrubber_formats_the_playhead() {
        let time = build_named(
            "timeline_scrubber",
            json!({ "id": "ts", "min": 0, "max": 300, "value": 95, "format": "time",
                    "ticks": ["0:00", "2:30", "5:00"] }),
        );
        assert_eq!(text_of(&time.node, "ts__v"), "1:35");
        assert_eq!(text_of(&time.node, "ts__r"), "0–300");
        assert_eq!(text_of(&time.node, "ts__tk1_t"), "2:30");
        match &find(&time.node, "ts__sl").unwrap().kind {
            NodeKind::Slider(d) => {
                assert_eq!(d.value, 95.0);
                assert_eq!((d.min, d.max), (0.0, 300.0));
            }
            other => panic!("unexpected {other:?}"),
        }

        let pct = build_named(
            "timeline_scrubber",
            json!({ "id": "ts", "min": 0, "max": 200, "value": 50, "format": "percent" }),
        );
        assert_eq!(text_of(&pct.node, "ts__v"), "25%");

        let clamped = build_named("timeline_scrubber", json!({ "id": "ts", "value": 999 }));
        assert_eq!(text_of(&clamped.node, "ts__v"), "100");
    }

    #[test]
    fn timeline_scrubber_marks_follow_the_playhead() {
        let out = build_named(
            "timeline_scrubber",
            json!({ "id": "ts", "min": 0, "max": 100, "value": 50, "marks": [0.25, 0.75] }),
        );
        let bg = |id: &str| match &find(&out.node, id).unwrap().kind {
            NodeKind::Surface { style, .. } => style.bg,
            other => panic!("unexpected {other:?}"),
        };
        assert_ne!(
            bg("ts__mk0"),
            bg("ts__mk1"),
            "passed marks differ from future ones"
        );
    }

    #[test]
    fn rule_builder_rows_and_handles() {
        let out = build_named(
            "rule_builder",
            json!({ "id": "rb", "fields": ["Status", "Owner"], "ops": ["is", "is not"],
                   "joiner": "OR",
                   "conditions": [{ "field": "Owner", "op": "is not", "value": "Ada" }, {}] }),
        );
        assert_eq!(text_of(&out.node, "rb__joiner__t"), "OR");
        assert_eq!(text_of(&out.node, "rb__r0__f__t"), "Owner");
        assert_eq!(text_of(&out.node, "rb__r0__o__t"), "is not");
        assert_eq!(text_of(&out.node, "rb__r0__v"), "Ada");
        assert_eq!(
            text_of(&out.node, "rb__r1__f__t"),
            "Status",
            "defaults to the first field"
        );
        let kinds: Vec<_> = out
            .handles
            .iter()
            .map(|h| (h.id.as_str(), h.event))
            .collect();
        assert!(kinds.contains(&("rb__r0__f", KitEvent::Select)));
        assert!(kinds.contains(&("rb__r0__o", KitEvent::Select)));
        assert!(kinds.contains(&("rb__r0__v", KitEvent::Change)));
        assert!(kinds.contains(&("rb__r0__x", KitEvent::Dismiss)));
        assert!(kinds.contains(&("rb__add", KitEvent::Click)));
        assert!(kinds.contains(&("rb__joiner", KitEvent::Click)));
    }

    #[test]
    fn rule_builder_empty_and_cap() {
        let empty = build_named("rule_builder", json!({ "id": "rb" }));
        assert_eq!(text_of(&empty.node, "rb__empty"), "No conditions");
        let many: Vec<serde_json::Value> = (0..5)
            .map(|i| json!({ "field": "F", "value": format!("{i}") }))
            .collect();
        let capped = build_named(
            "rule_builder",
            json!({ "id": "rb", "max": 2, "conditions": many }),
        );
        assert!(find(&capped.node, "rb__r1__v").is_some());
        assert!(find(&capped.node, "rb__r2__v").is_none());
    }

    #[test]
    fn clip_badge_truncates_and_opens() {
        let out = build_named(
            "clip_badge",
            json!({ "id": "cb", "index": 3, "source": "docs.rs", "score": 0.91,
                    "snippet": "the quick brown fox jumps over the lazy dog" }),
        );
        assert_eq!(text_of(&out.node, "cb__ix"), "[3]");
        assert_eq!(text_of(&out.node, "cb__src"), "docs.rs");
        assert_eq!(text_of(&out.node, "cb__sc"), "0.91");
        assert_eq!(
            text_of(&out.node, "cb__sn"),
            "the quick brown fox jumps over the lazy dog"
        );
        assert!(out
            .handles
            .iter()
            .any(|h| h.id == "cb__open" && h.event == KitEvent::Click));

        let short = build_named(
            "clip_badge",
            json!({ "id": "cb", "max_chars": 10, "snippet": "0123456789abcdef" }),
        );
        let sn = text_of(&short.node, "cb__sn");
        assert_eq!(sn.chars().count(), 10);
        assert!(sn.ends_with('…'));
    }

    #[test]
    fn eval_score_renders_fraction_and_tone() {
        let out = build_named(
            "eval_score",
            json!({ "id": "ev", "name": "SQL accuracy", "score": 0.42, "delta": -3.5 }),
        );
        assert_eq!(text_of(&out.node, "ev__s"), "42%");
        assert_eq!(text_of(&out.node, "ev__d"), "-3.5");
        match &find(&out.node, "ev__bar").unwrap().kind {
            NodeKind::Progress(d) => {
                assert!((d.value - 0.42).abs() < 1e-6);
                assert_eq!(d.tone, Tone::Danger);
            }
            other => panic!("unexpected {other:?}"),
        }
        let high = build_named(
            "eval_score",
            json!({ "id": "ev", "score": 0.95, "delta": 1.0 }),
        );
        match &find(&high.node, "ev__bar").unwrap().kind {
            NodeKind::Progress(d) => assert_eq!(d.tone, Tone::Ok),
            other => panic!("unexpected {other:?}"),
        }
    }
}
