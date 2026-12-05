//! Emulator Design Mode: sidecar design documents, projection, overlay,
//! session commands, catalog and the library view model.
//!
//! The module is engine-native: all math and rendering data are Rust, the
//! overlay is a second `DrawList`, and automation reaches it through typed
//! commands. It is never linked into app binaries' C ABI.

pub mod catalog;
pub mod doc;
pub mod export;
pub mod key;
pub mod library;
pub mod overlay;
pub mod panel;
pub mod project;
pub mod session;

pub use catalog::{CatalogEntry, CatalogKind};
pub use doc::{
    DesignDoc, DesignWarning, DeviceDesign, GridSettings, Instance, InstanceSource, NodeOverride,
};
pub use export::{DesignExport, ExportFormat, ExportInstance, ExportNode, ExportOrder};
pub use library::{LibraryState, LibraryTab};
pub use overlay::{build as build_overlay, OverlayContext};
pub use panel::DesignPanel;
pub use project::{project, Projection};
pub use session::{
    AlignEdge, DesignSession, DragMode, Guide, Handle, Measurement, Selectable, SnapResult,
    SpacingBadge,
};

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Load-time configuration threaded from the emulator CLI.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DesignConfig {
    /// Start with editing enabled (`--design`).
    pub enabled: bool,
    /// Explicit document path (`--design-doc`); otherwise the app sibling.
    pub doc_path: Option<PathBuf>,
    /// Do not load a document at all (`--no-design-doc`).
    pub no_doc: bool,
    /// Initial grid step (`--design-grid`).
    pub grid_step: Option<f32>,
    /// Start with snapping disabled (`--design-no-snap`).
    pub no_snap: bool,
    /// Save automatically after committed edits (`--design-autosave`).
    pub autosave: bool,
    /// Device preset id used for the document section.
    pub device_id: String,
    /// Informational app entry path stored in the document.
    pub app: String,
}
