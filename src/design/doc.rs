//! Versioned, human-readable design documents (sidecar over an app scene).
//!
//! A design document is a **diff**, never a second layout language. It stores
//! per-device node overrides and inserted instances; the app scene remains the
//! base layout. Unknown object fields are retained so a newer writer's data
//! survives an older reader's save.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fx::FxSpec;
use crate::ir::Node;
use crate::theme::Tone;

pub const DESIGN_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridSettings {
    pub step: f32,
    pub major: f32,
    pub snap: bool,
    pub guides: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            step: 8.0,
            major: 64.0,
            snap: true,
            guides: true,
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NodeOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dx: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dy: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<i32>,
    /// `Some(vec![])` explicitly clears app effects; `None` leaves them alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fx: Option<Vec<FxSpec>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl NodeOverride {
    pub fn is_empty(&self) -> bool {
        self.dx.is_none()
            && self.dy.is_none()
            && self.width.is_none()
            && self.height.is_none()
            && self.hidden.is_none()
            && self.order.is_none()
            && self.fx.is_none()
            && self.extra.is_empty()
    }

    pub fn offset(&self) -> [f32; 2] {
        [self.dx.unwrap_or(0.0), self.dy.unwrap_or(0.0)]
    }

    pub fn add_offset(&mut self, dx: f32, dy: f32) {
        if dx != 0.0 {
            self.dx = Some(self.dx.unwrap_or(0.0) + dx);
        }
        if dy != 0.0 {
            self.dy = Some(self.dy.unwrap_or(0.0) + dy);
        }
    }

    fn prune(&mut self) {
        if self.dx == Some(0.0) && self.dy == Some(0.0) {
            self.dx = None;
            self.dy = None;
        }
        if self.hidden == Some(false) {
            self.hidden = None;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum InstanceSource {
    Kit {
        widget: String,
        #[serde(default)]
        props: Value,
    },
    Node {
        node: Node,
    },
    Icon {
        name: String,
        #[serde(default = "default_icon_size")]
        size: f32,
        #[serde(default)]
        tone: Tone,
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<u32>,
    },
}

fn default_icon_size() -> f32 {
    24.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Instance {
    pub key: String,
    pub parent: String,
    pub index: usize,
    pub source: InstanceSource,
    pub overrides: NodeOverride,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Instance {
    fn default() -> Self {
        Self {
            key: String::new(),
            parent: String::new(),
            index: 0,
            source: InstanceSource::Kit {
                widget: "card".to_string(),
                props: Value::Null,
            },
            overrides: NodeOverride::default(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceDesign {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub nodes: BTreeMap<String, NodeOverride>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub instances: Vec<Instance>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesignDoc {
    pub version: u32,
    pub app: String,
    pub grid: GridSettings,
    pub devices: BTreeMap<String, DeviceDesign>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for DesignDoc {
    fn default() -> Self {
        Self {
            version: DESIGN_VERSION,
            app: String::new(),
            grid: GridSettings::default(),
            devices: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DesignWarning {
    pub code: String,
    pub message: String,
}

impl DesignWarning {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }

    pub fn to_json(&self) -> Value {
        serde_json::json!({ "code": self.code, "message": self.message })
    }
}

#[derive(Clone, Debug)]
pub struct LoadedDoc {
    pub doc: DesignDoc,
    pub path: PathBuf,
    pub raw: String,
    pub warnings: Vec<DesignWarning>,
    /// `false` when the on-disk document used an unknown schema version.
    pub writable: bool,
}

impl DesignDoc {
    /// Merge the shared `default` section with one device section.
    ///
    /// Instances from the device section replace (never concatenate with) the
    /// defaults. Node overrides are merged per key.
    pub fn merged_device(&self, device: &str) -> DeviceDesign {
        let mut out = self.devices.get("default").cloned().unwrap_or_default();
        if device != "default" {
            if let Some(specific) = self.devices.get(device) {
                for (key, over) in &specific.nodes {
                    out.nodes.insert(key.clone(), over.clone());
                }
                if !specific.instances.is_empty() {
                    out.instances = specific.instances.clone();
                }
                for (key, value) in &specific.extra {
                    out.extra.insert(key.clone(), value.clone());
                }
            }
        }
        out
    }

    pub fn device_mut(&mut self, device: &str) -> &mut DeviceDesign {
        self.devices.entry(device.to_string()).or_default()
    }

    pub fn pretty(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string());
        text.push('\n');
        text
    }

    /// Parse a document, preserving unknown fields. Unknown versions load but
    /// are reported read-only by the caller.
    pub fn parse(raw: &str) -> Result<(DesignDoc, bool), serde_json::Error> {
        let doc: DesignDoc = serde_json::from_str(raw)?;
        let writable = doc.version <= DESIGN_VERSION;
        Ok((doc, writable))
    }

    pub fn load(path: &Path) -> Result<LoadedDoc, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        match Self::parse(&raw) {
            Ok((doc, writable)) => Ok(LoadedDoc {
                doc,
                path: path.to_path_buf(),
                raw,
                warnings: Vec::new(),
                writable,
            }),
            Err(error) => {
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let backup = path.with_file_name(format!(
                    "{}.invalid-{stamp}.json",
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("design")
                ));
                let _ = fs::copy(path, &backup);
                Err(format!(
                    "invalid design document {}: {error} (quarantined as {})",
                    path.display(),
                    backup.display()
                ))
            }
        }
    }

    /// Atomic save: temp file in the same directory, `fsync`, previous file
    /// copied to `.bak` (best effort), then rename over the destination.
    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("invalid design path {}", path.display()))?;
        let tmp = path.with_file_name(format!(
            ".{file_name}.tmp-{}-{}",
            std::process::id(),
            SAVE_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let bytes = self.pretty();
        {
            let mut file =
                fs::File::create(&tmp).map_err(|e| format!("create {}: {e}", tmp.display()))?;
            file.write_all(bytes.as_bytes())
                .map_err(|e| format!("write {}: {e}", tmp.display()))?;
            file.sync_all()
                .map_err(|e| format!("sync {}: {e}", tmp.display()))?;
        }
        if path.exists() {
            let bak = path.with_extension(format!(
                "{}.bak",
                path.extension().and_then(|s| s.to_str()).unwrap_or("json")
            ));
            let _ = fs::copy(path, bak);
        }
        fs::rename(&tmp, path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("rename {} -> {}: {e}", tmp.display(), path.display())
        })
    }
}

/// Default sidecar path next to an app entry (`build/x.bundle.js` →
/// `build/x.bundle.design.json`).
pub fn default_doc_path(app: &str) -> PathBuf {
    let path = Path::new(app);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("app");
    let mut out = path.to_path_buf();
    out.set_file_name(format!("{stem}.design.json"));
    out
}

pub fn saved_at_label() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let minutes = (secs / 60) % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// Drop zero-valued overrides so a saved document stays a minimal diff.
pub fn prune_device(device: &mut DeviceDesign) {
    for over in device.nodes.values_mut() {
        over.prune();
    }
    device.nodes.retain(|_, over| !over.is_empty());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::NodeKind;

    #[test]
    fn round_trip_preserves_unknown_fields() {
        let raw = r#"{
            "version": 1,
            "app": "a.js",
            "grid": { "step": 8, "major": 64, "snap": true, "guides": true, "future": 7 },
            "devices": {
                "default": { "nodes": {}, "instances": [] },
                "phone": {
                    "nodes": { "root/a": { "dy": 8, "future_override": true } },
                    "instances": [],
                    "future_device": { "x": 1 }
                }
            },
            "future_top": [1, 2]
        }"#;
        let (doc, writable) = DesignDoc::parse(raw).unwrap();
        assert!(writable);
        let text = doc.pretty();
        assert!(text.contains("future_top"));
        assert!(text.contains("future_override"));
        assert!(text.contains("future_device"));
        assert!(text.contains("\"future\": 7"));
    }

    #[test]
    fn device_merge_prefers_specific_nodes_and_instances() {
        let (doc, _) = DesignDoc::parse(
            r#"{
                "version": 1,
                "devices": {
                    "default": {
                        "nodes": { "a": { "dx": 1 }, "b": { "dy": 2 } },
                        "instances": [{ "key": "inst_0001", "parent": "root",
                            "index": 0, "source": { "kind": "icon", "name": "home" } }]
                    },
                    "phone": {
                        "nodes": { "b": { "dy": 9 } },
                        "instances": [{ "key": "inst_0002", "parent": "root",
                            "index": 0, "source": { "kind": "icon", "name": "bell" } }]
                    }
                }
            }"#,
        )
        .unwrap();
        let merged = doc.merged_device("phone");
        assert_eq!(merged.nodes["a"].dx, Some(1.0));
        assert_eq!(merged.nodes["b"].dy, Some(9.0));
        assert_eq!(merged.instances.len(), 1);
        assert_eq!(merged.instances[0].key, "inst_0002");
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sofuu-design-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn invalid_document_is_quarantined_and_not_replaced() {
        let dir = temp_dir("invalid");
        let path = dir.join("app.design.json");
        let raw = "{ this is not json";
        fs::write(&path, raw).unwrap();
        let error = DesignDoc::load(&path).unwrap_err();
        assert!(error.contains("quarantined"), "{error}");
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        let quarantined: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".invalid-"))
            .collect();
        assert_eq!(quarantined.len(), 1);
        assert_eq!(fs::read_to_string(quarantined[0].path()).unwrap(), raw);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn newer_document_versions_load_read_only() {
        let (doc, writable) = DesignDoc::parse(r#"{"version": 99}"#).unwrap();
        assert_eq!(doc.version, 99);
        assert!(!writable);
    }

    #[test]
    fn atomic_save_replaces_the_file_and_keeps_a_backup() {
        let dir = temp_dir("save");
        let path = dir.join("app.design.json");
        let mut doc = DesignDoc::default();
        doc.save_atomic(&path).unwrap();
        let first = fs::read_to_string(&path).unwrap();
        doc.grid.step = 4.0;
        doc.save_atomic(&path).unwrap();
        let second = fs::read_to_string(&path).unwrap();
        assert!(second.contains("\"step\": 4.0"), "{second}");
        let bak = path.with_extension("json.bak");
        assert_eq!(fs::read_to_string(&bak).unwrap(), first);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_atomic_saves_leave_a_valid_document() {
        let dir = temp_dir("race");
        let path = dir.join("app.design.json");
        std::thread::scope(|scope| {
            for step in [4.0f32, 8.0, 16.0, 32.0] {
                let path = path.clone();
                scope.spawn(move || {
                    let mut doc = DesignDoc::default();
                    doc.grid.step = step;
                    for _ in 0..8 {
                        doc.save_atomic(&path).unwrap();
                    }
                });
            }
        });
        let text = fs::read_to_string(&path).unwrap();
        let (doc, writable) = DesignDoc::parse(&text).unwrap();
        assert!(writable);
        assert!([4.0, 8.0, 16.0, 32.0].contains(&doc.grid.step));
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn raw_node_instance_round_trips() {
        let instance = Instance {
            key: "inst_0003".to_string(),
            parent: "root".to_string(),
            index: 2,
            source: InstanceSource::Node {
                node: Node::new(
                    "raw".to_string(),
                    NodeKind::Text {
                        content: "Hi".to_string(),
                        size: 13.0,
                        color: None,
                        mono: false,
                        wrap: false,
                        weight: 400,
                        family: None,
                    },
                ),
            },
            overrides: NodeOverride::default(),
            extra: BTreeMap::new(),
        };
        let text = serde_json::to_string(&instance).unwrap();
        let back: Instance = serde_json::from_str(&text).unwrap();
        assert_eq!(instance, back);
    }
}
