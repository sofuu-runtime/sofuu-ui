//! Shared library view model and Scene builder.
//!
//! The `sofuu-library` binary and unit tests both call this module; no window
//! or OS API is required to build/filter the catalog.

use crate::ir::{Align, Axis, BoxStyle, Insets, Node, NodeKind, Scene, SizeSpec};
use crate::theme::{Theme, ThemeMode};

use super::catalog::{self, CatalogEntry, CatalogKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryTab {
    Components,
    Effects,
    Icons,
}

impl LibraryTab {
    pub fn index(self) -> usize {
        match self {
            LibraryTab::Components => 0,
            LibraryTab::Effects => 1,
            LibraryTab::Icons => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => LibraryTab::Effects,
            2 => LibraryTab::Icons,
            _ => LibraryTab::Components,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LibraryState {
    pub tab: LibraryTab,
    pub query: String,
    pub focus: usize,
    pub hovered: Option<String>,
    pub theme: ThemeMode,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            tab: LibraryTab::Components,
            query: String::new(),
            focus: 0,
            hovered: None,
            theme: ThemeMode::Light,
        }
    }
}

impl LibraryState {
    pub fn entries(&self) -> Vec<CatalogEntry> {
        let all = catalog::entries(self.theme);
        all.into_iter()
            .filter(|entry| match self.tab {
                LibraryTab::Components => {
                    matches!(entry.kind, CatalogKind::Kit | CatalogKind::Core)
                }
                LibraryTab::Effects => entry.kind == CatalogKind::Fx,
                LibraryTab::Icons => entry.kind == CatalogKind::Icon,
            })
            .filter(|entry| entry.matches(&self.query))
            .collect()
    }

    pub fn focused_entry(&self) -> Option<CatalogEntry> {
        let entries = self.entries();
        entries
            .get(self.focus.min(entries.len().saturating_sub(1)))
            .cloned()
    }

    pub fn pick_source(&self, entry_id: &str) -> Option<super::doc::InstanceSource> {
        let entry = catalog::find(entry_id)?;
        catalog::entry_source(&entry).ok()
    }
}

pub fn build_scene(state: &LibraryState) -> Scene {
    let theme = Theme::for_mode(state.theme);
    let entries = state.entries();
    let tiles: Vec<Node> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| tile(state, &theme, entry, index))
        .collect();
    let body = Node::new(
        "library-body",
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 10.0,
            fold_width: None,
            scrollable: true,
            interactive: false,
            style: None,
            children: vec![Node::new(
                "library-grid",
                NodeKind::Grid {
                    columns: 2,
                    min_col_width: 200.0,
                    gap: 12.0,
                    style: None,
                    children: tiles,
                },
            )],
        },
    )
    .with_size(SizeSpec::Fill(1.0), SizeSpec::Fill(1.0));

    let header = Node::new(
        "library-header",
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 12.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: None,
            children: vec![
                text("library-title", "Sofuu Library", 18.0, 700),
                Node::new("library-spacer", NodeKind::Spacer)
                    .with_size(SizeSpec::Fill(1.0), SizeSpec::Auto),
                Node::new(
                    "library-search",
                    NodeKind::Input {
                        value: state.query.clone(),
                        placeholder: "Search".to_string(),
                        tone: Default::default(),
                        keyboard: Default::default(),
                        prefix_icon: Some("search".to_string()),
                        clearable: true,
                        error: None,
                    },
                )
                .with_size(SizeSpec::Px(200.0), SizeSpec::Auto),
            ],
        },
    );

    let tabs = Node::new(
        "library-tabs",
        NodeKind::Segmented {
            active: state.tab.index(),
            options: vec![
                "Components".to_string(),
                "Effects".to_string(),
                "Icons".to_string(),
            ],
        },
    );

    let footer = text(
        "library-footer",
        "Click a tile to place it in the emulator · Esc cancels placement",
        11.0,
        400,
    );

    let root = Node::new(
        "library-root",
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 12.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: None,
            children: vec![header, tabs, body, footer],
        },
    )
    .with_padding(Insets::all(16.0));

    Scene::new("Sofuu Library", state.theme, root)
}

fn tile(state: &LibraryState, theme: &Theme, entry: &CatalogEntry, index: usize) -> Node {
    let hovered = state.hovered.as_deref() == Some(entry.id.as_str());
    let mut preview = match entry.kind {
        CatalogKind::Fx => catalog::preview_node(entry, state.theme),
        CatalogKind::Icon => {
            let icon = catalog::preview_node(entry, state.theme);
            Node::new(
                format!("tile-center-{index}"),
                NodeKind::Container {
                    axis: Axis::Row,
                    align: Align::Center,
                    gap: 8.0,
                    fold_width: None,
                    scrollable: false,
                    interactive: false,
                    style: None,
                    children: vec![
                        icon,
                        text(&format!("tile-icon-{index}"), &entry.label, 12.0, 500),
                    ],
                },
            )
        }
        _ => catalog::preview_scene_node(entry, state.theme),
    };
    /* The catalog is a picker, not a running app: animated previews (shimmer,
     * pulse, indeterminate) would keep the library window at 60 Hz while idle.
     * They light up on hover only. */
    if !hovered {
        preview.visit_mut(&mut |node| node.fx.clear());
    }
    let preview = Node::new(
        format!("tile-preview-{index}"),
        NodeKind::Surface {
            style: BoxStyle::card(8.0).with_bg(theme.surface_0),
            interactive: false,
            child: Some(Box::new(preview)),
        },
    )
    .with_size(SizeSpec::Fill(1.0), SizeSpec::Px(92.0));

    let label = Node::new(
        format!("tile-label-row-{index}"),
        NodeKind::Container {
            axis: Axis::Row,
            align: Align::Center,
            gap: 6.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: None,
            children: vec![
                text(&format!("tile-label-{index}"), &entry.label, 12.5, 600),
                Node::new(format!("tile-fill-{index}"), NodeKind::Spacer)
                    .with_size(SizeSpec::Fill(1.0), SizeSpec::Auto),
                text(
                    &format!("tile-category-{index}"),
                    &entry.category,
                    10.5,
                    400,
                ),
            ],
        },
    );

    let inner = Node::new(
        format!("tile-inner-{index}"),
        NodeKind::Container {
            axis: Axis::Column,
            align: Align::Stretch,
            gap: 8.0,
            fold_width: None,
            scrollable: false,
            interactive: false,
            style: None,
            children: vec![preview, label],
        },
    );
    Node::new(
        format!("tile:{}", entry.id),
        NodeKind::Surface {
            style: BoxStyle::card(10.0)
                .with_bg(if hovered {
                    theme.surface_2
                } else {
                    theme.surface_1
                })
                .with_border(Some(theme.border), 1.0),
            interactive: true,
            child: Some(Box::new(inner)),
        },
    )
    .with_padding(Insets::all(10.0))
}

fn text(id: &str, content: &str, size: f32, weight: u16) -> Node {
    Node::new(
        id,
        NodeKind::Text {
            content: content.to_string(),
            size,
            color: None,
            mono: false,
            wrap: false,
            weight,
            family: None,
        },
    )
}

/// Walk a library scene for the tile under a click id (`tile:<entry>`).
pub fn entry_for_click(id: &str) -> Option<String> {
    id.strip_prefix("tile:").map(str::to_string)
}

pub fn tab_for_click(index: usize) -> LibraryTab {
    LibraryTab::from_index(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::UiEngine;
    use crate::draw::DrawList;

    #[test]
    fn scene_builds_and_compiles_for_every_tab() {
        for tab in [
            LibraryTab::Components,
            LibraryTab::Effects,
            LibraryTab::Icons,
        ] {
            let state = LibraryState {
                tab,
                ..Default::default()
            };
            let mut engine = UiEngine::new(build_scene(&state), [560.0, 720.0]);
            let mut dl = DrawList::new();
            let status = engine.tick_and_compile(0.016, &mut dl);
            assert!(status.compiled, "{tab:?}");
            assert!(!dl.quads.is_empty(), "{tab:?}");
            assert!(!dl.glyphs.is_empty(), "{tab:?}");
        }
    }

    #[test]
    fn search_filters_components_and_icons() {
        let mut state = LibraryState::default();
        state.query = "card".to_string();
        let entries = state.entries();
        assert!(entries.iter().any(|e| e.id == "kit:card"));
        assert!(entries.iter().all(|e| e.matches("card")));

        state.tab = LibraryTab::Icons;
        state.query = "home".to_string();
        let entries = state.entries();
        assert!(entries.iter().any(|e| e.id == "icon:home"));
    }

    #[test]
    fn previews_are_static_and_the_window_settles() {
        for tab in [
            LibraryTab::Components,
            LibraryTab::Effects,
            LibraryTab::Icons,
        ] {
            let mut scene = build_scene(&LibraryState {
                tab,
                ..Default::default()
            });
            let mut with_fx = 0;
            scene.root.visit_mut(&mut |node| {
                if !node.fx.is_empty() {
                    with_fx += 1;
                }
            });
            assert_eq!(with_fx, 0, "{tab:?} previews must be static when idle");
            let mut engine = UiEngine::new(scene, [560.0, 720.0]);
            let mut dl = DrawList::new();
            for _ in 0..180 {
                engine.tick_and_compile(1.0 / 60.0, &mut dl);
            }
            assert!(
                !engine.is_dirty_or_animating(),
                "{tab:?} must settle so the library idles at 0.0% CPU"
            );
        }
    }

    #[test]
    fn tile_click_resolves_back_to_an_entry() {
        assert_eq!(
            entry_for_click("tile:kit:card").as_deref(),
            Some("kit:card")
        );
        assert!(entry_for_click("nope").is_none());
    }
}
