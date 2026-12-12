//! A snapshot of sibling IDs, captured only when a layer drag starts.
//! Stack slots are bottom-first. The panel displays them in reverse.
use crate::engine::groups::{GroupItem, ItemKind, MAX_DEPTH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Zone {
    Above,
    Inside,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Destination {
    pub parent: u64,
    pub index: usize,
}

pub(super) struct Stack {
    pub siblings: Vec<(u64, Vec<GroupItem>)>,
    pub shared: Vec<u64>,
}

const MISSING: &str = "The layer stack changed. Drag again.";
const NO_CHANGE: &str = "Already in this position.";

impl Stack {
    fn children(&self, parent: u64) -> Result<&[GroupItem], &'static str> {
        self.siblings
            .iter()
            .find(|row| row.0 == parent)
            .map(|row| row.1.as_slice())
            .ok_or(MISSING)
    }
    fn parent(&self, item: GroupItem) -> Result<u64, &'static str> {
        self.siblings
            .iter()
            .find(|row| row.1.contains(&item))
            .map(|row| row.0)
            .ok_or(MISSING)
    }
    fn height(&self, id: u64, budget: usize) -> Result<usize, &'static str> {
        if budget == 0 {
            return Err("Group depth limit reached");
        }
        let mut height = 1;
        for child in self.children(id)? {
            if child.kind == ItemKind::Group {
                height = height.max(1 + self.height(child.id, budget - 1)?);
            }
        }
        Ok(height)
    }
    pub(super) fn destination(
        &self,
        items: &[GroupItem],
        target: GroupItem,
        zone: Zone,
    ) -> Result<Destination, &'static str> {
        if items.is_empty() || items.contains(&target) {
            return Err(NO_CHANGE);
        }
        let parent = match zone {
            Zone::Inside if target.kind == ItemKind::Group => target.id,
            Zone::Inside => return Err(MISSING),
            Zone::Above | Zone::Below => self.parent(target)?,
        };
        let mut ancestor = parent;
        let mut depth = 0;
        while ancestor != 0 {
            let item = GroupItem::group(ancestor);
            if items.contains(&item) {
                return Err("A group cannot contain itself");
            }
            if depth >= MAX_DEPTH {
                return Err("Group depth limit reached");
            }
            depth += 1;
            ancestor = self.parent(item)?;
        }
        for item in items {
            match item.kind {
                ItemKind::Group => {
                    self.height(item.id, MAX_DEPTH - depth)?;
                }
                ItemKind::Adjustment if parent != 0 && self.shared.contains(&item.id) => {
                    return Err("Shared adjustment controllers must remain at the root");
                }
                _ => {}
            }
        }
        let siblings = self.children(parent)?;
        let cut = match zone {
            Zone::Inside => siblings.len(),
            Zone::Above | Zone::Below => {
                siblings
                    .iter()
                    .position(|row| *row == target)
                    .ok_or(MISSING)?
                    + usize::from(zone == Zone::Above)
            }
        };
        let index = siblings[..cut]
            .iter()
            .filter(|row| !items.contains(row))
            .count();
        // Noncontiguous selections must still move into a contiguous block.
        // The Session publishes the block in document order, independent of
        // the order in which the user selected its members.
        if siblings
            .get(index..index + items.len())
            .is_some_and(|block| block.iter().all(|row| items.contains(row)))
        {
            return Err(NO_CHANGE);
        }
        Ok(Destination { parent, index })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Zone::*;

    #[test]
    fn reversed_sibling_slots_match_every_small_flat_selection() {
        for size in 2..=7 {
            let rows = (1..=size).map(GroupItem::layer).collect::<Vec<_>>();
            let stack = Stack {
                siblings: vec![(0, rows.clone())],
                shared: vec![],
            };
            for bits in 1..1 << size {
                let mut selected = rows
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| bits & (1 << i) != 0)
                    .map(|(_, item)| *item)
                    .collect::<Vec<_>>();
                let mut visual = rows.clone();
                visual.reverse();
                selected.reverse();
                for &target in &visual {
                    for zone in [Above, Below] {
                        let drop = stack.destination(&selected, target, zone);
                        if selected.contains(&target) {
                            assert_eq!(drop, Err(NO_CHANGE));
                            continue;
                        }
                        let mut result = visual.clone();
                        result.retain(|v| !selected.contains(v));
                        let pos = result.iter().position(|v| *v == target).unwrap()
                            + usize::from(zone == Below);
                        result.splice(pos..pos, selected.iter().copied());
                        if result == visual {
                            assert_eq!(drop, Err(NO_CHANGE));
                        } else {
                            let dest = drop.unwrap();
                            assert_eq!(dest.parent, 0);
                            assert_eq!(dest.index, result.len() - pos - selected.len());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nested_moves_check_shared_controllers_descendants_and_mixed_parent_sets() {
        let l = GroupItem::layer;
        let g = GroupItem::group;
        let a = GroupItem::adjustment;
        let stack = Stack {
            siblings: vec![
                (0, vec![l(1), g(1), a(1), l(4)]),
                (1, vec![l(2), g(2)]),
                (2, vec![l(3), a(2)]),
            ],
            shared: vec![1],
        };
        assert_eq!(
            stack.destination(&[l(1), l(2), l(4)], g(1), Inside),
            Ok(Destination {
                parent: 1,
                index: 1
            })
        );
        assert_eq!(
            stack.destination(&[a(2)], l(1), Above),
            Ok(Destination {
                parent: 0,
                index: 1
            })
        );
        assert_eq!(
            stack.destination(&[g(2)], a(1), Below),
            Ok(Destination {
                parent: 0,
                index: 2
            })
        );
        assert!(stack.destination(&[g(1)], l(3), Above).is_err());
        assert!(stack.destination(&[g(1)], g(2), Inside).is_err());
        assert!(stack.destination(&[a(1)], g(1), Inside).is_err());
        assert_eq!(
            stack.destination(&[a(1)], l(1), Below),
            Ok(Destination {
                parent: 0,
                index: 0
            })
        );
    }

    #[test]
    fn placing_a_subtree_counts_its_deepest_descendant() {
        let g = GroupItem::group;
        let n = MAX_DEPTH as u64;
        let mut siblings = vec![(0, vec![g(1), g(n + 1)])];
        for id in 1..n {
            siblings.push((id, vec![g(id + 1)]));
        }
        siblings.extend([(n, vec![]), (n + 1, vec![g(n + 2)]), (n + 2, vec![])]);
        let stack = Stack {
            siblings,
            shared: vec![],
        };
        assert!(stack.destination(&[g(n + 1)], g(n - 1), Inside).is_err());
        assert!(stack.destination(&[g(n + 1)], g(n - 2), Inside).is_ok());
        assert!(stack.destination(&[g(n + 2)], g(n), Inside).is_err());
    }
}
