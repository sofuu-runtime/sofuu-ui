//! Stable design keys: a path from the scene root to one node.
//!
//! Each segment is the child's `id` when that id is non-empty and unique among
//! its siblings, otherwise `#<slot>`. Paths use the same child slots as layout
//! and paint order, so keys survive patches that keep node identity and shift
//! only when unnamed siblings are inserted or removed (documented caveat).

use std::collections::HashMap;

use crate::ir::{Node, NodeKind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEntry {
    pub key: String,
    /// Child-slot path from the root. Empty for the root itself.
    pub path: Vec<usize>,
    pub id: String,
    pub depth: usize,
    /// At least one segment came from the positional fallback.
    pub fallback: bool,
}

/// Number of addressable child slots for a node.
pub fn child_count(node: &Node) -> usize {
    match &node.kind {
        NodeKind::Container { children, .. }
        | NodeKind::Grid { children, .. }
        | NodeKind::Stack { children, .. } => children.len(),
        NodeKind::Tabs { items, .. } => items.len(),
        NodeKind::Surface { child, .. }
        | NodeKind::SafeArea { child, .. }
        | NodeKind::Overlay { child, .. }
        | NodeKind::Pressable { child, .. }
        | NodeKind::Draggable { child, .. } => usize::from(child.is_some()),
        NodeKind::NavStack { routes, .. } => routes.len(),
        NodeKind::ListView(list) => list.items.len(),
        NodeKind::Disclosure { .. } => 2,
        _ => 0,
    }
}

pub fn child_ref(node: &Node, slot: usize) -> Option<&Node> {
    match &node.kind {
        NodeKind::Container { children, .. }
        | NodeKind::Grid { children, .. }
        | NodeKind::Stack { children, .. } => children.get(slot),
        NodeKind::Tabs { items, .. } => items.get(slot).map(|i| &i.child),
        NodeKind::Surface { child, .. }
        | NodeKind::SafeArea { child, .. }
        | NodeKind::Overlay { child, .. }
        | NodeKind::Pressable { child, .. }
        | NodeKind::Draggable { child, .. } => {
            if slot == 0 {
                child.as_deref()
            } else {
                None
            }
        }
        NodeKind::NavStack { routes, .. } => routes.get(slot).map(|r| &r.child),
        NodeKind::ListView(list) => list.items.get(slot).map(|i| &i.child),
        NodeKind::Disclosure { header, body, .. } => match slot {
            0 => Some(header),
            1 => Some(body),
            _ => None,
        },
        _ => None,
    }
}

pub fn child_mut(node: &mut Node, slot: usize) -> Option<&mut Node> {
    match &mut node.kind {
        NodeKind::Container { children, .. }
        | NodeKind::Grid { children, .. }
        | NodeKind::Stack { children, .. } => children.get_mut(slot),
        NodeKind::Tabs { items, .. } => items.get_mut(slot).map(|i| &mut i.child),
        NodeKind::Surface { child, .. }
        | NodeKind::SafeArea { child, .. }
        | NodeKind::Overlay { child, .. }
        | NodeKind::Pressable { child, .. }
        | NodeKind::Draggable { child, .. } => {
            if slot == 0 {
                child.as_deref_mut()
            } else {
                None
            }
        }
        NodeKind::NavStack { routes, .. } => routes.get_mut(slot).map(|r| &mut r.child),
        NodeKind::ListView(list) => list.items.get_mut(slot).map(|i| &mut i.child),
        NodeKind::Disclosure { header, body, .. } => match slot {
            0 => Some(header),
            1 => Some(body),
            _ => None,
        },
        _ => None,
    }
}

pub fn node_at_path<'a>(root: &'a Node, path: &[usize]) -> Option<&'a Node> {
    let mut node = root;
    for slot in path {
        node = child_ref(node, *slot)?;
    }
    Some(node)
}

pub fn node_at_path_mut<'a>(root: &'a mut Node, path: &[usize]) -> Option<&'a mut Node> {
    if path.is_empty() {
        return Some(root);
    }
    let mut node = root;
    for slot in path {
        node = child_mut(node, *slot)?;
    }
    Some(node)
}

fn segments(node: &Node) -> Vec<(String, bool)> {
    let n = child_count(node);
    let mut ids: Vec<&str> = Vec::with_capacity(n);
    for slot in 0..n {
        ids.push(child_ref(node, slot).map(|c| c.id.as_str()).unwrap_or(""));
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for id in ids.iter().filter(|id| !id.is_empty()) {
        *counts.entry(id).or_default() += 1;
    }
    ids.iter()
        .enumerate()
        .map(|(slot, id)| {
            if !id.is_empty() && counts.get(*id).copied().unwrap_or(0) == 1 {
                ((*id).to_string(), false)
            } else {
                (format!("#{slot}"), true)
            }
        })
        .collect()
}

#[inline]
pub fn join(parent: &str, segment: &str) -> String {
    if parent.is_empty() {
        segment.to_string()
    } else {
        format!("{parent}/{segment}")
    }
}

/// Walk the paint-order tree and compute one key per node.
pub fn walk(root: &Node) -> Vec<KeyEntry> {
    let mut out = Vec::new();
    let root_segment = if root.id.is_empty() {
        "root".to_string()
    } else {
        root.id.clone()
    };
    walk_inner(root, "", &root_segment, true, &mut out);
    dedupe(&mut out);
    out
}

fn walk_inner(
    node: &Node,
    parent_key: &str,
    segment: &str,
    parent_fallback: bool,
    out: &mut Vec<KeyEntry>,
) {
    let key = join(parent_key, segment);
    let fallback = parent_fallback && segment.starts_with('#');
    out.push(KeyEntry {
        key: key.clone(),
        path: Vec::new(),
        id: node.id.clone(),
        depth: parent_key.matches('/').count() + usize::from(!parent_key.is_empty()),
        fallback,
    });
    let mut path = Vec::new();
    walk_children(node, &key, &mut path, fallback, out);
}

fn walk_children(
    node: &Node,
    parent_key: &str,
    path: &mut Vec<usize>,
    parent_fallback: bool,
    out: &mut Vec<KeyEntry>,
) {
    let n = child_count(node);
    if n == 0 {
        return;
    }
    // Fix `path` to this node: the caller pushed the parent path already.
    let parent_path = path.clone();
    for (slot, (segment, fallback_segment)) in segments(node).into_iter().enumerate() {
        let Some(child) = child_ref(node, slot) else {
            continue;
        };
        path.clear();
        path.extend_from_slice(&parent_path);
        path.push(slot);
        let key = join(parent_key, &segment);
        out.push(KeyEntry {
            key: key.clone(),
            path: path.clone(),
            id: child.id.clone(),
            depth: parent_key.matches('/').count() + 1,
            fallback: parent_fallback || fallback_segment,
        });
        let inherited = parent_fallback || fallback_segment;
        walk_children(child, &key, path, inherited, out);
    }
    path.clear();
    path.extend_from_slice(&parent_path);
}

/// Append deterministic `~n` suffixes when two paths produce the same key.
fn dedupe(entries: &mut [KeyEntry]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for entry in entries.iter_mut() {
        let count = seen.entry(entry.key.clone()).or_default();
        if *count > 0 {
            entry.key = format!("{}~{}", entry.key, *count);
        }
        *count += 1;
    }
}

/// Set each effective node's `design_key` from a base-tree walk. Instances use
/// their stable `instance:<key>` identity instead of a positional path.
pub fn stamp(node: &mut Node, path: &[usize], entries: &[KeyEntry]) {
    if node.design_key.is_none() {
        if let Some(entry) = entries.iter().find(|e| e.path == path && e.id == node.id) {
            node.design_key = Some(entry.key.clone());
        }
    }
    for slot in 0..child_count(node) {
        if let Some(child) = child_mut(node, slot) {
            let mut child_path = path.to_vec();
            child_path.push(slot);
            stamp(child, &child_path, entries);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{Align, Axis, NodeKind};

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

    #[test]
    fn ids_form_the_key_path() {
        let root = col(
            "root",
            vec![
                col("home", vec![Node::new("starter_0", NodeKind::Spacer)]),
                Node::new("send", NodeKind::Spacer),
            ],
        );
        let keys: Vec<String> = walk(&root).into_iter().map(|e| e.key).collect();
        assert_eq!(
            keys,
            vec!["root", "root/home", "root/home/starter_0", "root/send"]
        );
    }

    #[test]
    fn unnamed_and_duplicate_ids_fall_back_to_slots() {
        let root = col(
            "root",
            vec![
                Node::new("", NodeKind::Spacer),
                Node::new("dup", NodeKind::Spacer),
                Node::new("dup", NodeKind::Spacer),
            ],
        );
        let entries = walk(&root);
        let keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, vec!["root", "root/#0", "root/#1", "root/#2"]);
        assert!(entries[1].fallback);
    }

    #[test]
    fn paths_resolve_back_to_the_same_node() {
        let root = col(
            "root",
            vec![col(
                "home",
                vec![Node::new(
                    "a",
                    NodeKind::Text {
                        content: "x".to_string(),
                        size: 12.0,
                        color: None,
                        mono: false,
                        wrap: false,
                        weight: 400,
                        family: None,
                    },
                )],
            )],
        );
        for entry in walk(&root) {
            assert_eq!(
                node_at_path(&root, &entry.path).map(|n| n.id.clone()),
                Some(entry.id.clone())
            );
        }
    }
}
