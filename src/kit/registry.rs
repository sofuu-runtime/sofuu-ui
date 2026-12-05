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
            "gate": "r1",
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
        assert_eq!(COMPONENTS.len(), 72, "components");
        assert_eq!(EFFECTS.len(), 28, "effects");
        assert_eq!(COMPONENTS.len() + EFFECTS.len(), 100);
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
        assert_eq!(catalog["totals"]["components"], 72);
        assert_eq!(catalog["totals"]["effects"], 28);
        assert_eq!(catalog["totals"]["items"], 100);
        assert_eq!(catalog["components"].as_array().unwrap().len(), 72);
        assert_eq!(catalog["effects"].as_array().unwrap().len(), 28);
    }
}
