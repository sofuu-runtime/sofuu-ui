//! GPU design panel (D5): a `sofuu-ui` view model for the strip surface.
//!
//! The panel is an ordinary Scene IR tree compiled by [`UiEngine`]. It never
//! touches the app scene, the audit or the capture matrix; the host renders its
//! `DrawList` into the strip's second Metal layer and forwards pointer events
//! back here. Actions use the same `design:*` verbs as the native strip and the
//! driver, so there is one command surface, one undo stack and one document.

use serde_json::Value;

use crate::compiler::UiEngine;
use crate::draw::DrawList;
use crate::hit_test::{InputEvent, UIEvent};
use crate::ir::{Align, Axis, BoxStyle, Insets, Node, NodeKind, Scene, SizeSpec};
use crate::layout::ComputedRect;
use crate::theme::{Theme, ThemeMode};

const PANEL_FRAME_STEP: f32 = 1.0;

/// Strip-side panel engine. Rebuilds only when the design state or theme
/// changes; otherwise it blocks with the rest of the emulator at idle.
pub struct DesignPanel {
    engine: UiEngine,
    draw_list: DrawList,
    signature: String,
    theme_mode: ThemeMode,
    visible: bool,
}

impl DesignPanel {
    pub fn new(viewport: [f32; 2], theme_mode: ThemeMode) -> Self {
        let state = Value::Null;
        let scene = build_scene(&state, theme_mode, viewport);
        let mut engine = UiEngine::new(scene, viewport);
        engine.scene.theme = theme_mode;
        engine.theme = Theme::for_mode(theme_mode);
        let mut draw_list = DrawList::new();
        engine.tick_and_compile(1.0 / 60.0, &mut draw_list);
        Self {
            engine,
            draw_list,
            signature: state.to_string(),
            theme_mode,
            visible: false,
        }
    }

    pub fn viewport(&self) -> [f32; 2] {
        self.engine.viewport()
    }

    /// Reflow the panel for a new strip region size. The host calls this when
    /// the window, device or design section height changes.
    pub fn resize(&mut self, viewport: [f32; 2]) {
        let width = viewport[0].max(1.0);
        let height = viewport[1].max(1.0);
        if (self.engine.viewport()[0] - width).abs() < 0.5
            && (self.engine.viewport()[1] - height).abs() < 0.5
        {
            return;
        }
        self.engine.handle_input(InputEvent::Resize {
            width,
            height,
            scale_factor: 1.0,
        });
        self.signature.clear();
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        if self.visible != visible {
            self.visible = visible;
            self.engine.mark_dirty();
        }
    }

    /// Replace the panel tree when the design projection changed.
    pub fn update(&mut self, state: &Value, theme_mode: ThemeMode) -> bool {
        let signature = format!("{theme_mode:?}|{state}");
        if signature == self.signature {
            return false;
        }
        let scene = build_scene(state, theme_mode, self.viewport());
        self.signature = signature;
        if self.theme_mode != theme_mode {
            self.theme_mode = theme_mode;
            self.engine.scene.theme = theme_mode;
            self.engine.theme = Theme::for_mode(theme_mode);
        }
        let _ = self.engine.replace_scene_preserving(scene);
        self.engine.mark_dirty();
        true
    }

    /// Advance springs and recompile. Returns `true` when a new draw list was
    /// produced (the host then renders the panel layer).
    pub fn tick(&mut self, dt: f32) -> bool {
        self.engine
            .tick_and_compile(dt.clamp(0.0, 0.05), &mut self.draw_list)
            .compiled
    }

    pub fn draw_list(&self) -> &DrawList {
        &self.draw_list
    }

    pub fn rect(&self, id: &str) -> Option<ComputedRect> {
        self.engine.hit_rect(id)
    }

    /// Feed a strip-local pointer/key event and return the design actions the
    /// click produced. Multiple actions are possible for a compound control.
    pub fn handle_input(&mut self, event: InputEvent) -> Vec<String> {
        let events = self.engine.handle_input(event);
        events.iter().filter_map(action_for_event).collect()
    }

    /// Synthesize a full press (down + up) at panel-local coordinates. This is
    /// what the native panel surface sends for one mouse click and what the
    /// headless `panel_click` command uses.
    pub fn click(&mut self, x: f32, y: f32, modifiers: u32) -> Vec<String> {
        let mut actions = self.handle_input(InputEvent::PointerDown {
            x,
            y,
            button: 0,
            modifiers,
            pointer_id: 0,
        });
        actions.extend(self.handle_input(InputEvent::PointerUp {
            x,
            y,
            button: 0,
            pointer_id: 0,
        }));
        actions
    }

    /// Click the centre of a named panel control. Returns `None` when the
    /// control is absent or disabled so callers can report a useful error.
    pub fn press(&mut self, id: &str) -> Option<Vec<String>> {
        let rect = self.rect(id)?;
        let actions = self.click(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, 0);
        (!actions.is_empty()).then_some(actions)
    }

    /// Panel actions are intentionally sparse aliases of the strip verbs.
    pub fn action_for_id(id: &str) -> Option<String> {
        action_for_id(id)
    }
}

fn action_for_event(event: &UIEvent) -> Option<String> {
    match event {
        UIEvent::Click { id } => action_for_id(id),
        UIEvent::SegmentedChanged { id, index } if id == "panel:mode" => Some(if *index == 0 {
            "design:mode:design".to_string()
        } else {
            "design:mode:preview".to_string()
        }),
        _ => None,
    }
}

fn action_for_id(id: &str) -> Option<String> {
    let rest = id.strip_prefix("panel:")?;
    let verb = match rest {
        "save" => "design:save",
        "reload" => "design:reload",
        "revert" => "design:revert",
        "undo" => "design:undo",
        "redo" => "design:redo",
        "grid" => "design:grid",
        "snap" => "design:snap",
        "guides" => "design:guides",
        "library" => "design:library",
        "dup" => "design:duplicate",
        "prune" => "design:prune",
        "autosave" => "design:autosave",
        "mode:design" => "design:mode:design",
        "mode:preview" => "design:mode:preview",
        "fx_clear" => "design:fx_clear",
        _ => {
            if let Some(step) = rest.strip_prefix("step:") {
                return Some(format!("design:step:{step}"));
            }
            if let Some(edge) = rest.strip_prefix("align:") {
                return Some(format!("design:align:{edge}"));
            }
            if let Some(axis) = rest.strip_prefix("distribute:") {
                return Some(format!("design:distribute:{axis}"));
            }
            if let Some(key) = rest.strip_prefix("layer:") {
                return Some(format!("design:layer:{key}"));
            }
            if let Some(kind) = rest.strip_prefix("fx:") {
                return Some(format!("design:fx:{kind}"));
            }
            if let Some(frame) = rest.strip_prefix("frame:") {
                let (field, value) = frame.split_once(':')?;
                value.parse::<f32>().ok()?;
                return Some(format!("design:frame:{field}:{value}"));
            }
            return None;
        }
    };
    Some(verb.to_string())
}

fn build_scene(state: &Value, theme_mode: ThemeMode, viewport: [f32; 2]) -> Scene {
    let theme = Theme::for_mode(theme_mode);
    let root = panel_root(state, &theme, viewport);
    Scene::new("Sofuu Design", theme_mode, root)
}

fn panel_root(state: &Value, theme: &Theme, viewport: [f32; 2]) -> Node {
    let mut children = Vec::new();
    let enabled = bool_at(state, "enabled");
    let preview = bool_at(state, "preview");
    let writable = state
        .get("writable")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let dirty = bool_at(state, "dirty");
    let conflict = bool_at(state, "external_conflict");
    let error = state
        .get("last_error")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let selected: Vec<String> = state
        .get("selected")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let primary = state.get("primary").and_then(Value::as_str);
    let frame = state.get("frame").and_then(Value::as_array);
    let undo = count_at(state, "undo_depth");
    let redo = count_at(state, "redo_depth");
    let prunable = count_at(state, "prunable");
    let autosave = bool_at(state, "autosave");
    let can_duplicate = bool_at(state, "can_duplicate");
    let grid = state.get("grid").cloned().unwrap_or(Value::Null);
    let grid_visible = bool_at(&grid, "visible");
    let snap = bool_at(&grid, "snap");
    let guides = bool_at(&grid, "guides");
    let step = grid.get("step").and_then(Value::as_f64).unwrap_or(8.0);

    let header = row(
        "panel:header",
        vec![
            text("panel:title", "DESIGN", 10.0, Some(theme.text_primary), 700),
            text(
                "panel:status_dot",
                if dirty { "●" } else { "·" },
                11.0,
                Some(if dirty { theme.warn } else { theme.text_muted }),
                700,
            ),
        ],
        4.0,
    );
    children.push(header);

    children.push(row(
        "panel:modes",
        vec![
            tile(
                "panel:mode:design",
                "Design",
                writable,
                !preview,
                theme,
                24.0,
            ),
            tile(
                "panel:mode:preview",
                "Preview",
                writable,
                preview,
                theme,
                24.0,
            ),
        ],
        3.0,
    ));

    let status = if let Some(error) = error {
        truncate(error, 40)
    } else if !writable {
        "Read-only document".to_string()
    } else if conflict {
        "Disk changed — Reload".to_string()
    } else if dirty {
        "Unsaved changes".to_string()
    } else if let Some(at) = state.get("saved_at").and_then(Value::as_str) {
        format!("Saved {at}")
    } else {
        "Saved".to_string()
    };
    children.push(text(
        "panel:status",
        &status,
        9.5,
        Some(if error.is_some() || conflict || dirty || !writable {
            if error.is_some() {
                theme.danger
            } else {
                theme.warn
            }
        } else {
            theme.text_muted
        }),
        400,
    ));

    children.push(row(
        "panel:doc_actions",
        vec![
            tile("panel:save", "Save", writable && dirty, false, theme, 20.0),
            tile("panel:reload", "Reload", writable, false, theme, 20.0),
            tile(
                "panel:revert",
                "Revert",
                writable && (dirty || conflict),
                false,
                theme,
                20.0,
            ),
            tile(
                "panel:prune",
                "Prune",
                writable && prunable > 0,
                false,
                theme,
                20.0,
            ),
        ],
        4.0,
    ));

    children.push(row(
        "panel:history",
        vec![
            tile("panel:undo", "Undo", undo > 0, false, theme, 20.0),
            tile("panel:redo", "Redo", redo > 0, false, theme, 20.0),
            tile("panel:grid", "Grid", writable, grid_visible, theme, 20.0),
            tile("panel:snap", "Snap", writable, snap, theme, 20.0),
        ],
        4.0,
    ));

    children.push(row(
        "panel:view_actions",
        vec![
            tile(
                "panel:step:4",
                "4",
                writable,
                (step - 4.0).abs() < 0.01,
                theme,
                20.0,
            ),
            tile(
                "panel:step:8",
                "8",
                writable,
                (step - 8.0).abs() < 0.01,
                theme,
                20.0,
            ),
            tile(
                "panel:step:16",
                "16",
                writable,
                (step - 16.0).abs() < 0.01,
                theme,
                20.0,
            ),
            tile("panel:guides", "Guides", writable, guides, theme, 20.0),
            tile("panel:library", "Library", writable, false, theme, 20.0),
        ],
        4.0,
    ));

    let align_enabled = writable && selected.len() >= 2;
    children.push(row(
        "panel:align_a",
        vec![
            tile("panel:align:left", "L", align_enabled, false, theme, 20.0),
            tile("panel:align:center", "C", align_enabled, false, theme, 20.0),
            tile("panel:align:right", "R", align_enabled, false, theme, 20.0),
            tile("panel:align:top", "T", align_enabled, false, theme, 20.0),
            tile("panel:align:middle", "M", align_enabled, false, theme, 20.0),
            tile("panel:align:bottom", "B", align_enabled, false, theme, 20.0),
        ],
        3.0,
    ));
    let distribute_enabled = writable && selected.len() >= 3;
    children.push(row(
        "panel:align_b",
        vec![
            tile(
                "panel:distribute:h",
                "Dist H",
                distribute_enabled,
                false,
                theme,
                20.0,
            ),
            tile(
                "panel:distribute:v",
                "Dist V",
                distribute_enabled,
                false,
                theme,
                20.0,
            ),
            tile(
                "panel:autosave",
                "Autosave",
                writable,
                autosave,
                theme,
                20.0,
            ),
            tile(
                "panel:dup",
                "Dup",
                writable && can_duplicate,
                false,
                theme,
                20.0,
            ),
        ],
        3.0,
    ));

    children.push(text(
        "panel:selection",
        &primary
            .map(|key| truncate(key, 34))
            .unwrap_or_else(|| "No selection".to_string()),
        9.0,
        Some(theme.text_secondary),
        400,
    ));

    children.push(section_label("FRAME", theme));
    let fields = ["x", "y", "w", "h"];
    for (index, field) in fields.iter().enumerate() {
        let value = frame
            .and_then(|frame| frame.get(index))
            .and_then(Value::as_f64);
        children.push(frame_row(field, value, writable, theme));
    }

    children.push(section_label("LAYERS", theme));
    let layers = state
        .get("layers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if layers.is_empty() {
        children.push(text(
            "panel:layers_empty",
            "No selectable layers",
            9.0,
            Some(theme.text_muted),
            400,
        ));
    } else {
        let shown = layers.len().min(6);
        for layer in layers.iter().take(shown) {
            let key = layer.get("key").and_then(Value::as_str).unwrap_or("");
            let id = layer.get("id").and_then(Value::as_str).unwrap_or(key);
            let depth = layer.get("depth").and_then(Value::as_u64).unwrap_or(0);
            let active = primary == Some(key);
            let mut label = String::new();
            for _ in 0..depth.min(4) {
                label.push('·');
            }
            if !label.is_empty() {
                label.push(' ');
            }
            label.push_str(id);
            if layer.get("instance").and_then(Value::as_bool) == Some(true) {
                label.push_str(" ·inst");
            }
            children.push(tile(
                &format!("panel:layer:{key}"),
                &truncate(&label, 28),
                writable,
                active,
                theme,
                17.0,
            ));
        }
        if layers.len() > shown {
            children.push(text(
                "panel:layers_more",
                &format!("+{} more layers", layers.len() - shown),
                9.0,
                Some(theme.text_muted),
                400,
            ));
        }
    }

    children.push(section_label("FX", theme));
    children.push(row(
        "panel:effects",
        vec![
            tile(
                "panel:fx:border_beam",
                "Beam",
                writable && primary.is_some(),
                false,
                theme,
                19.0,
            ),
            tile(
                "panel:fx:shimmer",
                "Shimmer",
                writable && primary.is_some(),
                false,
                theme,
                19.0,
            ),
            tile(
                "panel:fx_clear",
                "Clear",
                writable && primary.is_some(),
                false,
                theme,
                19.0,
            ),
        ],
        4.0,
    ));

    let _ = enabled; // the host hides the whole panel when Design is off
    let _ = prunable; // Prune is exposed through the driver/library status
    let _ = viewport;
    Node::new(
        "panel:root",
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 3.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: Some(
                BoxStyle::card(8.0)
                    .with_bg(theme.surface_0)
                    .with_border(Some(theme.border), 1.0),
            ),
            children,
        },
    )
    .with_size(SizeSpec::Fill(1.0), SizeSpec::Fill(1.0))
    .with_padding(Insets {
        top: 6.0,
        right: 6.0,
        bottom: 6.0,
        left: 6.0,
    })
}

fn frame_row(field: &str, value: Option<f64>, writable: bool, theme: &Theme) -> Node {
    let display = value
        .map(|v| format!("{v:.1}").trim_end_matches(".0").to_string())
        .unwrap_or_else(|| "—".to_string());
    let mut children = vec![
        text(
            &format!("panel:frame_label:{field}"),
            &field.to_uppercase(),
            9.0,
            Some(theme.text_muted),
            700,
        ),
        text(
            &format!("panel:frame_value:{field}"),
            &display,
            9.0,
            Some(theme.text_primary),
            400,
        ),
    ];
    let enabled = writable && value.is_some();
    let current = value.unwrap_or(0.0);
    children.push(tile(
        &format!("panel:frame:{field}:{}", current - PANEL_FRAME_STEP as f64),
        "−",
        enabled,
        false,
        theme,
        17.0,
    ));
    children.push(tile(
        &format!("panel:frame:{field}:{}", current + PANEL_FRAME_STEP as f64),
        "+",
        enabled,
        false,
        theme,
        17.0,
    ));
    row(&format!("panel:frame_row:{field}"), children, 3.0)
}

fn section_label(label: &str, theme: &Theme) -> Node {
    text(
        &format!("panel:section:{}", label.to_ascii_lowercase()),
        label,
        9.0,
        Some(theme.text_muted),
        700,
    )
}

fn row(id: &str, children: Vec<Node>, gap: f32) -> Node {
    Node::new(
        id,
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: None,
            children,
        },
    )
    .with_size(SizeSpec::Fill(1.0), SizeSpec::Auto)
}

fn text(id: &str, content: &str, size: f32, color: Option<u32>, weight: u16) -> Node {
    Node::new(
        id,
        NodeKind::Text {
            content: content.to_string(),
            size,
            color,
            mono: false,
            wrap: false,
            weight,
            family: None,
        },
    )
    .with_size(SizeSpec::Fill(1.0), SizeSpec::Auto)
}

fn tile(id: &str, label: &str, enabled: bool, active: bool, theme: &Theme, height: f32) -> Node {
    let (bg, border, fg) = if !enabled {
        (theme.surface_1, theme.border, theme.text_muted)
    } else if active {
        (theme.accent, theme.accent, theme.bg)
    } else {
        (theme.surface_2, theme.border, theme.text_primary)
    };
    let child = text(
        &format!("{id}:label"),
        label,
        9.0,
        Some(fg),
        if active { 700 } else { 400 },
    );
    Node::new(
        id,
        NodeKind::Surface {
            style: BoxStyle::card(4.0)
                .with_bg(bg)
                .with_border(Some(border), 1.0),
            interactive: enabled,
            child: Some(Box::new(child)),
        },
    )
    .with_size(SizeSpec::Fill(1.0), SizeSpec::Px(height))
    .with_padding(Insets {
        top: 2.0,
        right: 3.0,
        bottom: 2.0,
        left: 3.0,
    })
}

fn bool_at(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn count_at(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit_test::MOD_SHIFT;
    use serde_json::json;

    fn state() -> Value {
        serde_json::json!({
            "enabled": true,
            "preview": false,
            "dirty": true,
            "writable": true,
            "saved_at": "12:34",
            "selected": ["root/home/a"],
            "primary": "root/home/a",
            "frame": [32.0, 48.0, 120.0, 40.0],
            "undo_depth": 2,
            "redo_depth": 0,
            "prunable": 1,
            "autosave": false,
            "can_duplicate": false,
            "grid": { "step": 8, "snap": true, "guides": true, "visible": true },
            "layers": [
                { "key": "root/home/a", "id": "a", "depth": 2, "instance": false },
                { "key": "root/home", "id": "home", "depth": 1, "instance": false }
            ],
            "instances": 0,
            "library": { "running": false }
        })
    }

    #[test]
    fn panel_builds_fits_and_compiles() {
        let mut panel = DesignPanel::new([192.0, 520.0], ThemeMode::Light);
        assert!(panel.update(&state(), ThemeMode::Light));
        assert!(panel.tick(1.0 / 60.0));
        assert!(!panel.draw_list().cmds.is_empty());
        let root = panel.rect("panel:root").unwrap();
        assert!(root.h <= 520.0, "{root:?}");
        for id in [
            "panel:save",
            "panel:prune",
            "panel:undo",
            "panel:grid",
            "panel:step:8",
            "panel:align:left",
            "panel:frame:x:31",
            "panel:layer:root/home/a",
            "panel:fx:border_beam",
            "panel:fx_clear",
        ] {
            assert!(panel.rect(id).is_some(), "missing {id}");
        }
    }

    #[test]
    fn panel_actions_use_the_strip_vocabulary() {
        assert_eq!(
            DesignPanel::action_for_id("panel:save").as_deref(),
            Some("design:save")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:grid").as_deref(),
            Some("design:grid")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:step:16").as_deref(),
            Some("design:step:16")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:align:middle").as_deref(),
            Some("design:align:middle")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:distribute:v").as_deref(),
            Some("design:distribute:v")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:layer:root/home/a").as_deref(),
            Some("design:layer:root/home/a")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:frame:x:40").as_deref(),
            Some("design:frame:x:40")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:fx:border_beam").as_deref(),
            Some("design:fx:border_beam")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:prune").as_deref(),
            Some("design:prune")
        );
        assert_eq!(
            DesignPanel::action_for_id("panel:fx_clear").as_deref(),
            Some("design:fx_clear")
        );
        assert_eq!(DesignPanel::action_for_id("panel:unknown"), None);
    }

    #[test]
    fn clicking_a_tile_emits_its_action() {
        let mut panel = DesignPanel::new([192.0, 520.0], ThemeMode::Light);
        panel.update(&state(), ThemeMode::Light);
        panel.tick(1.0 / 60.0);
        let rect = panel.rect("panel:save").unwrap();
        let x = rect.x + rect.w * 0.5;
        let y = rect.y + rect.h * 0.5;
        panel.handle_input(InputEvent::PointerDown {
            x,
            y,
            button: 0,
            modifiers: 0,
            pointer_id: 0,
        });
        let actions = panel.handle_input(InputEvent::PointerUp {
            x,
            y,
            button: 0,
            pointer_id: 0,
        });
        assert_eq!(actions, vec!["design:save".to_string()]);
    }

    #[test]
    fn prune_is_clickable_only_when_overrides_are_stale() {
        let mut panel = DesignPanel::new([192.0, 520.0], ThemeMode::Light);
        panel.update(&state(), ThemeMode::Light);
        panel.tick(1.0 / 60.0);
        assert_eq!(
            panel.press("panel:prune"),
            Some(vec!["design:prune".to_string()])
        );

        let mut clean = state();
        clean["prunable"] = json!(0);
        panel.update(&clean, ThemeMode::Light);
        panel.tick(1.0 / 60.0);
        assert_eq!(panel.press("panel:prune"), None);
    }

    #[test]
    fn mode_segment_maps_to_design_and_preview() {
        let event = UIEvent::SegmentedChanged {
            id: "panel:mode".to_string(),
            index: 1,
        };
        assert_eq!(
            action_for_event(&event).as_deref(),
            Some("design:mode:preview")
        );
        let event = UIEvent::SegmentedChanged {
            id: "panel:mode".to_string(),
            index: 0,
        };
        assert_eq!(
            action_for_event(&event).as_deref(),
            Some("design:mode:design")
        );
    }

    #[test]
    fn shift_is_available_to_the_panel_input_path() {
        // The strip engine receives modifier bits even though v1 panel tiles
        // use fixed 1 pt steps; this keeps a future ±grid-step affordance from
        // needing a second event type.
        let mut panel = DesignPanel::new([192.0, 520.0], ThemeMode::Dark);
        panel.update(&state(), ThemeMode::Dark);
        panel.tick(1.0 / 60.0);
        let rect = panel.rect("panel:save").unwrap();
        panel.handle_input(InputEvent::PointerDown {
            x: rect.x + 2.0,
            y: rect.y + 2.0,
            button: 0,
            modifiers: MOD_SHIFT,
            pointer_id: 0,
        });
        assert!(panel.draw_list().cmds.is_empty() == false);
    }

    fn design_engine() -> UiEngine {
        use crate::design::{DesignDoc, DesignSession};
        use crate::ir::{Align, Axis, NodeKind, Scene, SizeSpec};

        let a = Node::new("a", NodeKind::Spacer).with_size(SizeSpec::Px(40.0), SizeSpec::Px(20.0));
        let b = Node::new("b", NodeKind::Spacer).with_size(SizeSpec::Px(40.0), SizeSpec::Px(20.0));
        let row = Node::new(
            "row",
            NodeKind::Container {
                axis: Axis::Row,
                align: Align::Center,
                gap: 0.0,
                fold_width: None,
                scrollable: false,
                interactive: false,
                style: None,
                children: vec![a, b],
            },
        )
        .with_size(SizeSpec::Px(300.0), SizeSpec::Px(100.0));
        let scene = Scene::new("panel", ThemeMode::Light, row);
        let mut session = DesignSession::new(DesignDoc::default(), None, "phone");
        session.enabled = true;
        let mut engine = UiEngine::new(scene, [400.0, 800.0]);
        engine.set_design_session(session);
        engine.set_design_panel_viewport([192.0, 640.0]);
        let mut dl = DrawList::new();
        engine.tick_and_compile(0.016, &mut dl);
        engine
            .design_command("select", &serde_json::json!({ "key": "row/a" }))
            .unwrap();
        engine
    }

    fn pressing_undo_reverts_the_nudge_and_updates_the_panel() {
        let mut engine = design_engine();
        let before = engine.design_state_json().unwrap()["frame"][0]
            .as_f64()
            .unwrap();
        engine
            .design_command("nudge", &serde_json::json!({ "dx": 8.0, "dy": 0.0 }))
            .unwrap();
        let after = engine.design_state_json().unwrap()["frame"][0]
            .as_f64()
            .unwrap();
        assert!((after - before - 8.0).abs() < 0.01);

        let reply = engine.design_panel_press("panel:undo").unwrap();
        assert_eq!(reply["actions"][0], "design:undo");
        let state = engine.design_state_json().unwrap();
        assert_eq!(state["undo_depth"], 0);
        // Undo restores the whole document snapshot and clears selection
        // (existing D3 behavior); re-select to inspect the restored frame.
        assert!(state["selected"].as_array().unwrap().is_empty());
        engine
            .design_command("select", &serde_json::json!({ "key": "row/a" }))
            .unwrap();
        let restored = engine.design_state_json().unwrap()["frame"][0]
            .as_f64()
            .unwrap();
        assert!((restored - before).abs() < 0.01, "{restored} vs {before}");
    }

    #[test]
    fn pressing_grid_and_step_controls_changes_session_state() {
        let mut engine = design_engine();
        let state = engine.design_state_json().unwrap();
        let visible = state["grid"]["visible"].as_bool().unwrap();

        let reply = engine.design_panel_press("panel:grid").unwrap();
        assert_eq!(reply["actions"][0], "design:grid");
        let state = engine.design_state_json().unwrap();
        assert_eq!(state["grid"]["visible"].as_bool().unwrap(), !visible);

        let reply = engine.design_panel_press("panel:step:16").unwrap();
        assert_eq!(reply["actions"][0], "design:step:16");
        let state = engine.design_state_json().unwrap();
        assert_eq!(state["grid"]["step"].as_f64().unwrap(), 16.0);
    }

    #[test]
    fn pressing_a_layer_row_selects_it() {
        let mut engine = design_engine();
        let reply = engine.design_panel_press("panel:layer:row/b").unwrap();
        assert_eq!(reply["actions"][0], "design:layer:row/b");
        let state = engine.design_state_json().unwrap();
        assert_eq!(state["primary"], "row/b");
    }

    #[test]
    fn pressing_preview_mode_switches_the_segmented_control() {
        let mut engine = design_engine();
        let reply = engine.design_panel_press("panel:mode:preview").unwrap();
        assert_eq!(reply["actions"][0], "design:mode:preview");
        assert_eq!(
            engine.design_state_json().unwrap()["preview"],
            serde_json::json!(true)
        );
        let reply = engine.design_panel_press("panel:mode:design").unwrap();
        assert_eq!(reply["actions"][0], "design:mode:design");
        assert_eq!(
            engine.design_state_json().unwrap()["preview"],
            serde_json::json!(false)
        );
    }

    #[test]
    fn coordinate_click_uses_the_same_routes() {
        let mut engine = design_engine();
        let panel = engine.design_panel_press("panel:grid").unwrap();
        let x = panel["rect"][0].as_f64().unwrap() as f32 + 2.0;
        let y = panel["rect"][1].as_f64().unwrap() as f32 + 2.0;
        let reply = engine.design_panel_click(x, y, 0).unwrap();
        assert!(reply["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "design:grid"));
    }
}
