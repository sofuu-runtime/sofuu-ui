//! Design session: selection, direct manipulation, commands, undo and save.
//!
//! All state lives in Rust; the overlay/state JSON and the control channel are
//! projections of this struct. The session never executes app JS and never
//! rewrites app source.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::{json, Value};

use crate::fx::FxSpec;
use crate::layout::ComputedRect;
use crate::theme::Tone;

use super::catalog;
use super::doc::{
    saved_at_label, DesignDoc, DesignWarning, DeviceDesign, GridSettings, Instance, InstanceSource,
    NodeOverride, DESIGN_VERSION,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragMode {
    Move,
    Resize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    NorthWest,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
}

impl Handle {
    pub fn all() -> [Handle; 8] {
        [
            Handle::NorthWest,
            Handle::North,
            Handle::NorthEast,
            Handle::East,
            Handle::SouthEast,
            Handle::South,
            Handle::SouthWest,
            Handle::West,
        ]
    }

    pub fn cursor_sign(self) -> [f32; 2] {
        match self {
            Handle::NorthWest => [-1.0, -1.0],
            Handle::North => [0.0, -1.0],
            Handle::NorthEast => [1.0, -1.0],
            Handle::East => [1.0, 0.0],
            Handle::SouthEast => [1.0, 1.0],
            Handle::South => [0.0, 1.0],
            Handle::SouthWest => [-1.0, 1.0],
            Handle::West => [-1.0, 0.0],
        }
    }

    pub fn resizes_width(self) -> bool {
        !matches!(self, Handle::North | Handle::South)
    }

    pub fn resizes_height(self) -> bool {
        !matches!(self, Handle::East | Handle::West)
    }
}

#[derive(Clone, Debug)]
pub struct Selectable {
    pub key: String,
    pub id: String,
    pub rect: ComputedRect,
    pub depth: usize,
    pub interactive: bool,
    pub container: bool,
    pub instance: bool,
    pub parent_key: Option<String>,
    pub width_only: bool,
}

impl Selectable {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.rect.x
            && x <= self.rect.x + self.rect.w
            && y >= self.rect.y
            && y <= self.rect.y + self.rect.h
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Guide {
    /// `true` = vertical line at `pos` (an x coordinate).
    pub vertical: bool,
    pub pos: f32,
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Debug)]
pub struct SpacingBadge {
    pub x: f32,
    pub y: f32,
    pub text: String,
}

/// A measured gap between two sibling frames. `p0`/`p1` are the visible
/// measurement line endpoints; `text` is the gap in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    pub p0: [f32; 2],
    pub p1: [f32; 2],
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignEdge {
    Left,
    CenterX,
    Right,
    Top,
    MiddleY,
    Bottom,
}

impl AlignEdge {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "left" | "start" => Some(Self::Left),
            "center" | "center_x" | "cx" | "middle_x" => Some(Self::CenterX),
            "right" | "end" => Some(Self::Right),
            "top" => Some(Self::Top),
            "middle" | "center_y" | "cy" | "middle_y" => Some(Self::MiddleY),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DragState {
    pub mode: DragMode,
    pub handle: Option<Handle>,
    pub keys: Vec<String>,
    pub start_doc: DesignDoc,
    pub start_pointer: [f32; 2],
    pub start_offsets: HashMap<String, [f32; 2]>,
    pub start_rects: HashMap<String, ComputedRect>,
    pub current_rect: Option<ComputedRect>,
    pub delta: [f32; 2],
    pub pixels_moved: f32,
}

#[derive(Clone, Debug)]
pub struct DesignSession {
    pub doc: DesignDoc,
    pub doc_path: Option<PathBuf>,
    pub enabled: bool,
    pub preview: bool,
    pub device_id: String,
    pub selected: Vec<String>,
    pub hover: Option<String>,
    pub grid_visible: bool,
    pub placement: Option<InstanceSource>,
    pub drag: Option<DragState>,
    pub undo: Vec<DesignDoc>,
    pub redo: Vec<DesignDoc>,
    pub saved_doc: DesignDoc,
    pub last_saved: Option<String>,
    pub saved_at: Option<String>,
    pub warnings: Vec<DesignWarning>,
    pub stale_keys: Vec<String>,
    pub orphan_instances: Vec<String>,
    pub collision_keys: Vec<String>,
    /// Autosave enabled (`--design-autosave` or the strip toggle).
    pub autosave: bool,
    /// Last observed on-disk modification stamp for external reload.
    pub external_stamp: Option<SystemTime>,
    /// A newer external document exists while the session has unsaved edits.
    pub external_conflict: bool,
    pub library_running: bool,
    pub library_pid: Option<u32>,
    pub writable: bool,
    /// Last command error, surfaced by the strip status line.
    pub last_error: Option<String>,
    pub projection_dirty: bool,
    pub overlay_dirty: bool,
    pub guides: Vec<Guide>,
    pub spacings: Vec<SpacingBadge>,
    pub measurements: Vec<Measurement>,
}

const MAX_UNDO: usize = 200;

impl DesignSession {
    pub fn new(doc: DesignDoc, path: Option<PathBuf>, device_id: impl Into<String>) -> Self {
        let raw = doc.pretty();
        let saved_doc = doc.clone();
        let external_stamp = path.as_deref().and_then(file_stamp);
        Self {
            doc,
            doc_path: path,
            enabled: true,
            preview: false,
            device_id: device_id.into(),
            selected: Vec::new(),
            hover: None,
            grid_visible: true,
            placement: None,
            drag: None,
            undo: Vec::new(),
            redo: Vec::new(),
            saved_doc,
            last_saved: Some(raw),
            saved_at: None,
            warnings: Vec::new(),
            stale_keys: Vec::new(),
            orphan_instances: Vec::new(),
            collision_keys: Vec::new(),
            autosave: false,
            external_stamp,
            external_conflict: false,
            library_running: false,
            library_pid: None,
            writable: true,
            last_error: None,
            projection_dirty: true,
            overlay_dirty: true,
            guides: Vec::new(),
            spacings: Vec::new(),
            measurements: Vec::new(),
        }
    }

    pub fn empty(device_id: impl Into<String>) -> Self {
        let mut doc = DesignDoc::default();
        doc.version = DESIGN_VERSION;
        Self {
            last_saved: None,
            saved_doc: DesignDoc::default(),
            ..Self::new(doc, None, device_id)
        }
    }

    /// A document loaded in a non-editing run still projects over the app.
    pub fn loaded(
        doc: DesignDoc,
        path: PathBuf,
        device_id: impl Into<String>,
        writable: bool,
    ) -> Self {
        let raw = doc.pretty();
        Self {
            saved_doc: doc.clone(),
            last_saved: Some(raw),
            writable,
            ..Self::new(doc, Some(path), device_id)
        }
    }

    pub fn dirty(&self) -> bool {
        match &self.last_saved {
            Some(saved) => *saved != self.doc.pretty(),
            None => true,
        }
    }

    pub fn device(&self) -> DeviceDesign {
        self.doc.merged_device(&self.device_id)
    }

    fn device_mut(&mut self) -> &mut DeviceDesign {
        let id = self.device_id.clone();
        self.doc.device_mut(&id)
    }

    pub fn mark_changed(&mut self) {
        self.projection_dirty = true;
        self.overlay_dirty = true;
        self.warnings.retain(|w| w.code != "key_collision");
    }

    pub fn push_undo(&mut self, before: DesignDoc) {
        self.undo.push(before);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn snapshot(&self) -> DesignDoc {
        self.doc.clone()
    }

    pub fn undo(&mut self) -> bool {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, previous));
            self.selected.clear();
            self.mark_changed();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, next));
            self.selected.clear();
            self.mark_changed();
            true
        } else {
            false
        }
    }

    pub fn revert(&mut self) -> bool {
        if self.doc == self.saved_doc {
            return false;
        }
        self.doc = self.saved_doc.clone();
        self.warnings.clear();
        self.selected.clear();
        self.undo.clear();
        self.redo.clear();
        self.mark_changed();
        true
    }

    pub fn save(&mut self) -> Result<(), String> {
        if !self.writable {
            return Err("design document uses a newer schema; open read-only".to_string());
        }
        super::doc::prune_device(&mut self.device_mut());
        let Some(path) = self.doc_path.clone() else {
            return Err("design document has no path (use --design-doc)".to_string());
        };
        self.doc.save_atomic(&path)?;
        self.saved_doc = self.doc.clone();
        self.last_saved = Some(self.doc.pretty());
        self.saved_at = Some(saved_at_label());
        self.external_stamp = file_stamp(&path);
        self.external_conflict = false;
        self.warnings.retain(|w| w.code != "external_change");
        self.overlay_dirty = true;
        Ok(())
    }

    pub fn set_doc_path(&mut self, path: PathBuf) {
        self.external_stamp = file_stamp(&path);
        self.doc_path = Some(path);
    }

    pub fn set_autosave(&mut self, enabled: bool) {
        self.autosave = enabled;
    }

    /// Save now when autosave is on and the document has unsaved edits.
    /// Returns whether a write happened. Never saves mid-drag.
    pub fn autosave_now(&mut self) -> Result<bool, String> {
        if !self.autosave || self.drag.is_some() || !self.dirty() || self.doc_path.is_none() {
            return Ok(false);
        }
        if !self.writable {
            return Ok(false);
        }
        self.save()?;
        Ok(true)
    }

    /// Remove overrides for keys the current scene no longer has, plus
    /// instances whose parent disappeared. Explicit and undoable.
    pub fn prune_stale(&mut self) -> usize {
        let stale: HashSet<String> = self.stale_keys.iter().cloned().collect();
        let orphans: HashSet<String> = self.orphan_instances.iter().cloned().collect();
        if stale.is_empty() && orphans.is_empty() {
            return 0;
        }
        let before = self.snapshot();
        let device = self.device_mut();
        let nodes_before = device.nodes.len();
        device.nodes.retain(|key, _| !stale.contains(key.as_str()));
        let instances_before = device.instances.len();
        device
            .instances
            .retain(|instance| !orphans.contains(instance.key.as_str()));
        let removed =
            (nodes_before - device.nodes.len()) + (instances_before - device.instances.len());
        if removed == 0 {
            return 0;
        }
        self.push_undo(before);
        self.stale_keys.clear();
        self.orphan_instances.clear();
        self.warnings.retain(|w| w.code != "orphan_instance");
        self.mark_changed();
        removed
    }

    /// Replace the in-memory document from disk. Explicit `reload` semantics:
    /// unsaved edits are discarded and history resets. Returns whether the
    /// loaded document differed.
    pub fn reload_external(&mut self) -> Result<bool, String> {
        let Some(path) = self.doc_path.clone() else {
            return Err("design document has no path (use --design-doc)".to_string());
        };
        if !path.is_file() {
            return Err(format!("design document {} does not exist", path.display()));
        }
        let loaded = DesignDoc::load(&path)?;
        let changed = loaded.doc != self.doc || self.dirty();
        self.doc = loaded.doc;
        self.writable = loaded.writable;
        self.saved_doc = self.doc.clone();
        self.last_saved = Some(loaded.raw);
        self.saved_at = Some(saved_at_label());
        self.external_stamp = file_stamp(&path);
        self.external_conflict = false;
        self.warnings.retain(|w| w.code != "external_change");
        self.selected.clear();
        self.undo.clear();
        self.redo.clear();
        self.mark_changed();
        Ok(changed)
    }

    /// Check the document's mtime. Auto-reloads only when the session has no
    /// unsaved edits; otherwise records a conflict for the strip/status.
    pub fn poll_external(&mut self) -> Result<bool, String> {
        let Some(path) = self.doc_path.clone() else {
            return Ok(false);
        };
        let stamp = file_stamp(&path);
        if stamp.is_none() || stamp == self.external_stamp {
            return Ok(false);
        }
        if self.dirty() {
            self.external_conflict = true;
            if !self.warnings.iter().any(|w| w.code == "external_change") {
                self.warnings.push(DesignWarning::new(
                    "external_change",
                    "design document changed on disk while unsaved; use Reload to discard local edits",
                ));
            }
            return Ok(false);
        }
        self.reload_external()
    }

    /// Align selected sibling frames to the selection bounds. One undo entry.
    pub fn align(
        &mut self,
        keys: &[String],
        edge: AlignEdge,
        selectable: &[Selectable],
    ) -> Result<usize, String> {
        let frames = selected_frames(keys, selectable);
        if frames.len() < 2 {
            return Err("align needs at least two selectable nodes".to_string());
        }
        let bounds = frames
            .iter()
            .map(|(_, rect)| *rect)
            .reduce(union)
            .expect("non-empty");
        let before = self.snapshot();
        let mut moved = 0;
        for (key, rect) in &frames {
            let (dx, dy) = match edge {
                AlignEdge::Left => (bounds.x - rect.x, 0.0),
                AlignEdge::CenterX => (bounds.x + bounds.w * 0.5 - (rect.x + rect.w * 0.5), 0.0),
                AlignEdge::Right => (bounds.x + bounds.w - (rect.x + rect.w), 0.0),
                AlignEdge::Top => (0.0, bounds.y - rect.y),
                AlignEdge::MiddleY => (0.0, bounds.y + bounds.h * 0.5 - (rect.y + rect.h * 0.5)),
                AlignEdge::Bottom => (0.0, bounds.y + bounds.h - (rect.y + rect.h)),
            };
            if dx.abs() > 0.01 || dy.abs() > 0.01 {
                self.add_offset(key, dx, dy);
                moved += 1;
            }
        }
        if moved > 0 {
            self.push_undo(before);
            self.mark_changed();
        }
        Ok(moved)
    }

    /// Equal-gap distribution: the first and last frames stay put and the
    /// space between every pair is made equal. Needs three or more nodes.
    pub fn distribute(
        &mut self,
        keys: &[String],
        horizontal: bool,
        selectable: &[Selectable],
    ) -> Result<usize, String> {
        let mut frames = selected_frames(keys, selectable);
        if frames.len() < 3 {
            return Err("distribute needs at least three selectable nodes".to_string());
        }
        frames.sort_by(|a, b| {
            let aa = if horizontal { a.1.x } else { a.1.y };
            let bb = if horizontal { b.1.x } else { b.1.y };
            aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
        });
        let first = frames.first().expect("non-empty").1;
        let last = frames.last().expect("non-empty").1;
        let starts = frames
            .iter()
            .map(|(_, r)| if horizontal { r.x } else { r.y })
            .collect::<Vec<_>>();
        let sizes = frames
            .iter()
            .map(|(_, r)| if horizontal { r.w } else { r.h })
            .collect::<Vec<_>>();
        let span = if horizontal {
            last.x + last.w - first.x
        } else {
            last.y + last.h - first.y
        };
        let used: f32 = sizes.iter().sum();
        let gap = (span - used) / (frames.len() - 1) as f32;
        let before = self.snapshot();
        let mut moved = 0;
        let mut cursor = starts[0] + sizes[0];
        for index in 1..frames.len() - 1 {
            let target = cursor + gap;
            let delta = target - starts[index];
            if delta.abs() > 0.01 {
                let (key, _) = &frames[index];
                if horizontal {
                    self.add_offset(key, delta, 0.0);
                } else {
                    self.add_offset(key, 0.0, delta);
                }
                moved += 1;
            }
            cursor = target + sizes[index];
        }
        if moved > 0 {
            self.push_undo(before);
            self.mark_changed();
        }
        Ok(moved)
    }

    /// Numeric inspector edit. Coordinates are absolute screen points; size
    /// fields apply to the node's layout box. One undo entry per commit.
    pub fn set_frame(
        &mut self,
        key: &str,
        rect: ComputedRect,
        x: Option<f32>,
        y: Option<f32>,
        width: Option<f32>,
        height: Option<f32>,
    ) -> bool {
        let dx = x.map(|x| x - rect.x);
        let dy = y.map(|y| y - rect.y);
        let before = self.snapshot();
        if dx.is_some() || dy.is_some() {
            let current = current_offset(&self.device(), key);
            self.set_offset(
                key,
                [
                    current[0] + dx.unwrap_or(0.0),
                    current[1] + dy.unwrap_or(0.0),
                ],
            );
        }
        if width.is_some() || height.is_some() {
            self.set_size_raw(key, width, height);
        }
        let changed = self.doc != before;
        if changed {
            self.push_undo(before);
            self.mark_changed();
        }
        changed
    }

    pub fn select(
        &mut self,
        keys: Vec<String>,
        add: bool,
        selectable: &[Selectable],
    ) -> Vec<String> {
        let known: HashSet<&str> = selectable.iter().map(|s| s.key.as_str()).collect();
        let mut next: Vec<String> = if add {
            self.selected.clone()
        } else {
            Vec::new()
        };
        for key in keys {
            let key = resolve_alias(&key, selectable);
            if !known.contains(key.as_str()) {
                continue;
            }
            if !next.contains(&key) {
                next.push(key);
            }
        }
        self.selected = next;
        self.overlay_dirty = true;
        self.selected.clone()
    }

    pub fn deselect(&mut self) {
        self.selected.clear();
        self.overlay_dirty = true;
    }

    /// Shift-click: add the key when absent, remove it when already selected.
    pub fn toggle_select(&mut self, key: &str, selectable: &[Selectable]) -> Vec<String> {
        let key = resolve_alias(key, selectable);
        if !selectable.iter().any(|s| s.key == key) {
            return self.selected.clone();
        }
        if let Some(index) = self.selected.iter().position(|k| k == &key) {
            self.selected.remove(index);
        } else {
            self.selected.push(key);
        }
        self.overlay_dirty = true;
        self.selected.clone()
    }

    pub fn select_all(&mut self, selectable: &[Selectable]) -> Vec<String> {
        self.selected = selectable.iter().map(|s| s.key.clone()).collect();
        self.overlay_dirty = true;
        self.selected.clone()
    }

    /// Drop selected keys that no longer exist in the projected scene.
    /// Hidden nodes keep their key (they are still addressable), so hiding
    /// does not lose the selection needed to unhide.
    pub fn retain_known(&mut self, known: &HashSet<String>) {
        self.selected.retain(|key| known.contains(key));
    }

    pub fn primary(&self) -> Option<&str> {
        self.selected.last().map(String::as_str)
    }

    pub fn select_parent(&mut self, selectable: &[Selectable]) -> bool {
        let parent = self
            .selected
            .iter()
            .filter_map(|key| selectable.iter().find(|s| &s.key == key))
            .filter(|s| s.parent_key.is_some())
            .max_by_key(|s| s.depth)
            .and_then(|s| s.parent_key.clone());
        match parent {
            Some(parent) => {
                self.selected = vec![parent];
                self.overlay_dirty = true;
                true
            }
            None => {
                self.deselect();
                false
            }
        }
    }

    pub fn selection_rect(&self, selectable: &[Selectable]) -> Option<ComputedRect> {
        let mut rect: Option<ComputedRect> = None;
        for key in &self.selected {
            if let Some(s) = selectable.iter().find(|s| &s.key == key) {
                rect = Some(match rect {
                    None => s.rect,
                    Some(r) => union(r, s.rect),
                });
            }
        }
        rect
    }

    pub fn hits(&self, x: f32, y: f32, selectable: &[Selectable], drill: bool) -> Option<String> {
        let mut hits: Vec<&Selectable> = selectable
            .iter()
            .filter(|s| s.rect.w > 0.5 && s.rect.h > 0.5 && s.contains(x, y))
            .collect();
        if hits.is_empty() {
            return None;
        }
        // `selectable` is in paint order; the last hit is the topmost.
        if drill {
            return hits.pop().map(|s| s.key.clone());
        }
        if let Some(preferred) = hits.iter().rev().find(|s| s.interactive || s.container) {
            return Some(preferred.key.clone());
        }
        hits.last().map(|s| s.key.clone())
    }

    pub fn add_offset(&mut self, key: &str, dx: f32, dy: f32) {
        if key.starts_with("instance:") {
            if let Some(instance) = self
                .device_mut()
                .instances
                .iter_mut()
                .find(|i| format!("instance:{}", i.key) == key)
            {
                instance.overrides.add_offset(dx, dy);
            }
        } else {
            self.device_mut()
                .nodes
                .entry(key.to_string())
                .or_default()
                .add_offset(dx, dy);
        }
        self.mark_changed();
    }

    pub fn set_offset(&mut self, key: &str, offset: [f32; 2]) {
        if key.starts_with("instance:") {
            if let Some(instance) = self
                .device_mut()
                .instances
                .iter_mut()
                .find(|i| format!("instance:{}", i.key) == key)
            {
                instance.overrides.dx = (offset[0] != 0.0).then_some(offset[0]);
                instance.overrides.dy = (offset[1] != 0.0).then_some(offset[1]);
            }
        } else {
            let over = self.device_mut().nodes.entry(key.to_string()).or_default();
            over.dx = (offset[0] != 0.0).then_some(offset[0]);
            over.dy = (offset[1] != 0.0).then_some(offset[1]);
        }
        self.projection_dirty = true;
    }

    pub fn move_by(&mut self, keys: &[String], dx: f32, dy: f32) {
        let before = self.snapshot();
        let roots = top_level(keys);
        for key in &roots {
            self.add_offset(key, dx, dy);
        }
        self.push_undo(before);
    }

    pub fn resize(&mut self, key: &str, width: Option<f32>, height: Option<f32>) {
        let before = self.snapshot();
        self.set_size_raw(key, width, height);
        self.push_undo(before);
        self.mark_changed();
    }

    fn set_size_raw(&mut self, key: &str, width: Option<f32>, height: Option<f32>) {
        if key.starts_with("instance:") {
            if let Some(instance) = self
                .device_mut()
                .instances
                .iter_mut()
                .find(|i| format!("instance:{}", i.key) == key)
            {
                if let Some(w) = width {
                    instance.overrides.width = Some(w.max(8.0));
                }
                if let Some(h) = height {
                    instance.overrides.height = Some(h.max(8.0));
                }
            }
        } else {
            let over = self.device_mut().nodes.entry(key.to_string()).or_default();
            if let Some(w) = width {
                over.width = Some(w.max(8.0));
            }
            if let Some(h) = height {
                over.height = Some(h.max(8.0));
            }
        }
    }

    pub fn reorder(&mut self, key: &str, current: usize, delta: i32, siblings: usize) -> i32 {
        let before = self.snapshot();
        let target = (current as i32 + delta).clamp(0, siblings.saturating_sub(1) as i32);
        self.device_mut()
            .nodes
            .entry(key.to_string())
            .or_default()
            .order = Some(target);
        self.push_undo(before);
        self.mark_changed();
        target
    }

    /// Current hidden override for a node or inserted instance.
    pub fn is_hidden(&self, key: &str) -> bool {
        if let Some(instance_key) = key.strip_prefix("instance:") {
            self.device()
                .instances
                .iter()
                .find(|i| i.key == instance_key)
                .and_then(|i| i.overrides.hidden)
                .unwrap_or(false)
        } else {
            self.device()
                .nodes
                .get(key)
                .and_then(|o| o.hidden)
                .unwrap_or(false)
        }
    }

    pub fn set_hidden(&mut self, key: &str, hidden: bool) {
        let before = self.snapshot();
        if key.starts_with("instance:") {
            if let Some(instance) = self
                .device_mut()
                .instances
                .iter_mut()
                .find(|i| format!("instance:{}", i.key) == key)
            {
                instance.overrides.hidden = hidden.then_some(true);
            }
        } else {
            self.device_mut()
                .nodes
                .entry(key.to_string())
                .or_default()
                .hidden = hidden.then_some(true);
        }
        self.push_undo(before);
        self.mark_changed();
    }

    pub fn set_fx(&mut self, key: &str, fx: Vec<FxSpec>) {
        let before = self.snapshot();
        if key.starts_with("instance:") {
            if let Some(instance) = self
                .device_mut()
                .instances
                .iter_mut()
                .find(|i| format!("instance:{}", i.key) == key)
            {
                instance.overrides.fx = Some(fx);
            }
        } else {
            self.device_mut()
                .nodes
                .entry(key.to_string())
                .or_default()
                .fx = Some(fx);
        }
        self.push_undo(before);
        self.mark_changed();
    }

    pub fn clear_fx(&mut self, key: &str) {
        self.set_fx(key, Vec::new());
    }

    pub fn set_grid(
        &mut self,
        step: Option<f32>,
        major: Option<f32>,
        snap: Option<bool>,
        guides: Option<bool>,
    ) {
        let grid = &mut self.doc.grid;
        if let Some(step) = step {
            grid.step = step.clamp(1.0, 64.0);
        }
        if let Some(major) = major {
            grid.major = major.clamp(grid.step, 512.0);
        }
        if let Some(snap) = snap {
            grid.snap = snap;
        }
        if let Some(guides) = guides {
            grid.guides = guides;
        }
        self.mark_changed();
    }

    pub fn grid(&self) -> &GridSettings {
        &self.doc.grid
    }

    pub fn next_instance_key(&self) -> String {
        let used: HashSet<&str> = self
            .doc
            .devices
            .values()
            .flat_map(|d| d.instances.iter().map(|i| i.key.as_str()))
            .collect();
        for n in 1..=9999 {
            let key = format!("inst_{n:04}");
            if !used.contains(key.as_str()) {
                return key;
            }
        }
        format!("inst_{}", self.doc.devices.len() + 1)
    }

    pub fn insert(
        &mut self,
        source: InstanceSource,
        parent: String,
        index: Option<usize>,
    ) -> String {
        let before = self.snapshot();
        let key = self.next_instance_key();
        let device = self.device_mut();
        let _ = device;
        let index = index.unwrap_or_else(|| {
            // Append by default; projection clamps to the resolved parent.
            9999
        });
        self.device_mut().instances.push(Instance {
            key: key.clone(),
            parent,
            index,
            source,
            overrides: NodeOverride::default(),
            extra: Default::default(),
        });
        self.push_undo(before);
        self.selected = vec![format!("instance:{key}")];
        self.mark_changed();
        key
    }

    pub fn insert_entry(
        &mut self,
        entry: &catalog::CatalogEntry,
        parent: String,
        index: Option<usize>,
        props: Option<Value>,
    ) -> Result<String, String> {
        let mut source = catalog::entry_source(entry)?;
        if let (InstanceSource::Kit { props: base, .. }, Some(extra)) = (&mut source, props) {
            merge_json(base, extra);
        }
        Ok(self.insert(source, parent, index))
    }

    pub fn delete(&mut self, key: &str) -> bool {
        if let Some(instance_key) = key.strip_prefix("instance:") {
            let before = self.snapshot();
            let device = self.device_mut();
            let before_len = device.instances.len();
            device.instances.retain(|i| i.key != instance_key);
            if device.instances.len() != before_len {
                self.push_undo(before);
                self.selected.clear();
                self.mark_changed();
                return true;
            }
            false
        } else {
            self.set_hidden(key, true);
            true
        }
    }

    pub fn duplicate(&mut self, key: &str) -> Option<String> {
        let instance_key = key.strip_prefix("instance:")?;
        let source = self
            .device()
            .instances
            .iter()
            .find(|i| i.key == instance_key)
            .cloned()?;
        let before = self.snapshot();
        let new_key = self.next_instance_key();
        let mut copy = source;
        copy.key = new_key.clone();
        copy.overrides.add_offset(8.0, 8.0);
        self.device_mut().instances.push(copy);
        self.push_undo(before);
        self.selected = vec![format!("instance:{new_key}")];
        self.mark_changed();
        Some(new_key)
    }

    pub fn begin_drag(
        &mut self,
        keys: Vec<String>,
        mode: DragMode,
        handle: Option<Handle>,
        pointer: [f32; 2],
        selectable: &[Selectable],
    ) {
        let mut start_offsets = HashMap::new();
        let mut start_rects = HashMap::new();
        for key in &keys {
            let rect = selectable
                .iter()
                .find(|s| &s.key == key)
                .map(|s| s.rect)
                .unwrap_or_default();
            start_rects.insert(key.clone(), rect);
            start_offsets.insert(key.clone(), current_offset(&self.device(), key));
        }
        self.drag = Some(DragState {
            mode,
            handle,
            keys,
            start_doc: self.snapshot(),
            start_pointer: pointer,
            start_offsets,
            start_rects,
            current_rect: None,
            delta: [0.0, 0.0],
            pixels_moved: 0.0,
        });
        self.guides.clear();
        self.spacings.clear();
        self.measurements.clear();
        self.overlay_dirty = true;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn drag_to(
        &mut self,
        pointer: [f32; 2],
        selectable: &[Selectable],
        parent_rect: Option<ComputedRect>,
        viewport: [f32; 2],
        safe: [f32; 4],
        allow_snap: bool,
        shift: bool,
    ) {
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let mut dx = pointer[0] - drag.start_pointer[0];
        let mut dy = pointer[1] - drag.start_pointer[1];
        let moved = (dx * dx + dy * dy).sqrt();
        if moved < 2.0 {
            return;
        }
        self.guides.clear();
        self.spacings.clear();
        self.measurements.clear();

        match drag.mode {
            DragMode::Move => {
                let rect = drag.start_rects.values().copied().fold(
                    None,
                    |acc: Option<ComputedRect>, r| {
                        Some(match acc {
                            None => r,
                            Some(a) => union(a, r),
                        })
                    },
                );
                if let Some(mut r) = rect {
                    r.x += dx;
                    r.y += dy;
                    if allow_snap && self.doc.grid.snap && !shift {
                        let snap = snap_rect(
                            r,
                            self.doc.grid.step,
                            selectable,
                            &drag.keys,
                            parent_rect,
                            viewport,
                            safe,
                            self.doc.grid.guides,
                        );
                        dx += snap.dx;
                        dy += snap.dy;
                        self.guides = snap.guides;
                        self.spacings = snap.spacings;
                        self.measurements = snap.measurements;
                    }
                    if let Some(primary) = drag.keys.last() {
                        if let Some(start) = drag.start_rects.get(primary) {
                            let mut current = *start;
                            current.x += dx;
                            current.y += dy;
                            drag_current_rect(self, current);
                        }
                    }
                }
                for key in top_level(&drag.keys) {
                    let start = drag.start_offsets.get(&key).copied().unwrap_or([0.0, 0.0]);
                    self.set_offset(&key, [start[0] + dx, start[1] + dy]);
                }
                self.drag.as_mut().unwrap().delta = [dx, dy];
                self.drag.as_mut().unwrap().pixels_moved = moved;
            }
            DragMode::Resize => {
                let Some(handle) = drag.handle else { return };
                let Some(key) = drag.keys.first().cloned() else {
                    return;
                };
                let Some(start) = drag.start_rects.get(&key).copied() else {
                    return;
                };
                let sign = handle.cursor_sign();
                let min = 8.0f32;
                let width_only = selectable
                    .iter()
                    .find(|s| s.key == key)
                    .map(|s| s.width_only)
                    .unwrap_or(false);
                let mut width = start.w;
                let mut height = start.h;
                if handle.resizes_width() {
                    width = (start.w + dx * sign[0]).max(min);
                    if shift && !width_only && handle.resizes_height() {
                        height = (start.h + dy * sign[1]).max(min);
                        let ratio = start.w / start.h.max(1.0);
                        if width / height > ratio {
                            height = width / ratio;
                        } else {
                            width = height * ratio;
                        }
                    }
                }
                if handle.resizes_height() && !width_only && !shift {
                    height = (start.h + dy * sign[1]).max(min);
                }
                if width_only {
                    height = start.h;
                }
                self.set_size_raw(&key, Some(width), Some(height));
                let mut current = start;
                current.w = width;
                current.h = height;
                if handle.resizes_width() && sign[0] < 0.0 {
                    current.x = start.x + (start.w - width);
                }
                if handle.resizes_height() && sign[1] < 0.0 {
                    current.y = start.y + (start.h - height);
                }
                drag_current_rect(self, current);
                self.drag.as_mut().unwrap().delta = [dx, dy];
                self.drag.as_mut().unwrap().pixels_moved = moved;
            }
        }
        if let Some(d) = self.drag.as_mut() {
            d.delta = [dx, dy];
        }
        self.overlay_dirty = true;
    }

    pub fn end_drag(&mut self) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        self.guides.clear();
        self.spacings.clear();
        self.measurements.clear();
        self.overlay_dirty = true;
        if self.doc != drag.start_doc {
            self.undo.push(drag.start_doc);
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.mark_changed();
            true
        } else {
            false
        }
    }

    pub fn cancel_drag(&mut self) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        self.doc = drag.start_doc;
        self.guides.clear();
        self.spacings.clear();
        self.measurements.clear();
        self.projection_dirty = true;
        self.overlay_dirty = true;
        true
    }

    pub fn apply_projection_meta(
        &mut self,
        stale: Vec<String>,
        collisions: Vec<String>,
        orphans: Vec<String>,
    ) {
        self.stale_keys = stale;
        self.orphan_instances = orphans;
        self.collision_keys = collisions.clone();
        self.warnings.retain(|w| w.code != "key_collision");
        if !collisions.is_empty() {
            self.warnings.push(DesignWarning::new(
                "key_collision",
                format!("{} design keys needed a ~n suffix", collisions.len()),
            ));
        }
    }

    pub fn hidden_selection(&self) -> bool {
        let Some(key) = self.primary() else {
            return false;
        };
        if let Some(instance_key) = key.strip_prefix("instance:") {
            self.device()
                .instances
                .iter()
                .find(|i| i.key == instance_key)
                .and_then(|i| i.overrides.hidden)
                .unwrap_or(false)
        } else {
            self.device()
                .nodes
                .get(key)
                .and_then(|o| o.hidden)
                .unwrap_or(false)
        }
    }

    pub fn state_json(
        &self,
        selection_rect: Option<ComputedRect>,
        selectable: &[Selectable],
    ) -> Value {
        let selection = selection_rect.map(|r| vec![r.x, r.y, r.w, r.h]);
        let primary = self.primary();
        let primary_rect =
            primary.and_then(|key| selectable.iter().find(|s| s.key == key).map(|s| s.rect));
        let frame = primary_rect.map(|r| vec![r.x, r.y, r.w, r.h]);
        let layers: Vec<Value> = selectable
            .iter()
            .rev()
            .take(500)
            .map(|s| {
                json!({
                    "key": s.key,
                    "id": s.id,
                    "depth": s.depth,
                    "selected": self.selected.iter().any(|key| key == &s.key),
                    "instance": s.instance,
                })
            })
            .collect();
        json!({
            "enabled": self.enabled,
            "preview": self.preview,
            "doc_path": self.doc_path.as_ref().map(|p| p.to_string_lossy().to_string()),
            "dirty": self.dirty(),
            "saved_at": self.saved_at,
            "writable": self.writable,
            "last_error": self.last_error,
            "selected": self.selected,
            "primary": primary,
            "frame": frame,
            "can_duplicate": primary.map(|k| k.starts_with("instance:")).unwrap_or(false),
            "selection_rect": selection,
            "layers": layers,
            "guides": self.guides.len(),
            "measurements": self.measurements.len(),
            "grid": {
                "step": self.doc.grid.step,
                "major": self.doc.grid.major,
                "snap": self.doc.grid.snap,
                "guides": self.doc.grid.guides,
                "visible": self.grid_visible,
            },
            "undo_depth": self.undo.len(),
            "redo_depth": self.redo.len(),
            "stale_keys": self.stale_keys,
            "orphan_instances": self.orphan_instances,
            "prunable": self.stale_keys.len() + self.orphan_instances.len(),
            "key_collisions": self.collision_keys,
            "autosave": self.autosave,
            "external_conflict": self.external_conflict,
            "warnings": self.warnings.iter().map(DesignWarning::to_json).collect::<Vec<_>>(),
            "library": { "running": self.library_running, "pid": self.library_pid },
            "device": self.device_id,
            "instances": self.device().instances.len(),
        })
    }
}

fn resolve_alias(key: &str, selectable: &[Selectable]) -> String {
    if selectable.iter().any(|s| s.key == key) {
        return key.to_string();
    }
    selectable
        .iter()
        .find(|s| s.id == key)
        .map(|s| s.key.clone())
        .unwrap_or_else(|| key.to_string())
}

fn selected_frames(keys: &[String], selectable: &[Selectable]) -> Vec<(String, ComputedRect)> {
    top_level(keys)
        .into_iter()
        .filter_map(|key| {
            selectable
                .iter()
                .find(|s| s.key == key)
                .map(|s| (key, s.rect))
        })
        .collect()
}

fn file_stamp(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

fn current_offset(device: &DeviceDesign, key: &str) -> [f32; 2] {
    if let Some(instance_key) = key.strip_prefix("instance:") {
        device
            .instances
            .iter()
            .find(|i| i.key == instance_key)
            .map(|i| i.overrides.offset())
            .unwrap_or([0.0, 0.0])
    } else {
        device
            .nodes
            .get(key)
            .map(NodeOverride::offset)
            .unwrap_or([0.0, 0.0])
    }
}

fn drag_current_rect(session: &mut DesignSession, rect: ComputedRect) {
    if let Some(drag) = session.drag.as_mut() {
        drag.current_rect = Some(rect);
    }
}

/// Drop selected descendants when an ancestor is also selected: a multi-select
/// move applies each root's translation once.
pub fn top_level(keys: &[String]) -> Vec<String> {
    keys.iter()
        .filter(|key| {
            !keys.iter().any(|other| {
                other != *key
                    && (key.starts_with(&format!("{other}/"))
                        || key.starts_with(&format!("{other}#")))
            })
        })
        .cloned()
        .collect()
}

pub fn union(a: ComputedRect, b: ComputedRect) -> ComputedRect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    let x2 = (a.x + a.w).max(b.x + b.w);
    let y2 = (a.y + a.h).max(b.y + b.h);
    ComputedRect {
        x,
        y,
        w: x2 - x,
        h: y2 - y,
        content_h: a.content_h.max(b.content_h),
        folded: a.folded || b.folded,
    }
}

#[derive(Clone, Debug, Default)]
pub struct SnapResult {
    pub dx: f32,
    pub dy: f32,
    pub guides: Vec<Guide>,
    pub spacings: Vec<SpacingBadge>,
    pub measurements: Vec<Measurement>,
}

/// Snap a dragged rect to the grid, parent box, sibling edges/centers,
/// equal sibling spacing and the screen/safe-area edges. Grid has priority;
/// sibling/parent/screen guides are only returned when they win for an axis.
#[allow(clippy::too_many_arguments)]
pub fn snap_rect(
    rect: ComputedRect,
    step: f32,
    selectable: &[Selectable],
    moving: &[String],
    parent_rect: Option<ComputedRect>,
    viewport: [f32; 2],
    safe: [f32; 4],
    guides_enabled: bool,
) -> SnapResult {
    let threshold = 6.0f32;
    let mut out = SnapResult::default();

    // Grid candidate: nearest line for the left/top edge.
    let grid_step = step.max(1.0);
    let grid_dx = (rect.x / grid_step).round() * grid_step - rect.x;
    let grid_dy = (rect.y / grid_step).round() * grid_step - rect.y;
    let mut best_dx = (grid_dx, grid_dx.abs());
    let mut best_dy = (grid_dy, grid_dy.abs());
    let mut guide_x: Option<(f32, f32, f32)> = None;
    let mut guide_y: Option<(f32, f32, f32)> = None;

    let moving_set: HashSet<&str> = moving.iter().map(String::as_str).collect();
    let primary_parent = moving
        .last()
        .and_then(|key| selectable.iter().find(|s| &s.key == key))
        .and_then(|s| s.parent_key.as_deref());
    let mut xs: Vec<f32> = Vec::new();
    let mut ys: Vec<f32> = Vec::new();
    for other in selectable {
        if moving_set.contains(other.key.as_str()) {
            continue;
        }
        if primary_parent.is_some() && other.parent_key.as_deref() != primary_parent {
            continue;
        }
        xs.extend([
            other.rect.x,
            other.rect.x + other.rect.w * 0.5,
            other.rect.x + other.rect.w,
        ]);
        ys.extend([
            other.rect.y,
            other.rect.y + other.rect.h * 0.5,
            other.rect.y + other.rect.h,
        ]);
    }
    if let Some(parent) = parent_rect {
        xs.extend([parent.x, parent.x + parent.w * 0.5, parent.x + parent.w]);
        ys.extend([parent.y, parent.y + parent.h * 0.5, parent.y + parent.h]);
    }
    xs.extend([
        0.0,
        viewport[0] * 0.5,
        viewport[0],
        safe[0],
        viewport[0] - safe[1],
    ]);
    ys.extend([
        safe[2],
        viewport[1] * 0.5,
        viewport[1] - safe[3],
        viewport[1],
    ]);

    let own_x = [rect.x, rect.x + rect.w * 0.5, rect.x + rect.w];
    let own_y = [rect.y, rect.y + rect.h * 0.5, rect.y + rect.h];
    for line in &xs {
        for edge in own_x {
            let delta = *line - edge;
            if delta.abs() <= threshold && delta.abs() < best_dx.1 {
                best_dx = (delta, delta.abs());
                guide_x = Some((*line, rect.y, rect.y + rect.h));
            }
        }
    }
    for line in &ys {
        for edge in own_y {
            let delta = *line - edge;
            if delta.abs() <= threshold && delta.abs() < best_dy.1 {
                best_dy = (delta, delta.abs());
                guide_y = Some((*line, rect.x, rect.x + rect.w));
            }
        }
    }

    // Grid wins when it is within the same threshold; this keeps an 8 pt step
    // authoritative and only lets stronger sibling alignment override it.
    if grid_dx.abs() <= step * 0.5 && grid_dx.abs() <= best_dx.1 {
        best_dx = (grid_dx, grid_dx.abs());
        guide_x = Some((rect.x + grid_dx, rect.y, rect.y + rect.h));
    }
    if grid_dy.abs() <= step * 0.5 && grid_dy.abs() <= best_dy.1 {
        best_dy = (grid_dy, grid_dy.abs());
        guide_y = Some((rect.y + grid_dy, rect.x, rect.x + rect.w));
    }

    // Equal-spacing candidates use the already-aligned frame, so alignment
    // and spacing never fight over the same axis in one pass.
    let aligned = shift_rect(rect, best_dx.0, best_dy.0);
    if guides_enabled {
        if let Some(dx) = spacing_snap(aligned, selectable, &moving_set, primary_parent, true) {
            if dx.abs() < best_dx.1 || best_dx.0 == 0.0 {
                best_dx.0 += dx;
                guide_x = None;
            }
        }
        if let Some(dy) = spacing_snap(aligned, selectable, &moving_set, primary_parent, false) {
            if dy.abs() < best_dy.1 || best_dy.0 == 0.0 {
                best_dy.0 += dy;
                guide_y = None;
            }
        }
    }

    out.dx = best_dx.0;
    out.dy = best_dy.0;
    if guides_enabled {
        if let Some((pos, from, to)) = guide_x {
            out.guides.push(Guide {
                vertical: true,
                pos,
                from,
                to,
            });
        }
        if let Some((pos, from, to)) = guide_y {
            out.guides.push(Guide {
                vertical: false,
                pos,
                from,
                to,
            });
        }
        let final_rect = shift_rect(rect, out.dx, out.dy);
        out.measurements =
            spacing_measurements(final_rect, selectable, &moving_set, primary_parent);
        for measurement in &out.measurements {
            out.spacings.push(SpacingBadge {
                x: (measurement.p0[0] + measurement.p1[0]) * 0.5,
                y: (measurement.p0[1] + measurement.p1[1]) * 0.5,
                text: measurement.text.clone(),
            });
        }
    }
    out
}

fn shift_rect(mut rect: ComputedRect, dx: f32, dy: f32) -> ComputedRect {
    rect.x += dx;
    rect.y += dy;
    rect
}

struct SpacingRow<'a> {
    left: Option<&'a Selectable>,
    right: Option<&'a Selectable>,
    refs: Vec<f32>,
}

/// Same-parent siblings that share the moving frame's row (horizontal gaps)
/// or column (vertical gaps), split into the nearest left/top and right/bottom
/// neighbour plus the stationary gaps used as equal-spacing references.
fn spacing_row<'a>(
    rect: ComputedRect,
    selectable: &'a [Selectable],
    moving: &HashSet<&str>,
    parent: Option<&str>,
    horizontal: bool,
) -> SpacingRow<'a> {
    let mut row: Vec<&Selectable> = selectable
        .iter()
        .filter(|s| !moving.contains(s.key.as_str()))
        .filter(|s| parent.is_none() || s.parent_key.as_deref() == parent)
        .filter(|s| {
            if horizontal {
                overlap(s.rect.y, s.rect.y + s.rect.h, rect.y, rect.y + rect.h)
            } else {
                overlap(s.rect.x, s.rect.x + s.rect.w, rect.x, rect.x + rect.w)
            }
        })
        .collect();
    row.sort_by(|a, b| {
        let aa = if horizontal { a.rect.x } else { a.rect.y };
        let bb = if horizontal { b.rect.x } else { b.rect.y };
        aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let start = if horizontal { rect.x } else { rect.y };
    let end = if horizontal {
        rect.x + rect.w
    } else {
        rect.y + rect.h
    };
    let size = |s: &Selectable| if horizontal { s.rect.w } else { s.rect.h };
    let origin = |s: &Selectable| if horizontal { s.rect.x } else { s.rect.y };
    let left = row
        .iter()
        .filter(|s| origin(s) + size(s) <= start + 0.5)
        .max_by(|a, b| {
            (origin(a) + size(a))
                .partial_cmp(&(origin(b) + size(b)))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .copied();
    let right = row
        .iter()
        .filter(|s| origin(s) >= end - 0.5)
        .min_by(|a, b| {
            origin(a)
                .partial_cmp(&origin(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .copied();
    let mut refs = Vec::new();
    for pair in row.windows(2) {
        let gap = origin(pair[1]) - (origin(pair[0]) + size(pair[0]));
        if gap >= 0.0 {
            refs.push(gap);
        }
    }
    SpacingRow { left, right, refs }
}

fn spacing_snap(
    rect: ComputedRect,
    selectable: &[Selectable],
    moving: &HashSet<&str>,
    parent: Option<&str>,
    horizontal: bool,
) -> Option<f32> {
    let row = spacing_row(rect, selectable, moving, parent, horizontal);
    let start = if horizontal { rect.x } else { rect.y };
    let end = if horizontal {
        rect.x + rect.w
    } else {
        rect.y + rect.h
    };
    let size = |s: &Selectable| if horizontal { s.rect.w } else { s.rect.h };
    let origin = |s: &Selectable| if horizontal { s.rect.x } else { s.rect.y };
    let left_gap = row
        .left
        .map(|s| start - (origin(s) + size(s)))
        .filter(|gap| *gap >= 0.0);
    let right_gap = row.right.map(|s| origin(s) - end).filter(|gap| *gap >= 0.0);
    let threshold = 6.0f32;
    let mut candidates: Vec<f32> = Vec::new();
    if let (Some(left), Some(right)) = (left_gap, right_gap) {
        // Bracketed: equalise both gaps around the midpoint.
        let delta = (right - left) * 0.5;
        if delta.abs() <= threshold {
            candidates.push(delta);
        }
    }
    if let Some(gap) = left_gap {
        if let Some(reference) = nearest(&row.refs, gap) {
            candidates.push(reference - gap);
        }
    }
    if let Some(gap) = right_gap {
        if let Some(reference) = nearest(&row.refs, gap) {
            candidates.push(gap - reference);
        }
    }
    candidates
        .into_iter()
        .filter(|delta| delta.abs() <= threshold)
        .min_by(|a, b| {
            a.abs()
                .partial_cmp(&b.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

fn spacing_measurements(
    rect: ComputedRect,
    selectable: &[Selectable],
    moving: &HashSet<&str>,
    parent: Option<&str>,
) -> Vec<Measurement> {
    let mut out = Vec::new();
    let horizontal = spacing_row(rect, selectable, moving, parent, true);
    let mid_y = |other: &ComputedRect| {
        let top = rect.y.max(other.y);
        let bottom = (rect.y + rect.h).min(other.y + other.h);
        if bottom > top {
            (top + bottom) * 0.5
        } else {
            rect.y + rect.h * 0.5
        }
    };
    if let Some(left) = horizontal.left {
        let y = mid_y(&left.rect);
        push_segment(&mut out, [left.rect.x + left.rect.w, y], [rect.x, y]);
    }
    if let Some(right) = horizontal.right {
        let y = mid_y(&right.rect);
        push_segment(&mut out, [rect.x + rect.w, y], [right.rect.x, y]);
    }
    let vertical = spacing_row(rect, selectable, moving, parent, false);
    let mid_x = |other: &ComputedRect| {
        let left = rect.x.max(other.x);
        let right = (rect.x + rect.w).min(other.x + other.w);
        if right > left {
            (left + right) * 0.5
        } else {
            rect.x + rect.w * 0.5
        }
    };
    if let Some(top) = vertical.left {
        let x = mid_x(&top.rect);
        push_segment(&mut out, [x, top.rect.y + top.rect.h], [x, rect.y]);
    }
    if let Some(bottom) = vertical.right {
        let x = mid_x(&bottom.rect);
        push_segment(&mut out, [x, rect.y + rect.h], [x, bottom.rect.y]);
    }
    out
}

fn push_segment(out: &mut Vec<Measurement>, p0: [f32; 2], p1: [f32; 2]) {
    let length = ((p1[0] - p0[0]).powi(2) + (p1[1] - p0[1]).powi(2)).sqrt();
    if length >= 0.5 {
        out.push(Measurement {
            p0,
            p1,
            text: format!("{length:.0}"),
        });
    }
}

fn overlap(a0: f32, a1: f32, b0: f32, b1: f32) -> bool {
    b1.min(a1) - a0.max(b0) > 0.0
}

fn nearest(values: &[f32], target: f32) -> Option<f32> {
    values.iter().copied().min_by(|a, b| {
        (*a - target)
            .abs()
            .partial_cmp(&(*b - target).abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

pub fn fx_from_action(action: &Value) -> Result<Vec<FxSpec>, String> {
    let kind = action
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("fx needs kind")?;
    let kind = catalog::fx_kind(kind).ok_or_else(|| format!("unknown effect '{kind}'"))?;
    let tone = action
        .get("tone")
        .and_then(|v| serde_json::from_value::<Tone>(v.clone()).ok());
    Ok(vec![FxSpec {
        kind,
        tone,
        active: true,
        ..Default::default()
    }])
}

pub fn doc_exists(path: &Path) -> bool {
    path.is_file()
}

fn merge_json(base: &mut Value, extra: Value) {
    match (base, extra) {
        (Value::Object(base), Value::Object(extra)) => {
            for (key, value) in extra {
                base.insert(key, value);
            }
        }
        (base, extra) => *base = extra,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selectable(key: &str, rect: ComputedRect) -> Selectable {
        Selectable {
            key: key.to_string(),
            id: key.rsplit('/').next().unwrap_or(key).to_string(),
            rect,
            depth: key.matches('/').count(),
            interactive: false,
            container: false,
            instance: false,
            parent_key: None,
            width_only: false,
        }
    }

    #[test]
    fn undo_redo_round_trips_and_is_bounded() {
        let mut session = DesignSession::empty("phone");
        let key = "root/a".to_string();
        session.move_by(&[key.clone()], 8.0, 0.0);
        assert_eq!(session.device().nodes[&key].dx, Some(8.0));
        assert_eq!(session.undo.len(), 1);
        assert!(session.undo());
        assert!(session.device().nodes.get(&key).is_none());
        assert!(session.redo());
        assert_eq!(session.device().nodes[&key].dx, Some(8.0));
    }

    #[test]
    fn undo_survives_fifty_committed_operations() {
        let mut session = DesignSession::empty("phone");
        let key = "root/a".to_string();
        for _ in 0..50 {
            session.move_by(std::slice::from_ref(&key), 1.0, 1.0);
        }
        assert_eq!(session.undo.len(), 50);
        assert_eq!(session.device().nodes[&key].dx, Some(50.0));
        assert_eq!(session.device().nodes[&key].dy, Some(50.0));
        for _ in 0..50 {
            assert!(session.undo());
        }
        assert!(session.device().nodes.get(&key).is_none());
        assert_eq!(session.redo.len(), 50);
        for _ in 0..50 {
            assert!(session.redo());
        }
        assert_eq!(session.device().nodes[&key].dx, Some(50.0));
    }

    #[test]
    fn selection_parent_and_multi_select() {
        let mut session = DesignSession::empty("phone");
        let list = vec![
            Selectable {
                parent_key: None,
                ..selectable(
                    "root",
                    ComputedRect {
                        x: 0.0,
                        y: 0.0,
                        w: 400.0,
                        h: 800.0,
                        content_h: 800.0,
                        folded: false,
                    },
                )
            },
            Selectable {
                parent_key: Some("root".to_string()),
                ..selectable(
                    "root/a",
                    ComputedRect {
                        x: 10.0,
                        y: 10.0,
                        w: 100.0,
                        h: 40.0,
                        content_h: 40.0,
                        folded: false,
                    },
                )
            },
        ];
        session.select(vec!["root/a".to_string()], false, &list);
        assert_eq!(session.selected, vec!["root/a"]);
        session.select(vec!["root".to_string()], true, &list);
        assert_eq!(session.selected.len(), 2);
        assert!(session.select_parent(&list));
        assert_eq!(session.selected, vec!["root"]);
    }

    fn rect(x: f32, y: f32, w: f32, h: f32) -> ComputedRect {
        ComputedRect {
            x,
            y,
            w,
            h,
            content_h: h,
            folded: false,
        }
    }

    #[test]
    fn align_edges_use_the_selection_bounds_and_one_undo() {
        let mut session = DesignSession::empty("phone");
        let list = vec![
            selectable("root/a", rect(10.0, 0.0, 20.0, 20.0)),
            selectable("root/b", rect(50.0, 10.0, 20.0, 20.0)),
            selectable("root/c", rect(100.0, 20.0, 20.0, 20.0)),
        ];
        let keys = vec![
            "root/a".to_string(),
            "root/b".to_string(),
            "root/c".to_string(),
        ];
        assert_eq!(session.align(&keys, AlignEdge::Left, &list).unwrap(), 2);
        assert_eq!(session.device().nodes["root/b"].dx, Some(-40.0));
        assert_eq!(session.device().nodes["root/c"].dx, Some(-90.0));
        assert_eq!(session.undo.len(), 1);

        session.align(&keys, AlignEdge::Bottom, &list).unwrap();
        // b and c already share the bottom edge; a moves down 20.
        assert_eq!(session.device().nodes["root/a"].dy, Some(20.0));
        assert_eq!(session.undo.len(), 2);
    }

    #[test]
    fn distribute_makes_equal_gaps_and_keeps_ends_fixed() {
        let mut session = DesignSession::empty("phone");
        let list = vec![
            selectable("root/a", rect(0.0, 0.0, 10.0, 10.0)),
            selectable("root/b", rect(20.0, 0.0, 10.0, 10.0)),
            selectable("root/c", rect(100.0, 0.0, 10.0, 10.0)),
        ];
        let keys = vec![
            "root/a".to_string(),
            "root/b".to_string(),
            "root/c".to_string(),
        ];
        assert_eq!(session.distribute(&keys, true, &list).unwrap(), 1);
        assert_eq!(session.device().nodes["root/b"].dx, Some(30.0));
        assert!(session.device().nodes.get("root/a").is_none());
        assert!(session.device().nodes.get("root/c").is_none());
    }

    #[test]
    fn equal_spacing_between_siblings_snaps_and_measures() {
        let moving: HashSet<&str> = ["root/mid"].into_iter().collect();
        let selectable = vec![
            selectable("root/left", rect(0.0, 0.0, 20.0, 20.0)),
            selectable("root/mid", rect(45.0, 0.0, 20.0, 20.0)),
            selectable("root/right", rect(96.0, 0.0, 20.0, 20.0)),
        ];
        // Gaps are 25 and 31; equalising moves the frame 3 pt right.
        let dx = spacing_snap(
            rect(45.0, 0.0, 20.0, 20.0),
            &selectable,
            &moving,
            None,
            true,
        );
        assert!((dx.unwrap_or(0.0) - 3.0).abs() < 0.01, "{dx:?}");
        let final_rect = rect(48.0, 0.0, 20.0, 20.0);
        let measurements = spacing_measurements(final_rect, &selectable, &moving, None);
        assert_eq!(measurements.len(), 2);
        assert_eq!(measurements[0].text, "28");
        assert_eq!(measurements[1].text, "28");
    }

    #[test]
    fn prune_removes_stale_overrides_and_orphan_instances_with_undo() {
        let mut session = DesignSession::empty("phone");
        session
            .device_mut()
            .nodes
            .insert("missing".to_string(), NodeOverride::default());
        session.device_mut().instances.push(Instance {
            key: "inst_0001".to_string(),
            parent: "gone".to_string(),
            index: 0,
            source: InstanceSource::Icon {
                name: "home".to_string(),
                size: 24.0,
                tone: Tone::default(),
                color: None,
            },
            overrides: NodeOverride::default(),
            extra: Default::default(),
        });
        session.apply_projection_meta(
            vec!["missing".to_string()],
            Vec::new(),
            vec!["inst_0001".to_string()],
        );
        assert_eq!(session.prune_stale(), 2);
        assert!(session.device().nodes.is_empty());
        assert!(session.device().instances.is_empty());
        assert_eq!(session.undo.len(), 1);
        assert!(session.undo());
        assert!(session.device().nodes.contains_key("missing"));
    }

    #[test]
    fn numeric_frame_edit_sets_offset_and_size_in_one_undo() {
        let mut session = DesignSession::empty("phone");
        session.set_offset("root/a", [5.0, 3.0]);
        session.undo.clear();
        assert!(session.set_frame(
            "root/a",
            rect(10.0, 10.0, 40.0, 20.0),
            Some(20.0),
            Some(8.0),
            Some(80.0),
            Some(64.0),
        ));
        let over = &session.device().nodes["root/a"];
        assert_eq!(over.dx, Some(15.0));
        assert_eq!(over.dy, Some(1.0));
        assert_eq!(over.width, Some(80.0));
        assert_eq!(over.height, Some(64.0));
        assert_eq!(session.undo.len(), 1);
    }

    #[test]
    fn autosave_writes_once_and_clears_dirty() {
        let dir = std::env::temp_dir().join(format!(
            "sofuu-design-autosave-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.design.json");
        let mut session = DesignSession::empty("phone");
        session.set_doc_path(path.clone());
        session.set_autosave(true);
        session.move_by(&["root/a".to_string()], 8.0, 0.0);
        assert!(session.dirty());
        assert!(session.autosave_now().unwrap());
        assert!(!session.dirty());
        assert!(path.is_file());
        let saved = DesignDoc::load(&path).unwrap();
        assert_eq!(saved.doc.devices["phone"].nodes["root/a"].dx, Some(8.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn external_change_reloads_when_clean_and_conflicts_when_dirty() {
        let dir = std::env::temp_dir().join(format!(
            "sofuu-design-reload-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.design.json");
        let mut doc = DesignDoc::default();
        doc.save_atomic(&path).unwrap();
        let mut session = DesignSession::loaded(doc, path.clone(), "phone", true);
        session.set_autosave(false);

        std::thread::sleep(std::time::Duration::from_millis(20));
        let mut changed = DesignDoc::default();
        changed.grid.step = 16.0;
        changed.save_atomic(&path).unwrap();
        assert!(session.poll_external().unwrap());
        assert_eq!(session.doc.grid.step, 16.0);
        assert!(session.external_stamp.is_some());

        session.move_by(&["root/a".to_string()], 4.0, 0.0);
        std::thread::sleep(std::time::Duration::from_millis(20));
        let mut third = DesignDoc::default();
        third.grid.step = 4.0;
        third.save_atomic(&path).unwrap();
        assert!(!session.poll_external().unwrap());
        assert!(session.external_conflict);
        assert_eq!(session.doc.grid.step, 16.0, "local edits are not clobbered");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn drag_commit_records_one_undo_and_cancel_restores() {
        let mut session = DesignSession::empty("phone");
        let rect = ComputedRect {
            x: 10.0,
            y: 10.0,
            w: 100.0,
            h: 40.0,
            content_h: 40.0,
            folded: false,
        };
        let list = vec![selectable("root/a", rect)];
        session.begin_drag(
            vec!["root/a".to_string()],
            DragMode::Move,
            None,
            [20.0, 20.0],
            &list,
        );
        session.drag_to(
            [40.0, 20.0],
            &list,
            None,
            [400.0, 800.0],
            [0.0; 4],
            false,
            false,
        );
        assert!(session.end_drag());
        assert_eq!(session.undo.len(), 1);
        assert!(session.cancel_drag() == false);

        session.begin_drag(
            vec!["root/a".to_string()],
            DragMode::Move,
            None,
            [20.0, 20.0],
            &list,
        );
        session.drag_to(
            [80.0, 20.0],
            &list,
            None,
            [400.0, 800.0],
            [0.0; 4],
            false,
            false,
        );
        session.cancel_drag();
        assert_eq!(session.device().nodes["root/a"].dx, Some(20.0));
    }
}
