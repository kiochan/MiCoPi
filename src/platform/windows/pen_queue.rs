//! Window-local Ink queues and a bounded, reusable coalesced-move buffer.
use super::{PenInfo, PenPhase, PenSample};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Instant;

const MAX_PACKETS: usize = 4096;

#[derive(Default)]
pub(crate) struct PenBatch {
    pub(crate) first: Option<Instant>,
    pub(crate) contacts: u32,
    pub(crate) discarded: u64,
    pub(crate) missing_history: u64,
}

pub(super) struct PenQueue {
    samples: VecDeque<PenSample>,
    batch: PenBatch,
}
impl Default for PenQueue {
    fn default() -> Self {
        Self {
            samples: VecDeque::with_capacity(128),
            batch: PenBatch::default(),
        }
    }
}

impl PenQueue {
    pub(super) fn clear(&mut self) {
        self.samples.clear();
        self.batch = PenBatch::default();
    }
    pub(super) fn drain(&mut self, into: &mut Vec<PenSample>) -> PenBatch {
        into.clear();
        into.extend(self.samples.drain(..));
        std::mem::take(&mut self.batch)
    }
    pub(super) fn note_missing_history(&mut self, missing: usize) {
        self.batch.missing_history = self.batch.missing_history.saturating_add(missing as u64);
    }
    /// Wake once per drain, including for hovers. Only the first contact in a
    /// batch reads the clock. Preserve the existing Cancel fence on overflow.
    pub(super) fn push(&mut self, sample: PenSample) -> bool {
        let wake = self.samples.is_empty();
        if self.samples.len() >= MAX_PACKETS {
            self.samples.clear();
            self.batch.discarded = self
                .batch
                .discarded
                .saturating_add(u64::from(self.batch.contacts));
            self.batch.contacts = 0;
            self.batch.first = None;
            self.samples.push_back(PenSample {
                phase: PenPhase::Cancel,
                ..sample
            });
        }
        if matches!(sample.phase, PenPhase::Down | PenPhase::Move | PenPhase::Up) {
            self.batch.first.get_or_insert_with(Instant::now);
            self.batch.contacts += 1;
        }
        self.samples.push_back(sample);
        wake
    }
}

thread_local! {
    static HISTORY: RefCell<Vec<PenInfo>> = const { RefCell::new(Vec::new()) };
}

/// Windows reports the total available count even if it writes a shorter
/// prefix. The newest sample comes first and is already available in `latest`.
/// Keep the scratch loan outside RefCell borrows across reentrant OS calls.
pub(super) fn with_moves(
    mut latest: PenInfo,
    read: impl FnOnce(&mut [PenInfo]) -> usize,
    deliver: impl FnOnce(&mut [PenInfo], usize),
) {
    let count = latest.pointer.history as usize;
    if count <= 1 {
        deliver(std::slice::from_mut(&mut latest), 0);
        return;
    }
    let mut buffer = HISTORY.with(|slot| slot.take());
    let limit = count.min(MAX_PACKETS);
    if buffer.len() < limit {
        buffer.resize(limit.next_power_of_two().max(16), latest);
    }
    let available = read(&mut buffer);
    if available == 0 {
        // The driver no longer has the history. Keep the current position.
        deliver(std::slice::from_mut(&mut latest), count - 1);
    } else {
        let used = available.min(buffer.len());
        deliver(&mut buffer[..used], available - used);
    }
    HISTORY.with(|slot| {
        let mut cached = slot.borrow_mut();
        if cached.len() < buffer.len() {
            *cached = buffer;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(phase: PenPhase, time: u32) -> PenSample {
        PenSample {
            phase,
            x: 1.,
            y: 1.,
            pressure: 0.5,
            eraser: false,
            time,
        }
    }
    fn latest(count: u32) -> PenInfo {
        let mut info: PenInfo = unsafe { std::mem::zeroed() };
        info.pointer.history = count;
        info.pointer.time = 123;
        info
    }
    #[test]
    fn history_skips_singletons_keeps_long_batches_and_reuses_storage() {
        for count in [0, 1] {
            with_moves(
                latest(count),
                |_| panic!("Unexpected history read"),
                |rows, missing| {
                    assert_eq!(rows.len(), 1);
                    assert_eq!(rows[0].pointer.time, 123);
                    assert_eq!(missing, 0);
                },
            );
        }
        let mut previous = None;
        for n in [137, 65, 137] {
            with_moves(
                latest(n),
                |rows| {
                    let ptr = rows.as_ptr();
                    assert!(previous.replace(ptr).is_none_or(|old| old == ptr));
                    assert!(rows.len() >= n as usize);
                    for i in 0..n {
                        rows[i as usize].pointer.time = n - i;
                        rows[i as usize].pressure = i * 3;
                    }
                    n as usize
                },
                |rows, missing| {
                    assert_eq!(missing, 0);
                    assert_eq!(rows.len(), n as usize);
                    assert!(rows.iter().rev().map(|r| r.pointer.time).eq(1..=n));
                    assert!(rows.iter().map(|r| r.pressure).eq((0..n).map(|i| i * 3)));
                },
            );
        }
    }
    #[test]
    fn failed_truncated_and_reentrant_history_never_exposes_unwritten_rows() {
        with_moves(
            latest(8),
            |_| 0,
            |rows, missing| {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].pointer.time, 123);
                assert_eq!(missing, 7);
            },
        );
        with_moves(
            latest(6000),
            |rows| {
                assert_eq!(rows.len(), MAX_PACKETS);
                for (i, row) in rows.iter_mut().enumerate() {
                    row.pointer.time = i as u32;
                }
                with_moves(
                    latest(3),
                    |inner| {
                        inner[0].pointer.time = 8000;
                        1
                    },
                    |inner, _| assert_eq!(inner[0].pointer.time, 8000),
                );
                6000
            },
            |rows, missing| {
                assert_eq!(rows.len(), MAX_PACKETS);
                assert_eq!(missing, 6000 - MAX_PACKETS);
                assert_eq!(rows[0].pointer.time, 0);
                assert_eq!(rows[MAX_PACKETS - 1].pointer.time, 4095);
            },
        );
    }
    #[test]
    fn queue_times_first_contact_excludes_hover_and_resets_after_drain_or_clear() {
        let mut q = PenQueue::default();
        let mut packets = vec![];
        assert!(q.push(sample(PenPhase::Hover, 0)));
        assert!(q.batch.first.is_none());
        assert!(!q.push(sample(PenPhase::Down, 1)));
        let first = q.batch.first.unwrap();
        for n in 2..80 {
            assert!(!q.push(sample(PenPhase::Move, n)));
        }
        assert!(!q.push(sample(PenPhase::Up, 80)));
        q.note_missing_history(4);
        let batch = q.drain(&mut packets);
        assert_eq!(batch.first, Some(first));
        assert_eq!(batch.contacts, 80);
        assert_eq!(batch.missing_history, 4);
        assert!(packets.iter().map(|p| p.time).eq(0..=80));
        assert!(q.push(sample(PenPhase::Hover, 81)));
        let batch = q.drain(&mut packets);
        assert_eq!(batch.contacts, 0);
        assert!(batch.first.is_none());
        assert_eq!(batch.missing_history, 0);
        q.push(sample(PenPhase::Down, 82));
        q.clear();
        assert!(q.drain(&mut packets).first.is_none());
        assert!(packets.is_empty());
    }
}
