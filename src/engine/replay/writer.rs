//! One writer for contact segments and the intervening desktop tool changes.
use super::*;
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread::{self, JoinHandle},
    time::Duration,
};

const MAX_SNAPSHOTS: usize = 4;
const MAX_SNAPSHOT_BYTES: usize = 32 * 1024 * 1024;

struct Draft {
    captured: Captured,
    samples: usize,
    bytes: usize,
    complete: bool,
    #[cfg(test)]
    fail_after: Option<usize>,
    #[cfg(test)]
    gate: Option<Receiver<()>>,
}

struct Job {
    captured: Captured,
    previous: Arc<State>,
    head: Hash,
    length: u64,
    #[cfg(test)]
    fail_after: Option<usize>,
    #[cfg(test)]
    gate: Option<Receiver<()>>,
}

type Completion = (Result<Prepared, ActionError>, Duration);

pub(super) struct Writer {
    jobs: Option<SyncSender<Job>>,
    completions: Receiver<Completion>,
    thread: Option<JoinHandle<()>>,
    current: Option<(usize, usize, bool)>,
    waiting: VecDeque<Draft>,
}

fn disconnected() -> ActionError {
    ActionError::new("replay_storage", "Background replay writer stopped")
}

impl Writer {
    fn start(path: PathBuf) -> Result<Self, ActionError> {
        let (jobs, input) = mpsc::sync_channel::<Job>(1);
        let (output, completions) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("micopi-replay".into())
            .spawn(move || {
                // A separate open gives readers and the writer independent seek positions.
                let mut file = OpenOptions::new().write(true).open(path);
                while let Ok(job) = input.recv() {
                    #[cfg(test)]
                    if let Some(gate) = job.gate {
                        let _ = gate.recv_timeout(Duration::from_secs(10));
                    }
                    let start = Instant::now();
                    let result = (|| {
                        let file = file
                            .as_mut()
                            .map_err(|e| ActionError::new("replay_storage", e.to_string()))?;
                        let prepared =
                            Journal::encode(job.captured, &job.previous, job.head, job.length)?;
                        Journal::append(
                            file,
                            job.length,
                            &prepared,
                            #[cfg(test)]
                            job.fail_after,
                        )?;
                        Ok(prepared)
                    })();
                    if output.send((result, start.elapsed())).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            jobs: Some(jobs),
            completions,
            thread: Some(thread),
            current: None,
            waiting: VecDeque::new(),
        })
    }

    fn submit(
        &mut self,
        mut draft: Draft,
        previous: &Arc<State>,
        head: Hash,
        length: u64,
        sequence: usize,
    ) -> Result<(), ActionError> {
        debug_assert!(self.current.is_none());
        draft.captured.event.sequence = sequence;
        self.jobs
            .as_ref()
            .unwrap()
            .try_send(Job {
                captured: draft.captured,
                previous: previous.clone(),
                head,
                length,
                #[cfg(test)]
                fail_after: draft.fail_after,
                #[cfg(test)]
                gate: draft.gate,
            })
            .map_err(|_| disconnected())?;
        self.current = Some((draft.samples, draft.bytes, draft.complete));
        Ok(())
    }

    fn complete(&mut self, wait: bool) -> Option<Completion> {
        self.current?;
        let completion = if wait {
            self.completions
                .recv()
                .map_err(|_| TryRecvError::Disconnected)
        } else {
            self.completions.try_recv()
        };
        if matches!(completion, Err(TryRecvError::Empty)) {
            return None;
        }
        self.current = None;
        Some(completion.unwrap_or_else(|_| (Err(disconnected()), Duration::ZERO)))
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        drop(self.jobs.take());
        // Exactly one job can be outstanding and the reply channel holds one reply.
        // Join before Journal removes the spool file (also on Windows).
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Journal {
    // A queued tool change has no pointer samples, but still owns a slot,
    // a file append and a rollback boundary.
    pub(crate) fn has_pending_writes(&self) -> bool {
        self.writer
            .as_ref()
            .is_some_and(|writer| writer.current.is_some() || !writer.waiting.is_empty())
    }

    pub(crate) fn pending_tool_changes(&self) -> usize {
        self.writer.as_ref().map_or(0, |writer| {
            usize::from(writer.current.is_some_and(|(samples, _, _)| samples == 0))
                + writer
                    .waiting
                    .iter()
                    .filter(|draft| draft.samples == 0)
                    .count()
        })
    }

    pub(crate) fn in_flight_samples(&self) -> usize {
        self.writer.as_ref().map_or(0, |writer| {
            writer.current.map_or(0, |job| job.0)
                + writer.waiting.iter().map(|job| job.samples).sum::<usize>()
        })
    }

    pub(crate) fn can_queue_tail(&self, doc: &Document) -> bool {
        // Prefer leaving a short tail in the local buffer while a segment of
        // an active stroke is being encoded. The next Down can force capture.
        self.writer
            .as_ref()
            .and_then(|writer| writer.current)
            .is_none_or(|(_, _, complete)| complete)
            && self.can_queue_snapshot(doc)
    }

    pub(crate) fn can_queue_snapshot(&self, doc: &Document) -> bool {
        let Some(writer) = &self.writer else {
            return true;
        };
        let pending = usize::from(writer.current.is_some()) + writer.waiting.len();
        if pending == 0 {
            return true;
        }
        let current_bytes = writer.current.map_or(0, |(_, bytes, _)| bytes);
        pending < MAX_SNAPSHOTS
            && current_bytes
                + writer.waiting.iter().map(|job| job.bytes).sum::<usize>()
                + Self::capture_pixel_budget(doc)
                <= MAX_SNAPSHOT_BYTES
    }

    fn capture_pixel_budget(doc: &Document) -> usize {
        let raw = doc.replay_tiles.len() * TILE * TILE * 4;
        let mask = doc.replay_mask_tiles.len() * TILE * TILE;
        let surface = if doc.requires_renderer() {
            doc.replay_composite_tile_count() * TILE * TILE * 4
        } else {
            0
        };
        raw + mask + surface
    }

    pub(crate) fn queue_segment(
        &mut self,
        doc: &mut Document,
        metadata: Metadata,
        source: Source,
        error: Option<String>,
    ) -> Result<(), ActionError> {
        let (sample_count, complete) = match &source {
            Source::Pointer { samples, complete } if !samples.is_empty() => {
                (samples.len(), *complete)
            }
            Source::Action { action, .. }
                if matches!(action.as_str(), "tool.select" | "brush.set") =>
            {
                (0, true)
            }
            _ => return Err(bad("Unexpected background recording source")),
        };
        debug_assert!(self.can_queue_snapshot(doc));
        if self.writer.is_none() {
            self.writer = Some(Writer::start(self.path.clone())?);
        }
        let bytes = Self::capture_pixel_budget(doc);
        let captured = self.capture(doc, metadata, source, error.is_none(), error, true)?;
        let draft = Draft {
            captured,
            samples: sample_count,
            bytes,
            complete,
            #[cfg(test)]
            fail_after: self.fail_after.take(),
            #[cfg(test)]
            gate: self.writer_gate.take(),
        };
        let writer = self.writer.as_mut().unwrap();
        if writer.current.is_some() || !writer.waiting.is_empty() {
            writer.waiting.push_back(draft);
            Ok(())
        } else {
            writer.submit(
                draft,
                &self.state,
                self.head,
                self.length,
                self.entries.len(),
            )
        }
    }

    pub(crate) fn poll_segment(
        &mut self,
        wait: bool,
    ) -> Option<(Result<bool, ActionError>, Duration)> {
        let writer = self.writer.as_mut()?;
        if writer.current.is_none() {
            if let Some(draft) = writer.waiting.pop_front() {
                if let Err(error) = writer.submit(
                    draft,
                    &self.state,
                    self.head,
                    self.length,
                    self.entries.len(),
                ) {
                    writer.waiting.clear();
                    return Some((Err(error), Duration::ZERO));
                }
            }
        }
        let (result, elapsed) = writer.complete(wait)?;
        if result.is_err() {
            writer.waiting.clear();
        }
        let complete = result.map(|prepared| {
            let complete = matches!(
                prepared.event.source,
                Source::Pointer { complete: true, .. } | Source::Action { .. }
            );
            self.publish(prepared);
            complete
        });
        Some((complete, elapsed))
    }
}
