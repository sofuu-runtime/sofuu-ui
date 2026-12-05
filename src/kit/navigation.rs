//! Navigation components.
//!
//! Signature rule: **the spine**. Every navigational surface marks the active
//! destination with a 2px ink rail or cap — never a filled pill — and dims the
//! rest to `text_3`. Indices and shortcuts are mono, because wayfinding is data.

use serde_json::Value;

use crate::ir::{Align, Axis, BoxStyle, Insets, Node, NodeKind, SizeSpec, StackAlign};
use crate::kit::compose::{
    col, hairline, icon, icon_button, mono, nid, require_id, row, row_fill, spacer, tap_target,
    text,
};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitEvent, KitHandle, KitOutput, KitResult};

fn pressable_row(id: String, child: Node) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Pressable {
            hit_slop: 2.0,
            disabled: false,
            child: Some(Box::new(child)),
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Auto;
    n
}

/// 2px vertical rail used to mark the active row in a vertical spine.
fn active_rail(id: &str, t: &Tokens, active: bool) -> Node {
    let mut n = Node::new(
        id,
        NodeKind::Surface {
            style: BoxStyle {
                bg: if active { Some(t.text_1) } else { None },
                radius: [1.0; 4],
                ..BoxStyle::default()
            },
            interactive: false,
            child: None,
        },
    );
    n.width = SizeSpec::Px(2.0);
    n.height = SizeSpec::Fill(1.0);
    n
}

/// A single spine row: rail, glyph, label, trailing mono meta.
fn spine_row(
    id: &str,
    glyph: Option<&str>,
    label: &str,
    trailing: Option<&str>,
    active: bool,
    t: &Tokens,
) -> Node {
    let mut kids = vec![active_rail(&nid(id, "rail"), t, active)];
    if let Some(name) = glyph {
        kids.push(icon(
            nid(id, "i"),
            name,
            16.0,
            if active { t.text_1 } else { t.text_3 },
        ));
    }
    kids.push(text(
        nid(id, "t"),
        label,
        t.body,
        if active { t.text_1 } else { t.text_2 },
        false,
    ));
    kids.push(spacer(nid(id, "sp")));
    if let Some(meta) = trailing.filter(|s| !s.is_empty()) {
        kids.push(mono(nid(id, "m"), meta, t.caption, t.text_4, false));
    }
    let mut inner = row(nid(id, "in"), kids, 9.0, Align::Center);
    inner.width = SizeSpec::Fill(1.0);
    inner.height = SizeSpec::Px(t.control_h() + 4.0);
    inner.padding = Insets {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 0.0,
    };
    if active {
        crate::kit::compose::set_style(
            &mut inner,
            Some(BoxStyle {
                bg: Some(t.surface_2),
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
        );
    }
    pressable_row(id.to_string(), inner)
}

/// `sidebar` — vertical spine with a mono section header and active rail.
pub fn sidebar(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(mono(
            nid(&id, "head"),
            title.to_uppercase(),
            t.caption - 1.0,
            t.text_4,
            false,
        ));
    }
    let active = p.get("active").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let glyph = item.get("icon").and_then(Value::as_str);
        let badge = item.get("badge").and_then(Value::as_str);
        let row_id = nid(&id, &format!("n{i}"));
        kids.push(spine_row(&row_id, glyph, label, badge, i == active, t));
        handles.push(KitHandle::indexed(row_id, KitEvent::Select, i));
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 2.0,
            fold_width: None,
            scrollable: true,
            interactive: false,
            style: Some(BoxStyle {
                bg: Some(t.surface_1),
                border: Some(t.border),
                border_width: 1.0,
                radius: [t.radius_card; 4],
                ..BoxStyle::default()
            }),
            children: kids,
        },
    );
    n.width = if p.get("width").is_some() {
        p.size("width", "w")
    } else {
        SizeSpec::Px(232.0)
    };
    n.height = SizeSpec::Auto;
    n.padding = Insets::all(10.0);
    Ok(KitOutput::with_handles(n, handles))
}

/// `breadcrumb` — path with mono separators and an ink current page.
pub fn breadcrumb(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let items = p.array("items");
    let mut kids: Vec<Node> = Vec::new();
    if p.bool_or("home", false) {
        kids.push(icon(nid(&id, "home"), "home", 14.0, t.text_3));
    }
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            kids.push(mono(
                nid(&id, &format!("s{i}")),
                "/",
                t.caption,
                t.text_4,
                false,
            ));
        }
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        let last = i + 1 == items.len();
        let bid = nid(&id, &format!("b{i}"));
        let color = if last { t.text_1 } else { t.text_3 };
        if last {
            kids.push(text(bid, label, t.label, color, false));
        } else {
            kids.push(tap_target(
                bid.clone(),
                text(nid(&bid, "t"), label, t.label, color, false),
                t,
            ));
        }
    }
    let mut handles = Vec::new();
    for i in 0..items.len().saturating_sub(1) {
        handles.push(KitHandle::indexed(
            nid(&id, &format!("b{i}")),
            KitEvent::Select,
            i,
        ));
    }
    let mut n = row_fill(id, kids, 7.0, Align::Center);
    n.height = SizeSpec::Px(t.control_h().max(24.0));
    Ok(KitOutput::with_handles(n, handles))
}

/// `pagination` — prev, page plates, ellipsis, next.
pub fn pagination(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let page = p.get("page").and_then(Value::as_u64).unwrap_or(0) as usize;
    let total = p.get("total").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
    let window = p.get("window").and_then(Value::as_u64).unwrap_or(2) as usize;
    let mut kids = vec![icon_button(
        nid(&id, "prev"),
        "chevron-left",
        15.0,
        t.text_3,
        t,
    )];
    let mut handles = vec![KitHandle::new(nid(&id, "prev"), KitEvent::Click)];
    let lo = page.saturating_sub(window);
    let hi = (page + window).min(total - 1);
    if lo > 0 {
        kids.push(page_plate(&nid(&id, "p0"), 0, page == 0, t));
        if lo > 1 {
            kids.push(mono(nid(&id, "gap0"), "…", t.caption, t.text_4, false));
        }
    }
    for i in lo..=hi {
        kids.push(page_plate(&nid(&id, &format!("p{i}")), i, i == page, t));
        handles.push(KitHandle::indexed(
            nid(&id, &format!("p{i}")),
            KitEvent::Select,
            i,
        ));
    }
    if hi + 1 < total {
        if hi + 2 < total {
            kids.push(mono(nid(&id, "gap1"), "…", t.caption, t.text_4, false));
        }
        kids.push(page_plate(
            &nid(&id, "plast"),
            total - 1,
            page + 1 == total,
            t,
        ));
        handles.push(KitHandle::indexed(
            nid(&id, "plast"),
            KitEvent::Select,
            total - 1,
        ));
    }
    kids.push(icon_button(
        nid(&id, "next"),
        "chevron-right",
        15.0,
        t.text_3,
        t,
    ));
    handles.push(KitHandle::new(nid(&id, "next"), KitEvent::Click));
    // 28px plates live inside 44px targets; zero gap keeps eight controls at
    // 352px so nothing shrinks under the touch minimum on a 361px phone.
    let mut n = row_fill(id, kids, 0.0, Align::Center);
    n.height = SizeSpec::Px(t.control_h());
    Ok(KitOutput::with_handles(n, handles))
}

fn page_plate(id: &str, page: usize, active: bool, t: &Tokens) -> Node {
    let mut n = Node::new(
        nid(id, "s"),
        NodeKind::Stack {
            align: StackAlign::Center,
            gap: 0.0,
            style: Some(BoxStyle {
                bg: if active { Some(t.ink_bg) } else { None },
                radius: [t.radius_control; 4],
                ..BoxStyle::default()
            }),
            children: vec![mono(
                nid(id, "t"),
                (page + 1).to_string(),
                t.caption,
                if active { t.ink_fg } else { t.text_2 },
                false,
            )],
        },
    );
    n.width = SizeSpec::Px(28.0);
    n.height = SizeSpec::Px(28.0);
    tap_target(id.to_string(), n, t)
}

/// `steps` — numbered progress spine with connectors.
pub fn steps(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let active = p.get("active").and_then(Value::as_u64).unwrap_or(0) as usize;
    let items = p.array("items");
    let mut kids = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        let done = i < active;
        let current = i == active;
        let mut badge = Node::new(
            nid(&id, &format!("b{i}")),
            NodeKind::Stack {
                align: StackAlign::Center,
                gap: 0.0,
                style: Some(BoxStyle {
                    bg: if done || current {
                        Some(t.ink_bg)
                    } else {
                        Some(t.surface_0)
                    },
                    border: if done || current {
                        None
                    } else {
                        Some(t.border)
                    },
                    border_width: if done || current { 0.0 } else { 1.0 },
                    radius: [999.0; 4],
                    ..BoxStyle::default()
                }),
                children: vec![if done {
                    icon(nid(&id, "ck"), "check", 11.0, t.ink_fg)
                } else {
                    mono(
                        nid(&id, &format!("n{i}")),
                        (i + 1).to_string(),
                        t.caption,
                        if current { t.ink_fg } else { t.text_3 },
                        false,
                    )
                }],
            },
        );
        badge.width = SizeSpec::Px(22.0);
        badge.height = SizeSpec::Px(22.0);
        let mut col_kids = vec![
            badge,
            text(
                nid(&id, &format!("l{i}")),
                label,
                t.caption,
                if current { t.text_1 } else { t.text_3 },
                false,
            ),
        ];
        if let Some(desc) = item.get("description").and_then(Value::as_str) {
            col_kids.push(text(
                nid(&id, &format!("d{i}")),
                desc,
                t.caption - 1.0,
                t.text_4,
                false,
            ));
        }
        let step = col(nid(&id, &format!("s{i}")), col_kids, 5.0, Align::Center);
        kids.push(step);
        if i + 1 < items.len() {
            let mut conn = Node::new(
                nid(&id, &format!("c{i}")),
                NodeKind::Surface {
                    style: BoxStyle {
                        bg: Some(if i < active { t.text_2 } else { t.border }),
                        radius: [1.0; 4],
                        ..BoxStyle::default()
                    },
                    interactive: false,
                    child: None,
                },
            );
            conn.width = SizeSpec::Fill(1.0);
            conn.height = SizeSpec::Px(1.0);
            let mut wrap = col(
                nid(&id, &format!("cw{i}")),
                vec![spacer(nid(&id, &format!("sp{i}"))), conn],
                0.0,
                Align::Stretch,
            );
            wrap.height = SizeSpec::Px(23.0);
            wrap.width = SizeSpec::Fill(1.0);
            kids.push(wrap);
        }
    }
    let mut n = row_fill(id, kids, 8.0, Align::Start);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `toolbar` — grouped icon actions separated by vertical hairlines.
pub fn toolbar(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut groups: Vec<Vec<Node>> = vec![Vec::new()];
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        if item
            .get("separator")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            groups.push(Vec::new());
            continue;
        }
        let glyph = item.get("icon").and_then(Value::as_str).unwrap_or("dot");
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let tid = nid(&id, &format!("t{i}"));
        let mut cells = vec![icon(nid(&tid, "i"), glyph, 15.0, t.text_2)];
        if !label.is_empty() {
            cells.push(text(nid(&tid, "l"), label, t.caption, t.text_2, false));
        }
        let mut inner = row(nid(&tid, "in"), cells, 6.0, Align::Center);
        inner.height = SizeSpec::Px(t.control_h());
        inner.padding = Insets {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 8.0,
        };
        let mut plate = pressable_row(tid.clone(), inner);
        plate.width = SizeSpec::Auto;
        if label.is_empty() {
            plate.min_width = t.control_h().max(44.0);
        }
        groups.last_mut().unwrap().push(plate);
        handles.push(KitHandle::indexed(tid, KitEvent::Click, i));
    }
    let mut kids = Vec::new();
    for (gi, group) in groups.into_iter().filter(|g| !g.is_empty()).enumerate() {
        if gi > 0 {
            let mut sep = Node::new(
                nid(&id, &format!("sep{gi}")),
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
            sep.width = SizeSpec::Px(1.0);
            sep.height = SizeSpec::Px(18.0);
            kids.push(sep);
        }
        kids.push(row(nid(&id, &format!("g{gi}")), group, 2.0, Align::Center));
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 6.0,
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
    n.width = SizeSpec::Auto;
    n.height = SizeSpec::Px(t.control_h());
    n.padding = Insets {
        top: 0.0,
        right: 4.0,
        bottom: 0.0,
        left: 4.0,
    };
    Ok(KitOutput::with_handles(n, handles))
}

/// `bottom_nav` — phone tab bar with a 2px active cap and mono labels.
pub fn bottom_nav(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let active = p.get("active").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut tabs = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let glyph = item.get("icon").and_then(Value::as_str).unwrap_or("dot");
        let on = i == active;
        let tab_id = nid(&id, &format!("t{i}"));
        let mut cap = Node::new(
            nid(&tab_id, "cap"),
            NodeKind::Surface {
                style: BoxStyle {
                    bg: if on { Some(t.text_1) } else { None },
                    radius: [1.0; 4],
                    ..BoxStyle::default()
                },
                interactive: false,
                child: None,
            },
        );
        cap.width = SizeSpec::Px(20.0);
        cap.height = SizeSpec::Px(2.0);
        let content = col(
            nid(&tab_id, "c"),
            vec![
                cap,
                icon(
                    nid(&tab_id, "i"),
                    glyph,
                    19.0,
                    if on { t.text_1 } else { t.text_3 },
                ),
                text(
                    nid(&tab_id, "l"),
                    label,
                    t.caption - 1.0,
                    if on { t.text_1 } else { t.text_3 },
                    false,
                ),
            ],
            4.0,
            Align::Center,
        );
        let mut content = content;
        content.height = SizeSpec::Px(48.0);
        let cell = pressable_row(tab_id.clone(), content);
        tabs.push(cell);
        handles.push(KitHandle::indexed(tab_id, KitEvent::Select, i));
    }
    let mut bar = row_fill(nid(&id, "row"), tabs, 0.0, Align::Center);
    bar.height = SizeSpec::Px(56.0);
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
                radius: [0.0; 4],
                shadow_blur: 16.0,
                shadow_offset_y: -2.0,
                shadow_color: Some(t.shadow),
                ..BoxStyle::default()
            }),
            children: vec![bar],
        },
    );
    n.width = SizeSpec::Fill(1.0);
    Ok(KitOutput::with_handles(n, handles))
}

/// `menu` — vertical action list with a mono shortcut column.
pub fn menu(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        if item
            .get("separator")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            kids.push(hairline(&nid(&id, &format!("sep{i}")), t.border));
            continue;
        }
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let glyph = item.get("icon").and_then(Value::as_str);
        let shortcut = item.get("shortcut").and_then(Value::as_str);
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
                14.0,
                if danger { t.danger } else { t.text_3 },
            ));
        }
        cells.push(text(
            nid(&mid, "l"),
            label,
            t.body,
            if danger { t.danger } else { t.text_1 },
            false,
        ));
        cells.push(spacer(nid(&mid, "sp")));
        if let Some(key) = shortcut {
            cells.push(mono(nid(&mid, "k"), key, t.caption, t.text_4, false));
        }
        let mut inner = row(nid(&mid, "in"), cells, 9.0, Align::Center);
        inner.height = SizeSpec::Px(t.control_h());
        inner.padding = Insets {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 8.0,
        };
        kids.push(pressable_row(mid.clone(), inner));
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
            style: Some(BoxStyle {
                bg: Some(t.surface_1),
                border: Some(t.border),
                border_width: 1.0,
                radius: [t.radius_card; 4],
                shadow_blur: 18.0,
                shadow_offset_y: 6.0,
                shadow_color: Some(t.shadow),
                ..BoxStyle::default()
            }),
            children: kids,
        },
    );
    n.width = SizeSpec::Px(p.f32_or("width", 220.0));
    n.height = SizeSpec::Auto;
    n.padding = Insets::all(4.0);
    Ok(KitOutput::with_handles(n, handles))
}

/// `tree` — indented disclosure list with mono leaf counts.
pub fn tree(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let selected = p.str("selected").unwrap_or("");
    let mut kids = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("items").iter().enumerate() {
        let label = item.get("label").and_then(Value::as_str).unwrap_or("");
        let depth = item
            .get("depth")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(8) as f32;
        let is_dir = item.get("dir").and_then(Value::as_bool).unwrap_or(false);
        let open = item.get("open").and_then(Value::as_bool).unwrap_or(false);
        let active = label == selected;
        let tid = nid(&id, &format!("t{i}"));
        let glyph = if is_dir {
            if open {
                "chevron-down"
            } else {
                "chevron-right"
            }
        } else {
            "file"
        };
        let mut inner = row(
            nid(&tid, "in"),
            vec![
                icon(nid(&tid, "i"), glyph, 13.0, t.text_4),
                text(
                    nid(&tid, "l"),
                    label,
                    t.body,
                    if active { t.text_1 } else { t.text_2 },
                    false,
                ),
                spacer(nid(&tid, "sp")),
                if let Some(count) = item.get("count").and_then(Value::as_str) {
                    mono(nid(&tid, "c"), count, t.caption, t.text_4, false)
                } else {
                    spacer(nid(&tid, "sp2"))
                },
            ],
            6.0,
            Align::Center,
        );
        inner.height = SizeSpec::Px(t.control_h());
        inner.padding = Insets {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 8.0 + depth * 14.0,
        };
        if active {
            crate::kit::compose::set_style(
                &mut inner,
                Some(BoxStyle {
                    bg: Some(t.surface_2),
                    radius: [4.0; 4],
                    ..BoxStyle::default()
                }),
            );
        }
        kids.push(pressable_row(tid.clone(), inner));
        handles.push(KitHandle::indexed(tid, KitEvent::Select, i));
    }
    let mut n = col(id, kids, 1.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::with_handles(n, handles))
}

/// `footer` — hairline top, muted link row, mono build stamp.
pub fn footer(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut links = Vec::new();
    let mut handles = Vec::new();
    for (i, item) in p.array("links").iter().enumerate() {
        let label = item
            .as_str()
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or("");
        let lid = nid(&id, &format!("l{i}"));
        /* A footer link is navigation, not decoration: give it a tap target
         * and report its index so item-level `onClick` is reachable. */
        let link = text(nid(&lid, "t"), label, t.caption, t.text_3, false);
        links.push(tap_target(lid.clone(), link, t));
        handles.push(KitHandle::indexed(lid, KitEvent::Click, i));
    }
    let mut inner = row_fill(nid(&id, "row"), links, 14.0, Align::Center);
    // The row must fit the 44px link targets it contains; a 24px row would
    // clip them and shrink the hit box back under the touch minimum.
    inner.height = SizeSpec::Px(t.control_h().max(24.0));
    let mut kids = vec![hairline(&nid(&id, "rule"), t.border), inner];
    if let Some(meta) = p.str("meta").filter(|s| !s.is_empty()) {
        kids.push(mono(nid(&id, "m"), meta, t.caption - 1.0, t.text_4, false));
    }
    let mut n = col(id, kids, 8.0, Align::Start);
    n.padding = Insets {
        top: 10.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };
    Ok(KitOutput::with_handles(n, handles))
}
