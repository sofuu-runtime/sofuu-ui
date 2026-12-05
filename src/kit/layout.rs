//! Layout components.
//!
//! Signature rule: **edges carry the structure**. Pages get a max measure and a
//! real gutter; split panes get a 1px seam; clustered content wraps on a grid
//! instead of overflowing.

use crate::ir::{Align, Axis, BoxStyle, Insets, Node, NodeKind, SizeSpec};
use crate::kit::compose::{body_children, col, icon, nid, require_id, row_fill, text};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitOutput, KitResult};

/// `page` — scrollable content column with a max measure and page gutter.
pub fn page(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "title"), title, t.heading, t.text_1, true));
    }
    if let Some(sub) = p.str("subtitle").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "sub"), sub, t.body, t.text_3, true));
    }
    let body = body_children(p, "body", &id, t, 12.0)?;
    if !body.is_empty() {
        let mut inner = col(
            nid(&id, "body"),
            body,
            p.f32_or("gap", 16.0),
            Align::Stretch,
        );
        inner.width = SizeSpec::Fill(1.0);
        kids.push(inner);
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: p.f32_or("gap", 16.0),
            fold_width: None,
            scrollable: true,
            interactive: false,
            style: p.color("bg").map(BoxStyle::flat),
            children: kids,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.height = SizeSpec::Fill(1.0);
    let gutter = p.f32_or("padding", t.gutter());
    n.padding = Insets {
        top: gutter,
        right: gutter,
        bottom: gutter * 2.0,
        left: gutter,
    };
    n = n.with_max_size(Some(p.f32_or("maxWidth", 760.0)), None);
    Ok(KitOutput::new(n))
}

/// `cluster` — wrapping grid of chips, actions or small facts.
pub fn cluster(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let children = body_children(p, "items", &id, t, 8.0)?;
    let columns = p
        .get("columns")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as usize;
    let mut g = Node::new(
        id,
        NodeKind::Grid {
            columns,
            min_col_width: p.f32_or("minWidth", 96.0),
            gap: p.f32_or("gap", 8.0),
            style: None,
            children,
        },
    );
    g.width = SizeSpec::Fill(1.0);
    g.height = SizeSpec::Auto;
    Ok(KitOutput::new(g))
}

/// `split_pane` — two panes divided by a 1px seam.
pub fn split_pane(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let ratio = p.f32_or("ratio", 0.34).clamp(0.15, 0.85);
    let left = body_children(p, "left", &id, t, 8.0)?;
    let right = body_children(p, "right", &id, t, 8.0)?;
    let mut l = col(nid(&id, "l"), left, p.f32_or("gap", 12.0), Align::Stretch);
    l.width = SizeSpec::Fill(ratio);
    l.height = SizeSpec::Fill(1.0);
    let mut seam = Node::new(
        nid(&id, "seam"),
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
    seam.height = SizeSpec::Fill(1.0);
    let mut r = col(nid(&id, "r"), right, p.f32_or("gap", 12.0), Align::Stretch);
    r.width = SizeSpec::Fill(1.0 - ratio);
    r.height = SizeSpec::Fill(1.0);
    let mut n = row_fill(id, vec![l, seam, r], 0.0, Align::Stretch);
    n.height = SizeSpec::Fill(1.0);
    Ok(KitOutput::new(n))
}

/// `sticky_header` — fixed app bar over a scrollable body.
pub fn sticky_header(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut bar_kids = Vec::new();
    if p.bool_or("back", false) {
        bar_kids.push(icon(
            nid(&id, "back"),
            p.str("backIcon").unwrap_or("arrow-left"),
            18.0,
            t.text_1,
        ));
    }
    bar_kids.push(text(
        nid(&id, "title"),
        p.str("title").unwrap_or(""),
        t.title,
        t.text_1,
        false,
    ));
    bar_kids.push(crate::kit::compose::spacer(nid(&id, "sp")));
    if let Some(action) = p.node("action")? {
        bar_kids.push(action);
    }
    let mut bar = row_fill(nid(&id, "bar"), bar_kids, 10.0, Align::Center);
    bar.height = SizeSpec::Px(t.control_h() + 16.0);
    bar.padding = Insets {
        top: 0.0,
        right: t.gutter(),
        bottom: 0.0,
        left: t.gutter(),
    };
    if let NodeKind::Container { style, .. } = &mut bar.kind {
        *style = Some(BoxStyle {
            bg: Some(t.surface_1),
            border: Some(t.border),
            border_width: 1.0,
            radius: [0.0; 4],
            ..BoxStyle::default()
        });
    }
    let body = body_children(p, "body", &id, t, 12.0)?;
    let mut body_col = col(
        nid(&id, "body"),
        body,
        p.f32_or("gap", 12.0),
        Align::Stretch,
    );
    body_col.height = SizeSpec::Fill(1.0);
    body_col.padding = Insets::all(t.gutter());
    let mut scroller = Node::new(
        nid(&id, "scroll"),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 0.0,
            fold_width: None,
            scrollable: true,
            interactive: false,
            style: None,
            children: vec![body_col],
        },
    );
    scroller.width = SizeSpec::Fill(1.0);
    scroller.height = SizeSpec::Fill(1.0);
    let mut n = col(id, vec![bar, scroller], 0.0, Align::Stretch);
    n.height = SizeSpec::Fill(1.0);
    Ok(KitOutput::new(n))
}
