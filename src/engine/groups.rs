//! Bounded stable-ID group hierarchy over raster-only storage.
use super::graph::{BlendMode, Edge, Graph, Node, NodeKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_GROUPS: usize = 16;
pub const MAX_DEPTH: usize = 8;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupPolicy {
    #[default]
    Isolated,
    PassThrough,
}
impl GroupPolicy {
    pub fn is_isolated(&self) -> bool {
        *self == Self::Isolated
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Isolated => "Isolated",
            Self::PassThrough => "Pass Through",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Layer,
    Group,
    Adjustment,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupItem {
    pub kind: ItemKind,
    pub id: u64,
}
impl GroupItem {
    pub fn layer(id: u64) -> Self {
        Self {
            kind: ItemKind::Layer,
            id,
        }
    }
    pub fn group(id: u64) -> Self {
        Self {
            kind: ItemKind::Group,
            id,
        }
    }
    pub fn adjustment(id: u64) -> Self {
        Self {
            kind: ItemKind::Adjustment,
            id,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    pub opacity: u8,
    pub blend_mode: BlendMode,
    #[serde(default, skip_serializing_if = "GroupPolicy::is_isolated")]
    pub compositing: GroupPolicy,
    pub children: Vec<GroupItem>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupTree {
    pub version: u32,
    pub roots: Vec<GroupItem>,
    pub groups: Vec<Group>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adjustments: Vec<super::adjustments::Adjustment>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub next_adjustment_id: u64,
}
fn is_zero(value: &u64) -> bool {
    *value == 0
}
impl GroupTree {
    pub fn flat(ids: &[u64]) -> Self {
        Self {
            version: 1,
            roots: ids.iter().map(|id| GroupItem::layer(*id)).collect(),
            groups: Vec::new(),
            adjustments: Vec::new(),
            next_adjustment_id: 0,
        }
    }
    pub fn group(&self, id: u64) -> Result<&Group, String> {
        self.groups
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| "Group does not exist".into())
    }
    pub fn group_mut(&mut self, id: u64) -> Result<&mut Group, String> {
        self.groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or_else(|| "Group does not exist".into())
    }
    pub fn adjustment(&self, id: u64) -> Result<&super::adjustments::Adjustment, String> {
        self.adjustments
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| "Adjustment does not exist".into())
    }
    pub fn retain_tree(&self) -> bool {
        self.version >= 3 || !self.groups.is_empty()
    }
    pub fn adjustment_ids(&self, item: GroupItem) -> Result<Vec<u64>, String> {
        fn walk(
            tree: &GroupTree,
            item: GroupItem,
            out: &mut Vec<u64>,
            depth: usize,
        ) -> Result<(), String> {
            if depth > MAX_DEPTH {
                return Err("Group depth limit reached".into());
            }
            match item.kind {
                ItemKind::Layer => {}
                ItemKind::Adjustment => {
                    tree.adjustment(item.id)?;
                    out.push(item.id);
                }
                ItemKind::Group => {
                    for child in &tree.group(item.id)?.children {
                        walk(tree, *child, out, depth + 1)?;
                    }
                }
            }
            Ok(())
        }
        let mut out = Vec::new();
        walk(self, item, &mut out, 0)?;
        Ok(out)
    }
    pub fn children(&self, parent: u64) -> Result<&[GroupItem], String> {
        if parent == 0 {
            Ok(&self.roots)
        } else {
            Ok(&self.group(parent)?.children)
        }
    }
    pub fn children_mut(&mut self, parent: u64) -> Result<&mut Vec<GroupItem>, String> {
        if parent == 0 {
            Ok(&mut self.roots)
        } else {
            Ok(&mut self.group_mut(parent)?.children)
        }
    }
    pub fn parent(&self, item: GroupItem) -> Result<u64, String> {
        if self.roots.contains(&item) {
            return Ok(0);
        }
        self.groups
            .iter()
            .find(|g| g.children.contains(&item))
            .map(|g| g.id)
            .ok_or_else(|| "Tree item does not exist".into())
    }
    pub fn descendants(&self, item: GroupItem) -> Result<Vec<u64>, String> {
        fn visit(
            tree: &GroupTree,
            item: GroupItem,
            out: &mut Vec<u64>,
            depth: usize,
        ) -> Result<(), String> {
            if depth > MAX_DEPTH {
                return Err("Group depth limit reached".into());
            }
            match item.kind {
                ItemKind::Layer => out.push(item.id),
                ItemKind::Adjustment => {
                    tree.adjustment(item.id)?;
                }
                ItemKind::Group => {
                    for child in &tree.group(item.id)?.children {
                        visit(tree, *child, out, depth + 1)?;
                    }
                }
            }
            Ok(())
        }
        let mut out = Vec::new();
        visit(self, item, &mut out, 0)?;
        Ok(out)
    }
    pub fn layer_ids(&self) -> Result<Vec<u64>, String> {
        let mut out = Vec::new();
        for item in &self.roots {
            out.extend(self.descendants(*item)?);
        }
        Ok(out)
    }
    pub fn validate(&self, ids: &[u64], next: u64) -> Result<(), String> {
        if !matches!(self.version, 1 | 2 | 3)
            || (self.version == 1 && self.groups.iter().any(|g| !g.compositing.is_isolated()))
            || (self.version < 3
                && (self.groups.is_empty()
                    || !self.adjustments.is_empty()
                    || self.next_adjustment_id != 0))
            || self.groups.len() > MAX_GROUPS
            || (!self.groups.is_empty() && next == 0)
            || next > u32::MAX as u64 + 1
        {
            return Err("Invalid group count or allocator".into());
        }
        if self.adjustments.len() > super::adjustments::MAX_ADJUSTMENTS
            || (self.version == 3
                && (self.next_adjustment_id == 0 || self.next_adjustment_id > u32::MAX as u64 + 1))
        {
            return Err("Invalid adjustment count or allocator".into());
        }
        let mut previous = 0;
        for adjustment in &self.adjustments {
            adjustment.validate()?;
            if let Some(targets) = &adjustment.target_layer_ids {
                if self.parent(GroupItem::adjustment(adjustment.id))? != 0 {
                    return Err("Shared adjustment controllers must remain at the root".into());
                }
                if targets.iter().any(|id| !ids.contains(id)) {
                    return Err(
                        "A bound raster is missing; unbind it before deleting or replacing it"
                            .into(),
                    );
                }
            }

            if adjustment.id <= previous || adjustment.id >= self.next_adjustment_id {
                return Err("Invalid or duplicate adjustment identity".into());
            }
            previous = adjustment.id;
        }
        let mut group_ids = BTreeSet::new();
        for group in &self.groups {
            if group.id == 0
                || group.id >= next
                || !group_ids.insert(group.id)
                || group.name.trim().is_empty()
                || group.name.len() > 512
                || group.name.chars().any(char::is_control)
            {
                return Err("Invalid group identity or name".into());
            }
        }
        fn visit(
            tree: &GroupTree,
            children: &[GroupItem],
            seen: &mut BTreeSet<GroupItem>,
            leaves: &mut Vec<u64>,
            depth: usize,
        ) -> Result<(), String> {
            for item in children {
                if item.id == 0 || !seen.insert(*item) {
                    return Err("Duplicate or cyclic group membership".into());
                }
                match item.kind {
                    ItemKind::Layer => leaves.push(item.id),
                    ItemKind::Adjustment => {
                        tree.adjustment(item.id)?;
                    }
                    ItemKind::Group => {
                        if depth >= MAX_DEPTH {
                            return Err("Group depth limit reached".into());
                        }
                        visit(
                            tree,
                            &tree.group(item.id)?.children,
                            seen,
                            leaves,
                            depth + 1,
                        )?;
                    }
                }
            }
            Ok(())
        }
        let mut seen = BTreeSet::new();
        let mut leaves = Vec::new();
        visit(self, &self.roots, &mut seen, &mut leaves, 0)?;
        if leaves != ids
            || group_ids
                .iter()
                .any(|id| !seen.contains(&GroupItem::group(*id)))
            || self
                .adjustments
                .iter()
                .any(|a| !seen.contains(&GroupItem::adjustment(a.id)))
        {
            return Err(
                "Group leaves must contain every raster exactly once in storage order".into(),
            );
        }
        Ok(())
    }
    pub fn remove_layer(&mut self, id: u64) {
        self.roots.retain(|item| *item != GroupItem::layer(id));
        for g in &mut self.groups {
            g.children.retain(|item| *item != GroupItem::layer(id));
        }
    }
    pub fn insert_layer_after(&mut self, source: u64, id: u64) -> Result<(), String> {
        self.insert_layer_beside(source, id, true)
    }
    pub(crate) fn insert_layer_before(&mut self, source: u64, id: u64) -> Result<(), String> {
        self.insert_layer_beside(source, id, false)
    }
    fn insert_layer_beside(&mut self, source: u64, id: u64, after: bool) -> Result<(), String> {
        let item = GroupItem::layer(source);
        let parent = self.parent(item)?;
        let children = self.children_mut(parent)?;
        let index = children.iter().position(|v| *v == item).unwrap();
        children.insert(index + usize::from(after), GroupItem::layer(id));
        Ok(())
    }
    /// Preserve membership and reject raster permutations that split subtrees.
    pub fn reordered(&self, order: &[u64]) -> Result<Self, String> {
        let positions: BTreeMap<_, _> = order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let mut tree = self.clone();
        fn arrange(
            tree: &mut GroupTree,
            parent: u64,
            positions: &BTreeMap<u64, usize>,
        ) -> Result<(), String> {
            let mut children = tree.children(parent)?.to_vec();
            for item in &children {
                if item.kind == ItemKind::Group {
                    arrange(tree, item.id, positions)?;
                }
            }
            let mut nonempty: Vec<_> = children
                .iter()
                .copied()
                .filter_map(|item| {
                    let leaves = tree.descendants(item).ok()?;
                    leaves
                        .first()
                        .and_then(|id| positions.get(id))
                        .map(|p| (*p, item))
                })
                .collect();
            nonempty.sort_by_key(|v| v.0);
            let mut next = nonempty.into_iter();
            for child in &mut children {
                if !tree.descendants(*child)?.is_empty() {
                    *child = next.next().unwrap().1;
                }
            }
            *tree.children_mut(parent)? = children;
            Ok(())
        }
        arrange(&mut tree, 0, &positions)?;
        if tree.layer_ids()? != order {
            return Err(
                "Raster move would split a group subtree; move or reparent a tree item instead"
                    .into(),
            );
        }
        Ok(tree)
    }
    pub fn effective_visibility(&self, ids: &[u64]) -> [bool; super::MAX_LAYERS] {
        fn visit(
            tree: &GroupTree,
            items: &[GroupItem],
            visible: bool,
            out: &mut BTreeMap<u64, bool>,
        ) {
            for item in items {
                match item.kind {
                    ItemKind::Layer => {
                        out.insert(item.id, visible);
                    }
                    ItemKind::Adjustment => {}
                    ItemKind::Group => {
                        if let Ok(g) = tree.group(item.id) {
                            visit(tree, &g.children, visible && g.visible, out);
                        }
                    }
                }
            }
        }
        let mut map = BTreeMap::new();
        visit(self, &self.roots, true, &mut map);
        let mut out = [true; super::MAX_LAYERS];
        for (i, id) in ids.iter().enumerate() {
            out[i] = map.get(id).copied().unwrap_or(false);
        }
        out
    }
    /// Sources/filter identities remain owned by the existing linked graph.
    pub fn compile_graph(
        &self,
        source: &Graph,
        ids: &[u64],
        modes: &[BlendMode],
    ) -> Result<Graph, String> {
        self.compile_graph_details(source, ids, modes).map(|v| v.0)
    }
    pub fn compile_graph_details(
        &self,
        source: &Graph,
        ids: &[u64],
        modes: &[BlendMode],
    ) -> Result<(Graph, BTreeMap<u64, u32>), String> {
        self.compile_graph_masked_details(
            source,
            ids,
            modes,
            &vec![255; ids.len()],
            &super::raster_masks::MaskState::default(),
        )
    }
    /// Generated actual composition uses stable mask IDs; the source linked
    /// graph continues to own only raster/filter/blend identities.
    pub fn compile_graph_masked_details(
        &self,
        source: &Graph,
        ids: &[u64],
        modes: &[BlendMode],
        opacities: &[u8],
        masks: &super::raster_masks::MaskState,
    ) -> Result<(Graph, BTreeMap<u64, u32>), String> {
        self.compile_stack_details(source, ids, modes, opacities, masks, false)
            .map(|(graph, groups, _)| (graph, groups))
    }
    pub(crate) fn compile_stack_details(
        &self,
        source: &Graph,
        ids: &[u64],
        modes: &[BlendMode],
        opacities: &[u8],
        masks: &super::raster_masks::MaskState,
        validate_all: bool,
    ) -> Result<(Graph, BTreeMap<u64, u32>, BTreeMap<u64, u32>), String> {
        if !source.linked {
            return Err("Groups require linked layer-filter composition".into());
        }
        if modes.len() != ids.len() || opacities.len() != ids.len() {
            return Err("Layer composition metadata does not match raster identities".into());
        }
        let branches = source.stack_branches(ids.len())?;
        let mut graph = Graph {
            enabled: true,
            linked: false,
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        let mut next = source
            .nodes
            .iter()
            .map(|n| n.id as u64 + 1)
            .max()
            .unwrap_or(0);
        fn fresh(next: &mut u64, data: NodeKind, kind: &str) -> Result<Node, String> {
            let id = u32::try_from(*next).map_err(|_| "Node identity limit reached")?;
            *next += 1;
            Ok(Node {
                id,
                data,
                position: [0., 0.],
                node_type: Some(format!("compositing.{kind}")),
            })
        }
        let zero = fresh(&mut next, NodeKind::Transparent, "transparent")?;
        let zero_id = zero.id;
        graph.nodes.push(zero);
        let mut group_nodes = BTreeMap::new();
        let mut adjustment_nodes = BTreeMap::new();
        fn coverage(
            masks: &super::raster_masks::MaskState,
            owner: super::raster_masks::MaskOwner,
            graph: &mut Graph,
            next: &mut u64,
        ) -> Result<Option<u32>, String> {
            let Some(mask) = masks.items.iter().find(|m| m.owner == owner && m.enabled) else {
                return Ok(None);
            };
            let node = fresh(
                next,
                NodeKind::MaskSource { mask_id: mask.id },
                "mask_source",
            )?;
            let id = node.id;
            graph.nodes.push(node);
            Ok(Some(id))
        }
        fn apply(
            image: u32,
            coverage: u32,
            opacity: f32,
            graph: &mut Graph,
            next: &mut u64,
        ) -> Result<u32, String> {
            let node = fresh(next, NodeKind::ApplyMask { opacity }, "apply_mask")?;
            graph.edges.extend([
                Edge {
                    from: image,
                    to: node.id,
                    input: 0,
                },
                Edge {
                    from: coverage,
                    to: node.id,
                    input: 1,
                },
            ]);
            let id = node.id;
            graph.nodes.push(node);
            Ok(id)
        }
        fn adjustment_node(
            adjustment: &super::adjustments::Adjustment,
            input: u32,
            masks: &super::raster_masks::MaskState,
            graph: &mut Graph,
            next: &mut u64,
        ) -> Result<u32, String> {
            let (kind, operation) = if let Some(quantization) = adjustment.quantization {
                (NodeKind::Quantization { quantization }, "quantization")
            } else if let Some(hsl) = adjustment.hsl {
                (NodeKind::Hsl { hsl }, "hsl")
            } else if let Some(curves) = &adjustment.curves {
                (
                    NodeKind::Curves {
                        curves: curves.clone(),
                    },
                    "curves",
                )
            } else if let Some(parameters) = adjustment.levels {
                (NodeKind::Levels { parameters }, "levels")
            } else {
                (
                    NodeKind::Filter {
                        filter: adjustment.filter,
                        amount: adjustment.amount,
                    },
                    "filter",
                )
            };
            let mut filter = fresh(next, kind, operation)?;
            filter.node_type = Some(adjustment.node_type.clone());
            graph.edges.push(Edge {
                from: input,
                to: filter.id,
                input: 0,
            });
            let head = filter.id;
            graph.nodes.push(filter);
            let mask = coverage(
                masks,
                super::raster_masks::MaskOwner::Adjustment { id: adjustment.id },
                graph,
                next,
            )?;
            let opacity = if adjustment.visible {
                adjustment.opacity as f32 / 255.
            } else {
                0.
            };
            let mix = fresh(
                next,
                if mask.is_some() {
                    NodeKind::MaskedMix { opacity }
                } else {
                    NodeKind::Mix { opacity }
                },
                if mask.is_some() { "masked_mix" } else { "mix" },
            )?;
            graph.edges.extend([
                Edge {
                    from: input,
                    to: mix.id,
                    input: 0,
                },
                Edge {
                    from: head,
                    to: mix.id,
                    input: 1,
                },
            ]);
            if let Some(mask) = mask {
                graph.edges.push(Edge {
                    from: mask,
                    to: mix.id,
                    input: 2,
                });
            }
            let result = mix.id;
            graph.nodes.push(mix);
            Ok(result)
        }
        fn build(
            tree: &GroupTree,
            items: &[GroupItem],
            source: &Graph,
            ids: &[u64],
            modes: &[BlendMode],
            opacities: &[u8],
            masks: &super::raster_masks::MaskState,
            branches: &[super::linked_graph::Branch],
            graph: &mut Graph,
            next: &mut u64,
            zero: u32,
            seed: u32,
            group_nodes: &mut BTreeMap<u64, u32>,
            adjustment_nodes: &mut BTreeMap<u64, u32>,
            validate_all: bool,
        ) -> Result<u32, String> {
            let mut last = seed;
            for item in items {
                if item.kind == ItemKind::Adjustment {
                    let adjustment = tree.adjustment(item.id)?;
                    if adjustment.target_layer_ids.is_some() {
                        continue;
                    }
                    if !validate_all
                        && (!source.enabled || !adjustment.visible || adjustment.opacity == 0)
                    {
                        continue;
                    }
                    last = adjustment_node(adjustment, last, masks, graph, next)?;
                    adjustment_nodes.insert(item.id, last);
                    continue;
                }
                if item.kind == ItemKind::Group {
                    let g = tree.group(item.id)?;
                    if g.compositing == GroupPolicy::PassThrough {
                        let head = build(
                            tree,
                            &g.children,
                            source,
                            ids,
                            modes,
                            opacities,
                            masks,
                            branches,
                            graph,
                            next,
                            zero,
                            last,
                            group_nodes,
                            adjustment_nodes,
                            validate_all,
                        )?;
                        let mask = coverage(
                            masks,
                            super::raster_masks::MaskOwner::Group { id: g.id },
                            graph,
                            next,
                        )?;
                        let opacity = if g.visible {
                            g.opacity as f32 / 255.
                        } else {
                            0.
                        };
                        let mix = fresh(
                            next,
                            if mask.is_some() {
                                NodeKind::MaskedMix { opacity }
                            } else {
                                NodeKind::Mix { opacity }
                            },
                            if mask.is_some() { "masked_mix" } else { "mix" },
                        )?;
                        group_nodes.insert(g.id, mix.id);
                        graph.edges.extend([
                            Edge {
                                from: last,
                                to: mix.id,
                                input: 0,
                            },
                            Edge {
                                from: head,
                                to: mix.id,
                                input: 1,
                            },
                        ]);
                        if let Some(mask) = mask {
                            graph.edges.push(Edge {
                                from: mask,
                                to: mix.id,
                                input: 2,
                            });
                        }
                        last = mix.id;
                        graph.nodes.push(mix);
                        continue;
                    }
                }
                let (head, mode, opacity) = match item.kind {
                    ItemKind::Layer => {
                        let index = ids
                            .iter()
                            .position(|id| *id == item.id)
                            .ok_or("Missing group raster")?;
                        let branch = &branches[index];
                        let mut head = branch.source.id;
                        graph.nodes.push(branch.source.clone());
                        if source.enabled || validate_all {
                            for filter in &branch.filters {
                                graph.edges.push(Edge {
                                    from: head,
                                    to: filter.id,
                                    input: 0,
                                });
                                head = filter.id;
                                graph.nodes.push(filter.clone());
                            }
                        }
                        if source.enabled || validate_all {
                            // Sorted stable controller IDs define shared adjustment order;
                            // stack placement never applies the controller a second time.
                            for adjustment in &tree.adjustments {
                                if adjustment
                                    .target_layer_ids
                                    .as_ref()
                                    .is_some_and(|targets| targets.contains(&item.id))
                                    && (validate_all
                                        || (adjustment.visible && adjustment.opacity != 0))
                                {
                                    head = adjustment_node(adjustment, head, masks, graph, next)?;
                                }
                            }
                        }
                        if let Some(mask) = coverage(
                            masks,
                            super::raster_masks::MaskOwner::Layer { id: item.id },
                            graph,
                            next,
                        )? {
                            head = apply(head, mask, opacities[index] as f32 / 255., graph, next)?;
                        }
                        (head, modes[index], 1.)
                    }
                    ItemKind::Group => {
                        let g = tree.group(item.id)?;
                        let head = build(
                            tree,
                            &g.children,
                            source,
                            ids,
                            modes,
                            opacities,
                            masks,
                            branches,
                            graph,
                            next,
                            zero,
                            zero,
                            group_nodes,
                            adjustment_nodes,
                            validate_all,
                        )?;
                        let opacity = if g.visible {
                            g.opacity as f32 / 255.
                        } else {
                            0.
                        };
                        if let Some(mask) = coverage(
                            masks,
                            super::raster_masks::MaskOwner::Group { id: g.id },
                            graph,
                            next,
                        )? {
                            (apply(head, mask, opacity, graph, next)?, g.blend_mode, 1.)
                        } else {
                            (head, g.blend_mode, opacity)
                        }
                    }
                    ItemKind::Adjustment => {
                        unreachable!("Adjustment handled before source-over stacking")
                    }
                };
                let blend = fresh(next, NodeKind::Blend { mode, opacity }, "blend")?;
                if item.kind == ItemKind::Group {
                    group_nodes.insert(item.id, blend.id);
                }
                graph.edges.extend([
                    Edge {
                        from: last,
                        to: blend.id,
                        input: 0,
                    },
                    Edge {
                        from: head,
                        to: blend.id,
                        input: 1,
                    },
                ]);
                last = blend.id;
                graph.nodes.push(blend);
            }
            Ok(last)
        }
        let head = build(
            self,
            &self.roots,
            source,
            ids,
            modes,
            opacities,
            masks,
            &branches,
            &mut graph,
            &mut next,
            zero_id,
            zero_id,
            &mut group_nodes,
            &mut adjustment_nodes,
            validate_all,
        )?;
        let output = source
            .nodes
            .iter()
            .find(|n| matches!(n.data, NodeKind::Output))
            .ok_or("Missing output")?
            .clone();
        graph.edges.push(Edge {
            from: head,
            to: output.id,
            input: 0,
        });
        graph.nodes.push(output);
        let mut layout = BTreeMap::new();
        for node in &mut graph.nodes {
            let inputs: Vec<_> = graph
                .edges
                .iter()
                .filter(|e| e.to == node.id)
                .filter_map(|e| layout.get(&e.from).copied())
                .collect::<Vec<(usize, f32)>>();
            let column = inputs.iter().map(|v| v.0 + 1).max().unwrap_or(0);
            let mask_owner = if let NodeKind::MaskSource { mask_id } = node.data {
                masks
                    .items
                    .iter()
                    .find(|mask| mask.id == mask_id)
                    .map(|mask| mask.owner)
            } else {
                None
            };
            let row = match node.data {
                NodeKind::Layer { index } => index as f32 * 240.,
                NodeKind::Transparent => -160.,
                NodeKind::MaskSource { .. } => match mask_owner {
                    Some(super::raster_masks::MaskOwner::Layer { id }) => ids
                        .iter()
                        .position(|value| *value == id)
                        .map_or(0., |index| index as f32 * 240. + 140.),
                    Some(super::raster_masks::MaskOwner::Group { id }) => {
                        let indices: Vec<_> = self
                            .descendants(GroupItem::group(id))?
                            .iter()
                            .filter_map(|id| ids.iter().position(|value| value == id))
                            .collect();
                        let mut depth = 0;
                        let mut parent = self.parent(GroupItem::group(id))?;
                        while parent != 0 {
                            depth += 1;
                            parent = self.parent(GroupItem::group(parent))?;
                        }
                        indices
                            .iter()
                            .map(|index| *index as f32 * 240.)
                            .sum::<f32>()
                            / (indices.len().max(1) as f32)
                            + 140.
                            + depth as f32 * 140.
                    }
                    Some(super::raster_masks::MaskOwner::Adjustment { .. }) => {
                        inputs.first().map_or(0., |v| v.1)
                    }
                    None => 0.,
                },
                _ if !inputs.is_empty() => {
                    inputs.iter().map(|v| v.1).sum::<f32>() / inputs.len() as f32
                }
                _ => 0.,
            };
            node.position = [
                match mask_owner {
                    Some(super::raster_masks::MaskOwner::Layer { .. }) => -260.,
                    Some(super::raster_masks::MaskOwner::Group { .. }) => -520.,
                    Some(super::raster_masks::MaskOwner::Adjustment { .. }) => -780.,
                    None => column as f32 * 260.,
                },
                row,
            ];
            layout.insert(node.id, (column, row));
        }
        graph.compile_with_masks(
            ids.len(),
            &masks.items.iter().map(|mask| mask.id).collect::<Vec<_>>(),
        )?;
        Ok((graph, group_nodes, adjustment_nodes))
    }
    pub fn memory_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.roots.len() * std::mem::size_of::<GroupItem>()
            + self
                .groups
                .iter()
                .map(|g| {
                    std::mem::size_of::<Group>()
                        + g.name.len()
                        + g.children.len() * std::mem::size_of::<GroupItem>()
                })
                .sum::<usize>()
            + self
                .adjustments
                .iter()
                .map(super::adjustments::Adjustment::memory_bytes)
                .sum::<usize>()
    }
}
