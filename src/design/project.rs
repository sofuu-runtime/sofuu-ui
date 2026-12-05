//! Projection of a design document over a base app scene.
//!
//! The app scene stays the source of truth. Projection clones it, stamps
//! stable design keys, applies per-device overrides (translation, size,
//! paint-hide, order, effects) and inserts design instances. Layout then runs
//! on the effective scene exactly as it does for an app-owned tree.

use std::collections::{BTreeMap, HashMap};

use crate::ir::{Node, NodeKind, Scene, SizeSpec};

use super::catalog;
use super::doc::{DesignWarning, DeviceDesign, Instance, InstanceSource, NodeOverride};
use super::key::{self, KeyEntry};

#[derive(Clone, Debug)]
pub struct Projection {
    pub scene: Scene,
    pub warnings: Vec<DesignWarning>,
    pub stale_keys: Vec<String>,
    pub orphan_instances: Vec<String>,
    pub collision_keys: Vec<String>,
    pub keys: Vec<KeyEntry>,
}

impl Default for Projection {
    fn default() -> Self {
        Self {
            scene: Scene::new(
                "",
                crate::theme::ThemeMode::Light,
                Node::new("", NodeKind::Spacer),
            ),
            warnings: Vec::new(),
            stale_keys: Vec::new(),
            orphan_instances: Vec::new(),
            collision_keys: Vec::new(),
            keys: Vec::new(),
        }
    }
}

impl Projection {
    pub fn key_for_id(&self, id: &str) -> Option<&str> {
        self.keys
            .iter()
            .find(|k| k.id == id)
            .map(|k| k.key.as_str())
    }
}

/// Build the effective scene for one device section.
pub fn project(base: &Scene, device: &DeviceDesign) -> Projection {
    let mut out = Projection {
        scene: base.clone(),
        ..Projection::default()
    };
    out.scene.root.design_key = None;
    out.scene.root.design_offset = [0.0; 2];
    out.scene.root.design_hidden = false;

    let entries = key::walk(&out.scene.root);
    out.collision_keys = entries
        .iter()
        .filter(|e| e.key.contains('~'))
        .map(|e| e.key.clone())
        .collect();
    KeyIndex::stamp(&mut out.scene.root, &entries);

    let index = KeyIndex::new(&entries);
    for (design_key, over) in &device.nodes {
        let Some(path) = index.path(design_key) else {
            out.stale_keys.push(design_key.clone());
            continue;
        };
        if let Some(node) = key::node_at_path_mut(&mut out.scene.root, path) {
            apply_override(node, over);
        }
    }

    apply_orders(&mut out.scene.root, &index, device);

    let mut instance_keys = Vec::new();
    for instance in &device.instances {
        let Some(parent_path) = index.path(&instance.parent) else {
            out.orphan_instances.push(instance.key.clone());
            out.warnings.push(DesignWarning::new(
                "orphan_instance",
                format!(
                    "instance '{}' targets missing parent '{}'",
                    instance.key, instance.parent
                ),
            ));
            continue;
        };
        let Some(parent) = key::node_at_path_mut(&mut out.scene.root, parent_path) else {
            continue;
        };
        match build_instance(instance, base.theme) {
            Ok(mut node) => {
                apply_override(&mut node, &instance.overrides);
                node.design_key = Some(format!("instance:{}", instance.key));
                let slot = instance.index.min(key::child_count(parent));
                insert_child(parent, slot, node);
                instance_keys.push(format!("instance:{}", instance.key));
            }
            Err(error) => out.warnings.push(DesignWarning::new(
                "instance_build_failed",
                format!("instance '{}': {error}", instance.key),
            )),
        }
    }

    out.keys = entries;
    for key in instance_keys {
        out.keys.push(KeyEntry {
            key: key.clone(),
            path: Vec::new(),
            id: format!("__design_{}", key.trim_start_matches("instance:")),
            depth: 0,
            fallback: false,
        });
    }
    out
}

struct KeyIndex<'a> {
    entries: &'a [KeyEntry],
    by_key: HashMap<&'a str, &'a KeyEntry>,
}

impl<'a> KeyIndex<'a> {
    fn new(entries: &'a [KeyEntry]) -> Self {
        let by_key = entries.iter().map(|e| (e.key.as_str(), e)).collect();
        Self { entries, by_key }
    }

    fn stamp(node: &mut Node, entries: &[KeyEntry]) {
        Self::stamp_inner(node, &mut Vec::new(), entries);
    }

    fn stamp_inner(node: &mut Node, path: &mut Vec<usize>, entries: &[KeyEntry]) {
        if node.design_key.is_none() {
            if let Some(entry) = entries.iter().find(|e| e.path == *path && e.id == node.id) {
                node.design_key = Some(entry.key.clone());
            }
        }
        let n = key::child_count(node);
        for slot in 0..n {
            path.push(slot);
            if let Some(child) = key::child_mut(node, slot) {
                Self::stamp_inner(child, path, entries);
            }
            path.pop();
        }
    }

    fn path(&self, design_key: &str) -> Option<&'a [usize]> {
        self.by_key.get(design_key).map(|e| e.path.as_slice())
    }

    fn entry(&self, design_key: &str) -> Option<&'a KeyEntry> {
        self.by_key.get(design_key).copied()
    }

    #[allow(dead_code)]
    fn all(&self) -> &'a [KeyEntry] {
        self.entries
    }
}

fn apply_override(node: &mut Node, over: &NodeOverride) {
    if let Some(width) = over.width {
        node.width = SizeSpec::Px(width.max(node.min_width));
    }
    if let Some(height) = over.height {
        node.height = SizeSpec::Px(height.max(node.min_height));
    }
    if let Some(hidden) = over.hidden {
        node.design_hidden = hidden;
    }
    if let Some(fx) = &over.fx {
        node.fx = fx.clone();
    }
    node.design_offset = over.offset();
}

fn build_instance(instance: &Instance, theme: crate::theme::ThemeMode) -> Result<Node, String> {
    let mut node = catalog::build_source(&instance.source, theme)?;
    prefix_ids(&mut node, &instance.key);
    node.id = format!("__design_{}", instance.key);
    Ok(node)
}

fn prefix_ids(node: &mut Node, key: &str) {
    if !node.id.is_empty() {
        node.id = format!("{key}_{}", node.id);
    }
    let n = key::child_count(node);
    for slot in 0..n {
        if let Some(child) = key::child_mut(node, slot) {
            prefix_ids(child, key);
        }
    }
}

fn apply_orders(root: &mut Node, index: &KeyIndex<'_>, device: &DeviceDesign) {
    let mut by_parent: BTreeMap<Vec<usize>, Vec<(usize, i32)>> = BTreeMap::new();
    for (design_key, over) in &device.nodes {
        let Some(order) = over.order else { continue };
        let Some(entry) = index.entry(design_key) else {
            continue;
        };
        if entry.path.is_empty() {
            continue;
        }
        let (slot, parent) = entry.path.split_last().expect("non-empty path");
        by_parent
            .entry(parent.to_vec())
            .or_default()
            .push((*slot, order));
    }
    // Deepest parents first so a reorder never invalidates another pending
    // parent path in the same pass.
    let mut parents: Vec<_> = by_parent.into_iter().collect();
    parents.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
    for (parent_path, entries) in parents {
        let Some(parent) = node_at_path(root, &parent_path) else {
            continue;
        };
        let n = key::child_count(parent);
        if n == 0 {
            continue;
        }
        let mut wants: Vec<Option<usize>> = vec![None; n];
        for (slot, target) in entries {
            if slot < n {
                wants[slot] = Some((target.max(0) as usize).min(n - 1));
            }
        }
        let mut used = vec![false; n];
        let mut slots: Vec<usize> = Vec::with_capacity(n);
        for pos in 0..n {
            let pick = (0..n)
                .find(|slot| !used[*slot] && wants[*slot] == Some(pos))
                .or_else(|| (0..n).find(|slot| !used[*slot] && wants[*slot].is_none()))
                .or_else(|| (0..n).find(|slot| !used[*slot]));
            if let Some(slot) = pick {
                used[slot] = true;
                slots.push(slot);
            }
        }
        let Some(node) = node_at_path_mut_mut(root, &parent_path) else {
            continue;
        };
        reorder_children(node, &slots);
    }
}

fn node_at_path<'a>(root: &'a Node, path: &[usize]) -> Option<&'a Node> {
    key::node_at_path(root, path)
}

fn node_at_path_mut_mut<'a>(root: &'a mut Node, path: &[usize]) -> Option<&'a mut Node> {
    key::node_at_path_mut(root, path)
}

fn reorder_children(node: &mut Node, order: &[usize]) {
    match &mut node.kind {
        NodeKind::Container { children, .. }
        | NodeKind::Grid { children, .. }
        | NodeKind::Stack { children, .. } => permute(children, order),
        NodeKind::Tabs { items, .. } => permute(items, order),
        NodeKind::NavStack { routes, .. } => permute(routes, order),
        NodeKind::ListView(list) => permute(&mut list.items, order),
        _ => {}
    }
}

fn permute<T>(items: &mut Vec<T>, order: &[usize]) {
    if order.len() != items.len() || order.is_empty() {
        return;
    }
    let mut seen = vec![false; items.len()];
    for slot in order {
        if *slot >= items.len() || seen[*slot] {
            return;
        }
        seen[*slot] = true;
    }
    let old = std::mem::take(items);
    let mut slots: Vec<Option<T>> = old.into_iter().map(Some).collect();
    for slot in order {
        if let Some(item) = slots[*slot].take() {
            items.push(item);
        }
    }
    if items.len() != order.len() {
        items.clear();
        items.extend(slots.into_iter().flatten());
    }
}

pub fn insert_child(node: &mut Node, index: usize, child: Node) {
    match &mut node.kind {
        NodeKind::Container { children, .. }
        | NodeKind::Grid { children, .. }
        | NodeKind::Stack { children, .. } => {
            let at = index.min(children.len());
            children.insert(at, child);
        }
        NodeKind::Tabs { items, .. } => {
            items.insert(
                index.min(items.len()),
                crate::ir::TabItem {
                    label: "Design".to_string(),
                    child,
                },
            );
        }
        NodeKind::NavStack { routes, .. } => {
            routes.insert(
                index.min(routes.len()),
                crate::ir::NavRoute {
                    id: child.id.clone(),
                    title: String::new(),
                    child,
                },
            );
        }
        NodeKind::ListView(list) => {
            list.items.insert(
                index.min(list.items.len()),
                crate::ir::ListItem {
                    id: child.id.clone(),
                    height: None,
                    child,
                },
            );
        }
        NodeKind::Disclosure { header, body, .. } => {
            if index == 0 {
                **header = child;
            } else {
                **body = child;
            }
        }
        _ => {}
    }
}

pub fn is_container(node: &Node) -> bool {
    matches!(
        node.kind,
        NodeKind::Container { .. }
            | NodeKind::Grid { .. }
            | NodeKind::Stack { .. }
            | NodeKind::Tabs { .. }
            | NodeKind::NavStack { .. }
            | NodeKind::ListView(_)
            | NodeKind::Disclosure { .. }
    )
}

pub fn source_from_entry(entry: &catalog::CatalogEntry) -> InstanceSource {
    match &entry.kind {
        catalog::CatalogKind::Kit => InstanceSource::Kit {
            widget: entry.id.trim_start_matches("kit:").to_string(),
            props: entry.defaults.clone(),
        },
        catalog::CatalogKind::Core => match serde_json::from_value(entry.defaults.clone()) {
            Ok(node) => InstanceSource::Node { node },
            Err(_) => InstanceSource::Node {
                node: Node::new("design-node", NodeKind::Spacer),
            },
        },
        catalog::CatalogKind::Icon => InstanceSource::Icon {
            name: entry.id.trim_start_matches("icon:").to_string(),
            size: 24.0,
            tone: crate::theme::Tone::Neutral,
            color: None,
        },
        catalog::CatalogKind::Fx => InstanceSource::Kit {
            widget: "card".to_string(),
            props: serde_json::json!({ "id": "effect", "title": entry.label }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{Align, Axis};
    use crate::theme::ThemeMode;

    fn col(id: &str, children: Vec<Node>) -> Node {
        Node::new(
            id,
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
        )
    }

    fn scene() -> Scene {
        Scene::new(
            "t",
            ThemeMode::Light,
            col(
                "root",
                vec![
                    col("home", vec![Node::new("a", NodeKind::Spacer)]),
                    Node::new("b", NodeKind::Spacer),
                ],
            ),
        )
    }

    #[test]
    fn translation_is_stamped_post_layout() {
        let mut device = DeviceDesign::default();
        device.nodes.insert(
            "root/home/a".to_string(),
            NodeOverride {
                dx: Some(4.0),
                dy: Some(-8.0),
                ..Default::default()
            },
        );
        let out = project(&scene(), &device);
        let a = key::node_at_path(&out.scene.root, &[0, 0]).unwrap();
        assert_eq!(a.design_offset, [4.0, -8.0]);
    }

    #[test]
    fn order_moves_the_node_and_keeps_keys() {
        let mut device = DeviceDesign::default();
        device.nodes.insert(
            "root/b".to_string(),
            NodeOverride {
                order: Some(0),
                ..Default::default()
            },
        );
        let out = project(&scene(), &device);
        let root = &out.scene.root;
        assert_eq!(key::child_ref(root, 0).unwrap().id, "b");
        assert_eq!(key::child_ref(root, 1).unwrap().id, "home");
    }

    #[test]
    fn dormant_keys_are_reported_not_dropped() {
        let mut device = DeviceDesign::default();
        device
            .nodes
            .insert("root/missing".to_string(), NodeOverride::default());
        let out = project(&scene(), &device);
        assert_eq!(out.stale_keys, vec!["root/missing"]);
        assert!(device.nodes.contains_key("root/missing"));
    }

    #[test]
    fn icon_instance_is_inserted_and_keyed() {
        let mut device = DeviceDesign::default();
        device.instances.push(Instance {
            key: "inst_0001".to_string(),
            parent: "root/home".to_string(),
            index: 0,
            source: InstanceSource::Icon {
                name: "home".to_string(),
                size: 24.0,
                tone: crate::theme::Tone::Neutral,
                color: None,
            },
            overrides: NodeOverride::default(),
            extra: BTreeMap::new(),
        });
        let out = project(&scene(), &device);
        let home = key::node_at_path(&out.scene.root, &[0]).unwrap();
        let child = key::child_ref(home, 0).unwrap();
        assert_eq!(child.id, "__design_inst_0001");
        assert_eq!(child.design_key.as_deref(), Some("instance:inst_0001"));
    }
}
