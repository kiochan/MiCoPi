//! Undo and redo stacks shared by document rollback checkpoints.
//!
//! A pointer Down pins a root. Pushing a stroke while that root is still in
//! flight copies a directory of page handles and at most one page of handles.
//! It never clones previous edit payloads (including saved canvas buffers).
use std::collections::VecDeque;
use std::sync::Arc;

const PAGE_LEN: usize = 64;
type Page<T> = VecDeque<(Arc<T>, usize)>;

#[derive(Clone)]
pub(crate) struct Stack<T> {
    pages: Arc<VecDeque<Arc<Page<T>>>>,
    len: usize,
    bytes: usize,
}

impl<T> Default for Stack<T> {
    fn default() -> Self {
        Self {
            pages: Default::default(),
            len: 0,
            bytes: 0,
        }
    }
}

impl<T> Stack<T> {
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub(crate) fn clear(&mut self) {
        if !self.is_empty() {
            *self = Self::default();
        }
    }

    pub(crate) fn push_sized(&mut self, edit: T, bytes: usize) {
        let pages = Arc::make_mut(&mut self.pages);
        if pages.back().is_none_or(|page| page.len() == PAGE_LEN) {
            pages.push_back(Arc::new(Page::new()));
        }
        let tail = Arc::make_mut(pages.back_mut().unwrap());
        tail.push_back((Arc::new(edit), bytes));
        self.len += 1;
        self.bytes += bytes;
    }

    // Drop the oldest handle without materializing a shared edit. Keep the
    // newest edit even when it alone exceeds the history budget.
    pub(crate) fn trim(&mut self, limit: usize) {
        while self.len() > 1 && self.bytes > limit {
            let pages = Arc::make_mut(&mut self.pages);
            let page = Arc::make_mut(pages.front_mut().unwrap());
            let (_, bytes) = page.pop_front().unwrap();
            if page.is_empty() {
                pages.pop_front();
            }
            self.len -= 1;
            self.bytes -= bytes;
        }
    }
}

impl<T: Clone> Stack<T> {
    pub(crate) fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let pages = Arc::make_mut(&mut self.pages);
        let page = Arc::make_mut(pages.back_mut().unwrap());
        let (edit, bytes) = page.pop_back().unwrap();
        if page.is_empty() {
            pages.pop_back();
        }
        self.len -= 1;
        self.bytes -= bytes;
        // Only Undo/Redo needs a mutable inverse. A pinned checkpoint must
        // retain its exact original edit when we swap in current document data.
        Some(Arc::unwrap_or_clone(edit))
    }
}

#[cfg(test)]
impl<T> std::ops::Index<usize> for Stack<T> {
    type Output = T;
    fn index(&self, index: usize) -> &Self::Output {
        &self
            .pages
            .iter()
            .flat_map(|page| page.iter())
            .nth(index)
            .unwrap()
            .0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Counted<'a>(&'a AtomicUsize, usize);
    impl Clone for Counted<'_> {
        fn clone(&self) -> Self {
            self.0.fetch_add(1, Ordering::Relaxed);
            Self(self.0, self.1)
        }
    }

    #[test]
    fn checkpoints_share_payloads_during_append_prune_and_clear() {
        let clones = AtomicUsize::new(0);
        let mut history = Stack::default();
        for i in 0..(PAGE_LEN * 4 + 1) {
            history.push_sized(Counted(&clones, i), 4);
        }
        let saved = history.clone();
        assert!(Arc::ptr_eq(&history.pages, &saved.pages));
        history.push_sized(Counted(&clones, 999), 7);
        history.trim(PAGE_LEN * 8 + 7);
        assert!(Arc::ptr_eq(&history.pages[1], &saved.pages[3]));
        assert_eq!(history.len(), PAGE_LEN * 2 + 1);
        assert_eq!(history[0].1, PAGE_LEN * 2 + 1);
        assert_eq!(history.pop().unwrap().1, 999);
        assert_eq!(clones.load(Ordering::Relaxed), 0);
        let mut inverse = history.pop().unwrap();
        inverse.1 = 678;
        history.push_sized(inverse, 123);
        assert_eq!(clones.load(Ordering::Relaxed), 1);
        assert_eq!(saved[saved.len() - 1].1, PAGE_LEN * 4);
        assert_eq!(history.bytes(), (PAGE_LEN * 2 - 1) * 4 + 123);
        history.clear();
        assert_eq!(history.bytes(), 0);
        assert_eq!(saved.bytes(), (PAGE_LEN * 4 + 1) * 4);
        assert_eq!(clones.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn cached_history_cost_and_order_match_a_full_rescan_across_forks() {
        let mut history = Stack::default();
        let mut reference = VecDeque::new();
        let mut saved = None;
        let mut seed = 0x8173_5512_u32;
        for i in 0..8000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            match seed >> 24 {
                0..=45 => {
                    assert_eq!(history.pop(), reference.pop_back().map(|(value, _)| value));
                }
                46..=53 => {
                    let limit = (seed as usize % 2400) + 32;
                    history.trim(limit);
                    while reference.len() > 1
                        && reference.iter().map(|(_, b)| *b).sum::<usize>() > limit
                    {
                        reference.pop_front();
                    }
                }
                54..=72 => saved = Some((history.clone(), reference.clone())),
                73..=79 => {
                    if let Some((old, edits)) = saved.take() {
                        history = old;
                        reference = edits;
                    }
                }
                80 => {
                    history.clear();
                    reference.clear();
                }
                _ => {
                    let cost = seed as usize % 19;
                    history.push_sized(i, cost);
                    reference.push_back((i, cost));
                }
            }
            assert_eq!(
                history.bytes(),
                reference.iter().map(|(_, b)| *b).sum::<usize>()
            );
            assert_eq!(history.len(), reference.len());
            if !history.is_empty() {
                assert_eq!(history[0], reference[0].0);
                assert_eq!(history[history.len() - 1], reference.back().unwrap().0);
            }
        }
    }

    #[test]
    fn zero_cost_edits_and_a_single_oversized_edit_keep_old_budget_semantics() {
        let mut history = Stack::default();
        for i in 0..PAGE_LEN * 3 {
            history.push_sized(i, 0);
        }
        history.trim(0);
        assert_eq!(history.len(), PAGE_LEN * 3);
        history.push_sized(1111, 9999);
        history.trim(32);
        assert_eq!(history.bytes(), 9999);
        assert_eq!(history.len(), 1);
        history.push_sized(2222, 0);
        history.trim(32);
        assert_eq!(history.bytes(), 0);
        assert_eq!(history.pop(), Some(2222));
        assert_eq!(history.pop(), None);
    }
}
