//! Session journal boundary and read-only outcome replay. No recorded command is reexecuted.
use super::{ActionError, ActionResult, Operation, Session};
use crate::engine::replay::{Journal, Metadata, Source, State, MAX_ARCHIVE};
use serde_json::{json, Value};
use std::path::PathBuf;

pub(super) const POINTER_SEGMENT_SAMPLES: usize = 256;
const MAX_PENDING_POINTER_SAMPLES: usize = 1024;

impl Session {
    pub(crate) fn replay_metadata(&self) -> Metadata {
        Metadata {
            width: self.doc.width,
            height: self.doc.height,
            active: self.doc.active,
            composition: self.doc.composition(),
            selected_tool: self.selected_tool.clone(),
            tool: self.tool,
            parameters: self.parameters.clone(),
            view: self.view,
            revision: self.revision,
            dirty: self.doc.dirty,
            file: self.file.clone(),
            source_file: self.source_file.clone(),
            ui: self.ui.clone(),
            drawing: self.is_drawing(),
            render_error: self.doc.render_error.clone(),
        }
    }
    pub(crate) fn replay_ensure(&mut self) -> Result<(), ActionError> {
        if let Some(error) = &self.replay_error {
            return Err(ActionError::new(
                "replay_storage",
                format!("Recording stopped after a journal error: {error}"),
            ));
        }
        if self.journal.is_none() {
            let meta = self.replay_metadata();
            let environment = self.registry.describe();
            self.journal = Some(Journal::new(&mut self.doc, meta, environment)?);
            self.replay_identity = self.doc.identity;
        }
        Ok(())
    }
    pub(crate) fn replay_flush(
        &mut self,
        complete: bool,
        error: Option<String>,
    ) -> Result<(), ActionError> {
        self.poll_replay_segment(true)?;
        if self.replay_samples.is_empty() {
            return Ok(());
        }
        let deferred_finish = self.replay_finish_pending;
        let started = std::time::Instant::now();
        let samples = std::mem::take(&mut self.replay_samples);
        let result = self.replay_commit(
            Source::Pointer {
                samples,
                complete: complete || deferred_finish,
            },
            error.is_none(),
            error,
        );
        self.drawing_performance
            .replay_flush
            .observe(started.elapsed());
        self.replay_samples = Vec::with_capacity(POINTER_SEGMENT_SAMPLES);
        self.finish_segment_result(result)?;
        if deferred_finish {
            self.clear_replay_contact();
        }
        Ok(())
    }

    fn finish_segment_result(
        &mut self,
        result: Result<(), ActionError>,
    ) -> Result<(), ActionError> {
        if let Err(error) = &result {
            if error.code != "render_error" {
                self.replay_error = Some(error.to_string());
            }
            let current = self.pointer_checkpoint.take();
            if let Some((saved, mark)) = self.released_checkpoints.pop_front().or(current) {
                let rollback = self.journal.as_mut().unwrap().rollback(mark);
                saved.restore(self);
                if let Err(error) = rollback {
                    self.replay_error = Some(format!("Contact rollback failed: {error}"));
                }
            }
        }
        result
    }

    pub(super) fn poll_replay_segment(&mut self, wait: bool) -> Result<(), ActionError> {
        while self.poll_next_replay_segment(wait)? {}
        Ok(())
    }

    pub(super) fn poll_next_replay_segment(&mut self, wait: bool) -> Result<bool, ActionError> {
        let Some(journal) = self.journal.as_mut() else {
            return Ok(false);
        };
        if !journal.has_pending_writes() {
            return Ok(false);
        }
        let started = wait.then(std::time::Instant::now);
        let Some((result, worker_time)) = journal.poll_segment(wait) else {
            return Ok(false);
        };
        if let Some(started) = started {
            self.drawing_performance
                .replay_wait
                .observe(started.elapsed());
        }
        self.drawing_performance.replay_worker.observe(worker_time);
        let completed_contact = result.as_ref().is_ok_and(|finished| *finished);
        self.finish_segment_result(result.map(|_| ()))?;
        if completed_contact {
            if self.released_checkpoints.pop_front().is_some() {
                let journal = self.journal.as_ref().unwrap();
                let (saved, mark) = self
                    .released_checkpoints
                    .front_mut()
                    .or(self.pointer_checkpoint.as_mut())
                    .expect("overlapped contact");
                saved.use_replay_base(journal.state.clone());
                *mark = journal.checkpoint();
            } else {
                self.clear_replay_contact();
            }
        }
        Ok(true)
    }

    pub(super) fn admit_rapid_replay_tail(&mut self) -> Result<(), ActionError> {
        // Capture the released contact before another one changes its pixels.
        if self.replay_finish_pending && !self.replay_samples.is_empty() {
            self.queue_with_backpressure(true)?;
        }
        Ok(())
    }

    pub(super) fn retain_released_checkpoint(&mut self) {
        self.released_checkpoints.push_back(
            self.pointer_checkpoint
                .take()
                .expect("released desktop operation"),
        );
        self.replay_finish_pending = false;
    }

    pub(super) fn begin_queued_control(
        &mut self,
        action: &super::Action,
    ) -> Result<bool, ActionError> {
        if !self.replay_finish_pending
            || self.runtime != "desktop"
            || self.execution_depth != 0
            || self.atomic_depth != 0
            || self.read_depth != 0
            || self.stroke.active()
            || self.pointer_checkpoint.is_none()
            || self.replay_error.is_some()
            || self.replay_identity != self.doc.identity
            || self.pending_save.is_some()
            || self.restored_replay.is_some()
            || action.expected_revision.is_some()
        {
            return Ok(false);
        }
        // Never defer plugin macros, document effects or external requests.
        let operation = self
            .registry
            .actions
            .get(&action.action)
            .and_then(|d| d.operation);
        if !matches!(
            (action.action.as_str(), operation),
            ("tool.select", Some(Operation::SelectTool))
                | ("brush.set", Some(Operation::Parameters))
        ) {
            return Ok(false);
        }

        self.poll_replay_segment(false)?;
        if !self.replay_finish_pending {
            return Ok(false);
        }
        self.admit_rapid_replay_tail()?;
        self.reserve_replay_snapshot()?;
        if !self.replay_finish_pending || !self.replay_writer_busy() {
            return Ok(false);
        }
        // The preceding operation already owns its immutable pixel snapshot.
        // As each predecessor publishes, poll_next_replay_segment advances
        // the next rollback base before submitting the following append.
        self.retain_released_checkpoint();
        self.pointer_checkpoint = Some((
            super::atomic::Checkpoint::capture(self),
            self.journal.as_ref().unwrap().checkpoint(),
        ));
        self.replay_direct_contact = false;
        Ok(true)
    }

    pub(super) fn finish_queued_control(
        &mut self,
        action: super::Action,
        result: &ActionResult,
    ) -> Result<(), ActionError> {
        let error = result.as_ref().err().map(ToString::to_string);
        self.replay_finish_pending = true;
        self.submit_replay_segment(
            Source::Action {
                action: action.action,
                args: action.args,
                depth: 1,
                context: None,
            },
            error,
        )
    }

    fn queue_with_backpressure(&mut self, complete: bool) -> Result<(), ActionError> {
        self.reserve_replay_snapshot()?;
        self.queue_replay_segment(complete)
    }

    fn reserve_replay_snapshot(&mut self) -> Result<(), ActionError> {
        // The worker rebases each queued snapshot on the last acknowledged
        // state at submission. Wait only for enough space for this snapshot.
        while !self.journal.as_ref().unwrap().can_queue_snapshot(&self.doc) {
            self.poll_next_replay_segment(true)?;
        }
        Ok(())
    }

    pub(super) fn replay_provisional_segment(&mut self) -> Result<(), ActionError> {
        if self.runtime != "desktop" || self.pointer_checkpoint.is_none() || self.atomic_depth != 0
        {
            return self.replay_flush(false, None);
        }
        if self.replay_samples.len() < MAX_PENDING_POINTER_SAMPLES && self.replay_writer_busy() {
            // Coalesce while busy without capturing tiles on every sample.
            return Ok(());
        }
        self.queue_with_backpressure(false)
    }

    fn queue_replay_segment(&mut self, complete: bool) -> Result<(), ActionError> {
        let samples = std::mem::replace(
            &mut self.replay_samples,
            Vec::with_capacity(POINTER_SEGMENT_SAMPLES),
        );
        self.submit_replay_segment(Source::Pointer { samples, complete }, None)
    }

    fn submit_replay_segment(
        &mut self,
        source: Source,
        error: Option<String>,
    ) -> Result<(), ActionError> {
        let started = std::time::Instant::now();
        let metadata = self.replay_metadata();
        let result =
            self.journal
                .as_mut()
                .unwrap()
                .queue_segment(&mut self.doc, metadata, source, error);
        self.drawing_performance
            .replay_flush
            .observe(started.elapsed());
        if result.is_err() {
            // Capture can fail before submitting the current contact. Settle
            // predecessors first so a failed capture never races their writes.
            self.poll_replay_segment(true)?;
        }
        self.finish_segment_result(result)
    }

    pub(super) fn clear_replay_contact(&mut self) {
        self.replay_direct_contact = false;
        self.replay_finish_pending = false;
        self.pointer_checkpoint = None;
    }

    pub(super) fn defer_replay_finish(&mut self) -> Result<(), ActionError> {
        self.replay_finish_pending = true;
        self.advance_replay_writer()
    }

    pub(crate) fn advance_replay_writer(&mut self) -> Result<(), ActionError> {
        self.poll_replay_segment(false)?;
        if self.replay_finish_pending
            && !self.replay_samples.is_empty()
            && self
                .journal
                .as_ref()
                .is_some_and(|journal| journal.can_queue_tail(&self.doc))
        {
            self.queue_replay_segment(true)?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn settle_submitted_replay(&mut self) -> Result<(), ActionError> {
        self.poll_replay_segment(true)?;
        self.advance_replay_writer()?;
        self.poll_replay_segment(true)
    }

    fn replay_pending_samples(&self) -> usize {
        self.replay_samples.len() + self.replay_worker_pending_samples()
    }

    pub(crate) fn replay_worker_pending_samples(&self) -> usize {
        self.journal.as_ref().map_or(0, Journal::in_flight_samples)
    }
    pub(crate) fn replay_writer_busy(&self) -> bool {
        self.journal
            .as_ref()
            .is_some_and(Journal::has_pending_writes)
    }
    pub(crate) fn replay_boundary(&mut self) -> Result<(), ActionError> {
        if self.atomic_depth != 0 {
            return Ok(());
        }
        self.replay_ensure()?;
        self.replay_flush(false, None)?;
        let meta = self.replay_metadata();
        let journal = self.journal.as_ref().unwrap();
        if journal.already_observed(&self.doc, &meta) {
            return Ok(());
        }
        let prepared = journal.prepare(
            &mut self.doc,
            meta,
            Source::Observed {
                reason: "State synchronized before an operation".into(),
            },
            true,
            None,
        );
        let p = match prepared {
            Ok(p) => p,
            Err(error) => {
                self.replay_error = Some(error.to_string());
                return Err(error);
            }
        };
        if Journal::changed(&p) {
            if let Err(error) = self.journal.as_mut().unwrap().commit(p) {
                self.replay_error = Some(error.to_string());
                return Err(error);
            }
        }
        Ok(())
    }
    pub(crate) fn replay_commit(
        &mut self,
        source: Source,
        success: bool,
        error: Option<String>,
    ) -> Result<(), ActionError> {
        if self.atomic_depth != 0 {
            return Ok(());
        }
        self.replay_ensure()?;
        let metadata = self.replay_metadata();
        let result = (|| {
            let prepared = self.journal.as_ref().unwrap().prepare(
                &mut self.doc,
                metadata,
                source,
                success,
                error,
            )?;
            self.journal.as_mut().unwrap().commit(prepared)
        })();
        if let Err(error) = &result {
            // A compositor failure leaves the journal untouched and can be
            // retried after document rollback; it is not a storage fault.
            if error.code != "render_error" {
                self.replay_error = Some(error.to_string());
            }
        }
        result
    }
    pub(crate) fn replay_action(
        &mut self,
        id: &str,
        args: &Value,
        op: Option<Operation>,
        success: bool,
        error: Option<String>,
        result: Option<&Value>,
    ) -> Result<(), ActionError> {
        if self.atomic_depth != 0 {
            return Ok(());
        }
        if let Some(journal) = self.restored_replay.take() {
            self.journal = Some(journal);
            self.replay_identity = self.doc.identity;
            self.replay_error = None;
        } else if self.replay_identity != self.doc.identity && op != Some(Operation::New) {
            self.journal = None;
            self.replay_error = None;
            self.replay_identity = self.doc.identity;
        }
        let context = if op == Some(Operation::Export) {
            let artifact = self.export_event.take();
            if success {
                artifact
            } else {
                None
            }
        } else if success
            && matches!(
                op,
                Some(
                    Operation::TransformPixels
                        | Operation::TransformRepeat
                        | Operation::TransformRepeatCopy
                )
            )
        {
            self.transform_event.take()
        } else if success && op == Some(Operation::Liquify) {
            result.map(|result| serde_json::json!({"liquify":result}))
        } else if success && op.is_some_and(Operation::is_brush_preset) {
            result.map(|result| serde_json::json!({"brush_presets":result}))
        } else if success && op == Some(Operation::ArrangeLayers) {
            result.map(|result| {
                serde_json::json!({"arrangement":{
                    "mode":result["mode"],"reference":result["reference"],
                    "reference_bounds":result["reference_bounds"],"targets":result["targets"]
                }})
            })
        } else if success && matches!(op, Some(Operation::MovePixels | Operation::Nudge)) {
            Some(
                serde_json::json!({"movement":crate::plugins::movement::context(self,op.unwrap(),args)}),
            )
        } else if success && op.is_some_and(Operation::system_clipboard_mutation) {
            self.system_clipboard_event.take()
        } else if success
            && matches!(
                op,
                Some(
                    Operation::ClipboardCopy
                        | Operation::ClipboardCopyMerged
                        | Operation::ClipboardCut
                        | Operation::ClipboardPaste
                        | Operation::ClipboardPasteInPlace
                )
            )
        {
            Some(serde_json::json!({"clipboard": crate::plugins::clipboard::state(self)}))
        } else {
            None
        };
        let source = Source::Action {
            action: id.into(),
            args: args.clone(),
            depth: self.execution_depth,
            context,
        };
        if success && op == Some(Operation::New) {
            // Publish a new document recording only after its genesis and action
            // are durable; retain the old recording for the caller's rollback.
            let meta = self.replay_metadata();
            let mut replacement =
                Journal::new(&mut self.doc, meta.clone(), self.registry.describe())?;
            #[cfg(test)]
            if let Some(old) = self.journal.as_mut() {
                old.transfer_pending_write_fault(&mut replacement);
            }
            let prepared = replacement.prepare(&mut self.doc, meta, source, true, None)?;
            replacement.commit(prepared)?;
            self.journal = Some(replacement);
            self.replay_identity = self.doc.identity;
            self.replay_error = None;
            return Ok(());
        }
        if let Some((path, old_file, old_dirty, old_revision)) = self.pending_save.take() {
            // A saved project is a full verification boundary, including callers of
            // the public engine API which may have written pixel storage directly.
            self.doc.invalidate();
            let count = self.doc.width.div_ceil(crate::engine::TILE)
                * self.doc.height.div_ceil(crate::engine::TILE);
            self.doc
                .replay_tiles
                .extend((0..self.doc.layers.len()).flat_map(|l| (0..count).map(move |id| (l, id))));
            let mask_ids: Vec<_> = self
                .doc
                .mask_state()
                .items
                .iter()
                .map(|mask| mask.id)
                .collect();
            self.doc.replay_mask_tiles.extend(
                mask_ids
                    .into_iter()
                    .flat_map(|mask_id| (0..count).map(move |tile| (mask_id, tile))),
            );
            let preparation = (|| {
                self.replay_ensure()?;
                let meta = self.replay_metadata();
                let p = self.journal.as_ref().unwrap().prepare(
                    &mut self.doc,
                    meta,
                    source,
                    true,
                    None,
                )?;
                let bytes = self.journal.as_mut().unwrap().bytes(Some(&p))?;
                Ok::<_, ActionError>((p, bytes))
            })();
            let (p, bytes) = match preparation {
                Ok(value) => value,
                Err(error) => {
                    self.file = old_file;
                    self.doc.dirty = old_dirty;
                    self.revision = old_revision;
                    self.replay_error = Some(error.to_string());
                    return Err(error);
                }
            };
            let mark = self.journal.as_ref().unwrap().checkpoint();
            if let Err(error) = self.journal.as_mut().unwrap().commit(p) {
                self.file = old_file;
                self.doc.dirty = old_dirty;
                self.revision = old_revision;
                self.replay_error = Some(error.to_string());
                return Err(error);
            }
            match self.doc.save_with_replay(&path, Some(&bytes)) {
                Ok(()) => return Ok(()),
                Err(error) => {
                    self.file = old_file;
                    self.doc.dirty = old_dirty;
                    self.revision = old_revision;
                    if let Err(rollback) = self.journal.as_mut().unwrap().rollback(mark) {
                        self.replay_error = Some(rollback.to_string());
                        return Err(rollback);
                    }
                    self.replay_commit(
                        Source::Action {
                            action: id.into(),
                            args: args.clone(),
                            depth: self.execution_depth,
                            context: None,
                        },
                        false,
                        Some(error.to_string()),
                    )?;
                    return Err(error.into());
                }
            }
        }
        let _ = op;
        self.replay_commit(source, success, error)
    }
    pub fn replay_status(&self) -> Value {
        let mut status = self
            .journal
            .as_ref()
            .map(Journal::status)
            .unwrap_or(json!({"recording":true,"events":0,"frames":0,"bytes":0}));
        status["pending_samples"] = json!(self.replay_pending_samples());
        status["worker_pending_samples"] = json!(self.replay_worker_pending_samples());
        status["worker_pending_tool_changes"] = json!(self
            .journal
            .as_ref()
            .map_or(0, Journal::pending_tool_changes));
        status["contact_finish_pending"] =
            json!(self.replay_finish_pending && self.replay_pending_samples() != 0);
        status["transaction_pending"] =
            json!(self.atomic_depth != 0 || self.pointer_checkpoint.is_some());
        let earliest_contact = self
            .released_checkpoints
            .front()
            .or(self.pointer_checkpoint.as_ref());
        status["committed_head_hash"] = earliest_contact
            .map(|(_, m)| json!(m.head_hash()))
            .unwrap_or_else(|| status["head_hash"].clone());
        status["committed_events"] = earliest_contact
            .map(|(_, m)| json!(m.event_count()))
            .unwrap_or_else(|| status["events"].clone());
        status["fault"] = json!(self.replay_error);
        status["recording"] = json!(self.replay_error.is_none());
        status["loaded"] = self
            .loaded_replay
            .as_ref()
            .map(Journal::status)
            .unwrap_or(Value::Null);
        status
    }
    pub fn replay_journal(&mut self, loaded: bool) -> Result<&mut Journal, ActionError> {
        if loaded {
            self.loaded_replay.as_mut().ok_or_else(|| {
                ActionError::new("replay_missing", "No replay archive has been loaded")
            })
        } else {
            self.journal.as_mut().ok_or_else(|| {
                ActionError::new("replay_missing", "No operations have been recorded yet")
            })
        }
    }
    pub fn replay_preview(&mut self, index: usize, loaded: bool) -> Result<State, ActionError> {
        self.replay_journal(loaded)?.preview(index)
    }
}
pub fn execute(s: &mut Session, op: Operation, args: Value) -> ActionResult {
    use Operation::*;
    let loaded = args["source"].as_str() == Some("loaded");
    let path = || {
        args["path"]
            .as_str()
            .map(PathBuf::from)
            .ok_or_else(|| ActionError::new("invalid_arguments", "Missing path"))
    };
    match op {
        ReplayOpen => {
            s.ui_effects.push_back(json!({"id":"replay.open"}));
            Ok(json!({"opened":true,"runtime":s.runtime}))
        }
        ReplayStatus => Ok(s.replay_status()),
        ReplayEvents => s.replay_journal(loaded)?.events(
            args["start"].as_u64().unwrap_or(0) as usize,
            args["limit"].as_u64().unwrap_or(64) as usize,
        ),
        ReplayVerify => {
            if !loaded && s.replay_error.is_some() {
                return Err(ActionError::new("replay_incomplete","The live document has an uncommitted recording failure; only the stored prefix can be trusted"));
            }
            let mut result = s
                .replay_journal(loaded)?
                .verify(args["expected_head"].as_str())?;
            let pending = !loaded && s.pointer_checkpoint.is_some();
            result["scope"] = json!(if pending {
                "provisional contact prefix"
            } else {
                "committed events"
            });
            result["transaction_pending"] = json!(pending || s.atomic_depth != 0);
            result["pending_samples"] = json!(if loaded {
                0
            } else {
                s.replay_pending_samples()
            });
            result["stroke_in_progress"] = json!(!loaded && s.is_drawing());
            Ok(result)
        }
        ReplayExport => {
            if !loaded && s.replay_finish_pending {
                s.replay_flush(true, None)?;
            }
            if !loaded && s.pointer_checkpoint.is_some() {
                return Err(ActionError::new(
                    "stroke_active",
                    "Finish the current contact before sealing a replay archive",
                ));
            }
            let path = path()?;
            s.replay_journal(loaded)?.export(&path)?;
            Ok(json!({"path":path,"head_hash":s.replay_journal(loaded)?.status()["head_hash"]}))
        }
        ReplayLoad => {
            let file = path()?;
            let journal = Journal::from_path(&file)?;
            let status = journal.status();
            s.loaded_replay = Some(journal);
            Ok(status)
        }
        ReplaySeek | ReplaySnapshot => {
            let index = args["event"]
                .as_u64()
                .map(|n| n as usize)
                .unwrap_or(s.replay_journal(loaded)?.entries.len() - 1);
            let state = s.replay_preview(index, loaded)?;
            if op == ReplaySnapshot {
                let bytes = png(&state)?;
                Ok(
                    json!({"mimeType":"image/png","data":super::codec::base64(&bytes),"width":state.metadata.width,"height":state.metadata.height,"event":index}),
                )
            } else {
                Ok(
                    json!({"event":index,"metadata":state.metadata,"state_hash":crate::engine::replay::hex(&state.digest()),"surface_hash":crate::engine::replay::hex(&state.surface_hash())}),
                )
            }
        }
        ReplayFrames => {
            if !loaded && s.replay_finish_pending {
                s.replay_flush(true, None)?;
            }
            if !loaded && s.pointer_checkpoint.is_some() {
                return Err(ActionError::new(
                    "stroke_active",
                    "Finish the current contact before exporting replay frames",
                ));
            }
            let directory = path()?;
            if directory.exists() && std::fs::read_dir(&directory)?.next().is_some() {
                return Err(ActionError::new(
                    "replay_output_exists",
                    "Frame export requires a new or empty directory",
                ));
            }
            std::fs::create_dir_all(&directory)?;
            let limit = args["max_frames"].as_u64().unwrap_or(300) as usize;
            let candidates: Vec<_> = s
                .replay_journal(loaded)?
                .entries
                .iter()
                .filter(|e| e.visual)
                .map(|e| e.sequence)
                .collect();
            let step = candidates.len().div_ceil(limit.max(1)).max(1);
            let mut selected: Vec<_> = candidates.into_iter().step_by(step).collect();
            let last = s.replay_journal(loaded)?.entries.len() - 1;
            if selected.last() != Some(&last) {
                if selected.len() >= limit.max(1) {
                    selected.pop();
                }
                selected.push(last);
            }
            let mut frames = vec![];
            for (number, index) in selected.into_iter().enumerate() {
                let state = s.replay_preview(index, loaded)?;
                let name = format!("frame-{number:06}.png");
                std::fs::write(directory.join(&name), png(&state)?)?;
                frames.push(json!({"file":name,"event":index,"state_hash":crate::engine::replay::hex(&state.digest())}));
            }
            let manifest = json!({"format":"MiCoPi PNG time-lapse frames","fps":args["fps"].as_u64().unwrap_or(12),"head_hash":s.replay_journal(loaded)?.status()["head_hash"],"frames":frames});
            std::fs::write(
                directory.join("manifest.json"),
                serde_json::to_vec_pretty(&manifest)?,
            )?;
            Ok(json!({"path":directory,"frames":manifest["frames"].as_array().unwrap().len()}))
        }
        ReplayRecover => {
            let path = path()?;
            super::codec::export(&mut s.doc, &path)?;
            Ok(
                json!({"path":path,"verified_recording":false,"purpose":"Recover current canvas independently of a failed journal"}),
            )
        }
        _ => Err(ActionError::new("internal", "Invalid replay operation")),
    }
}
pub fn png(state: &State) -> Result<Vec<u8>, ActionError> {
    super::png_io::encode(
        state.metadata.width,
        state.metadata.height,
        state.pixels(),
        state.metadata.composition.document_info.export_density(),
    )
}

pub fn read_embedded(doc: &mut crate::engine::Document) -> Result<Option<Journal>, ActionError> {
    if let Some(bytes) = doc.replay_data.take() {
        if bytes.len() > MAX_ARCHIVE {
            return Err(ActionError::new("replay_limit", "Oversized project replay"));
        }
        let journal = Journal::import(&bytes)?;
        if !journal.state.matches_document(doc) {
            return Err(ActionError::new(
                "replay_integrity",
                "Saved document does not match its replay head",
            ));
        }
        Ok(Some(journal))
    } else {
        Ok(None)
    }
}
