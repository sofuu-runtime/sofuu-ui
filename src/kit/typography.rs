//! Typography and content components.
//!
//! Signature rule for this family: an **overline anchor** — every titled block
//! opens with a 10–11px mono overline and a hairline, which is what makes the
//! type system read as engineered rather than as a default heading stack.

use crate::ir::{Align, BoxStyle, Insets, Node, NodeKind, SizeSpec};
use crate::kit::compose::{
    body_children, col, hairline, icon, mono, nid, require_id, role_text, row_fill, text, Role,
};
use crate::kit::props::Props;
use crate::kit::tokens::Tokens;
use crate::kit::{KitOutput, KitResult};

/// `heading` — overline, display title, optional subtitle and trailing action.
pub fn heading(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    if let Some(overline) = p.str("overline").filter(|s| !s.is_empty()) {
        kids.push(mono(
            nid(&id, "over"),
            overline.to_uppercase(),
            t.caption - 1.0,
            t.text_3,
            false,
        ));
    }
    let title = p.str("title").or_else(|| p.str("text")).unwrap_or("");
    let mut head = vec![text(
        nid(&id, "title"),
        title,
        p.f32_or("size", t.heading),
        t.text_1,
        true,
    )];
    if let Some(node) = p.node("action")? {
        head.push(node);
    }
    kids.push(row_fill(nid(&id, "row"), head, 12.0, Align::Center));
    if let Some(sub) = p.str("subtitle").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "sub"), sub, t.body, t.text_3, true));
    }
    if p.bool_or("rule", false) {
        kids.push(hairline(&nid(&id, "rule"), t.border));
    }
    let mut n = col(id, kids, 6.0, Align::Stretch);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `section` — titled content block with a body and a right-aligned action row.
pub fn section(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let mut kids = Vec::new();
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        let mut head = vec![role_text(nid(&id, "title"), title, Role::Title, t, false)];
        if let Some(node) = p.node("action")? {
            head.push(node);
        }
        kids.push(row_fill(nid(&id, "head"), head, 12.0, Align::Center));
    }
    if let Some(sub) = p.str("subtitle").filter(|s| !s.is_empty()) {
        kids.push(text(nid(&id, "sub"), sub, t.body, t.text_3, true));
    }
    let body = body_children(p, "body", &id, t, 8.0)?;
    if !body.is_empty() {
        kids.push(col(
            nid(&id, "body"),
            body,
            p.f32_or("gap", 8.0),
            Align::Stretch,
        ));
    }
    let (acts, _) = crate::kit::compose::actions(p, &id, t);
    if !acts.is_empty() {
        kids.push(row_fill(nid(&id, "acts"), acts, 8.0, Align::End));
    }
    let mut n = col(id, kids, p.f32_or("gap", 10.0), Align::Stretch);
    n.padding = Insets {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };
    Ok(KitOutput::new(n))
}

/// `label` — form label with required marker and optional right-hand hint.
pub fn label(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let name = p.str("text").or_else(|| p.str("label")).unwrap_or("");
    let mut left = vec![text(nid(&id, "t"), name, t.label, t.text_2, false)];
    if p.bool_or("required", false) {
        left.push(text(nid(&id, "req"), "*", t.label, t.danger, false));
    }
    let mut line = vec![row_fill(nid(&id, "l"), left, 3.0, Align::Center)];
    if let Some(hint) = p.str("hint").filter(|s| !s.is_empty()) {
        line.push(crate::kit::compose::spacer(nid(&id, "sp")));
        line.push(text(nid(&id, "hint"), hint, t.caption, t.text_4, false));
    }
    let row_id = nid(&id, "row");
    let mut n = col(
        id,
        vec![row_fill(row_id, line, 6.0, Align::Center)],
        2.0,
        Align::Stretch,
    );
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `caption` — muted metadata line with an optional leading glyph.
pub fn caption(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let body = p.str("text").unwrap_or("");
    let mut kids = Vec::new();
    if let Some(name) = p.str("icon").filter(|s| !s.is_empty()) {
        kids.push(icon(nid(&id, "i"), name, 12.0, t.text_4));
    }
    kids.push(text(nid(&id, "t"), body, t.caption, t.text_3, true));
    let mut n = row_fill(id, kids, 5.0, Align::Center);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `code_text` — inline code chip.
pub fn code_text(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let body = p.str("text").unwrap_or("");
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: crate::ir::Axis::Row,
            align: Align::Center,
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
            children: vec![mono("code_text__c", body, t.mono, t.text_1, false)],
        },
    );
    n.width = SizeSpec::Auto;
    n.height = SizeSpec::Px(t.caption + 10.0);
    n.padding = Insets {
        top: 1.0,
        right: 5.0,
        bottom: 1.0,
        left: 5.0,
    };
    Ok(KitOutput::new(n))
}

/// `kbd` — keycap: mono glyph, 2px bottom edge, control radius.
pub fn kbd(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let body = p.str("text").unwrap_or("");
    let cap_id = nid(&id, "c");
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: crate::ir::Axis::Row,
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
                shadow_blur: 0.0,
                shadow_offset_y: 1.0,
                shadow_color: Some(t.border),
                ..BoxStyle::default()
            }),
            children: vec![mono(cap_id, body, t.caption, t.text_2, false)],
        },
    );
    n.width = SizeSpec::Auto;
    n.height = SizeSpec::Px(20.0);
    n.padding = Insets {
        top: 0.0,
        right: 6.0,
        bottom: 2.0,
        left: 6.0,
    };
    Ok(KitOutput::new(n))
}

/// `blockquote` — 2px ink rail, quote body, attribution.
pub fn blockquote(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let body = p.str("text").or_else(|| p.str("title")).unwrap_or("");
    let mut quote = vec![text(nid(&id, "q"), body, t.title, t.text_2, true)];
    if let Some(cite) = p.str("cite").filter(|s| !s.is_empty()) {
        quote.push(mono(
            nid(&id, "cite"),
            format!("— {cite}"),
            t.caption,
            t.text_4,
            false,
        ));
    }
    let mut rail = Node::new(
        nid(&id, "rail"),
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
    rail.width = SizeSpec::Px(2.0);
    rail.height = SizeSpec::Fill(1.0);
    let content = col(nid(&id, "c"), quote, 6.0, Align::Stretch);
    let mut n = row_fill(id, vec![rail, content], 12.0, Align::Start);
    n.height = SizeSpec::Auto;
    Ok(KitOutput::new(n))
}

/// `callout` — tone wash, left rail, glyph, title and body.
pub fn callout(p: &Props, t: &Tokens) -> KitResult<KitOutput> {
    let id = require_id(p)?;
    let tone = crate::kit::compose::tone(p);
    let mut head = Vec::new();
    let glyph = p.str("icon").unwrap_or(match tone {
        crate::theme::Tone::Danger => "alert-triangle",
        crate::theme::Tone::Warn => "alert-circle",
        crate::theme::Tone::Ok => "check-circle",
        crate::theme::Tone::Info => "info",
        _ => "info",
    });
    head.push(icon(nid(&id, "i"), glyph, 16.0, t.tone(tone)));
    if let Some(title) = p.str("title").filter(|s| !s.is_empty()) {
        head.push(text(nid(&id, "t"), title, t.label, t.text_1, false));
    }
    let mut kids = vec![row_fill(nid(&id, "head"), head, 7.0, Align::Center)];
    if let Some(body) = p
        .str("text")
        .or_else(|| p.str("body"))
        .filter(|s| !s.is_empty())
    {
        kids.push(text(nid(&id, "b"), body, t.body, t.text_2, true));
    }
    if let Some(node) = p.node("action")? {
        kids.push(node);
    }
    let mut n = Node::new(
        id,
        NodeKind::Container {
            axis: crate::ir::Axis::Column,
            align: Align::Stretch,
            gap: 5.0,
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
            children: kids,
        },
    );
    n.width = SizeSpec::Fill(1.0);
    n.padding = Insets {
        top: 10.0,
        right: 12.0,
        bottom: 10.0,
        left: 10.0,
    };
    Ok(KitOutput::new(n))
}
