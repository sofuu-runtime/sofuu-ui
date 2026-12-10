//! Design overlay DrawList builder: grid, safe area, hover/selection, handles,
//! guides, badges and the placement ghost.
//!
//! This list is never merged into the audited app list. The GPU loop draws it
//! after the app list; captures include it only when `overlay: true`.

use crate::draw::{scale_alpha, with_alpha, DrawList, QuadInstance, StrokeInstance};
use crate::ir::Insets;
use crate::layout::ComputedRect;
use crate::text::GlyphAtlas;
use crate::theme::Theme;

use super::session::{DesignSession, DragMode, Selectable};

pub struct OverlayContext<'a> {
    pub theme: &'a Theme,
    pub atlas: &'a GlyphAtlas,
    pub viewport: [f32; 2],
    pub safe_insets: Insets,
    pub session: &'a DesignSession,
    pub selectable: &'a [Selectable],
    pub selection_rect: Option<ComputedRect>,
    pub placement_rect: Option<ComputedRect>,
}

pub fn build(ctx: &OverlayContext<'_>, dl: &mut DrawList) {
    if !ctx.session.enabled || ctx.session.preview {
        return;
    }
    if ctx.session.grid_visible {
        draw_grid(ctx, dl);
    }
    draw_safe_area(ctx, dl);
    if let Some(hover) = ctx.session.hover.as_deref() {
        if !ctx.session.selected.iter().any(|k| k == hover) {
            if let Some(s) = ctx.selectable.iter().find(|s| s.key == hover) {
                outline(dl, s.rect, 1.0, scale_alpha(ctx.theme.accent, 0.4), 0.5);
            }
        }
    }
    if let Some(rect) = ctx.selection_rect {
        outline(dl, rect, 1.5, ctx.theme.accent, 0.6);
        if ctx.session.drag.is_none() {
            draw_handles(ctx, dl, rect);
        }
    }
    for guide in &ctx.session.guides {
        if guide.vertical {
            dl.push_stroke(StrokeInstance::solid(
                [guide.pos, guide.from - 12.0],
                [guide.pos, guide.to + 12.0],
                1.0,
                0.4,
                ctx.theme.accent,
                0,
            ));
        } else {
            dl.push_stroke(StrokeInstance::solid(
                [guide.from - 12.0, guide.pos],
                [guide.to + 12.0, guide.pos],
                1.0,
                0.4,
                ctx.theme.accent,
                0,
            ));
        }
    }
    for measurement in &ctx.session.measurements {
        dl.push_stroke(StrokeInstance::solid(
            measurement.p0,
            measurement.p1,
            1.0,
            0.7,
            ctx.theme.accent,
            0,
        ));
        let [x0, y0] = measurement.p0;
        let [x1, y1] = measurement.p1;
        let vertical = (x1 - x0).abs() < (y1 - y0).abs();
        for (x, y) in [(x0, y0), (x1, y1)] {
            if vertical {
                dl.push_stroke(StrokeInstance::solid(
                    [x - 3.0, y],
                    [x + 3.0, y],
                    1.0,
                    0.7,
                    ctx.theme.accent,
                    0,
                ));
            } else {
                dl.push_stroke(StrokeInstance::solid(
                    [x, y - 3.0],
                    [x, y + 3.0],
                    1.0,
                    0.7,
                    ctx.theme.accent,
                    0,
                ));
            }
        }
    }
    for badge in &ctx.session.spacings {
        pill_text(
            ctx,
            dl,
            [badge.x, badge.y - 8.0],
            &badge.text,
            ctx.theme.bg,
            ctx.theme.text_primary,
        );
    }
    draw_drag_badge(ctx, dl);
    if let Some(rect) = ctx.placement_rect {
        let fill = with_alpha(ctx.theme.accent, 38);
        dl.push_quad(QuadInstance {
            rect: [rect.x, rect.y, rect.w, rect.h],
            radii: [8.0; 4],
            color_top: fill,
            color_bottom: fill,
            border_color: with_alpha(ctx.theme.accent, 180),
            params: [1.5, 0.0, 0.0, 1.0],
            ..Default::default()
        });
        pill_text(
            ctx,
            dl,
            [rect.x, (rect.y - 22.0).max(4.0)],
            "Click to place · Esc cancels",
            ctx.theme.text_primary,
            ctx.theme.bg,
        );
    }
}

fn draw_grid(ctx: &OverlayContext<'_>, dl: &mut DrawList) {
    let step = ctx.session.doc.grid.step.max(2.0);
    let major = ctx.session.doc.grid.major.max(step);
    let minor_color = with_alpha(ctx.theme.text_primary, 26);
    let major_color = with_alpha(ctx.theme.text_primary, 46);
    let [w, h] = ctx.viewport;
    let mut x = 0.0;
    let mut major_index = 0usize;
    while x <= w + 0.5 {
        let color = if major_index.is_multiple_of((major / step).round().max(1.0) as usize) {
            major_color
        } else {
            minor_color
        };
        dl.push_quad(QuadInstance {
            rect: [x.round(), 0.0, 1.0, h],
            color_top: color,
            color_bottom: color,
            ..Default::default()
        });
        x += step;
        major_index += 1;
    }
    let mut y = 0.0;
    let mut major_index = 0usize;
    while y <= h + 0.5 {
        let color = if major_index.is_multiple_of((major / step).round().max(1.0) as usize) {
            major_color
        } else {
            minor_color
        };
        dl.push_quad(QuadInstance {
            rect: [0.0, y.round(), w, 1.0],
            color_top: color,
            color_bottom: color,
            ..Default::default()
        });
        y += step;
        major_index += 1;
    }
}

fn draw_safe_area(ctx: &OverlayContext<'_>, dl: &mut DrawList) {
    let [w, h] = ctx.viewport;
    let safe = &ctx.safe_insets;
    let color = with_alpha(ctx.theme.text_muted, 150);
    let dash = 5.0;
    let gap = 4.0;
    let lines = [
        ([safe.left, safe.top], [w - safe.right, safe.top]),
        (
            [safe.left, h - safe.bottom],
            [w - safe.right, h - safe.bottom],
        ),
        ([safe.left, safe.top], [safe.left, h - safe.bottom]),
        (
            [w - safe.right, safe.top],
            [w - safe.right, h - safe.bottom],
        ),
    ];
    for (p0, p1) in lines {
        dl.push_stroke(StrokeInstance::dashed(
            p0, p1, 1.0, 0.5, dash, gap, color, 0,
        ));
    }
}

fn outline(dl: &mut DrawList, rect: ComputedRect, width: f32, color: u32, feather: f32) {
    let x2 = rect.x + rect.w;
    let y2 = rect.y + rect.h;
    for (p0, p1) in [
        ([rect.x, rect.y], [x2, rect.y]),
        ([x2, rect.y], [x2, y2]),
        ([x2, y2], [rect.x, y2]),
        ([rect.x, y2], [rect.x, rect.y]),
    ] {
        dl.push_stroke(StrokeInstance::solid(p0, p1, width, feather, color, 0));
    }
}

fn draw_handles(ctx: &OverlayContext<'_>, dl: &mut DrawList, rect: ComputedRect) {
    let size = 6.0;
    let half = size * 0.5;
    let x2 = rect.x + rect.w;
    let y2 = rect.y + rect.h;
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + rect.h * 0.5;
    let points = [
        (rect.x, rect.y),
        (cx, rect.y),
        (x2, rect.y),
        (x2, cy),
        (x2, y2),
        (cx, y2),
        (rect.x, y2),
        (rect.x, cy),
    ];
    for (x, y) in points {
        dl.push_quad(QuadInstance {
            rect: [x - half, y - half, size, size],
            radii: [1.0; 4],
            color_top: ctx.theme.bg,
            color_bottom: ctx.theme.bg,
            border_color: ctx.theme.accent,
            params: [1.0, 0.0, 0.0, 1.0],
            ..Default::default()
        });
    }
}

fn draw_drag_badge(ctx: &OverlayContext<'_>, dl: &mut DrawList) {
    let Some(drag) = &ctx.session.drag else {
        return;
    };
    let Some(rect) = drag.current_rect else {
        return;
    };
    let text = match drag.mode {
        DragMode::Move => format!("{:+.0}, {:+.0}", drag.delta[0], drag.delta[1]),
        DragMode::Resize => format!("{:.0} × {:.0}", rect.w, rect.h),
    };
    pill_text(
        ctx,
        dl,
        [rect.x + rect.w - 8.0, rect.y + rect.h + 6.0],
        &text,
        ctx.theme.text_primary,
        ctx.theme.bg,
    );
}

fn pill_text(
    ctx: &OverlayContext<'_>,
    dl: &mut DrawList,
    _anchor: [f32; 2],
    text: &str,
    bg: u32,
    fg: u32,
) {
    let (tw, th) = ctx.atlas.measure(text, 10.0, false);
    let pad = 4.0;
    let w = tw + pad * 2.0;
    let x = _anchor[0].min(ctx.viewport[0] - w - 4.0).max(4.0);
    let y = _anchor[1]
        .min(ctx.viewport[1] - th - pad * 2.0 - 4.0)
        .max(4.0);
    dl.push_quad(QuadInstance {
        rect: [x, y, w, th + pad * 2.0],
        radii: [3.0; 4],
        color_top: bg,
        color_bottom: bg,
        border_color: with_alpha(fg, 40),
        params: [1.0, 0.0, 0.0, 0.92],
        ..Default::default()
    });
    ctx.atlas
        .layout_dl(text, x + pad, y + pad, 10.0, fg, false, None, dl);
}
