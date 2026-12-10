//! Domain-agnostic Scene IR (retained node tree + incremental patches).
//!
//! Layout containers (`Container`, `Grid`, `Tabs`), base structural surfaces (`Surface`, `Text`,
//! `Rule`, `Spacer`), and patch commands sit here without any baked-in domain schemas.

use serde::{Deserialize, Serialize};

use crate::components::code::{CodeData, CodeHighlight};
use crate::components::feed::{FeedData, FeedItem};
use crate::components::graph::{GraphData, GraphEdge, GraphNode};
use crate::components::plot::{
    CandlePoint, PlotData, PlotPane, PlotPoint, PlotSeries, PlotSeriesKind, PlotThreshold,
};
use crate::components::stat::StatData;
use crate::components::table::{reapply_table_sort, sort_table_rows, TableData, TableRow};
use crate::fx::{FxKind, FxSpec};
use crate::images::ImageFit;
use crate::theme::{ThemeMode, Tone};

/// Hard ceiling on nodes accepted into one scene (Security §1.1). A hostile
/// or buggy script cannot allocate an unbounded GPU/CPU scene.
pub const MAX_SCENE_NODES: usize = 100_000;
/// Hard recursion ceiling for every scene walker (Reliability §2).
pub const MAX_TREE_DEPTH: usize = 32;
/// Largest single text payload accepted from a script (bytes).
pub const MAX_TEXT_BYTES: usize = 1_048_576;
/// Largest per-node child count before the sanitizer truncates.
pub const MAX_CHILDREN: usize = 10_000;

/// Replace NaN/infinity with `fallback`.
#[inline]
pub fn clamp_finite(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

/// Clamp a finite or non-finite value into `[lo, hi]` without panicking.
#[inline]
pub fn clamp_finite_range(v: f32, fallback: f32, lo: f32, hi: f32) -> f32 {
    let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    clamp_finite(v, fallback).clamp(lo, hi)
}

/// Per-node structural revision and dirty flags.
///
/// `PartialEq` is intentionally always true: these are runtime bookkeeping,
/// never scene content. Keeping them out of equality preserves hot-reload
/// "same scene" detection while still giving the compiler cheap dirty checks.
#[derive(Clone, Copy, Debug, Default)]
pub struct NodeDirty {
    /// Bumped on every patch that touches this node.
    pub node_rev: u64,
    /// Geometry may have changed (text, size, children, style).
    pub layout_dirty: bool,
    /// Draw output may have changed without a layout change (color/theme).
    pub paint_dirty: bool,
}

impl PartialEq for NodeDirty {
    #[inline]
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}
impl Eq for NodeDirty {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    #[default]
    Column,
    Row,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Stretch,
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SizeSpec {
    #[default]
    Auto,
    Px(f32),
    /// Grow share inside a flex container (e.g., `1.0`).
    Fill(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Insets {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    pub const fn all(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    pub const fn xy(x: f32, y: f32) -> Self {
        Self {
            top: y,
            right: x,
            bottom: y,
            left: x,
        }
    }

    #[inline]
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    #[inline]
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

/// Visual surface styling options for base boxes/panels.
///
/// Borders and drop shadows are **disabled by default** (`border = None`, `shadow_blur = 0.0`)
/// and only rendered when explicitly configured. `bg = None` resolves dynamically from the active `Theme`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoxStyle {
    pub bg: Option<u32>,
    pub bg_bottom: Option<u32>,
    pub hover_bg: Option<u32>,
    pub border: Option<u32>,
    pub border_width: f32,
    pub radius: [f32; 4],
    pub shadow_color: Option<u32>,
    pub shadow_blur: f32,
    pub shadow_offset_y: f32,
    pub opacity: f32,
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            bg: None,
            bg_bottom: None,
            hover_bg: None,
            border: None,
            border_width: 0.0,
            radius: [0.0; 4],
            shadow_color: None,
            shadow_blur: 0.0,
            shadow_offset_y: 0.0,
            opacity: 1.0,
        }
    }
}

impl BoxStyle {
    /// Theme-adaptive elevated card surface with NO border and NO shadow by default.
    pub fn card(radius: f32) -> Self {
        Self {
            radius: [radius; 4],
            ..Self::default()
        }
    }

    pub fn flat(bg: u32) -> Self {
        Self {
            bg: Some(bg),
            ..Self::default()
        }
    }

    pub fn with_bg(mut self, bg: u32) -> Self {
        self.bg = Some(bg);
        self
    }

    pub fn with_border(mut self, color: Option<u32>, width: f32) -> Self {
        self.border = color;
        self.border_width = width.max(0.0);
        self
    }

    pub fn with_shadow(mut self, blur: f32, offset_y: f32, color: Option<u32>) -> Self {
        self.shadow_blur = blur.max(0.0);
        self.shadow_offset_y = offset_y;
        self.shadow_color = color;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabItem {
    pub label: String,
    pub child: Node,
}

/// One option inside a [`NodeKind::Select`] dropdown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SelectOption {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// Alignment used by `Stack` / `Overlay` children that are smaller than the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackAlign {
    TopLeft,
    Top,
    TopRight,
    Left,
    #[default]
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl StackAlign {
    /// Resolve child origin inside a stack `(x, y, w, h)` for a child size.
    #[inline]
    pub fn place(self, stack: [f32; 4], child: [f32; 2]) -> [f32; 2] {
        let [x, y, w, h] = stack;
        let (cw, ch) = (child[0], child[1]);
        let cx = match self {
            Self::TopLeft | Self::Left | Self::BottomLeft => x,
            Self::Top | Self::Center | Self::Bottom => x + (w - cw) * 0.5,
            Self::TopRight | Self::Right | Self::BottomRight => x + w - cw,
        };
        let cy = match self {
            Self::TopLeft | Self::Top | Self::TopRight => y,
            Self::Left | Self::Center | Self::Right => y + (h - ch) * 0.5,
            Self::BottomLeft | Self::Bottom | Self::BottomRight => y + h - ch,
        };
        [cx, cy]
    }

    /// Cross-axis `Align` equivalent for leaf layout.
    #[inline]
    pub fn cross_align(self) -> Align {
        match self {
            Self::TopLeft | Self::Left | Self::BottomLeft => Align::Start,
            Self::Top | Self::Center | Self::Bottom => Align::Center,
            Self::TopRight | Self::Right | Self::BottomRight => Align::End,
        }
    }
}

/// Optional edge pinning for a child inside a `Stack`/`Overlay`.
///
/// Omitted edges keep the stack alignment on that axis; specifying both
/// `left` and `right` stretches (or overrides the width).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InsetHint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<f32>,
}

/// Extra per-node layout constraints (all opt-in, zero cost when unset).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutHints {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_height: Option<f32>,
    /// `width / height`; the cross axis is derived from the resolved main axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<f32>,
    /// Flex shrink weight (`0` = never shrink, `1` = default).
    pub flex_shrink: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_self: Option<Align>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inset: Option<InsetHint>,
    /// Paint/hit order hint inside a `Stack` (lower paints first).
    pub z: i32,
}

impl Default for LayoutHints {
    fn default() -> Self {
        Self {
            max_width: None,
            max_height: None,
            aspect_ratio: None,
            flex_shrink: 1.0,
            align_self: None,
            inset: None,
            z: 0,
        }
    }
}

/// One inline run in a rich text node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextSpan {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    #[serde(default = "default_span_weight")]
    pub weight: u16,
    #[serde(default)]
    pub mono: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
}

const fn default_span_weight() -> u16 {
    400
}

/// Rich text payload: styled runs sharing one line box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RichTextData {
    pub spans: Vec<TextSpan>,
    #[serde(default = "default_rich_size")]
    pub size: f32,
    #[serde(default)]
    pub wrap: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f32>,
}

const fn default_rich_size() -> f32 {
    14.0
}

const fn default_text_weight() -> u16 {
    400
}

const fn is_default_text_weight(weight: &u16) -> bool {
    *weight == 400
}

/// One named route inside a `NavStack`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavRoute {
    pub id: String,
    #[serde(default)]
    pub title: String,
    pub child: Node,
}

/// One virtualized list row. `height` omitted means "use the estimate".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    pub child: Node,
}

impl ListItem {
    /// Explicit height, or the list's estimate (clamped to a usable row).
    #[inline]
    pub fn estimated_or(&self, estimate: f32) -> f32 {
        self.height.unwrap_or(estimate).max(1.0)
    }
}

/// Virtualized heterogeneous-height list payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListViewData {
    pub items: Vec<ListItem>,
    #[serde(default = "default_item_height")]
    pub estimated_height: f32,
    #[serde(default)]
    pub spacing: f32,
    /// Extra screen-heights to keep measured above/below the viewport.
    #[serde(default = "default_overscan")]
    pub overscan: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<BoxStyle>,
}

const fn default_item_height() -> f32 {
    56.0
}

const fn default_overscan() -> f32 {
    1.0
}

/// Mobile/desktop soft-keyboard type for an editable field. Purely a host
/// hint: the renderer never changes its glyphs or layout based on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardHint {
    #[default]
    Text,
    Email,
    Number,
    Phone,
    Url,
    Search,
    Password,
    Decimal,
}

impl KeyboardHint {
    pub fn as_str(self) -> &'static str {
        match self {
            KeyboardHint::Text => "text",
            KeyboardHint::Email => "email",
            KeyboardHint::Number => "number",
            KeyboardHint::Phone => "phone",
            KeyboardHint::Url => "url",
            KeyboardHint::Search => "search",
            KeyboardHint::Password => "password",
            KeyboardHint::Decimal => "decimal",
        }
    }

    /// Stable wire code for the C ABI (`SOFUU_KEYBOARD_*`).
    pub fn abi_code(self) -> i32 {
        match self {
            KeyboardHint::Text => 0,
            KeyboardHint::Email => 1,
            KeyboardHint::Number => 2,
            KeyboardHint::Phone => 3,
            KeyboardHint::Url => 4,
            KeyboardHint::Search => 5,
            KeyboardHint::Password => 6,
            KeyboardHint::Decimal => 7,
        }
    }
}

/// Multi-line editable text payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextAreaData {
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default = "default_text_rows")]
    pub rows: u32,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default)]
    pub secure: bool,
    #[serde(default)]
    pub max_len: usize,
    #[serde(default)]
    pub keyboard: KeyboardHint,
}

const fn default_text_rows() -> u32 {
    3
}

/// Horizontal slider payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SliderData {
    pub value: f32,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "default_slider_max")]
    pub max: f32,
    /// `0` = continuous.
    #[serde(default)]
    pub step: f32,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default = "default_true")]
    pub show_value: bool,
}

const fn default_slider_max() -> f32 {
    1.0
}

/// Dual-handle value slider (`RangeSlider`) — a min/max pair on one track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RangeSliderData {
    pub low: f32,
    #[serde(default = "default_slider_max")]
    pub high: f32,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "default_slider_max")]
    pub max: f32,
    /// `0` = continuous.
    #[serde(default)]
    pub step: f32,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default = "default_true")]
    pub show_value: bool,
}

impl RangeSliderData {
    /// Clamp both handles into `min..=max` and keep `low <= high`.
    pub fn clamped(&self) -> (f32, f32) {
        let lo = clamp_finite(self.min.min(self.max), 0.0);
        let hi = clamp_finite(self.max.max(self.min), 1.0);
        let low = snap(clamp_finite_range(self.low, lo, lo, hi), lo, self.step);
        let high = snap(clamp_finite_range(self.high, hi, lo, hi), lo, self.step);
        if low <= high {
            (low, high)
        } else {
            (high, low)
        }
    }
}

/// Snap `v` to the nearest `step` multiple offset from `origin` (`0` = continuous).
#[inline]
pub fn snap(v: f32, origin: f32, step: f32) -> f32 {
    if !v.is_finite() || !origin.is_finite() {
        return if origin.is_finite() { origin } else { 0.0 };
    }
    if step.is_finite() && step > 0.0 {
        origin + ((v - origin) / step).round() * step
    } else {
        v
    }
}

/// Visual shape of a `Progress` meter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressVariant {
    #[default]
    Linear,
    /// Ring/spinner drawn into a square box.
    Circular,
}

/// Deterministic progress meter (linear bar or circular ring).
///
/// `indeterminate` renders a moving sweep instead of a fraction; the sweep is
/// driven by the engine clock, so it animates only while visible.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProgressData {
    /// Completion fraction `0.0..=1.0`.
    #[serde(default)]
    pub value: f32,
    #[serde(default)]
    pub variant: ProgressVariant,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub indeterminate: bool,
}

impl ProgressData {
    #[inline]
    pub fn fraction(&self) -> f32 {
        clamp_finite_range(self.value, 0.0, 0.0, 1.0)
    }
}

const fn default_true() -> bool {
    true
}

/// Axis lock for `Draggable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DragAxis {
    #[default]
    Both,
    Horizontal,
    Vertical,
}

const fn default_toggle_size() -> f32 {
    36.0
}

const fn default_node_priority() -> u8 {
    100
}

const fn default_node_visible() -> bool {
    true
}

/// Core retained Scene IR node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    #[serde(default = "default_node_priority")]
    pub priority: u8,
    #[serde(default = "default_node_visible")]
    pub visible: bool,
    #[serde(default)]
    pub width: SizeSpec,
    #[serde(default)]
    pub height: SizeSpec,
    #[serde(default)]
    pub min_width: f32,
    #[serde(default)]
    pub min_height: f32,
    #[serde(default)]
    pub padding: Insets,
    /// Optional GPU effects / choreography attached to this node (opt-in, zero cost when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<FxSpec>,
    /// Extra constraints and `Stack` positioning hints.
    #[serde(default)]
    pub layout: LayoutHints,
    /// Keep the current text-field focus when this node is tapped. Used by
    /// on-screen keyboards and other auxiliary controls that must not blur the
    /// field they are typing into.
    #[serde(default)]
    pub preserve_focus: bool,
    /// Emulator design-mode identity. Set by the design projection; never
    /// authored by apps and never serialized to the scene JSON.
    #[serde(skip)]
    pub design_key: Option<String>,
    /// Emulator design-mode post-layout translation in logical points.
    #[serde(default, skip_serializing_if = "is_zero_offset")]
    pub design_offset: [f32; 2],
    /// Emulator design-mode paint-only hide. The node keeps its layout space
    /// (so siblings do not jump) but emits no draw/hit content.
    #[serde(default, skip_serializing_if = "is_false")]
    pub design_hidden: bool,
    /// Runtime dirty bookkeeping; never serialized and never part of equality.
    #[serde(skip)]
    pub dirty: NodeDirty,
    pub kind: NodeKind,
}

#[inline]
fn is_zero_offset(offset: &[f32; 2]) -> bool {
    offset[0] == 0.0 && offset[1] == 0.0
}

#[inline]
fn is_false(value: &bool) -> bool {
    !*value
}

impl Node {
    pub fn new(id: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id: id.into(),
            priority: 100,
            visible: true,
            width: SizeSpec::Auto,
            height: SizeSpec::Auto,
            min_width: 0.0,
            min_height: 0.0,
            padding: Insets::ZERO,
            fx: Vec::new(),
            layout: LayoutHints::default(),
            preserve_focus: false,
            design_key: None,
            design_offset: [0.0, 0.0],
            design_hidden: false,
            dirty: NodeDirty::default(),
            kind,
        }
    }

    /// Sanitize hostile scene input in place: clamp non-finite geometry,
    /// bound text/child counts and truncate past [`MAX_TREE_DEPTH`] /
    /// [`MAX_SCENE_NODES`].
    pub fn sanitize(&mut self, depth: usize, budget: &mut usize) {
        if *budget == 0 {
            self.clear_children();
            return;
        }
        *budget -= 1;
        self.min_width = clamp_finite_range(self.min_width, 0.0, 0.0, 1_000_000.0);
        self.min_height = clamp_finite_range(self.min_height, 0.0, 0.0, 1_000_000.0);
        self.width = sanitize_size(self.width, 0.0, 1_000_000.0);
        self.height = sanitize_size(self.height, 0.0, 1_000_000.0);
        self.padding.top = clamp_finite_range(self.padding.top, 0.0, -100_000.0, 100_000.0);
        self.padding.right = clamp_finite_range(self.padding.right, 0.0, -100_000.0, 100_000.0);
        self.padding.bottom = clamp_finite_range(self.padding.bottom, 0.0, -100_000.0, 100_000.0);
        self.padding.left = clamp_finite_range(self.padding.left, 0.0, -100_000.0, 100_000.0);
        self.design_offset[0] =
            clamp_finite_range(self.design_offset[0], 0.0, -1_000_000.0, 1_000_000.0);
        self.design_offset[1] =
            clamp_finite_range(self.design_offset[1], 0.0, -1_000_000.0, 1_000_000.0);
        self.layout.max_width = self
            .layout
            .max_width
            .map(|v| clamp_finite_range(v, 0.0, 0.0, 1_000_000.0));
        self.layout.max_height = self
            .layout
            .max_height
            .map(|v| clamp_finite_range(v, 0.0, 0.0, 1_000_000.0));
        self.layout.aspect_ratio = self
            .layout
            .aspect_ratio
            .map(|v| clamp_finite_range(v, 1.0, 0.001, 1_000.0));
        self.layout.flex_shrink = clamp_finite_range(self.layout.flex_shrink, 1.0, 0.0, 1_000.0);
        if let Some(inset) = &mut self.layout.inset {
            inset.top = inset
                .top
                .map(|v| clamp_finite_range(v, 0.0, -1_000_000.0, 1_000_000.0));
            inset.right = inset
                .right
                .map(|v| clamp_finite_range(v, 0.0, -1_000_000.0, 1_000_000.0));
            inset.bottom = inset
                .bottom
                .map(|v| clamp_finite_range(v, 0.0, -1_000_000.0, 1_000_000.0));
            inset.left = inset
                .left
                .map(|v| clamp_finite_range(v, 0.0, -1_000_000.0, 1_000_000.0));
        }
        for fx in &mut self.fx {
            fx.sanitize();
        }
        self.fx.truncate(64);
        sanitize_kind(&mut self.kind);
        if depth >= MAX_TREE_DEPTH {
            self.clear_children();
            return;
        }
        self.sanitize_children(depth, budget);
    }

    fn sanitize_children(&mut self, depth: usize, budget: &mut usize) {
        match &mut self.kind {
            NodeKind::Container { children, .. }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children, .. } => {
                sanitize_children_vec(children, depth, budget);
            }
            NodeKind::Surface { child, .. }
            | NodeKind::SafeArea { child, .. }
            | NodeKind::Overlay { child, .. }
            | NodeKind::Pressable { child, .. }
            | NodeKind::Draggable { child, .. } => {
                if let Some(child) = child {
                    child.sanitize(depth + 1, budget);
                }
            }
            NodeKind::Tabs { items, .. } => {
                items.truncate(MAX_CHILDREN);
                for item in items {
                    item.child.sanitize(depth + 1, budget);
                }
            }
            NodeKind::NavStack { routes, .. } => {
                routes.truncate(MAX_CHILDREN);
                for route in routes {
                    route.child.sanitize(depth + 1, budget);
                }
            }
            NodeKind::Disclosure { header, body, .. } => {
                header.sanitize(depth + 1, budget);
                body.sanitize(depth + 1, budget);
            }
            NodeKind::ListView(list) => {
                list.items.truncate(MAX_CHILDREN);
                for item in &mut list.items {
                    item.child.sanitize(depth + 1, budget);
                }
            }
            _ => {}
        }
    }

    fn clear_children(&mut self) {
        match &mut self.kind {
            NodeKind::Container { children, .. }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children, .. } => children.clear(),
            NodeKind::Surface { child, .. }
            | NodeKind::SafeArea { child, .. }
            | NodeKind::Overlay { child, .. }
            | NodeKind::Pressable { child, .. }
            | NodeKind::Draggable { child, .. } => *child = None,
            NodeKind::Tabs { items, .. } => items.clear(),
            NodeKind::NavStack { routes, .. } => routes.clear(),
            NodeKind::Disclosure { header, body, .. } => {
                **header = Node::new("__truncated_header__", NodeKind::Spacer);
                **body = Node::new("__truncated_body__", NodeKind::Spacer);
            }
            NodeKind::ListView(list) => list.items.clear(),
            _ => {}
        }
    }

    pub fn with_size(mut self, width: SizeSpec, height: SizeSpec) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn with_padding(mut self, padding: Insets) -> Self {
        self.padding = padding;
        self
    }

    pub fn with_priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }

    /// Replace the layout hint block (builder convenience).
    pub fn with_layout(mut self, layout: LayoutHints) -> Self {
        self.layout = layout;
        self
    }

    /// Constrain the node's maximum size.
    pub fn with_max_size(mut self, max_width: Option<f32>, max_height: Option<f32>) -> Self {
        self.layout.max_width = max_width;
        self.layout.max_height = max_height;
        self
    }

    /// Lock an aspect ratio (`width / height`).
    pub fn with_aspect_ratio(mut self, ratio: f32) -> Self {
        self.layout.aspect_ratio = (ratio > 0.0).then_some(ratio);
        self
    }

    /// Pin this node inside a `Stack`/`Overlay`.
    pub fn with_inset(mut self, inset: InsetHint) -> Self {
        self.layout.inset = Some(inset);
        self
    }

    /// Immutable lookup by node id (used by hot-reload state preservation).
    pub fn find(&self, id: &str) -> Option<&Node> {
        if self.id == id {
            return Some(self);
        }
        match &self.kind {
            NodeKind::Container { children, .. }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children, .. } => children.iter().find_map(|c| c.find(id)),
            NodeKind::Tabs { items, .. } => items.iter().find_map(|i| i.child.find(id)),
            NodeKind::Surface { child, .. }
            | NodeKind::SafeArea { child, .. }
            | NodeKind::Overlay { child, .. }
            | NodeKind::Pressable { child, .. }
            | NodeKind::Draggable { child, .. } => child.as_deref().and_then(|c| c.find(id)),
            NodeKind::NavStack { routes, .. } => routes.iter().find_map(|r| r.child.find(id)),
            NodeKind::ListView(list) => list.items.iter().find_map(|i| i.child.find(id)),
            NodeKind::Disclosure { header, body, .. } => header.find(id).or_else(|| body.find(id)),
            _ => None,
        }
    }

    /// Visit this node and every layout/paint descendant mutably.
    pub fn visit_mut(&mut self, f: &mut impl FnMut(&mut Node)) {
        f(self);
        match &mut self.kind {
            NodeKind::Container { children, .. }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children, .. } => {
                for child in children {
                    child.visit_mut(f);
                }
            }
            NodeKind::Tabs { items, .. } => {
                for item in items {
                    item.child.visit_mut(f);
                }
            }
            NodeKind::Surface { child, .. }
            | NodeKind::SafeArea { child, .. }
            | NodeKind::Overlay { child, .. }
            | NodeKind::Pressable { child, .. }
            | NodeKind::Draggable { child, .. } => {
                if let Some(child) = child {
                    child.visit_mut(f);
                }
            }
            NodeKind::NavStack { routes, .. } => {
                for route in routes {
                    route.child.visit_mut(f);
                }
            }
            NodeKind::ListView(list) => {
                for item in &mut list.items {
                    item.child.visit_mut(f);
                }
            }
            NodeKind::Disclosure { header, body, .. } => {
                header.visit_mut(f);
                body.visit_mut(f);
            }
            _ => {}
        }
    }

    /// Recursively visit all nodes mutably to apply targeted incremental patches.
    pub fn find_mut(&mut self, id: &str) -> Option<&mut Node> {
        if self.id == id {
            return Some(self);
        }
        match &mut self.kind {
            NodeKind::Container { children, .. } | NodeKind::Grid { children, .. } => {
                for c in children {
                    if let Some(found) = c.find_mut(id) {
                        return Some(found);
                    }
                }
            }
            NodeKind::Tabs { items, .. } => {
                for item in items {
                    if let Some(found) = item.child.find_mut(id) {
                        return Some(found);
                    }
                }
            }
            NodeKind::Surface { child, .. }
            | NodeKind::SafeArea { child, .. }
            | NodeKind::Overlay { child, .. }
            | NodeKind::Pressable { child, .. }
            | NodeKind::Draggable { child, .. } => {
                if let Some(c) = child {
                    return c.find_mut(id);
                }
            }
            NodeKind::Stack { children, .. } => {
                for c in children {
                    if let Some(found) = c.find_mut(id) {
                        return Some(found);
                    }
                }
            }
            NodeKind::NavStack { routes, .. } => {
                for route in routes {
                    if let Some(found) = route.child.find_mut(id) {
                        return Some(found);
                    }
                }
            }
            NodeKind::ListView(list) => {
                for item in &mut list.items {
                    if let Some(found) = item.child.find_mut(id) {
                        return Some(found);
                    }
                }
            }
            NodeKind::Disclosure { header, body, .. } => {
                if let Some(found) = header.find_mut(id) {
                    return Some(found);
                }
                if let Some(found) = body.find_mut(id) {
                    return Some(found);
                }
            }
            NodeKind::RichText(_)
            | NodeKind::Icon { .. }
            | NodeKind::Image { .. }
            | NodeKind::TextArea(_)
            | NodeKind::Slider(_)
            | NodeKind::RangeSlider(_)
            | NodeKind::Progress(_)
            | NodeKind::Text { .. }
            | NodeKind::Rule { .. }
            | NodeKind::Spacer
            | NodeKind::ThemeToggle { .. }
            | NodeKind::Segmented { .. }
            | NodeKind::Button { .. }
            | NodeKind::Switch { .. }
            | NodeKind::Checkbox { .. }
            | NodeKind::Radio { .. }
            | NodeKind::Select { .. }
            | NodeKind::Input { .. }
            | NodeKind::Stat(_)
            | NodeKind::Plot(_)
            | NodeKind::Table(_)
            | NodeKind::Feed(_)
            | NodeKind::Graph(_)
            | NodeKind::CodeText(_) => {}
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeKind {
    /// Flex container supporting automatic responsive folding (`Row` -> `Column` below `fold_width`).
    Container {
        axis: Axis,
        align: Align,
        gap: f32,
        /// Optional viewport/parent width threshold under which `Axis::Row` folds into `Axis::Column`.
        fold_width: Option<f32>,
        scrollable: bool,
        /// When true the container itself is a click target (`HitKind::Pressable`),
        /// so a `ui.row(..., {onClick})` no longer needs a JS-synthesized wrapper.
        #[serde(default)]
        interactive: bool,
        style: Option<BoxStyle>,
        children: Vec<Node>,
    },
    /// Responsive multi-column grid. Computes column count automatically from `min_col_width` when `columns == 0`.
    Grid {
        columns: usize,
        min_col_width: f32,
        gap: f32,
        style: Option<BoxStyle>,
        children: Vec<Node>,
    },
    /// Interactive segmented tab view with animated active pill indicator.
    Tabs { active: usize, items: Vec<TabItem> },
    /// Elevated or interactive card/panel box (supports hover/click springs when `interactive = true`).
    Surface {
        style: BoxStyle,
        interactive: bool,
        child: Option<Box<Node>>,
    },
    /// SDF typography primitive.
    Text {
        content: String,
        size: f32,
        color: Option<u32>,
        mono: bool,
        wrap: bool,
        #[serde(
            default = "default_text_weight",
            skip_serializing_if = "is_default_text_weight"
        )]
        weight: u16,
        /// Optional face override (`roboto` for platform chrome); `mono` wins
        /// when set so existing scenes keep their tabular numbers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        family: Option<crate::text::FontFamily>,
    },
    /// Hairline horizontal separator.
    Rule { thickness: f32, color: Option<u32> },
    /// Flexible empty spacer.
    Spacer,
    /// Borderless, shadowless single icon showing Sun in Light mode and Crescent Moon in Dark mode.
    ThemeToggle {
        #[serde(default = "default_toggle_size")]
        size: f32,
    },
    /// Animated pill option group (e.g. timeframes, view variants).
    Segmented { active: usize, options: Vec<String> },
    /// Borderless, shadowless pill action button.
    Button {
        label: String,
        #[serde(default)]
        tone: Tone,
        /// Disabled buttons render dimmed and are removed from hit-testing.
        #[serde(default, skip_serializing_if = "is_false")]
        disabled: bool,
    },
    /// Borderless animated pill toggle switch with optional label.
    Switch {
        checked: bool,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        tone: Tone,
    },
    /// Checkbox with a Rust-owned toggle state and optional label.
    Checkbox {
        #[serde(default)]
        checked: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default)]
        tone: Tone,
        #[serde(default)]
        disabled: bool,
    },
    /// Radio button with a Rust-owned selected state and optional label.
    Radio {
        #[serde(default)]
        checked: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default)]
        tone: Tone,
        #[serde(default)]
        disabled: bool,
    },
    /// Collapsible section: a clickable header plus a body shown while `open`.
    Disclosure {
        #[serde(default)]
        open: bool,
        header: Box<Node>,
        body: Box<Node>,
    },
    /// Dropdown select; `selected`/`open` are Rust-owned state.
    Select {
        options: Vec<SelectOption>,
        #[serde(default)]
        selected: usize,
        #[serde(default)]
        open: bool,
        #[serde(default)]
        placeholder: String,
        #[serde(default)]
        tone: Tone,
    },
    /// Interactive single-line monospace text input field.
    Input {
        value: String,
        #[serde(default)]
        placeholder: String,
        #[serde(default)]
        tone: Tone,
        #[serde(default)]
        keyboard: KeyboardHint,
        /// Optional leading SDF icon name (see `icons.rs`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prefix_icon: Option<String>,
        /// Show a `×` affordance that clears the field.
        #[serde(default)]
        clearable: bool,
        /// Inline validation message drawn under the field (danger tone).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// Adaptive KPI metric tile with counter spring, delta pill, sparkline/range bar.
    Stat(StatData),
    /// Multi-series / multi-pane GPU chart (Line, Area, StackedArea, Band, Candles, Histogram).
    Plot(PlotData),
    /// Virtualized GPU data table with sortable columns and row selection.
    Table(TableData),
    /// Chronological event/alert stream with arrival highlights and kinetic scroll.
    Feed(FeedData),
    /// Topological node-edge DAG visualizer with auto-layout and active Bezier edges.
    Graph(GraphData),
    /// Monospace syntax-tinted code/log viewer with line gutter and highlights.
    CodeText(CodeData),
    // ── Wave 1 app surfaces (additive: never renumbers existing variants) ──
    /// Inline rich text with per-run color, weight, family and size.
    RichText(RichTextData),
    /// Crisp SDF vector icon from the built-in/custom icon atlas.
    Icon {
        name: String,
        #[serde(default = "default_icon_size")]
        size: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<u32>,
    },
    /// Decoded bitmap (`UiEngine::images` key) drawn through the sprite pipeline.
    Image {
        /// Stable cache key: `https://…`, `file://…`, `asset:<id>` or any app id.
        src: String,
        #[serde(default)]
        fit: ImageFit,
        #[serde(default)]
        radius: [f32; 4],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tint: Option<u32>,
        /// Shimmer color while the image is not decoded yet.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placeholder: Option<u32>,
        #[serde(default)]
        alt: String,
    },
    /// Layered Z container; children overlap inside the shared bounds.
    Stack {
        #[serde(default)]
        align: StackAlign,
        #[serde(default)]
        gap: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style: Option<BoxStyle>,
        children: Vec<Node>,
    },
    /// Applies platform safe-area insets and optional soft-keyboard avoidance.
    SafeArea {
        #[serde(default)]
        insets: Insets,
        #[serde(default = "default_true")]
        keyboard_avoidance: bool,
        #[serde(default)]
        keyboard_height: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        child: Option<Box<Node>>,
    },
    /// Modal/backdrop surface that traps input behind it.
    Overlay {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scrim: Option<u32>,
        #[serde(default)]
        dismissable: bool,
        #[serde(default)]
        align: StackAlign,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style: Option<BoxStyle>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        child: Option<Box<Node>>,
    },
    /// Route stack with a horizontal slide transition and edge-swipe back.
    NavStack {
        routes: Vec<NavRoute>,
        #[serde(default)]
        active: usize,
        /// `0.0` = settled on `active`, `1.0` = previous route fully visible.
        #[serde(default)]
        progress: f32,
        #[serde(default = "default_true")]
        swipe_back: bool,
    },
    /// Virtualized heterogeneous-height list (compiles only the visible window).
    ListView(ListViewData),
    /// Multi-line editable text field.
    TextArea(TextAreaData),
    /// Horizontal value slider.
    Slider(SliderData),
    /// Dual-handle range slider.
    RangeSlider(RangeSliderData),
    /// Linear or circular progress meter.
    Progress(ProgressData),
    /// Headless pressable wrapper (hover/press springs + semantic click).
    Pressable {
        #[serde(default)]
        hit_slop: f32,
        #[serde(default)]
        disabled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        child: Option<Box<Node>>,
    },
    /// Headless drag primitive with persistent offset.
    Draggable {
        #[serde(default)]
        axis: DragAxis,
        #[serde(default)]
        offset: [f32; 2],
        #[serde(default)]
        inertia: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        child: Option<Box<Node>>,
    },
}

const fn default_icon_size() -> f32 {
    20.0
}

/// Complete scene root held by `UiEngine`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub title: String,
    pub theme: ThemeMode,
    pub root: Node,
}

fn sanitize_size(size: SizeSpec, lo: f32, hi: f32) -> SizeSpec {
    match size {
        SizeSpec::Auto => SizeSpec::Auto,
        SizeSpec::Px(v) => SizeSpec::Px(clamp_finite_range(v, lo, lo, hi)),
        SizeSpec::Fill(v) => SizeSpec::Fill(clamp_finite_range(v, 0.0, 0.0, hi)),
    }
}

fn sanitize_children_vec(children: &mut Vec<Node>, depth: usize, budget: &mut usize) {
    children.truncate(MAX_CHILDREN);
    for child in children.iter_mut() {
        if *budget == 0 {
            break;
        }
        child.sanitize(depth + 1, budget);
    }
    // Drop children that never got a budget slice.
    let mut remaining = children.len();
    if *budget == 0 {
        remaining = 0;
    }
    children.truncate(remaining);
}

fn truncate_text(s: &mut String, max: usize) {
    if s.len() <= max {
        return;
    }
    let mut cut = max;
    while cut > 0 && !s.is_char_boundary(cut) {
        cut -= 1;
    }
    s.truncate(cut);
}

fn sanitize_kind(kind: &mut NodeKind) {
    match kind {
        NodeKind::Text {
            content,
            size,
            weight,
            ..
        } => {
            truncate_text(content, MAX_TEXT_BYTES);
            *size = clamp_finite_range(*size, 14.0, 1.0, 512.0);
            *weight = (*weight).clamp(100, 950);
        }
        NodeKind::RichText(data) => {
            data.size = clamp_finite_range(data.size, 14.0, 1.0, 512.0);
            data.line_height = data
                .line_height
                .map(|v| clamp_finite_range(v, 14.0, 1.0, 1_024.0));
            data.spans.truncate(1_024);
            for span in &mut data.spans {
                truncate_text(&mut span.text, MAX_TEXT_BYTES);
                span.weight = span.weight.clamp(100, 950);
                span.size = span
                    .size
                    .map(|v| clamp_finite_range(v, data.size, 1.0, 512.0));
            }
        }
        NodeKind::Input {
            value, placeholder, ..
        } => {
            truncate_text(value, MAX_TEXT_BYTES);
            truncate_text(placeholder, 16_384);
        }
        NodeKind::TextArea(data) => {
            truncate_text(&mut data.value, MAX_TEXT_BYTES);
            truncate_text(&mut data.placeholder, 16_384);
            data.rows = data.rows.min(1_000);
            data.max_len = data.max_len.min(MAX_TEXT_BYTES);
        }
        NodeKind::Button { label, .. } => truncate_text(label, 16_384),
        NodeKind::Checkbox { label, .. }
        | NodeKind::Radio { label, .. }
        | NodeKind::Switch { label, .. } => {
            if let Some(label) = label {
                truncate_text(label, 16_384);
            }
        }
        NodeKind::Segmented { options, .. } => {
            options.truncate(256);
            for o in options {
                truncate_text(o, 4_096);
            }
        }
        NodeKind::Select {
            options,
            placeholder,
            ..
        } => {
            truncate_text(placeholder, 16_384);
            options.truncate(4_096);
            for o in options {
                truncate_text(&mut o.label, 16_384);
            }
        }
        NodeKind::Tabs { items, .. } => {
            items.truncate(256);
            for item in items {
                truncate_text(&mut item.label, 16_384);
            }
        }
        NodeKind::CodeText(data) => {
            truncate_text(&mut data.content, MAX_TEXT_BYTES);
        }
        NodeKind::Feed(data) => {
            data.items.truncate(2_000);
            for item in &mut data.items {
                truncate_text(&mut item.title, 16_384);
                if let Some(body) = &mut item.body {
                    truncate_text(body, MAX_TEXT_BYTES);
                }
            }
        }
        NodeKind::Table(data) => {
            data.columns.truncate(256);
            data.rows.truncate(10_000);
            for row in &mut data.rows {
                row.cells.truncate(256);
                for cell in &mut row.cells {
                    truncate_text(&mut cell.text, 16_384);
                }
            }
        }
        NodeKind::Stat(data) => {
            truncate_text(&mut data.label, 16_384);
            truncate_text(&mut data.prefix, 256);
            truncate_text(&mut data.suffix, 256);
            if let Some(v) = &mut data.value_text {
                truncate_text(v, 16_384);
            }
        }
        NodeKind::RangeSlider(data) => {
            let (low, high) = data.clamped();
            data.low = low;
            data.high = high;
            data.min = clamp_finite(data.min, 0.0);
            data.max = clamp_finite(data.max, 1.0);
            data.step = clamp_finite_range(data.step, 0.0, 0.0, 1_000_000.0);
        }
        NodeKind::Progress(data) => {
            data.value = data.fraction();
        }
        _ => {}
    }
}

impl Scene {
    pub fn new(title: impl Into<String>, theme: ThemeMode, root: Node) -> Self {
        Self {
            title: title.into(),
            theme,
            root,
        }
    }

    /// Mark one node as structurally/paint dirty after a patch.
    pub fn mark_node_dirty(&mut self, id: &str) {
        if let Some(node) = self.root.find_mut(id) {
            node.dirty.node_rev = node.dirty.node_rev.wrapping_add(1);
            node.dirty.layout_dirty = true;
            node.dirty.paint_dirty = true;
        }
    }

    /// Mark every node dirty (theme swap, viewport change, full replace).
    pub fn mark_all_dirty(&mut self) {
        self.root.visit_mut(&mut |node| {
            node.dirty.node_rev = node.dirty.node_rev.wrapping_add(1);
            node.dirty.layout_dirty = true;
            node.dirty.paint_dirty = true;
        });
    }

    /// Clear paint/layout dirty flags after a successful compile.
    pub fn clear_dirty(&mut self) {
        self.root.visit_mut(&mut |node| {
            node.dirty.layout_dirty = false;
            node.dirty.paint_dirty = false;
        });
    }

    /// Subtree revision signature used as a paint-cache key component.
    pub fn subtree_rev(&self) -> u64 {
        fn walk(node: &Node, out: &mut u64) {
            *out = out
                .wrapping_mul(1_000_003)
                .wrapping_add(node.dirty.node_rev)
                .wrapping_add(node.id.len() as u64);
            match &node.kind {
                NodeKind::Container { children, .. }
                | NodeKind::Grid { children, .. }
                | NodeKind::Stack { children, .. } => {
                    for c in children {
                        walk(c, out);
                    }
                }
                NodeKind::Surface { child, .. }
                | NodeKind::SafeArea { child, .. }
                | NodeKind::Overlay { child, .. }
                | NodeKind::Pressable { child, .. }
                | NodeKind::Draggable { child, .. } => {
                    if let Some(c) = child {
                        walk(c, out);
                    }
                }
                NodeKind::Tabs { items, .. } => {
                    for i in items {
                        walk(&i.child, out);
                    }
                }
                NodeKind::NavStack { routes, .. } => {
                    for r in routes {
                        walk(&r.child, out);
                    }
                }
                NodeKind::Disclosure { header, body, .. } => {
                    walk(header, out);
                    walk(body, out);
                }
                NodeKind::ListView(list) => {
                    for i in &list.items {
                        walk(&i.child, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = 0xcbf2_9ce4_8422_2325u64;
        walk(&self.root, &mut out);
        out
    }

    /// Sanitize one patched subtree in place without walking the whole scene.
    pub fn sanitize_node(&mut self, id: &str) -> usize {
        let Some(node) = self.root.find_mut(id) else {
            return 0;
        };
        let mut budget = MAX_SCENE_NODES;
        node.sanitize(0, &mut budget);
        MAX_SCENE_NODES - budget
    }

    /// Sanitize the whole tree, enforcing [`MAX_SCENE_NODES`] and
    /// [`MAX_TREE_DEPTH`]. Returns the number of nodes kept.
    pub fn sanitize(&mut self) -> usize {
        let mut budget = MAX_SCENE_NODES;
        self.root.sanitize(0, &mut budget);
        MAX_SCENE_NODES - budget
    }

    pub fn apply_patch(&mut self, patch: ScenePatch) -> bool {
        match patch {
            ScenePatch::ReplaceScene(scene) => {
                *self = scene;
                true
            }
            ScenePatch::SetTheme { mode } => {
                if self.theme != mode {
                    self.theme = mode;
                    true
                } else {
                    false
                }
            }
            ScenePatch::SetText { id, content } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Text { content: old, .. } = &mut node.kind {
                        if *old != content {
                            *old = content;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetVisible { id, visible } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if node.visible != visible {
                        node.visible = visible;
                        return true;
                    }
                }
                false
            }
            ScenePatch::SetTab { id, active } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Tabs { active: cur, items } = &mut node.kind {
                        if !items.is_empty() {
                            let clamped = active.min(items.len() - 1);
                            if *cur != clamped {
                                *cur = clamped;
                                return true;
                            }
                        }
                    }
                }
                false
            }
            ScenePatch::ReplaceNode { id, node } => {
                if let Some(target) = self.root.find_mut(&id) {
                    *target = node;
                    true
                } else {
                    false
                }
            }
            ScenePatch::UpdateStat {
                id,
                value,
                value_text,
                delta,
                tone,
                caption,
                push_sparkline,
                sparkline_max_len,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Stat(stat) = &mut node.kind {
                        if let Some(v) = value {
                            stat.value = v;
                        }
                        if let Some(vt) = value_text {
                            stat.value_text = vt;
                        }
                        if let Some(d) = delta {
                            stat.delta = d;
                        }
                        if let Some(t) = tone {
                            stat.tone = t;
                        }
                        if let Some(c) = caption {
                            stat.caption = c;
                        }
                        if let Some(sp) = push_sparkline {
                            stat.sparkline.push(sp);
                            let cap = sparkline_max_len.unwrap_or(64).max(4);
                            if stat.sparkline.len() > cap {
                                let excess = stat.sparkline.len() - cap;
                                stat.sparkline.drain(0..excess);
                            }
                        }
                        stat.update_seq = stat.update_seq.wrapping_add(1);
                        return true;
                    }
                }
                false
            }
            ScenePatch::AppendPlotPoint {
                id,
                series_id,
                point,
                max_points,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Plot(plot) = &mut node.kind {
                        let cap = max_points.unwrap_or(2000).max(8);
                        if let Some(s) = find_plot_series_mut(plot, &series_id) {
                            s.points.push(point);
                            if s.points.len() > cap {
                                let excess = s.points.len() - cap;
                                s.points.drain(0..excess);
                            }
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::UpsertCandle {
                id,
                series_id,
                candle,
                max_candles,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Plot(plot) = &mut node.kind {
                        let cap = max_candles.unwrap_or(500).max(8);
                        if let Some(s) = find_plot_series_mut(plot, &series_id) {
                            if let Some(last) = s.candles.last_mut() {
                                if (last.x - candle.x).abs() < 1e-6 {
                                    *last = candle;
                                    return true;
                                }
                            }
                            s.candles.push(candle);
                            if s.candles.len() > cap {
                                let excess = s.candles.len() - cap;
                                s.candles.drain(0..excess);
                            }
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::TogglePlotSeries { id, series_index } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Plot(plot) = &mut node.kind {
                        let target = if let Some(first_pane) = plot.panes.first_mut() {
                            first_pane.series.get_mut(series_index)
                        } else {
                            plot.series.get_mut(series_index)
                        };
                        if let Some(s) = target {
                            s.visible = !s.visible;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetSegmented { id, active } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Segmented {
                        active: cur,
                        options,
                    } = &mut node.kind
                    {
                        if !options.is_empty() {
                            let clamped = active.min(options.len() - 1);
                            if *cur != clamped {
                                *cur = clamped;
                                return true;
                            }
                        }
                    }
                }
                false
            }
            ScenePatch::ZoomPlot {
                id,
                delta_y,
                anchor_frac,
            } => {
                if !delta_y.is_finite() || !anchor_frac.is_finite() {
                    return false;
                }
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Plot(plot) = &mut node.kind {
                        let [f0, f1] = plot.view_range.unwrap_or([0.0, 1.0]);
                        let span = (f1 - f0).clamp(0.05, 1.0);
                        let zoom = (1.0 - (delta_y as f64) * 0.002).clamp(0.65, 1.45);
                        let new_span = (span * zoom).clamp(0.05, 1.0);
                        let anchor = anchor_frac.clamp(0.0, 1.0) as f64;
                        let center = f0 + span * anchor;
                        let nf0 = (center - new_span * anchor).clamp(0.0, 1.0 - new_span);
                        if new_span >= 0.995 {
                            plot.view_range = None;
                        } else {
                            plot.view_range = Some([nf0, nf0 + new_span]);
                        }
                        return true;
                    }
                }
                false
            }
            ScenePatch::PanPlot { id, delta_frac } => {
                if !delta_frac.is_finite() {
                    return false;
                }
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Plot(plot) = &mut node.kind {
                        if let Some([f0, f1]) = plot.view_range {
                            let span = f1 - f0;
                            let nf0 = (f0 + delta_frac as f64 * span).clamp(0.0, 1.0 - span);
                            plot.view_range = Some([nf0, nf0 + span]);
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::ResetPlotView { id } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Plot(plot) = &mut node.kind {
                        if plot.view_range.take().is_some() {
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetSwitch { id, checked } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Switch { checked: cur, .. } = &mut node.kind {
                        if *cur != checked {
                            *cur = checked;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetChecked { id, checked } => {
                if let Some(node) = self.root.find_mut(&id) {
                    match &mut node.kind {
                        NodeKind::Checkbox { checked: cur, .. }
                        | NodeKind::Radio { checked: cur, .. } => {
                            if *cur != checked {
                                *cur = checked;
                                return true;
                            }
                        }
                        _ => {}
                    }
                }
                false
            }
            ScenePatch::SetDisclosureOpen { id, open } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Disclosure { open: cur, .. } = &mut node.kind {
                        if *cur != open {
                            *cur = open;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetSelect { id, selected, open } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Select {
                        options,
                        selected: cur,
                        open: cur_open,
                        ..
                    } = &mut node.kind
                    {
                        let next = selected.min(options.len().saturating_sub(1));
                        let mut changed = false;
                        if *cur != next {
                            *cur = next;
                            changed = true;
                        }
                        if let Some(open) = open {
                            if *cur_open != open {
                                *cur_open = open;
                                changed = true;
                            }
                        }
                        if changed {
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetInput { id, value } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Input { value: cur, .. } = &mut node.kind {
                        if *cur != value {
                            *cur = value;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetFx { id, fx } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if node.fx != fx {
                        node.fx = fx;
                        return true;
                    }
                }
                false
            }
            ScenePatch::SetFxAmplitude { id, value } => {
                if let Some(node) = self.root.find_mut(&id) {
                    let clamped = value.clamp(0.0, 1.0);
                    let mut changed = false;
                    for spec in &mut node.fx {
                        if spec.kind == FxKind::VoiceOrb && (spec.amplitude - clamped).abs() > 1e-4
                        {
                            spec.amplitude = clamped;
                            changed = true;
                        }
                    }
                    return changed;
                }
                false
            }
            ScenePatch::FxTrigger { .. } => false,
            ScenePatch::SortTable { id, col_index } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Table(table) = &mut node.kind {
                        if col_index < table.columns.len() {
                            sort_table_rows(table, col_index);
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SelectTableRow { id, row_id } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Table(table) = &mut node.kind {
                        if table.selected_row != row_id {
                            table.selected_row = row_id;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::AppendFeedItem {
                id,
                item,
                max_items,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Feed(feed) = &mut node.kind {
                        let cap = max_items.unwrap_or(feed.max_items).max(1);
                        if feed.newest_first {
                            feed.items.insert(0, item);
                            if feed.items.len() > cap {
                                feed.items.truncate(cap);
                            }
                        } else {
                            feed.items.push(item);
                            if feed.items.len() > cap {
                                let excess = feed.items.len() - cap;
                                feed.items.drain(0..excess);
                            }
                        }
                        feed.update_seq = feed.update_seq.wrapping_add(1);
                        return true;
                    }
                }
                false
            }
            ScenePatch::SelectGraphNode { id, node_id } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Graph(graph) = &mut node.kind {
                        if graph.selected_node != node_id {
                            graph.selected_node = node_id;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetGraphNodeTone { id, node_id, tone } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Graph(graph) = &mut node.kind {
                        if let Some(gn) = graph.nodes.iter_mut().find(|n| n.id == node_id) {
                            if gn.tone != tone {
                                gn.tone = tone;
                                return true;
                            }
                        }
                    }
                }
                false
            }
            ScenePatch::SetGraphEdgeActive {
                id,
                from,
                to,
                active,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Graph(graph) = &mut node.kind {
                        let mut changed = false;
                        for edge in &mut graph.edges {
                            if edge.from == from && edge.to == to && edge.active != active {
                                edge.active = active;
                                changed = true;
                            }
                        }
                        return changed;
                    }
                }
                false
            }
            ScenePatch::SetCode {
                id,
                content,
                highlights,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::CodeText(code) = &mut node.kind {
                        code.content = content;
                        if let Some(hl) = highlights {
                            code.highlights = hl;
                        }
                        return true;
                    }
                }
                false
            }
            ScenePatch::SetTableRows {
                id,
                rows,
                selected_row,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Table(table) = &mut node.kind {
                        let mut changed = table.rows != rows;
                        if changed {
                            table.rows = rows;
                            // Preserve the user's sort selection: re-order the
                            // new rows by the current column/direction instead
                            // of resetting `sort_col`/`sort_dir`.
                            reapply_table_sort(table);
                        }
                        if let Some(sel) = selected_row {
                            if table.selected_row != sel {
                                table.selected_row = sel;
                                changed = true;
                            }
                        }
                        return changed;
                    }
                }
                false
            }
            ScenePatch::SetPlotData {
                id,
                title,
                subtitle,
                series,
                panes,
                thresholds,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Plot(plot) = &mut node.kind {
                        let old_shape = plot_shape(plot);
                        if let Some(t) = title {
                            plot.title = t;
                        }
                        if let Some(st) = subtitle {
                            plot.subtitle = st;
                        }
                        if let Some(s) = series {
                            plot.series = s;
                        }
                        if let Some(p) = panes {
                            plot.panes = p;
                        }
                        if let Some(th) = thresholds {
                            plot.thresholds = th;
                        }
                        // The node's bounds are untouched, so a compatible
                        // data swap keeps the user's zoom window. Only a
                        // structural change (series/pane count or candle vs
                        // point layout) clears it.
                        if old_shape != plot_shape(plot) {
                            plot.view_range = None;
                        }
                        return true;
                    }
                }
                false
            }
            ScenePatch::SetGraph {
                id,
                title,
                nodes,
                edges,
                selected_node,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Graph(graph) = &mut node.kind {
                        let mut changed = false;
                        if let Some(t) = title {
                            if graph.title != t {
                                graph.title = t;
                                changed = true;
                            }
                        }
                        if graph.nodes != nodes {
                            graph.nodes = nodes;
                            changed = true;
                        }
                        if graph.edges != edges {
                            graph.edges = edges;
                            changed = true;
                        }
                        if let Some(sel) = selected_node {
                            if graph.selected_node != sel {
                                graph.selected_node = sel;
                                changed = true;
                            }
                        }
                        return changed;
                    }
                }
                false
            }
            ScenePatch::SetListItems { id, items } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::ListView(data) = &mut node.kind {
                        if data.items != items {
                            data.items = items;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetRichText { id, spans } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::RichText(data) = &mut node.kind {
                        if data.spans != spans {
                            data.spans = spans;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetIcon { id, name, color } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Icon {
                        name: old_name,
                        color: old_color,
                        ..
                    } = &mut node.kind
                    {
                        let mut changed = *old_name != name;
                        *old_name = name;
                        if color.is_some() && *old_color != color {
                            *old_color = color;
                            changed = true;
                        }
                        return changed;
                    }
                }
                false
            }
            ScenePatch::SetImage { id, src } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Image { src: old, .. } = &mut node.kind {
                        if *old != src {
                            *old = src;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetSlider { id, value } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Slider(data) = &mut node.kind {
                        let v = value.clamp(data.min.min(data.max), data.min.max(data.max));
                        if (data.value - v).abs() > 1e-6 {
                            data.value = v;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetTextArea { id, value } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::TextArea(data) = &mut node.kind {
                        if data.value != value {
                            data.value = value;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetRangeSlider { id, low, high } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::RangeSlider(data) = &mut node.kind {
                        let probe = RangeSliderData {
                            low,
                            high,
                            ..data.clone()
                        };
                        let (lo, hi) = probe.clamped();
                        if (data.low - lo).abs() > 1e-6 || (data.high - hi).abs() > 1e-6 {
                            data.low = lo;
                            data.high = hi;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetProgress {
                id,
                value,
                indeterminate,
            } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Progress(data) = &mut node.kind {
                        let v = value.clamp(0.0, 1.0);
                        let mut changed = false;
                        if (data.value - v).abs() > 1e-6 {
                            data.value = v;
                            changed = true;
                        }
                        if let Some(ind) = indeterminate {
                            if data.indeterminate != ind {
                                data.indeterminate = ind;
                                changed = true;
                            }
                        }
                        if changed {
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetDraggable { id, offset } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::Draggable { offset: old, .. } = &mut node.kind {
                        if *old != offset {
                            *old = offset;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetNavProgress { id, progress } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::NavStack { progress: old, .. } = &mut node.kind {
                        let p = progress.clamp(0.0, 1.0);
                        if (*old - p).abs() > 1e-4 {
                            *old = p;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::NavPush { id, route } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::NavStack {
                        routes,
                        active,
                        progress,
                        ..
                    } = &mut node.kind
                    {
                        routes.truncate((*active).saturating_add(1));
                        routes.push(route);
                        *active = routes.len().saturating_sub(1);
                        *progress = 0.0;
                        return true;
                    }
                }
                false
            }
            ScenePatch::NavPop { id } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::NavStack {
                        routes,
                        active,
                        progress,
                        ..
                    } = &mut node.kind
                    {
                        if *active > 0 && !routes.is_empty() {
                            routes.remove(*active);
                            *active = active.saturating_sub(1);
                            *progress = 0.0;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::NavReplace { id, route } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::NavStack { routes, active, .. } = &mut node.kind {
                        if let Some(slot) = routes.get_mut(*active) {
                            let mut route = route;
                            route.id = slot.id.clone();
                            *slot = route;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::NavPopToRoot { id } => {
                if let Some(node) = self.root.find_mut(&id) {
                    if let NodeKind::NavStack {
                        routes,
                        active,
                        progress,
                        ..
                    } = &mut node.kind
                    {
                        if *active > 0 {
                            routes.truncate(1);
                            *active = 0;
                            *progress = 0.0;
                            return true;
                        }
                    }
                }
                false
            }
            ScenePatch::SetChildren { id, children } => {
                if let Some(node) = self.root.find_mut(&id) {
                    match &mut node.kind {
                        NodeKind::Container {
                            children: current, ..
                        }
                        | NodeKind::Grid {
                            children: current, ..
                        } => {
                            if *current != children {
                                *current = children;
                                return true;
                            }
                        }
                        _ => {}
                    }
                }
                false
            }
        }
    }
}

/// Structural fingerprint used by [`ScenePatch::SetPlotData`] to decide whether
/// the existing zoom window is still valid (`PlotSeriesKind`, series count,
/// pane count, and whether each series carries points or candles).
fn plot_shape(plot: &PlotData) -> (usize, usize, Vec<(PlotSeriesKind, bool, bool)>) {
    fn push(out: &mut Vec<(PlotSeriesKind, bool, bool)>, series: &[PlotSeries]) {
        for s in series {
            out.push((s.kind, !s.points.is_empty(), !s.candles.is_empty()));
        }
    }
    let mut out = Vec::new();
    push(&mut out, &plot.series);
    for pane in &plot.panes {
        push(&mut out, &pane.series);
    }
    (out.len(), plot.panes.len(), out)
}

fn find_plot_series_mut<'a>(
    plot: &'a mut PlotData,
    series_id: &str,
) -> Option<&'a mut crate::components::plot::PlotSeries> {
    if let Some(s) = plot.series.iter_mut().find(|s| s.id == series_id) {
        return Some(s);
    }
    for pane in &mut plot.panes {
        if let Some(s) = pane.series.iter_mut().find(|s| s.id == series_id) {
            return Some(s);
        }
    }
    None
}

/// Partial state mutations dispatched from background threads / JS runtime without rebuilding unchanged trees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ScenePatch {
    ReplaceScene(Scene),
    SetTheme {
        mode: ThemeMode,
    },
    SetText {
        id: String,
        content: String,
    },
    SetVisible {
        id: String,
        visible: bool,
    },
    SetTab {
        id: String,
        active: usize,
    },
    SetSegmented {
        id: String,
        active: usize,
    },
    SetSwitch {
        id: String,
        checked: bool,
    },
    /// Set a `Checkbox`/`Radio` checked state.
    SetChecked {
        id: String,
        checked: bool,
    },
    /// Expand/collapse a `Disclosure` section.
    SetDisclosureOpen {
        id: String,
        open: bool,
    },
    /// Select one `Select` option (and optionally close the menu).
    SetSelect {
        id: String,
        selected: usize,
        #[serde(default)]
        open: Option<bool>,
    },
    SetInput {
        id: String,
        value: String,
    },
    /// Move both handles of a `RangeSlider` (clamped and ordered by the engine).
    SetRangeSlider {
        id: String,
        low: f32,
        high: f32,
    },
    /// Set a `Progress` fraction `0.0..=1.0` (and optionally clear `indeterminate`).
    SetProgress {
        id: String,
        value: f32,
        #[serde(default)]
        indeterminate: Option<bool>,
    },
    /// Attach/replace a node's opt-in effect list (`sofuu.fx`).
    SetFx {
        id: String,
        #[serde(default)]
        fx: Vec<FxSpec>,
    },
    /// Update a `voice_orb` amplitude without rebuilding the scene.
    SetFxAmplitude {
        id: String,
        value: f32,
    },
    /// Fire an impulse effect (`confetti`, `spark_burst`, `shake`) at a target/origin.
    FxTrigger {
        #[serde(default)]
        target: Option<String>,
        kind: FxKind,
        #[serde(default)]
        count: Option<usize>,
        #[serde(default)]
        x: Option<f32>,
        #[serde(default)]
        y: Option<f32>,
        #[serde(default)]
        seed: Option<u32>,
    },
    SortTable {
        id: String,
        col_index: usize,
    },
    SelectTableRow {
        id: String,
        row_id: Option<String>,
    },
    AppendFeedItem {
        id: String,
        item: FeedItem,
        #[serde(default)]
        max_items: Option<usize>,
    },
    SelectGraphNode {
        id: String,
        node_id: Option<String>,
    },
    SetGraphNodeTone {
        id: String,
        node_id: String,
        tone: Tone,
    },
    SetGraphEdgeActive {
        id: String,
        from: String,
        to: String,
        active: bool,
    },
    SetCode {
        id: String,
        content: String,
        #[serde(default)]
        highlights: Option<Vec<CodeHighlight>>,
    },
    ReplaceNode {
        id: String,
        node: Node,
    },
    /// Replace a table's rows while preserving `sort_col`/`sort_dir` and the
    /// engine's kinetic scroll state. `selected_row` omitted = keep selection.
    SetTableRows {
        id: String,
        rows: Vec<TableRow>,
        #[serde(default)]
        selected_row: Option<Option<String>>,
    },
    /// Swap a plot's data while keeping the outer node bounds and (when the
    /// series/pane shape is compatible) the user's zoom window.
    SetPlotData {
        id: String,
        #[serde(default)]
        title: Option<Option<String>>,
        #[serde(default)]
        subtitle: Option<Option<String>>,
        #[serde(default)]
        series: Option<Vec<PlotSeries>>,
        #[serde(default)]
        panes: Option<Vec<PlotPane>>,
        #[serde(default)]
        thresholds: Option<Vec<PlotThreshold>>,
    },
    /// Replace a graph's nodes/edges while preserving its style and bounds.
    SetGraph {
        id: String,
        #[serde(default)]
        title: Option<Option<String>>,
        nodes: Vec<GraphNode>,
        edges: Vec<GraphEdge>,
        #[serde(default)]
        selected_node: Option<Option<String>>,
    },
    /// Replace the children of a container or grid, keeping its id, gap,
    /// alignment, fold width, padding and style untouched.
    SetChildren {
        id: String,
        children: Vec<Node>,
    },
    UpdateStat {
        id: String,
        #[serde(default)]
        value: Option<f64>,
        #[serde(default)]
        value_text: Option<Option<String>>,
        #[serde(default)]
        delta: Option<Option<String>>,
        #[serde(default)]
        tone: Option<Tone>,
        #[serde(default)]
        caption: Option<Option<String>>,
        #[serde(default)]
        push_sparkline: Option<f32>,
        #[serde(default)]
        sparkline_max_len: Option<usize>,
    },
    AppendPlotPoint {
        id: String,
        series_id: String,
        point: PlotPoint,
        #[serde(default)]
        max_points: Option<usize>,
    },
    UpsertCandle {
        id: String,
        series_id: String,
        candle: CandlePoint,
        #[serde(default)]
        max_candles: Option<usize>,
    },
    TogglePlotSeries {
        id: String,
        series_index: usize,
    },
    ZoomPlot {
        id: String,
        delta_y: f32,
        anchor_frac: f32,
    },
    PanPlot {
        id: String,
        delta_frac: f32,
    },
    ResetPlotView {
        id: String,
    },
    // ── Wave 1 app surfaces ──
    SetListItems {
        id: String,
        items: Vec<ListItem>,
    },
    SetRichText {
        id: String,
        spans: Vec<TextSpan>,
    },
    SetIcon {
        id: String,
        name: String,
        #[serde(default)]
        color: Option<u32>,
    },
    SetImage {
        id: String,
        src: String,
    },
    SetSlider {
        id: String,
        value: f32,
    },
    SetTextArea {
        id: String,
        value: String,
    },
    SetDraggable {
        id: String,
        offset: [f32; 2],
    },
    SetNavProgress {
        id: String,
        progress: f32,
    },
    NavPush {
        id: String,
        route: NavRoute,
    },
    NavPop {
        id: String,
    },
    NavReplace {
        id: String,
        route: NavRoute,
    },
    NavPopToRoot {
        id: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_node_json_deserializes_with_defaults() {
        let json = r#"{
            "title": "Boot",
            "theme": "light",
            "root": {
                "id": "root",
                "kind": {
                    "type": "container",
                    "axis": "column",
                    "align": "stretch",
                    "gap": 10.0,
                    "fold_width": null,
                    "scrollable": false,
                    "style": null,
                    "children": [
                        {
                            "id": "lbl",
                            "kind": {
                                "type": "text",
                                "content": "Hello",
                                "size": 14.0,
                                "color": null,
                                "mono": false,
                                "wrap": false
                            }
                        }
                    ]
                }
            }
        }"#;
        let scene: Scene = serde_json::from_str(json).expect("deserialize minimal scene");
        assert_eq!(scene.root.priority, 100);
        assert!(scene.root.visible);
        assert_eq!(scene.root.width, SizeSpec::Auto);
    }

    #[test]
    fn input_and_textarea_keyboard_hints_are_backward_compatible() {
        let legacy: Node = serde_json::from_str(
            r#"{"id":"mail","kind":{"type":"input","value":"a@b.c","placeholder":"Email","tone":"neutral"}}"#,
        )
        .expect("legacy input without keyboard");
        match legacy.kind {
            NodeKind::Input { keyboard, .. } => assert_eq!(keyboard, KeyboardHint::Text),
            other => panic!("unexpected kind {other:?}"),
        }

        let typed: Node = serde_json::from_str(
            r#"{"id":"mail","kind":{"type":"input","value":"","placeholder":"Email","tone":"neutral","keyboard":"email"}}"#,
        )
        .expect("input with keyboard hint");
        match typed.kind {
            NodeKind::Input { keyboard, .. } => assert_eq!(keyboard, KeyboardHint::Email),
            other => panic!("unexpected kind {other:?}"),
        }

        let area: TextAreaData =
            serde_json::from_str(r#"{"value":"","placeholder":"Note","rows":2,"tone":"neutral"}"#)
                .expect("legacy textarea");
        assert_eq!(area.keyboard, KeyboardHint::Text);
    }

    fn container(children: Vec<Node>) -> Node {
        Node::new(
            "root",
            NodeKind::Container {
                axis: Axis::Column,
                align: Align::Stretch,
                gap: 8.0,
                fold_width: None,
                scrollable: false,
                interactive: false,
                style: None,
                children,
            },
        )
    }

    fn row_text(id: &str, text: &str) -> TableRow {
        TableRow::new(id, vec![crate::components::table::TableCell::new(text)])
    }

    #[test]
    fn incremental_table_rows_reapply_existing_sort_without_resetting_it() {
        use crate::components::table::{TableColumn, TableSortDir};

        let table = Node::new(
            "tbl",
            NodeKind::Table(TableData {
                columns: vec![TableColumn::new("n", "N")],
                rows: vec![row_text("a", "2"), row_text("b", "10")],
                sort_col: Some(0),
                sort_dir: TableSortDir::Desc,
                ..TableData::default()
            }),
        );
        let mut scene = Scene::new("T", ThemeMode::Light, container(vec![table]));

        let patch: ScenePatch = serde_json::from_str(
            r#"{"op":"set_table_rows","id":"tbl","rows":[{"id":"c","cells":[{"text":"5"}]},{"id":"d","cells":[{"text":"1"}]},{"id":"e","cells":[{"text":"9"}]}]}"#,
        )
        .expect("set_table_rows json");
        assert!(scene.apply_patch(patch));

        let NodeKind::Table(table) = &scene.root.find_mut("tbl").unwrap().kind else {
            panic!("table missing");
        };
        assert_eq!(table.sort_col, Some(0));
        assert_eq!(table.sort_dir, TableSortDir::Desc);
        let values: Vec<&str> = table
            .rows
            .iter()
            .map(|r| r.cells[0].text.as_str())
            .collect();
        assert_eq!(values, vec!["9", "5", "1"]);

        // Selected-row is only touched when the patch asks for it.
        assert_eq!(table.selected_row, None);
        let select: ScenePatch = serde_json::from_str(
            r#"{"op":"set_table_rows","id":"tbl","rows":[],"selected_row":"d"}"#,
        )
        .expect("selected_row json");
        assert!(scene.apply_patch(select));
        let NodeKind::Table(table) = &scene.root.find_mut("tbl").unwrap().kind else {
            panic!("table missing");
        };
        assert_eq!(table.selected_row.as_deref(), Some("d"));
    }

    fn line_series(id: &str) -> PlotSeries {
        PlotSeries {
            id: id.to_string(),
            name: id.to_string(),
            kind: PlotSeriesKind::Line,
            color: None,
            secondary_color: None,
            visible: true,
            dashed: false,
            stroke_width: None,
            points: vec![PlotPoint {
                x: 0.0,
                y: 1.0,
                y2: None,
                label: None,
            }],
            candles: Vec::new(),
        }
    }

    #[test]
    fn incremental_plot_data_keeps_compatible_zoom_and_resets_on_shape_change() {
        let plot = Node::new(
            "p1",
            NodeKind::Plot(PlotData {
                series: vec![line_series("price")],
                view_range: Some([0.2, 0.8]),
                ..PlotData::default()
            }),
        );
        let mut scene = Scene::new("T", ThemeMode::Light, container(vec![plot]));

        let compatible: ScenePatch = serde_json::from_str(
            r#"{"op":"set_plot_data","id":"p1","title":"Updated","series":[{"id":"price","name":"Price","kind":"line","points":[{"x":0,"y":2}]}]}"#,
        )
        .expect("set_plot_data json");
        assert!(scene.apply_patch(compatible));
        let NodeKind::Plot(plot) = &scene.root.find_mut("p1").unwrap().kind else {
            panic!("plot missing");
        };
        assert_eq!(plot.title.as_deref(), Some("Updated"));
        assert_eq!(plot.view_range, Some([0.2, 0.8]));

        let incompatible: ScenePatch = serde_json::from_str(
            r#"{"op":"set_plot_data","id":"p1","series":[{"id":"price","name":"Price","kind":"line","points":[{"x":0,"y":2}]},{"id":"vol","name":"Volume","kind":"histogram","points":[{"x":0,"y":3}]}]}"#,
        )
        .expect("set_plot_data shape json");
        assert!(scene.apply_patch(incompatible));
        let NodeKind::Plot(plot) = &scene.root.find_mut("p1").unwrap().kind else {
            panic!("plot missing");
        };
        assert_eq!(plot.view_range, None);
        assert_eq!(plot.series.len(), 2);
    }

    #[test]
    fn incremental_set_children_preserves_grid_geometry() {
        let grid = Node::new(
            "g",
            NodeKind::Grid {
                columns: 3,
                min_col_width: 150.0,
                gap: 7.0,
                style: None,
                children: vec![Node::new("old", NodeKind::Spacer)],
            },
        )
        .with_size(SizeSpec::Fill(1.0), SizeSpec::Px(220.0));
        let mut scene = Scene::new("T", ThemeMode::Light, container(vec![grid]));

        let patch: ScenePatch = serde_json::from_str(
            r#"{"op":"set_children","id":"g","children":[{"id":"n1","kind":{"type":"spacer"}}]}"#,
        )
        .expect("set_children json");
        assert!(scene.apply_patch(patch));
        let NodeKind::Grid {
            gap,
            columns,
            min_col_width,
            children,
            ..
        } = &scene.root.find_mut("g").unwrap().kind
        else {
            panic!("grid missing");
        };
        assert_eq!(*gap, 7.0);
        assert_eq!(*columns, 3);
        assert_eq!(*min_col_width, 150.0);
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].id, "n1");
    }

    #[test]
    fn incremental_graph_swap_keeps_style_and_title_control() {
        let graph = Node::new(
            "dag",
            NodeKind::Graph(GraphData {
                title: Some("Old".into()),
                nodes: vec![GraphNode::new("a", "A")],
                edges: Vec::new(),
                ..GraphData::default()
            }),
        );
        let mut scene = Scene::new("T", ThemeMode::Light, container(vec![graph]));
        let patch: ScenePatch = serde_json::from_str(
            r#"{"op":"set_graph","id":"dag","title":null,"nodes":[{"id":"b","label":"B"}],"edges":[{"from":"b","to":"a"}]}"#,
        )
        .expect("set_graph json");
        assert!(scene.apply_patch(patch));
        let NodeKind::Graph(graph) = &scene.root.find_mut("dag").unwrap().kind else {
            panic!("graph missing");
        };
        // `title: null` deserializes to "leave unchanged" under Option<Option<_>>.
        assert_eq!(graph.title.as_deref(), Some("Old"));
        assert_eq!(graph.nodes.len(), 1);
        assert_eq!(graph.nodes[0].id, "b");
        assert_eq!(graph.edges.len(), 1);
    }
    #[test]
    fn sanitize_clamps_nan_geometry_and_hostile_sizes() {
        let mut node = Node::new(
            "bad",
            NodeKind::Text {
                content: "x".repeat(MAX_TEXT_BYTES + 100),
                size: f32::NAN,
                color: None,
                mono: false,
                wrap: true,
                weight: 60_000,
                family: None,
            },
        );
        node.min_width = f32::INFINITY;
        node.padding.top = f32::NAN;
        node.width = SizeSpec::Px(f32::NAN);
        node.layout.aspect_ratio = Some(f32::NEG_INFINITY);
        let mut scene = Scene::new("sanitize", ThemeMode::Light, node);
        let kept = scene.sanitize();
        assert_eq!(kept, 1);
        assert!(scene.root.min_width.is_finite());
        assert_eq!(scene.root.padding.top, 0.0);
        assert!(matches!(scene.root.width, SizeSpec::Px(v) if v == 0.0));
        assert!(scene.root.layout.aspect_ratio.unwrap().is_finite());
        let NodeKind::Text {
            content,
            size,
            weight,
            ..
        } = &scene.root.kind
        else {
            panic!("text");
        };
        assert!(content.len() <= MAX_TEXT_BYTES);
        assert!(size.is_finite());
        assert!(*weight <= 950);
    }

    #[test]
    fn sanitize_enforces_node_and_depth_budgets() {
        // A deep chain stops at MAX_TREE_DEPTH.
        let mut leaf = Node::new("leaf", NodeKind::Spacer);
        for i in 0..(MAX_TREE_DEPTH * 3) {
            leaf = Node::new(
                format!("n{i}"),
                NodeKind::Container {
                    axis: Axis::Column,
                    align: Align::Stretch,
                    gap: 0.0,
                    fold_width: None,
                    scrollable: false,
                    interactive: false,
                    style: None,
                    children: vec![leaf],
                },
            );
        }
        let mut deep = Scene::new("deep", ThemeMode::Light, leaf);
        deep.sanitize();
        fn depth(node: &Node) -> usize {
            match &node.kind {
                NodeKind::Container { children, .. } => {
                    1 + children.first().map(depth).unwrap_or(0)
                }
                _ => 1,
            }
        }
        assert!(depth(&deep.root) <= MAX_TREE_DEPTH + 1);

        // A wide tree is truncated to the node budget.
        let children: Vec<Node> = (0..20_000)
            .map(|i| Node::new(format!("c{i}"), NodeKind::Spacer))
            .collect();
        let mut wide = Scene::new(
            "wide",
            ThemeMode::Light,
            Node::new(
                "root",
                NodeKind::Container {
                    axis: Axis::Column,
                    align: Align::Stretch,
                    gap: 0.0,
                    fold_width: None,
                    scrollable: false,
                    interactive: false,
                    style: None,
                    children,
                },
            ),
        );
        let kept = wide.sanitize();
        assert!(kept <= MAX_SCENE_NODES);
    }

    #[test]
    fn nan_plot_zoom_patch_is_finite_and_does_not_panic() {
        let mut scene = Scene::new(
            "plot",
            ThemeMode::Dark,
            container(vec![Node::new("p", NodeKind::Plot(PlotData::default()))]),
        );
        assert!(!scene.apply_patch(ScenePatch::ZoomPlot {
            id: "p".into(),
            delta_y: f32::NAN,
            anchor_frac: f32::NAN,
        }));
        assert!(!scene.apply_patch(ScenePatch::PanPlot {
            id: "p".into(),
            delta_frac: f32::NAN,
        }));
    }
}
