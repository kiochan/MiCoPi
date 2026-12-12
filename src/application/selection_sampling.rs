//! Configured selection defaults and explicit session-local desktop controls.
use super::Session;
use serde::{Deserialize, Serialize};

/// Session-local visibility of the desktop selection. The document always
/// retains the exact 8-bit coverage, even when its outline is hidden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionDisplay {
    #[default]
    Outline,
    Overlay,
    Hidden,
}

/// Desktop fill controls are session preferences. Only resolved arguments
/// reach the native fill action, including when a reference is pinned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FillOptions {
    pub tolerance: u8,
    pub contiguous: bool,
    pub sample_merged: bool,
    pub close_gap: u8,
    pub expand: i8,
    pub feather: u8,
}
impl Default for FillOptions {
    fn default() -> Self {
        Self {
            tolerance: 0,
            contiguous: true,
            sample_merged: false,
            close_gap: 0,
            expand: 0,
            feather: 0,
        }
    }
}
impl FillOptions {
    pub(crate) fn valid(&self) -> bool {
        self.close_gap <= 8 && (-32..=32).contains(&self.expand) && self.feather <= 32
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SelectionSampling {
    pub tolerance: u8,
    pub contiguous: bool,
    pub sample_merged: bool,
}
impl Default for SelectionSampling {
    fn default() -> Self {
        Self {
            tolerance: 32,
            contiguous: true,
            sample_merged: false,
        }
    }
}
impl Session {
    pub fn selection_display(&self) -> SelectionDisplay {
        self.ui
            .get("selection.display")
            .and_then(|v| SelectionDisplay::deserialize(v).ok())
            .unwrap_or_default()
    }

    pub(crate) fn reset_selection_display(&mut self) {
        if let Some(ui) = self.ui.as_object_mut() {
            ui.remove("selection.display");
        }
    }

    pub fn fill_options(&self) -> FillOptions {
        self.ui
            .get("fill.options")
            .and_then(|v| FillOptions::deserialize(v).ok())
            .filter(FillOptions::valid)
            .unwrap_or_default()
    }

    /// Keep a missing reference pinned. A deleted ID must never silently
    /// redirect the next fill to a different source. Undo can restore it.
    pub fn line_art_reference(&self) -> Option<u64> {
        self.ui["painting.reference"].as_u64()
    }

    pub(crate) fn set_line_art_reference(&mut self, id: u64) {
        debug_assert!(self.doc.layer_index(id).is_some());
        self.ui["painting.reference"] = id.into();
    }

    pub fn follow_line_ends(&self) -> bool {
        self.ui["fill.follow_ends"] == true
    }

    pub fn fill_behind(&self) -> bool {
        self.ui["fill.behind"] == true
    }

    pub(crate) fn reset_line_art_reference(&mut self) {
        if let Some(ui) = self.ui.as_object_mut() {
            ui.remove("painting.reference");
        }
    }

    pub fn sampling_args(&self, mut args: serde_json::Value, merged: bool) -> serde_json::Value {
        if let Some(id) = self.line_art_reference() {
            args["sample_layer_id"] = id.into();
        } else {
            args["sample_merged"] = merged.into();
        }
        args
    }

    /// Preference changes reset the old override; unrelated settings preserve it.
    pub fn apply_selection_defaults(&mut self, defaults: SelectionSampling) {
        if self.selection_defaults != defaults {
            self.selection_defaults = defaults;
            if let Some(ui) = self.ui.as_object_mut() {
                ui.remove("selection.options");
            }
        }
    }

    pub fn selection_sampling(&self) -> SelectionSampling {
        serde_json::from_value(self.ui["selection.options"].clone())
            .unwrap_or(self.selection_defaults)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::Action;
    use serde_json::json;
    #[test]
    fn fill_controls_are_desktop_only_validated_and_reference_ids_do_not_leak_between_documents() {
        let mut s = Session::new(crate::plugins::Registry::bundled()).unwrap();
        s.apply(Action::new("canvas.new", json!({"width":8,"height":8})))
            .unwrap();
        let id = s.doc.layer_id(0);
        let options = json!({"tolerance":16,"contiguous":true,"sample_merged":true,"close_gap":2,"expand":1,"feather":0});
        for (command, args) in [
            ("painting.fill.behind", json!({})),
            ("painting.fill.over", json!({})),
            ("painting.gaps.follow", json!({})),
            ("painting.gaps.straight", json!({})),
            ("painting.reference.active", json!({})),
            ("painting.reference.clear", json!({})),
            ("painting.reference.set", json!({"layer_id":id})),
            ("painting.fill.options", options.clone()),
        ] {
            assert_eq!(
                s.apply(Action::new(command, args)).unwrap_err().code,
                "ui_unavailable"
            );
        }
        s.runtime = "desktop";
        assert!(!s.fill_behind());
        s.apply(Action::new("painting.fill.behind", json!({})))
            .unwrap();
        assert!(s.fill_behind());
        assert!(s
            .apply(Action::new(
                "ui.dispatch",
                json!({"id":"fill.behind","value":2})
            ))
            .is_err());
        assert!(s.fill_behind());
        s.apply(Action::new("painting.fill.over", json!({})))
            .unwrap();
        assert!(!s.fill_behind());
        assert!(!s.follow_line_ends());
        s.apply(Action::new("painting.gaps.follow", json!({})))
            .unwrap();
        assert!(s.follow_line_ends());
        s.apply(Action::new("painting.gaps.straight", json!({})))
            .unwrap();
        assert!(!s.follow_line_ends());
        s.apply(Action::new("painting.fill.options", options.clone()))
            .unwrap();
        assert_eq!(json!(s.fill_options()), options);
        s.apply(Action::new("painting.reference.active", json!({})))
            .unwrap();
        assert_eq!(s.line_art_reference(), Some(id));
        assert_eq!(
            s.sampling_args(json!({"x":2}), true),
            json!({"x":2,"sample_layer_id":id})
        );
        let before = s.state();
        for (field, bad) in [
            ("tolerance", json!(-1)),
            ("expand", json!(-33)),
            ("feather", json!(33)),
            ("close_gap", json!(9)),
            ("extra", json!(1)),
        ] {
            let mut value = options.clone();
            value[field] = bad;
            assert!(s
                .apply(Action::new(
                    "ui.dispatch",
                    json!({"id":"fill.options","value":value})
                ))
                .is_err());
        }
        assert!(s
            .apply(Action::new(
                "painting.reference.set",
                json!({"layer_id":999})
            ))
            .is_err());
        assert_eq!(s.state(), before);
        s.apply(Action::new("painting.reference.clear", json!({})))
            .unwrap();
        assert_eq!(
            s.sampling_args(json!({}), true),
            json!({"sample_merged":true})
        );
        s.apply(Action::new(
            "painting.reference.set",
            json!({"layer_id":id}),
        ))
        .unwrap();
        s.apply(Action::new("canvas.new", json!({"width":4,"height":4})))
            .unwrap();
        assert!(s.line_art_reference().is_none());
        assert_eq!(json!(s.fill_options()), options);
    }

    #[test]
    fn sampling_controls_validate_publish_state_and_require_desktop() {
        let mut s = Session::new(crate::plugins::Registry::bundled()).unwrap();
        s.apply(Action::new("canvas.new", json!({"width":12,"height":8})))
            .unwrap();
        let defaults = json!({"tolerance":32,"contiguous":true,"sample_merged":false});
        assert_eq!(s.state()["selection_sampling"], defaults);
        let before = s.state();
        for (id, args) in [
            ("toolbox.mode.selection_wand", json!({})),
            ("toolbox.selection.options", defaults.clone()),
        ] {
            assert_eq!(
                s.apply(Action::new(id, args)).unwrap_err().code,
                "ui_unavailable"
            );
            assert_eq!(s.state(), before);
        }
        s.runtime = "desktop";
        for bad in [
            json!({"tolerance":256,"contiguous":true,"sample_merged":false}),
            json!({"tolerance":-1}),
            json!({"tolerance":3,"contiguous":"yes"}),
            json!({"tolerance":0,"unknown":true}),
        ] {
            assert!(s
                .apply(Action::new(
                    "ui.dispatch",
                    json!({"id":"selection.options","value":bad})
                ))
                .is_err());
            assert_eq!(s.state(), before);
        }
        let changed = json!({"tolerance":7,"contiguous":false,"sample_merged":true});
        s.apply(Action::new("toolbox.selection.options", changed.clone()))
            .unwrap();
        assert_eq!(s.state()["selection_sampling"], changed);
        assert_eq!(s.state()["ui"]["selection.options"], changed);
        assert!(!s.doc.selection().current.is_some());
        assert!(s.doc.layers[0].pixels.iter().all(|p| *p == 0));
    }
}
