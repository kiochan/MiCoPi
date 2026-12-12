//! Desktop shortcuts remember two tool snapshots for this app run. The action
//! itself contains the full payload, so playback never relies on this cache.
use super::*;
use crate::configuration::brush_presets::{canonical_value, PresetParameters};
use serde_json::{json, Value};

#[derive(Default)]
pub(in crate::desktop) struct ToolRecall {
    brush: Option<Slot>,
    eraser: Option<Slot>,
}

pub(in crate::desktop) struct Slot {
    kind: Tool,
    tool_id: String,
    owner: Option<String>,
    parameters: PresetParameters,
}

impl ToolRecall {
    pub(in crate::desktop) fn remember(&mut self, slot: Slot) {
        match slot.kind {
            Tool::Brush => self.brush = Some(slot),
            Tool::Eraser => self.eraser = Some(slot),
            _ => {}
        }
    }
}

impl Editor {
    // Standalone third-party tools keep their own icons and explicit IDs.
    // Only the two base tools and their registered presets share B/E slots.
    fn recallable_tool(&self, id: &str, kind: Tool) -> bool {
        self.session.registry.tools.get(id).is_some_and(|tool| {
            tool.kind == kind && (tool.preset || matches!(id, "brush" | "eraser"))
        })
    }

    pub(in crate::desktop) fn departing_paint_tool(&mut self, action: &str) -> Option<Slot> {
        if !matches!(action, "tool.select" | "brush.presets.apply") {
            return None;
        }
        if !self.settings.ui.remember_brush_eraser {
            self.tool_recall = ToolRecall::default();
            return None;
        }
        let s = &self.session;
        if !matches!(s.tool, Tool::Brush | Tool::Eraser)
            || !self.recallable_tool(&s.selected_tool, s.tool)
        {
            return None;
        }
        Some(Slot {
            kind: s.tool,
            tool_id: s.selected_tool.clone(),
            owner: s
                .registry
                .contribution_owner("tools", &s.selected_tool)
                .map(str::to_owned),
            parameters: PresetParameters::from_validated(&s.parameters),
        })
    }

    /// Build a self-contained request only on explicit desktop tool selection.
    /// A temporary contact override never changes the active tool or these slots.
    pub(in crate::desktop) fn paint_tool_request(&self, id: &str) -> Result<Option<Value>, String> {
        let defaults = || Ok(Some(json!({"tool": id})));
        if !self.settings.ui.remember_brush_eraser {
            return defaults();
        }
        let (kind, slot) = match id {
            "brush" => (Tool::Brush, &self.tool_recall.brush),
            "eraser" => (Tool::Eraser, &self.tool_recall.eraser),
            _ => return defaults(),
        };
        let s = &self.session;
        if s.tool == kind && self.recallable_tool(&s.selected_tool, kind) {
            // Pressing B again must not replace a tuned pencil with its defaults.
            return Ok(None);
        }
        let Some(slot) = slot else { return defaults() };
        if !self.recallable_tool(&slot.tool_id, kind)
            || s.registry.contribution_owner("tools", &slot.tool_id) != slot.owner.as_deref()
        {
            return defaults();
        }
        let mut parameters = slot.parameters.clone();
        parameters.symmetry = s.parameters.symmetry;
        parameters.symmetry_x = s.parameters.symmetry_x;
        parameters.symmetry_y = s.parameters.symmetry_y;
        Ok(Some(
            json!({"tool":slot.tool_id, "parameters":canonical_value(&parameters)?}),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Studio {
        let mut app = crate::desktop::tests::studio();
        let editor = &mut app.editor;
        editor.session = crate::application::Session::new(
            crate::plugins::Registry::load(
                &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"),
            )
            .unwrap(),
        )
        .unwrap();
        editor.session.runtime = "desktop";
        editor.register_commands();
        assert!(editor.core("canvas.new", json!({"width":12,"height":8})));
        editor.sync_from_session();
        app
    }

    #[test]
    fn shortcut_switches_after_pen_up_do_not_drain_the_replay_writer() {
        use crate::application::{Pointer, PointerPhase};
        let mut app = fixture();
        app.editor.select_tool("pencil");
        let s = &mut app.editor.session;
        let release = s.journal.as_mut().unwrap().pause_next_writer_job();
        s.begin_desktop_pointer(Pointer {
            phase: PointerPhase::Down,
            x: 4.,
            y: 4.,
            pressure: 0.65,
            pen: true,
            eraser: false,
            time: 12,
            view_x: None,
            view_y: None,
            tool_override: None,
        })
        .unwrap();
        s.finish_desktop_stroke().unwrap();
        let ctx = Context::default();
        for key in ['E', 'B'] {
            let action = app.editor.settings.keys.resolve(key as usize, 0).unwrap();
            app.editor.actions.push(action);
            app.run_actions(&ctx);
            let expected = if key == 'E' { "eraser" } else { "pencil" };
            assert_eq!(
                app.editor.session.selected_tool, expected,
                "{}",
                app.editor.status
            );
        }
        let s = &mut app.editor.session;
        assert_eq!(s.replay_status()["worker_pending_tool_changes"], 2);
        assert_eq!(s.drawing_performance.replay_wait.snapshot()["count"], 0);
        release.send(()).unwrap();
        s.settle_submitted_replay().unwrap();
        assert_eq!(
            s.journal.as_mut().unwrap().verify(None).unwrap()["valid"],
            true
        );
    }

    #[test]
    fn b_and_e_recall_tuned_presets_through_other_tools_with_shared_ink_and_axes() {
        let mut e = fixture().editor;
        let history = e.session.doc.history_bytes();
        e.select_tool("pencil");
        assert!(e.core("brush.set",json!({
            "radius":2.5,"spacing":0.01,"opacity":0.45,"hardness":0.4,
            "pressure_curve":[12,45,87],"texture":"paper","tip_bitmap":crate::application::codec::base64(&[123;4096]),
            "variation":{"angle":20},"adaptive_stabilizer":true
        })), "{}", e.status);
        e.sync_from_session();
        let mut pencil = e.session.parameters.clone();
        e.select_tool("eraser");
        assert_eq!(e.session.selected_tool, "eraser");
        e.select_tool("erase");
        assert!(e.session.parameters.tip_bitmap.is_empty());
        assert!(e.core(
            "brush.set",
            json!({"radius":30,"pressure_gamma":1.4,"color":"#DD3355",
            "background_color":"#FF8800","symmetry":"vertical","symmetry_x":0.35,"symmetry_y":0.23})
        ));
        e.sync_from_session();
        let eraser = e.session.parameters.clone();
        pencil.color.clone_from(&eraser.color);
        pencil.background_color.clone_from(&eraser.background_color);
        pencil.symmetry = eraser.symmetry;
        pencil.symmetry_x = eraser.symmetry_x;
        pencil.symmetry_y = eraser.symmetry_y;
        let before = e.session.revision;
        e.select_tool("brush");
        assert_eq!(e.session.selected_tool, "pencil", "{}", e.status);
        assert_eq!(e.session.revision, before + 1);
        assert_eq!(e.session.parameters, pencil);
        assert!(e.gui_parameter_patch().is_none());
        e.select_tool("brush");
        assert_eq!(e.session.revision, before + 1);
        assert_eq!(e.session.parameters, pencil);
        e.select_tool("picker");
        e.select_tool("eraser");
        assert_eq!(e.session.selected_tool, "erase");
        assert_eq!(e.session.parameters, eraser);
        assert!(e.gui_parameter_patch().is_none());
        assert_eq!(e.session.doc.history_bytes(), history);
    }

    #[test]
    fn failed_switches_do_not_publish_slots_and_explicit_presets_win() {
        let mut e = fixture().editor;
        let wrong_revision = e.session.revision + 1;
        assert!(!e.core_at_revision(
            "tool.select",
            json!({"tool":"eraser"}),
            Some(wrong_revision)
        ));
        assert!(e.tool_recall.brush.is_none());
        e.radius = 13.;
        e.select_tool("eraser");
        assert_eq!(e.tool_recall.brush.as_ref().unwrap().parameters.radius, 13.);
        e.select_tool("pencil");
        assert_eq!(e.session.selected_tool, "pencil");
        assert_eq!(e.session.parameters.radius, 2.);
        e.select_tool("hand");
        e.tool_recall.brush.as_mut().unwrap().owner = Some("unrelated-plugin".into());
        e.select_tool("brush");
        assert_eq!(e.session.selected_tool, "brush");
        e.settings.ui.remember_brush_eraser = false;
        e.select_tool("eraser");
        e.radius = 31.;
        e.select_tool("brush");
        assert_eq!(e.session.selected_tool, "brush");
        assert_eq!(e.session.parameters.radius, 31.);
        assert!(e.tool_recall.brush.is_none() && e.tool_recall.eraser.is_none());
    }
}
