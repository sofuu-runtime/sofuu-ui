//! Catalog registry: one entry per shipped component and effect.
//!
//! This module is the **source of truth for what Release 1 contains**. The
//! dispatch in [`crate::kit::widgets::build`] and the [`crate::fx::FxKind`]
//! enum must match these tables exactly; tests fail if either drifts.
//!
//! Each entry records the three things that keep the library from reading as
//! generated UI:
//!
//! * `family` — the structural group it belongs to.
//! * `signature` — the one behavioural trait that belongs to this component
//!   and no other. If a trait could describe five components, it is not a
//!   signature.
//! * `brief` — the art-direction rule that decides the pixels.
//!
//! Metadata is deliberately Rust-only: the JS layer authors props, it does not
//! own the catalog.

#[cfg(test)]
use crate::fx::FxKind;

/// Structural family for a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Typography,
    Layout,
    Display,
    Forms,
    Navigation,
    Overlays,
    Feedback,
    Assistant,
}

impl Family {
    pub const ALL: [Family; 8] = [
        Family::Typography,
        Family::Layout,
        Family::Display,
        Family::Forms,
        Family::Navigation,
        Family::Overlays,
        Family::Feedback,
        Family::Assistant,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Family::Typography => "typography",
            Family::Layout => "layout",
            Family::Display => "display",
            Family::Forms => "forms",
            Family::Navigation => "navigation",
            Family::Overlays => "overlays",
            Family::Feedback => "feedback",
            Family::Assistant => "assistant",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Family::Typography => "Typography",
            Family::Layout => "Layout",
            Family::Display => "Display",
            Family::Forms => "Forms",
            Family::Navigation => "Navigation",
            Family::Overlays => "Overlays",
            Family::Feedback => "Feedback",
            Family::Assistant => "Assistant",
        }
    }
}

/// Craft gate an item must clear before it may ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gate {
    /// Release 1: neutral tokens, desktop + phone, 10-state interaction matrix.
    R1,
    /// `kit-r2-ai-desktop`: enabled only by that feature.
    R2,
}

/// One shipped component (`sofuu.uiKit.<Name>`).
#[derive(Clone, Copy, Debug)]
pub struct ComponentMeta {
    /// Wire name used by `uiKit.<Name>` and [`crate::kit::build`].
    pub name: &'static str,
    pub family: Family,
    /// The one trait this component owns.
    pub signature: &'static str,
    /// The rule that decides the pixels.
    pub brief: &'static str,
    pub gate: Gate,
}

/// Where an effect executes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Backend {
    /// CPU spring/timeline that rewrites opacity/translation/scale.
    Motion,
    /// GPU effect quad (`EFFECT_*` shader branch).
    Shader,
    /// GPU particle instances.
    Particle,
    /// GPU Kawase blur region.
    Backdrop,
    /// CPU text rewrite (roll, reveal, scramble).
    Text,
}

/// One shipped effect (`sofuu.fx.<name>`).
#[derive(Clone, Copy, Debug)]
pub struct EffectMeta {
    /// Wire name: the `snake_case` serde name on [`FxKind`].
    pub name: &'static str,
    pub signature: &'static str,
    pub brief: &'static str,
    pub backend: Backend,
    pub ambient: bool,
    pub gate: Gate,
}

macro_rules! component {
    ($name:literal, $family:ident, $signature:literal, $brief:literal) => {
        ComponentMeta {
            name: $name,
            family: Family::$family,
            signature: $signature,
            brief: $brief,
            gate: Gate::R1,
        }
    };
}

macro_rules! component_r2 {
    ($name:literal, $family:ident, $signature:literal, $brief:literal) => {
        ComponentMeta {
            name: $name,
            family: Family::$family,
            signature: $signature,
            brief: $brief,
            gate: Gate::R2,
        }
    };
}

macro_rules! effect {
    ($name:literal, $signature:literal, $brief:literal, $backend:ident, $ambient:literal) => {
        EffectMeta {
            name: $name,
            signature: $signature,
            brief: $brief,
            backend: Backend::$backend,
            ambient: $ambient,
            gate: Gate::R1,
        }
    };
}

pub const COMPONENTS: &[ComponentMeta] = &[
    // ── Typography ──────────────────────────────────────────────────────────
    component!(
        "heading",
        Typography,
        "three-tier masthead: overline, display title, subtitle",
        "The action sits on the title baseline; the rule appears only when asked."
    ),
    component!(
        "section",
        Typography,
        "title and subtitle above an unboxed body",
        "Separation comes from spacing, never card chrome."
    ),
    component!(
        "label",
        Typography,
        "form label with required mark and right-hand hint",
        "The hint column never pushes the control."
    ),
    component!(
        "caption",
        Typography,
        "muted one-line metadata with an optional glyph",
        "Set in body text; never uppercase, never letter-spaced."
    ),
    component!(
        "code_text",
        Typography,
        "inline mono chip on surface-1",
        "4px radius; padding is optical, not uniform."
    ),
    component!(
        "kbd",
        Typography,
        "mono keycap with a 2px bottom weight",
        "Weight is bottom-only so it reads as a physical key."
    ),
    component!(
        "blockquote",
        Typography,
        "2px ink rail, quote body, attribution",
        "Ink rail, not a colored bar."
    ),
    component!(
        "callout",
        Typography,
        "tone wash, left rail, glyph, title and body",
        "Wash stays at 20% so the rail carries the signal."
    ),
    // ── Layout ──────────────────────────────────────────────────────────────
    component!(
        "page",
        Layout,
        "max-measure scroll column with a page gutter",
        "The measure stops at 76ch even when the window keeps growing."
    ),
    component!(
        "cluster",
        Layout,
        "wrapping grid of chips, actions or facts",
        "Wrap is the layout; items are never truncated to fit."
    ),
    component!(
        "split_pane",
        Layout,
        "two panes divided by a 1px seam",
        "A seam, not a shadow, marks the split."
    ),
    component!(
        "sticky_header",
        Layout,
        "fixed app bar over a scrolling body",
        "The bar keeps its border while the body moves beneath it."
    ),
    // ── Display ─────────────────────────────────────────────────────────────
    component!(
        "stat_row",
        Display,
        "label left, value and signed delta on one baseline",
        "No card: the number itself is the object."
    ),
    component!(
        "delta",
        Display,
        "signed change pill with arrow and tone",
        "Arrow and sign both encode direction; color is the third cue."
    ),
    component!(
        "key_value",
        Display,
        "key and value joined by a dotted leader",
        "The leader is the signature; it survives dark mode."
    ),
    component!(
        "description_list",
        Display,
        "stacked key/value rows with hairline dividers",
        "Dividers inset to the text column, not the panel edge."
    ),
    component!(
        "empty_state",
        Display,
        "52px glyph plate, title, body, one action",
        "One action only; a second would turn it into a decision."
    ),
    component!(
        "error_state",
        Display,
        "danger-toned empty state with a retry action",
        "Retry is the only primary; details stay secondary."
    ),
    component!(
        "loading_state",
        Display,
        "indeterminate spinner beside a label",
        "No skeleton duplicate; a surface picks one loading language."
    ),
    component!(
        "presence",
        Display,
        "status LED plus label, no avatar dependency",
        "Works inside a table cell without a portrait."
    ),
    component!(
        "meter",
        Display,
        "segmented level bar with an optional caption",
        "Segments read as quantity without a legend."
    ),
    component!(
        "rating",
        Display,
        "star row, ink fill against a muted track",
        "Half-stars snap; no hover explosion."
    ),
    component!(
        "avatar_group",
        Display,
        "row of plates plus an overflow count, no overlap",
        "No stacked fan: every identity stays countable."
    ),
    component!(
        "timeline",
        Display,
        "vertical rail, tone dot, title, mono meta",
        "The rail is continuous; dots interrupt it rather than sit beside it."
    ),
    // ── Forms ───────────────────────────────────────────────────────────────
    component!(
        "field",
        Forms,
        "label, control, description and error rail",
        "The error replaces the description instead of stacking under it."
    ),
    component!(
        "form_actions",
        Forms,
        "submit first, secondary after, right-aligned",
        "A destructive action is separated by a gap, not by color alone."
    ),
    component!(
        "search_field",
        Forms,
        "leading glyph, mono shortcut keycap, clearable input",
        "The shortcut is a keycap, never placeholder text."
    ),
    component!(
        "number_field",
        Forms,
        "stepper plates around a mono value cell",
        "The value cell stays editable; the plates stay control-height."
    ),
    component!(
        "password_field",
        Forms,
        "locked input with a reveal affordance",
        "Reveal is an icon button, never a checkbox."
    ),
    component!(
        "otp_field",
        Forms,
        "fixed-width digit cells with a mono face",
        "Cells stay square on phone and desktop."
    ),
    component!(
        "checkbox_group",
        Forms,
        "vertical checks with per-row change handles",
        "The group is unboxed; the rows are the rhythm."
    ),
    component!(
        "radio_group",
        Forms,
        "vertical single-select with a drawn inner dot",
        "Selection is a filled disc, not a thicker border."
    ),
    component!(
        "switch_row",
        Forms,
        "label and description with a row-wide switch target",
        "The row is the target; the switch is only the state."
    ),
    component!(
        "slider_row",
        Forms,
        "label, live value, slider",
        "The value updates in mono so digits never reflow the row."
    ),
    component!(
        "validation_summary",
        Forms,
        "danger panel listing every failed rule",
        "Each rule links to its field; no toast duplicate."
    ),
    component!(
        "file_drop",
        Forms,
        "upload target with corner brackets and a size hint",
        "Brackets frame the drop zone instead of a dashed border."
    ),
    // ── Navigation ──────────────────────────────────────────────────────────
    component!(
        "sidebar",
        Navigation,
        "vertical spine, mono section header, active rail",
        "Active state is a left rail plus ink text, never a pill."
    ),
    component!(
        "breadcrumb",
        Navigation,
        "path with mono separators and an ink current page",
        "The current page is not a link."
    ),
    component!(
        "pagination",
        Navigation,
        "prev, page plates, ellipsis, next",
        "The current plate is ink; neighbours are hairlines."
    ),
    component!(
        "steps",
        Navigation,
        "numbered spine with connectors",
        "Completed steps keep their number; they do not become checks."
    ),
    component!(
        "toolbar",
        Navigation,
        "grouped icon actions separated by vertical hairlines",
        "Labels appear only when the group has room."
    ),
    component!(
        "bottom_nav",
        Navigation,
        "phone tab bar with a 2px active cap and mono labels",
        "The cap sits on the top edge; no floating pill."
    ),
    component!(
        "menu",
        Navigation,
        "vertical actions with a mono shortcut column",
        "The shortcut column is right-aligned and dimmed."
    ),
    component!(
        "tree",
        Navigation,
        "indented disclosure list with mono leaf counts",
        "Indent is 16px per level; guides are hairlines."
    ),
    component!(
        "footer",
        Navigation,
        "hairline top, muted links, mono build stamp",
        "The build stamp is the only mono element."
    ),
    // ── Overlays ────────────────────────────────────────────────────────────
    component!(
        "dialog",
        Overlays,
        "scrim and centered plate with a mono kicker and action row",
        "Plate radius is 12px; actions are right-aligned."
    ),
    component!(
        "confirm_dialog",
        Overlays,
        "compact plate with one destructive action emphasized",
        "Destructive is outlined, not filled red."
    ),
    component!(
        "sheet",
        Overlays,
        "bottom plate with a grabber and scrollable body",
        "The grabber is a 36px hairline, not a pill handle."
    ),
    component!(
        "drawer",
        Overlays,
        "side plate with a header and a vertical item spine",
        "Width caps at 320; the body scrolls independently."
    ),
    component!(
        "popover",
        Overlays,
        "small anchored plate with a 2px ink cap",
        "The cap marks the anchor edge."
    ),
    component!(
        "tooltip",
        Overlays,
        "ink plate, 12px mono, 4px radius",
        "Inverted ink, not a shadowed white card."
    ),
    component!(
        "toast",
        Overlays,
        "320px plate with a tone rail and one action",
        "One action; the rail carries the tone."
    ),
    component!(
        "banner",
        Overlays,
        "full-width tone bar with dismiss and action",
        "It sits inline in the flow, not floating above it."
    ),
    component!(
        "command_palette",
        Overlays,
        "search plate over a grouped result list with mono keys",
        "Group headers are mono; keys are right-aligned."
    ),
    component!(
        "context_menu",
        Overlays,
        "floating menu with separators and a danger slot",
        "The danger slot is last and separated by a rule."
    ),
    // ── Feedback ────────────────────────────────────────────────────────────
    component!(
        "alert",
        Feedback,
        "tone panel with a 2px left rail, glyph, copy and actions",
        "The rail is 2px and the wash stays under 20%."
    ),
    component!(
        "skeleton",
        Feedback,
        "shimmer bars and an optional avatar disc",
        "Bars mirror the real text rhythm, not a uniform grid."
    ),
    component!(
        "badge",
        Feedback,
        "capsule count with a mono face and tone wash",
        "The count never wraps; 99+ is the overflow."
    ),
    component!(
        "status_bar",
        Feedback,
        "LED, label, mono telemetry, action",
        "Telemetry is right-aligned and truncates first."
    ),
    component!(
        "progress_line",
        Feedback,
        "label row, linear meter, mono fraction",
        "The fraction shares the label baseline."
    ),
    component!(
        "toast_stack",
        Feedback,
        "up to three plates, newest first, each with a tone rail",
        "Older plates recede by opacity, not by offset."
    ),
    component!(
        "checklist",
        Feedback,
        "drawn check plates with a done strike",
        "The check is drawn, not a glyph."
    ),
    component!(
        "notification_bell",
        Feedback,
        "bell plate with a count stamp beside it",
        "The count sits outside the bell, not on it."
    ),
    component!(
        "connection_state",
        Feedback,
        "link glyph, latency stamp, tone LED",
        "Latency is mono; the LED is the only color."
    ),
    // ── Assistant ───────────────────────────────────────────────────────────
    component!(
        "agent_message",
        Assistant,
        "ledger row with a mono speaker stamp, body and meta",
        "No bubble, no avatar; the stamp column is fixed."
    ),
    component!(
        "tool_call",
        Assistant,
        "receipt: mono tool path, status stamp, args plate",
        "Args are a code plate, never prose."
    ),
    component!(
        "reasoning",
        Assistant,
        "numbered rail, mono steps, collapsing remainder",
        "The rail is continuous; numbers are fixed-width."
    ),
    component!(
        "composer",
        Assistant,
        "prompt field with attach, model stamp and send hint",
        "The model stamp sits below the field, not in a toolbar."
    ),
    component!(
        "citation",
        Assistant,
        "bracketed index, source title, mono domain",
        "The index is the anchor; the domain is the trust signal."
    ),
    component!(
        "diff_block",
        Assistant,
        "file stamp, +/- counts, gutter-aligned mono lines",
        "Adds and removes share one gutter."
    ),
    component!(
        "agent_status",
        Assistant,
        "pulsing LED, phase, elapsed and token stamps",
        "The LED is the only animation on the row."
    ),
    component!(
        "artifact",
        Assistant,
        "2px ink cap, glyph, mono name, kind stamp, actions",
        "The cap marks a produced object, not a message."
    ),
    // ── kit-r2-ai-desktop ────────────────────────────────────────────────
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "tag_input",
        Forms,
        "removable chips share one plate with the entry",
        "The chip row is the value; the field is only the next token."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "color_picker",
        Forms,
        "the ring, never the fill, marks the chosen color",
        "Swatches keep the user's color; selection is a 2px ink ring around it."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "time_picker",
        Forms,
        "mono clock where every segment is its own stepper",
        "The colon is the only static glyph; each segment is a 44px target."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "date_picker",
        Forms,
        "month grid whose selection is an ink plate, not a fill",
        "Today earns a ring, the chosen day earns the plate; they never compete."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "autocomplete",
        Forms,
        "typed text narrows the list under it, never reorders it",
        "The field is the filter; rows keep their source index."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "combobox",
        Forms,
        "the chevron, not the field, owns the open state",
        "One control, two surfaces: the field types, the list chooses."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "inline_edit",
        Forms,
        "the value becomes its own editor in place",
        "The host owns the mode, so a click is never ambiguous."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "fieldset",
        Forms,
        "legend, rule and body as one structural group",
        "No state and no handles: grouping is the whole job."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "masked_input",
        Forms,
        "the secret is redacted before it reaches the tree",
        "Hidden shows a mask; only the host can ask for the value."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "form",
        Forms,
        "one plate submits while the errors stay in the flow",
        "The action row is the only place a form commits or dismisses."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "transfer",
        Forms,
        "items cross the seam, never reorder inside a pane",
        "Two independent lists, one flat handle sequence, one moving control."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "cascader",
        Forms,
        "the path is the value; each column narrows the next",
        "Selection is a chain: a later column exists because an earlier one did."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "stepper_field",
        Forms,
        "the number snaps to its step before anyone sees it",
        "Two plates and a track: the value is always a legal step."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "filter_group",
        Forms,
        "the count lives inside the chip it filters",
        "Selected chips invert; the header only summarizes."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "currency_field",
        Forms,
        "the symbol is part of the value, not a badge",
        "Minor units are rounded before the text exists, never after."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "phone_field",
        Forms,
        "the dial code is a control, the number is regrouped",
        "Digits only: the country plate is separate from the national number."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "url_field",
        Forms,
        "the scheme is a plate, the rest is the field",
        "A missing scheme is shown, not invented into the value."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "date_range_picker",
        Forms,
        "two endpoints and the band between are one object",
        "Reversed ranges are ordered before a single pixel is placed."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "autosave_field",
        Forms,
        "the input carries its own save state",
        "One LED answers \"is it saved?\" without leaving the field."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "multi_select",
        Forms,
        "the trigger summarizes, the list decides",
        "Selected values collapse to chips so the field never grows without bound."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "icon_picker",
        Forms,
        "the plate carries the selection, not the glyph",
        "Filtering hides cells but never renumbers the handle behind them."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "split_button",
        Forms,
        "the seam is the surface showing through, not a divider",
        "Two presses, one plate: the action and its menu never share a target."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "fab",
        Forms,
        "one plate, one action, no menu until it is a speed dial",
        "The circle is the commitment; the extended pill names it."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "tri_state_checkbox",
        Forms,
        "three states drawn, none of them a faded check",
        "Indeterminate is a minus on the same ink plate, not an opacity trick."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "link",
        Forms,
        "the glyph says whether the destination leaves the app",
        "Underline is a separate rule so it can be turned off without losing the target."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "copy_button",
        Forms,
        "the affordance confirms itself in place",
        "One boolean swaps glyph, label and border to the success tone."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "skeleton_group",
        Feedback,
        "one placeholder shape per row, all shimmering",
        "Structure previews the real layout; nothing in it is interactive."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "popconfirm",
        Overlays,
        "the question has exactly two exits",
        "Confirm or dismiss; there is no third way out of the plate."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "inline_message",
        Feedback,
        "errors are announced where they happened",
        "One row, one tone: never a toast for a field-level failure."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "rating_input",
        Forms,
        "each star is its own target, not one slider in disguise",
        "Filled stars use the ink tone; the row never reflows as the value changes."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "file_list",
        Display,
        "one row per file, size in mono, removal in the row",
        "The trailing rule belongs to the gap, never to the last row."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "center",
        Layout,
        "both axes centered; `full` opts into the viewport",
        "Auto height wraps the content, so centering never invents space."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "cover",
        Layout,
        "fills the parent but never drops below its floor",
        "min_height is a floor, not a target: the parent still wins when larger."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "log_viewer",
        Display,
        "the level is a glyph; the tail is what survives",
        "max keeps the newest lines, because a log without its tail is useless."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "terminal",
        Display,
        "the prompt gutter marks commands, not output",
        "Output is quieter than the command that produced it."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "json_viewer",
        Display,
        "structure is indentation, not brackets alone",
        "Depth is capped by summary, rows by a +N line; the document is never reflowed."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "comment",
        Display,
        "replies hang from a rail, not from a card",
        "Author and time share one header; reactions are chips under the body."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "markdown_view",
        Display,
        "Markdown is structure, never HTML",
        "Headings, lists, quotes, fences and rules map to nodes; nothing is interpreted."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "suggestion_chips",
        Assistant,
        "each chip is one follow-up, one target",
        "The row wraps before it scrolls; a suggestion is never half visible."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "citation_inspector",
        Assistant,
        "a source is opened or dismissed from its own plate",
        "The bracket index is the only link back to the transcript."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "agent_trace",
        Assistant,
        "the LED carries the status, never the title",
        "A trace is read top to bottom; max keeps the head, not the tail."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "budget_meter",
        Assistant,
        "the limit stays visible even when the bar is full",
        "The bar clamps; the numbers never do."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "model_picker",
        Assistant,
        "one model at a time, its context in mono",
        "The radio fills only for the chosen row; provider and size stay metadata."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "token_usage",
        Assistant,
        "counts and window share one line",
        "The bar is the fraction; the stamps are the truth."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "approval_card",
        Assistant,
        "a risky action has exactly two exits",
        "Approve is the plate, reject is text: the safe path is never the loud one."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "prompt_library",
        Assistant,
        "the count is post-filter, the handle is pre-filter",
        "Search narrows rows; a row's index still addresses the original list."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "key_value_editor",
        Forms,
        "each pair is two fields and one removal",
        "Keys are mono-free text; values keep the mono face they will be read in."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "copy_field",
        Forms,
        "the value and its copy affordance are one row",
        "Read-only by construction: the field never edits, it only hands off."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "coachmark",
        Overlays,
        "a tour step has exactly two ways out",
        "The dot row is the progress; the counter is the same fact in mono."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "notification_center",
        Feedback,
        "unread is a dot and a weight, never a colour alone",
        "Read rows stay, muted, so the list never jumps under the finger."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "settings_list",
        Navigation,
        "one row, one destination, one trailing control",
        "The trailing slot is exactly one of chevron, switch or value."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "profile_card",
        Display,
        "identity first, then the numbers that describe it",
        "Initials are derived, never required; the primary action is the only plate."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "offline_banner",
        Feedback,
        "the bar names the loss and offers one way back",
        "Queued changes are counted, never silently dropped."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "sync_status",
        Feedback,
        "one LED answers whether the data is safe to leave",
        "Syncing has no action; every settled state can re-sync."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "page_header",
        Layout,
        "one masthead: path, title, sentence, actions",
        "The overline is the only place the path appears."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "data_grid_toolbar",
        Display,
        "search, filters and view controls sit in one band",
        "Filters are chips with state; sort, columns and density are icons."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "wizard",
        Navigation,
        "one step visible, the rest counted",
        "Back is absent on the first step; Next becomes Finish on the last."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "table_of_contents",
        Navigation,
        "levels indent, the active row carries the rail",
        "Every row is a jump target; the numbering is mono because it is data."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "help_panel",
        Overlays,
        "keys are caps, labels are text",
        "The keycap is the only boxed element; rows stay quiet."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "error_boundary",
        Feedback,
        "the plate shows the evidence, not just the apology",
        "Code, message and a capped trace, with retry as the only plate."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "segmented_field",
        Forms,
        "the selection is a value, not a view",
        "One plate slides worth of contrast: the chosen segment is surface-0 on surface-1."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "empty_search",
        Feedback,
        "the field and the nothing-it-found share one block",
        "Suggestions are chips only when there is no result to show."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "column_picker",
        Display,
        "visibility is a checkbox, order is a grip",
        "Hidden columns stay listed and muted, so re-showing is one press."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "chat_thread",
        Assistant,
        "a transcript is a ledger of rows, never bubbles",
        "Message ids are namespaced by position, so repeated inner ids cannot collide."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "approval_queue",
        Assistant,
        "every card keeps its own exit ids",
        "The queue counts what is waiting; namespacing makes each answer traceable."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "diff_stat",
        Display,
        "the size of a change before you read it",
        "Additions and deletions share one bar, so imbalance is visible."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "chat_controls",
        Assistant,
        "one row answers, retries or stops the reply",
        "Each control keeps a stable id so a chosen state is never positional."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "table_footer",
        Display,
        "the range is mono; the arrows exist only when the page does",
        "Page clamps to the data, so a stale page number can never point past the end."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "code_header",
        Display,
        "the bar names the block before you read it",
        "Language is a stamp, not a picker; copy is the only action by default."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "action_sheet",
        Overlays,
        "the bottom menu always offers a way out",
        "Cancel is structural, not an action the caller can forget."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "metric_tile",
        Display,
        "one number owns the tile",
        "Delta is signed and toned; the bar is 3px and never competes."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "emoji_picker",
        Forms,
        "the plate marks the glyph, the filter never renumbers it",
        "Grid cells are square and sized by one number."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "font_size_picker",
        Forms,
        "the sample is the size it selects",
        "Each cell shows A at its own size with the number in mono."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "country_picker",
        Forms,
        "the dial code is the sort key, the name is the label",
        "Matching accepts code, name or dial so a user can type any of them."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "timezone_picker",
        Forms,
        "the offset leads, the city follows",
        "Offsets stay mono and signed so zones line up as a column."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "avatar_picker",
        Forms,
        "the plate is the person; the ring is the choice",
        "Initials are derived, never required, so every name is pickable."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "file_picker",
        Forms,
        "the location line is the context for every row",
        "Folders point right; files only carry their size."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "focus_ring",
        Forms,
        "focus is drawn around the child, never by it",
        "Keyboard-only by default: the rail appears when the keyboard arrived."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "skip_link",
        Navigation,
        "the first tab stop is invisible until it is needed",
        "Collapsed it is quiet text; focused it becomes the ink plate."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "code_block",
        Display,
        "the header and the gutter frame the same text",
        "Line numbers are a gutter column, never part of the code string."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "breadcrumb_overflow",
        Navigation,
        "the middle collapses, the ends stay",
        "The ellipsis is a target for the first hidden item, not a decoration."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "input_chip",
        Forms,
        "the value and its removal share one pill",
        "Pressed inverts the pill; the close is a separate target inside it."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "toggle_button",
        Forms,
        "pressed is an inversion, not a colour",
        "Icon-only and labelled forms share one plate."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "nav_rail",
        Navigation,
        "the rail is the app's spine, not a tab bar",
        "One active row carries the ink rail; badges are mono stamps."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "tab_strip",
        Navigation,
        "the underline is the only active marker",
        "Counts are mono and live inside the tab, not beside it."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "meta_strip",
        Display,
        "metadata is a single mono line, never a paragraph",
        "The separator is data too: it is configurable, not assumed."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "avatar_label",
        Display,
        "person, handle and presence share one row",
        "Initials are derived; the LED is the only colour."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "kanban_card",
        Display,
        "one work item, its stamps on one line",
        "Title wraps; tags and metadata never do."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "kanban_column",
        Display,
        "a lane is a title, a count and its cards",
        "Card ids are namespaced by position inside the column."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "heatmap_row",
        Display,
        "intensity is alpha on one tone",
        "The scale comes from the data's maximum, never a fixed cap."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "progress_segments",
        Display,
        "shares of one total, each on its own line",
        "Bars are proportions; the mono stamps are the raw values."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "diff_line",
        Display,
        "one line of a diff, both gutters, one sign column",
        "The tint is the tone at low alpha; the sign column never shifts."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "signal_bars",
        Display,
        "strength is height and fill, not a number",
        "Five bars, rising heights; the label is optional."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "sparkline",
        Display,
        "the smallest honest chart",
        "Grid, legend and crosshair are off; one shape is the whole story."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "gauge",
        Display,
        "one fraction, a ring and the number it stands for",
        "The ring is the engine's circular progress; the label is mono."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "bar_row",
        Display,
        "bars are the only mark",
        "No grid, no legend, no crosshair: the histogram is the whole chart."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "legend_row",
        Display,
        "the key sits beside what it explains",
        "A dashed series gets a rule; a solid one gets a dot."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "sheet_header",
        Overlays,
        "a sheet names itself and offers the way out",
        "The grabber is three hairlines; the close is the only control."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "dialog_footer",
        Overlays,
        "actions align right in reading order",
        "Primary is plated, danger is oxide, disabled is silent."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "prompt_editor",
        Assistant,
        "template text and insertable variables share one block",
        "The counter is mono and turns danger past the limit."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "context_badges",
        Assistant,
        "what produced this answer, in one strip",
        "Absent fields render nothing; present ones are mono pills."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "tool_result",
        Assistant,
        "the return value sits next to how it went",
        "Structured output is a JSON ledger; text stays mono lines."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "agent_plan",
        Assistant,
        "done is struck, active is dotted, blocked is red",
        "The counter at the end is the plan's own summary, not the host's."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "mention_input",
        Assistant,
        "the @ opens a list that keeps its source order",
        "Rows are indexed by the mention list, not by what survived the filter."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "chat_attachment",
        Assistant,
        "a file rides along with its own progress",
        "The kind picks the glyph; the size is mono and right-aligned."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "sort_header",
        Display,
        "the caret exists only when the column is sorted",
        "An unsorted column shows its type instead, so the width never jumps."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "bulk_action_bar",
        Feedback,
        "actions exist only while something is selected",
        "Zero selected is a state, not an empty bar."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "checkbox_card",
        Forms,
        "the card is the checkbox",
        "A 1.5px ink border is the only checked cue beyond the box itself."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "notice_bar",
        Feedback,
        "one tone, one message, its exits",
        "The plate stays a surface; the border and LED carry the tone."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "run_header",
        Assistant,
        "one run, its status, its clock, its actions",
        "The id is mono because it is a handle, not a title."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "agent_team",
        Assistant,
        "each member owns one LED and one word",
        "Role is metadata; status is the only colour in the row."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "toggle_group",
        Forms,
        "independent toggles share one plate",
        "Pressed is an inversion per segment; the host owns the set."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "tour_steps",
        Overlays,
        "the tour shows where it is, not only where it is going",
        "Only the active step expands; the rest stay as numbered titles."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "command_item",
        Overlays,
        "one row of the palette: glyph, name, keys",
        "The shortcut is keycaps, never a plain string."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "kbd_combo",
        Typography,
        "a shortcut is a row of caps",
        "Each key is its own box; the action name follows in plain text."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "timeline_scrubber",
        Display,
        "the playhead is a number first, a thumb second",
        "Marks darken once passed; ticks are mono and evenly spread."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "rule_builder",
        Forms,
        "conditions are rows, the joiner is one switch",
        "Each row owns four handles: field, operator, value and removal."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "clip_badge",
        Assistant,
        "a quote with its source, never a bare footnote",
        "The snippet truncates at a character boundary, not a byte."
    ),
    #[cfg(feature = "kit-r2-ai-desktop")]
    component_r2!(
        "eval_score",
        Assistant,
        "a score is a tone, not just a number",
        "The bar carries the verdict; the percent carries the value."
    ),
];

pub const EFFECTS: &[EffectMeta] = &[
    // ── Motion ──────────────────────────────────────────────────────────────
    effect!(
        "enter",
        "preset-driven entrance",
        "The default: every surface enters once.",
        Motion,
        false
    ),
    effect!(
        "fade",
        "opacity-only entrance",
        "Use when geometry must not move.",
        Motion,
        false
    ),
    effect!(
        "slide",
        "translation-only entrance",
        "Direction comes from slide_x/slide_y.",
        Motion,
        false
    ),
    effect!(
        "scale_pop",
        "scale-up entrance from a start scale",
        "Origin defaults to the node centre.",
        Motion,
        false
    ),
    effect!(
        "shared",
        "bounds morph from the previous keyed rect",
        "Continuity between screens, not a crossfade.",
        Motion,
        false
    ),
    effect!(
        "shake",
        "damped horizontal impulse",
        "Bounded to 12px; settles and drops to idle.",
        Motion,
        false
    ),
    effect!(
        "caret_blink",
        "square-wave opacity for carets and record dots",
        "50% duty; reduced motion freezes it on.",
        Motion,
        true
    ),
    effect!(
        "float",
        "slow vertical drift",
        "Ambient; amplitude never exceeds 24px.",
        Motion,
        true
    ),
    effect!(
        "breathe",
        "slow scale breathing",
        "Ambient; scale delta stays at or below 2%.",
        Motion,
        true
    ),
    effect!(
        "draw_in",
        "horizontal reveal from the left edge",
        "The origin is the node's left edge.",
        Motion,
        false
    ),
    effect!(
        "marquee",
        "looping horizontal travel for tickers",
        "Span is spec-driven; pauses under reduced motion.",
        Motion,
        true
    ),
    effect!(
        "parallax",
        "pointer-driven counter-translation",
        "Bounded to 12px inside the node bounds.",
        Motion,
        false
    ),
    effect!(
        "hover_lift",
        "2px lift and 1% scale while hovered",
        "No shadow; movement carries the state.",
        Motion,
        false
    ),
    effect!(
        "press_compress",
        "3% compression while pressed",
        "Returns on release; no bounce.",
        Motion,
        false
    ),
    // ── Shader ──────────────────────────────────────────────────────────────
    effect!(
        "shimmer",
        "diagonal light sweep across a surface",
        "Band width and speed are spec-driven.",
        Shader,
        true
    ),
    effect!(
        "touch_ripple",
        "pointer-origin ripple clipped to the node",
        "The origin is the press point, not the centre.",
        Shader,
        false
    ),
    effect!(
        "border_beam",
        "travelling beam around a 1px border",
        "Inside the stroke; never a glow outside it.",
        Shader,
        true
    ),
    effect!(
        "cursor_glow",
        "pointer-following radial wash",
        "Only while hovered; no glow at rest.",
        Shader,
        true
    ),
    effect!(
        "aurora",
        "slow low-frequency color field",
        "Low contrast; never a background gradient.",
        Shader,
        true
    ),
    effect!(
        "pulse_ring",
        "expanding ring from the node centre",
        "One ring per trigger; no infinite throb.",
        Shader,
        true
    ),
    effect!(
        "voice_orb",
        "amplitude-driven orb rim",
        "Voice surfaces only.",
        Shader,
        true
    ),
    effect!(
        "text_shimmer",
        "shimmer clipped to a text run",
        "Same shader, glyph clip.",
        Shader,
        true
    ),
    // ── Text ────────────────────────────────────────────────────────────────
    effect!(
        "number_roll",
        "odometer interpolation for numeric text",
        "Preserves prefix, suffix and precision.",
        Text,
        false
    ),
    effect!(
        "typewriter",
        "prefix reveal over a fixed duration",
        "The caret is a separate effect.",
        Text,
        false
    ),
    effect!(
        "text_scramble",
        "glyph scramble settling into the final string",
        "Deterministic per node.",
        Text,
        false
    ),
    // ── Particle / backdrop ─────────────────────────────────────────────────
    effect!(
        "confetti",
        "gravity-driven paper burst",
        "Celebration only; never for errors.",
        Particle,
        false
    ),
    effect!(
        "spark_burst",
        "radial spark burst",
        "Short-lived; no looping.",
        Particle,
        false
    ),
    effect!(
        "backdrop_blur",
        "Kawase blur region behind a plate",
        "GPU-only; the region is the node rect.",
        Backdrop,
        false
    ),
];

/// Look up a shipped component by wire name.
pub fn component(name: &str) -> Option<&'static ComponentMeta> {
    COMPONENTS.iter().find(|c| c.name == name)
}

/// Look up a shipped effect by wire name.
pub fn effect(name: &str) -> Option<&'static EffectMeta> {
    EFFECTS.iter().find(|e| e.name == name)
}

/// Components in one family, in registry order.
pub fn family_members(family: Family) -> impl Iterator<Item = &'static ComponentMeta> {
    COMPONENTS.iter().filter(move |c| c.family == family)
}

/// Snapshot of the registry for tooling and docs (`schema: "sofuu.ui.catalog/1"`).
pub fn to_json() -> serde_json::Value {
    use serde_json::json;
    json!({
        "schema": "sofuu.ui.catalog/1",
        "components": COMPONENTS.iter().map(|c| json!({
            "name": c.name,
            "family": c.family.slug(),
            "signature": c.signature,
            "brief": c.brief,
            "gate": match c.gate {
                Gate::R1 => "r1",
                Gate::R2 => "r2",
            },
        })).collect::<Vec<_>>(),
        "effects": EFFECTS.iter().map(|e| json!({
            "name": e.name,
            "signature": e.signature,
            "brief": e.brief,
            "backend": match e.backend {
                Backend::Motion => "motion",
                Backend::Shader => "shader",
                Backend::Particle => "particle",
                Backend::Backdrop => "backdrop",
                Backend::Text => "text",
            },
            "ambient": e.ambient,
            "gate": "r1",
        })).collect::<Vec<_>>(),
        "totals": {
            "components": COMPONENTS.len(),
            "effects": EFFECTS.len(),
            "items": COMPONENTS.len() + EFFECTS.len(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::widgets;
    use crate::theme::ThemeMode;
    use serde_json::json;

    #[test]
    fn release_one_is_exactly_one_hundred_items() {
        // Release 1 is the R1 slice: later tiers may extend the list, but the
        // default surface stays 72 + 28.
        let r2 = COMPONENTS.iter().filter(|c| c.gate == Gate::R2).count();
        assert_eq!(COMPONENTS.len() - r2, 72, "components");
        assert_eq!(EFFECTS.len(), 28, "effects");
        assert_eq!(COMPONENTS.len() - r2 + EFFECTS.len(), 100);
    }

    #[test]
    fn r2_components_follow_the_feature() {
        let has = component("tag_input").is_some();
        assert_eq!(has, cfg!(feature = "kit-r2-ai-desktop"));
        if let Some(meta) = component("tag_input") {
            assert_eq!(meta.family, Family::Forms);
            assert_eq!(meta.gate, Gate::R2);
        }
    }

    #[test]
    fn every_component_name_is_unique_and_dispatches() {
        let mut seen = std::collections::HashSet::new();
        for meta in COMPONENTS {
            assert!(seen.insert(meta.name), "duplicate component {}", meta.name);
            let props = json!({ "id": format!("reg_{}", meta.name) });
            let out = widgets::build(meta.name, &props, ThemeMode::Light).unwrap_or_else(|e| {
                panic!("{} is registered but does not dispatch: {e:?}", meta.name)
            });
            assert_eq!(out.node.id, format!("reg_{}", meta.name));
        }
    }

    #[test]
    fn every_fx_kind_is_registered() {
        assert_eq!(FxKind::ALL.len(), EFFECTS.len());
        for kind in FxKind::ALL {
            let wire = serde_json::to_value(kind)
                .expect("FxKind serializes")
                .as_str()
                .expect("FxKind is a string")
                .to_string();
            let meta =
                effect(&wire).unwrap_or_else(|| panic!("{wire} is missing from the registry"));
            assert_eq!(meta.ambient, kind.is_ambient(), "{wire}: ambient flag");
        }
        let mut seen = std::collections::HashSet::new();
        for meta in EFFECTS {
            assert!(seen.insert(meta.name), "duplicate effect {}", meta.name);
        }
    }

    #[test]
    fn every_family_has_members_and_a_slug() {
        for family in Family::ALL {
            let count = family_members(family).count();
            assert!(count > 0, "{family:?} is empty");
            assert!(!family.slug().is_empty());
            assert!(!family.title().is_empty());
        }
    }

    #[test]
    fn metadata_is_specific_not_template_copy() {
        let mut signatures = std::collections::HashSet::new();
        let mut briefs = std::collections::HashSet::new();
        for meta in COMPONENTS {
            assert!(
                meta.signature.split_whitespace().count() >= 4,
                "{}: signature is too thin",
                meta.name
            );
            assert!(
                meta.brief.split_whitespace().count() >= 5,
                "{}: brief is too thin",
                meta.name
            );
            assert!(
                signatures.insert(meta.signature),
                "{}: reused signature",
                meta.name
            );
            assert!(briefs.insert(meta.brief), "{}: reused brief", meta.name);
        }
        for meta in EFFECTS {
            assert!(
                signatures.insert(meta.signature),
                "{}: reused signature",
                meta.name
            );
            assert!(briefs.insert(meta.brief), "{}: reused brief", meta.name);
        }
    }

    #[test]
    fn catalog_json_reports_the_same_totals() {
        let catalog = to_json();
        assert_eq!(catalog["schema"], "sofuu.ui.catalog/1");
        assert_eq!(catalog["totals"]["components"], COMPONENTS.len());
        assert_eq!(catalog["totals"]["effects"], 28);
        assert_eq!(catalog["totals"]["items"], COMPONENTS.len() + EFFECTS.len());
        assert_eq!(
            catalog["components"].as_array().unwrap().len(),
            COMPONENTS.len()
        );
        assert_eq!(catalog["effects"].as_array().unwrap().len(), 28);
    }
}
