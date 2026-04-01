use std::collections::VecDeque;

use crate::gui::GpuiRoot;

use super::tree_types::{EdgeRole, GraphLayout, NodeRole, VisualEdge};

impl GpuiRoot {
    pub(crate) fn visible_layout(&self) -> Option<GraphLayout> {
        let layout = self.tree.layout.clone()?;
        if self.tree.collapsed_ancestors_nodes.is_empty() && self.tree.collapsed_children_nodes.is_empty() {
            return Some(layout);
        }
        if !self.tree.collapsed_ancestors_nodes.is_empty() || !self.tree.collapsed_children_nodes.is_empty() {
            eprintln!(
                "visible_layout: collapsed_ancestors={:?}, collapsed_children={:?}",
                self.tree.collapsed_ancestors_nodes, self.tree.collapsed_children_nodes
            );
        }
        if layout.nodes.is_empty() {
            return Some(layout);
        }

        let root_idx = layout
            .nodes
            .iter()
            .position(|n| n.person_id == self.explorer.root_person_id)
            .or_else(|| layout.nodes.iter().position(|n| n.role == NodeRole::Root))
            .unwrap_or(0);

        // Determine whether to preserve the root node as always-visible. If the
        // user collapsed a branch above the root (i.e., an ancestor's ↓), the
        // root should be allowed to be hidden along with the rest of that branch.
        let root_y = layout.nodes.get(root_idx).map(|n| n.center.y).unwrap_or(0.0);
        let mut preserve_root = true;
        for (idx, node) in layout.nodes.iter().enumerate() {
            if self.tree.collapsed_children_nodes.contains(&node.person_id) {
                // collapsing children from an anchor above the root should hide root
                if node.center.y < root_y - 0.1 {
                    preserve_root = false;
                    break;
                }
            }
            if self.tree.collapsed_ancestors_nodes.contains(&node.person_id) {
                // collapsing ancestors from an anchor below the root should hide root
                if node.center.y > root_y + 0.1 {
                    preserve_root = false;
                    break;
                }
            }
        }

        // Build a working edge list that includes family_brackets as implicit
        // parent/child connections so closure and connectivity calculations
        // consider those relationships as well.
        let mut all_edges = layout.edges.clone();
        for (ri, si, children) in &layout.family_brackets {
            for &ci in children {
                // Connect root -> child and spouse -> child as parent/child edges
                all_edges.push(VisualEdge {
                    from: *ri,
                    to: ci,
                    role: EdgeRole::Child,
                });
                all_edges.push(VisualEdge {
                    from: *si,
                    to: ci,
                    role: EdgeRole::Child,
                });
            }
        }

        let mut hidden = vec![false; layout.nodes.len()];
        let traverse_direction = |start_idx: usize, go_up: bool, hidden: &mut [bool]| {
            if start_idx >= layout.nodes.len() {
                return;
            }
            let mut visited = vec![false; layout.nodes.len()];
            let mut queue = VecDeque::new();
            visited[start_idx] = true;
            queue.push_back(start_idx);

            while let Some(idx) = queue.pop_front() {
                let Some(current) = layout.nodes.get(idx) else {
                    continue;
                };
                let current_y = current.center.y;
                for edge in &all_edges {
                    if !matches!(edge.role, EdgeRole::Parent | EdgeRole::Child) {
                        continue;
                    }
                    let other_idx = if edge.from == idx {
                        Some(edge.to)
                    } else if edge.to == idx {
                        Some(edge.from)
                    } else {
                        None
                    };
                    let Some(other_idx) = other_idx else {
                        continue;
                    };
                    if other_idx >= layout.nodes.len() || visited[other_idx] {
                        continue;
                    }
                    // Root may be a visibility barrier depending on the collapse anchor.
                    if other_idx == root_idx && preserve_root {
                        visited[other_idx] = true;
                        continue;
                    }
                    let Some(other) = layout.nodes.get(other_idx) else {
                        continue;
                    };
                    let follow = if go_up {
                        other.center.y < current_y - 0.1
                    } else {
                        other.center.y > current_y + 0.1
                    };
                    if !follow {
                        continue;
                    }
                    visited[other_idx] = true;
                    hidden[other_idx] = true;
                    queue.push_back(other_idx);
                }
            }
        };

        for (idx, node) in layout.nodes.iter().enumerate() {
            if self.tree.collapsed_ancestors_nodes.contains(&node.person_id) {
                traverse_direction(idx, true, &mut hidden);
            }
            if self.tree.collapsed_children_nodes.contains(&node.person_id) {
                traverse_direction(idx, false, &mut hidden);
            }
        }

        // Expand the hidden set to include any nodes connected to the hidden
        // descendants via any edge role (spouse, siblings, etc.). Do not hide
        // the root or the collapse-anchor nodes themselves.
        let mut anchor_indices = std::collections::HashSet::new();
        for (idx, node) in layout.nodes.iter().enumerate() {
            if self.tree.collapsed_ancestors_nodes.contains(&node.person_id)
                || self.tree.collapsed_children_nodes.contains(&node.person_id)
            {
                anchor_indices.insert(idx);
            }
        }

        let mut queue = std::collections::VecDeque::new();
        for idx in 0..hidden.len() {
            if hidden[idx] {
                queue.push_back(idx);
            }
        }

        while let Some(idx) = queue.pop_front() {
            for edge in &all_edges {
                let other_idx = if edge.from == idx {
                    Some(edge.to)
                } else if edge.to == idx {
                    Some(edge.from)
                } else {
                    None
                };
                let Some(other_idx) = other_idx else {
                    continue;
                };
                if other_idx >= layout.nodes.len() {
                    continue;
                }
                if other_idx == root_idx {
                    continue;
                }
                if anchor_indices.contains(&other_idx) {
                    continue;
                }
                if !hidden[other_idx] {
                    hidden[other_idx] = true;
                    queue.push_back(other_idx);
                }
            }
        }
        let hidden_count = hidden.iter().filter(|h| **h).count();
        eprintln!("visible_layout: hidden_count after descendant closure = {}", hidden_count);

        // Only force the root to remain visible when preserve_root is true.
        if preserve_root && root_idx < hidden.len() {
            hidden[root_idx] = false;
        }
        for (idx, node) in layout.nodes.iter().enumerate() {
            if self.tree.collapsed_ancestors_nodes.contains(&node.person_id)
                || self.tree.collapsed_children_nodes.contains(&node.person_id)
            {
                hidden[idx] = false;
            }
        }

        let mut kept_edges = Vec::with_capacity(all_edges.len());
        for edge in &all_edges {
            if edge.from >= hidden.len() || edge.to >= hidden.len() {
                continue;
            }
            // Keep the direct root<->collapse-anchor edge so anchor nodes never float detached.
            // When preserving the root, keep direct root<->anchor edges so
            // the anchor nodes don't float detached. When root is allowed to be
            // hidden, no special treatment is necessary.
            let root_anchor_edge = if preserve_root && edge.from == root_idx {
                layout.nodes.get(edge.to).is_some_and(|n| {
                    self.tree.collapsed_ancestors_nodes.contains(&n.person_id)
                        || self.tree.collapsed_children_nodes.contains(&n.person_id)
                })
            } else if preserve_root && edge.to == root_idx {
                layout.nodes.get(edge.from).is_some_and(|n| {
                    self.tree.collapsed_ancestors_nodes.contains(&n.person_id)
                        || self.tree.collapsed_children_nodes.contains(&n.person_id)
                })
            } else {
                false
            };
            if root_anchor_edge {
                kept_edges.push(*edge);
                continue;
            }
            if hidden[edge.from] || hidden[edge.to] {
                continue;
            }
            kept_edges.push(*edge);
        }

        let mut adjacency = vec![Vec::<usize>::new(); layout.nodes.len()];
        for edge in &kept_edges {
            if edge.from < adjacency.len() && edge.to < adjacency.len() {
                adjacency[edge.from].push(edge.to);
                adjacency[edge.to].push(edge.from);
            }
        }

        let mut reachable = vec![false; layout.nodes.len()];
        let mut queue = VecDeque::new();
        let seed = |idx: usize, reachable: &mut [bool], queue: &mut VecDeque<usize>| {
            if idx < reachable.len() && !reachable[idx] {
                reachable[idx] = true;
                queue.push_back(idx);
            }
        };
        // Keep root component, plus collapse anchors so the clicked node never disappears.
        seed(root_idx, &mut reachable, &mut queue);
        for (idx, node) in layout.nodes.iter().enumerate() {
            if self.tree.collapsed_ancestors_nodes.contains(&node.person_id)
                || self.tree.collapsed_children_nodes.contains(&node.person_id)
            {
                seed(idx, &mut reachable, &mut queue);
            }
        }
        while let Some(idx) = queue.pop_front() {
            for &next in &adjacency[idx] {
                if !reachable[next] {
                    reachable[next] = true;
                    queue.push_back(next);
                }
            }
        }

        let mut remap = vec![usize::MAX; layout.nodes.len()];
        let mut nodes = Vec::new();
        for (idx, node) in layout.nodes.iter().enumerate() {
            if reachable[idx] {
                remap[idx] = nodes.len();
                nodes.push(node.clone());
            }
        }

        let mut edges = Vec::new();
        for edge in kept_edges {
            if edge.from < remap.len()
                && edge.to < remap.len()
                && remap[edge.from] != usize::MAX
                && remap[edge.to] != usize::MAX
            {
                edges.push(VisualEdge {
                    from: remap[edge.from],
                    to: remap[edge.to],
                    role: edge.role,
                });
            }
        }

        // Remap bracket groups through the same node index remapping.
        let family_brackets = layout
            .family_brackets
            .iter()
            .filter_map(|(ri, si, children)| {
                let new_ri = remap.get(*ri).copied().filter(|&x| x != usize::MAX)?;
                let new_si = remap.get(*si).copied().filter(|&x| x != usize::MAX)?;
                let new_ch: Vec<usize> = children
                    .iter()
                    .filter_map(|&ci| remap.get(ci).copied().filter(|&x| x != usize::MAX))
                    .collect();
                if new_ch.is_empty() {
                    None
                } else {
                    Some((new_ri, new_si, new_ch))
                }
            })
            .collect();

        Some(GraphLayout { nodes, edges, family_brackets })
    }

    /// Common logic for detecting visible relatives in a given direction.
    ///
    /// `upward` – `true` means looking for nodes above (parents); `false` for nodes below (children).
    /// `filter_parent_child_edges` – when `true`, only edges with `EdgeRole::Parent | EdgeRole::Child` are considered.
    /// `exclude_root` – when `true`, the root person is excluded from results.
    fn node_has_visible_relative_in_direction(
        &self,
        person_id: &str,
        upward: bool,
        filter_parent_child_edges: bool,
        exclude_root: bool,
    ) -> bool {
        let Some(layout) = self.visible_layout() else {
            return false;
        };
        let Some(node_idx) = layout.nodes.iter().position(|n| n.person_id == person_id) else {
            return false;
        };
        let node_y = layout.nodes[node_idx].center.y;
        layout.edges.iter().any(|edge| {
            if filter_parent_child_edges && !matches!(edge.role, EdgeRole::Parent | EdgeRole::Child) {
                return false;
            }
            let other_idx = if edge.from == node_idx {
                Some(edge.to)
            } else if edge.to == node_idx {
                Some(edge.from)
            } else {
                None
            };
            let Some(other_idx) = other_idx else {
                return false;
            };
            let Some(other) = layout.nodes.get(other_idx) else {
                return false;
            };
            if exclude_root && other.person_id == self.explorer.root_person_id {
                return false;
            }
            if upward {
                other.center.y < node_y - 0.1
            } else {
                other.center.y > node_y + 0.1
            }
        })
    }

    #[allow(dead_code)]
    pub(crate) fn node_has_visible_relative(&self, person_id: &str, search_above: bool) -> bool {
        self.node_has_visible_relative_in_direction(person_id, search_above, true, false)
    }

    pub(crate) fn node_has_visible_non_root_parent(&self, person_id: &str) -> bool {
        self.node_has_visible_relative_in_direction(person_id, true, true, true)
    }

    pub(crate) fn node_has_visible_non_root_child(&self, person_id: &str) -> bool {
        self.node_has_visible_relative_in_direction(person_id, false, false, true)
    }
}
