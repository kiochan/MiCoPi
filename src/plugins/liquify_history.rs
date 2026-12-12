//! Desktop-only gesture history. An edit lends the single native field to
//! one worker. Neither a Session pointer nor an owner buffer leaves the host.
use super::*;
use crate::plugins::native::NativeLiquify;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::JoinHandle;

type Damage = [Option<abi::Region>; 4];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Undo,
    Redo,
}

#[derive(Clone, Copy)]
struct Gesture {
    start: usize,
    end: usize,
    damage: Damage,
}

struct Job {
    direction: Direction,
    gesture: Gesture,
    cancelled: Arc<AtomicBool>,
    worker: Option<JoinHandle<Result<NativeLiquify, String>>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        // Closing the draft never waits on the worker or on a large field.
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(super) struct History {
    strokes: Vec<Gesture>,
    applied: usize,
    redo: Vec<Step>,
    new_stroke: bool,
    job: Option<Job>,
}

pub(super) fn include(damage: &mut Damage, update: &abi::LiquifyUpdate) {
    for (slot, &r) in damage
        .iter_mut()
        .zip(&update.regions[..update.count as usize])
    {
        extend(slot, r);
    }
}
fn extend(slot: &mut Option<abi::Region>, r: abi::Region) {
    *slot = Some(match *slot {
        None => r,
        Some(old) => {
            let x = old.x.min(r.x);
            let y = old.y.min(r.y);
            abi::Region {
                x,
                y,
                width: (old.x + old.width).max(r.x + r.width) - x,
                height: (old.y + old.height).max(r.y + r.height) - y,
            }
        }
    });
}
pub(super) fn push_field(
    field: &mut NativeLiquify,
    step: &Step,
) -> Result<abi::LiquifyUpdate, String> {
    let mut native = [step[0].native(); 4];
    for (a, p) in native.iter_mut().zip(step.iter()).skip(1) {
        *a = p.native();
    }
    field.push(&native[..step.len()])
}

impl History {
    /// Only requested when the artist changes targets, never on a pointer
    /// packet. Imported steps can predate local history and need a full pass.
    pub(super) fn applied_damage(&self, steps: usize) -> Option<Damage> {
        let mut damage = [None; 4];
        let mut prefix = 0;
        for stroke in &self.strokes[..self.applied] {
            if stroke.start != prefix {
                return None;
            }
            for (slot, region) in damage.iter_mut().zip(stroke.damage) {
                if let Some(region) = region {
                    extend(slot, region);
                }
            }
            prefix = stroke.end;
        }
        (prefix == steps).then_some(damage)
    }

    pub(super) fn record(&mut self, index: usize, update: &abi::LiquifyUpdate) {
        // Only a changed native step forks the history. Taps, a zero-pressure
        // pass and fully off-canvas gestures preserve the redo branch.
        if self.new_stroke || self.applied == 0 {
            self.strokes.truncate(self.applied);
            self.redo.clear();
            self.strokes.push(Gesture {
                start: index,
                end: index,
                damage: [None; 4],
            });
            self.applied += 1;
            self.new_stroke = false;
        }
        let current = &mut self.strokes[self.applied - 1];
        debug_assert_eq!(current.end, index);
        current.end += 1;
        include(&mut current.damage, update);
    }

    fn next(&self, direction: Direction) -> Option<Gesture> {
        let i = match direction {
            Direction::Undo => self.applied.checked_sub(1)?,
            Direction::Redo => self.applied,
        };
        self.strokes.get(i).copied()
    }
}

impl Draft {
    pub(crate) fn enable_history(mut self) -> Result<Self, String> {
        let mut history = Box::<History>::default();
        history
            .strokes
            .try_reserve_exact(MAX_STEPS)
            .map_err(|_| "Cannot reserve Liquify stroke history")?;
        self.history = Some(history);
        Ok(self)
    }
    pub(super) fn clear_history(&mut self) {
        if let Some(history) = &mut self.history {
            history.strokes.clear();
            history.applied = 0;
            history.redo.clear();
            history.new_stroke = true;
        }
    }
    pub(super) fn cancel_history_work(&mut self) {
        if let Some(history) = &mut self.history {
            history.job = None;
        }
    }
    pub(crate) fn start_gesture(&mut self) {
        if let Some(history) = &mut self.history {
            history.new_stroke = true;
        }
    }
    pub(crate) fn history_pending(&self) -> bool {
        self.history.as_ref().is_some_and(|h| h.job.is_some())
    }
    pub(crate) fn can_step(&self, direction: Direction) -> bool {
        self.valid
            && self.pending.iter().all(Option::is_none)
            && self
                .history
                .as_ref()
                .is_some_and(|h| h.job.is_none() && h.next(direction).is_some())
    }

    pub(crate) fn start_history_step(
        &mut self,
        s: &Session,
        direction: Direction,
    ) -> Result<(), String> {
        self.check_source(s)?;
        if !self.can_step(direction) {
            return Err("No Liquify stroke available".into());
        }
        s.doc.validate_owner_transform_scope(&self.scope)?;
        let h = self.history.as_mut().unwrap();
        let gesture = h.next(direction).unwrap();
        let count = gesture.end - gesture.start;
        let mut work = Vec::new();
        let source = match direction {
            Direction::Undo => {
                if self.request.steps.len() != gesture.end {
                    return Err("Liquify stroke history changed".into());
                }
                if h.redo.capacity() < MAX_STEPS {
                    h.redo
                        .try_reserve_exact(MAX_STEPS - h.redo.len())
                        .map_err(|_| "Cannot reserve Liquify redo steps")?;
                }
                &self.request.steps[..gesture.start]
            }
            Direction::Redo => {
                if self.request.steps.len() != gesture.start || h.redo.len() < count {
                    return Err("Liquify stroke history changed".into());
                }
                &h.redo[h.redo.len() - count..]
            }
        };
        work.try_reserve_exact(source.len())
            .map_err(|_| "Cannot reserve Liquify history work")?;
        work.extend_from_slice(source);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let mut field = self.field.take().unwrap();
        self.valid = false;
        // The independent handle permits serialized use. Move its sole owner
        // (including the module lease) and keep the last preview on screen.
        let worker = std::thread::Builder::new()
            .name("liquify-history".into())
            .spawn(move || {
                if direction == Direction::Undo {
                    field.clear()?;
                }
                for step in work {
                    if stop.load(Ordering::Relaxed) {
                        return Err("Liquify draft closed".into());
                    }
                    if push_field(&mut field, &step)?.count == 0 {
                        return Err("Liquify history no longer matches the original draft".into());
                    }
                }
                Ok(field)
            });
        match worker {
            Ok(worker) => {
                h.job = Some(Job {
                    direction,
                    gesture,
                    cancelled,
                    worker: Some(worker),
                });
                Ok(())
            }
            Err(error) => {
                self.release_working_set();
                Err(error.to_string())
            }
        }
    }

    /// The caller polls during idle UI frames. Publish a new transcript only
    /// after every affected owner region has been sampled successfully.
    pub(crate) fn poll_history(&mut self, s: &Session) -> Result<bool, String> {
        let Some(history) = &mut self.history else {
            return Ok(false);
        };
        let Some(job) = history.job.as_ref() else {
            return Ok(false);
        };
        if self.request.document_identity != s.doc.identity
            || self.request.document_revision != s.revision
        {
            self.release_working_set();
            return Err("Liquify source changed; discard the stale draft".into());
        }
        if !job.worker.as_ref().unwrap().is_finished()
            || crate::plugins::owner_affine::require_idle(s).is_err()
        {
            return Ok(false);
        }
        let mut job = history.job.take().unwrap();
        let field = job
            .worker
            .take()
            .unwrap()
            .join()
            .map_err(|_| "Liquify history worker stopped".to_string())
            .and_then(|result| result);
        let restore = field.and_then(|field| {
            // Recheck the exact mask pairing and staging limits before a
            // completed worker result can touch any private owner buffer.
            s.doc.validate_owner_transform_scope(&self.scope)?;
            self.field = Some(field);
            self.valid = true;
            self.pending = job.gesture.damage;
            self.flush(s)
        });
        if let Err(error) = restore {
            self.release_working_set();
            return Err(error);
        }

        let history = self.history.as_mut().unwrap();
        let gesture = job.gesture;
        let steps = &mut self.request.steps;
        match job.direction {
            Direction::Undo => {
                history.redo.extend_from_slice(&steps[gesture.start..]);
                steps.truncate(gesture.start);
                history.applied -= 1;
            }
            Direction::Redo => {
                let start = history.redo.len() - (gesture.end - gesture.start);
                steps.extend_from_slice(&history.redo[start..]);
                history.redo.truncate(start);
                history.applied += 1;
            }
        }
        history.new_stroke = true;
        Ok(true)
    }
}
