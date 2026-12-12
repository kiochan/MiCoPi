//! Take pixel coverage from a thumbnail without switching the painting layer.
use super::*;
use crate::ui::keymap::{Hold, Kind};

#[derive(Clone, Copy)]
struct Press {
    revision: u64,
    mode: &'static str,
}

impl Editor {
    pub(super) fn painted_pixel_button(
        &self,
        ui: &mut Ui,
        title: &str,
        ids: &[u64],
    ) -> Option<crate::application::Action> {
        let ready = !ids.is_empty()
            && !self.backend_contact_active()
            && !self.input_owned
            && !self.drawing
            && self.panning.is_none();
        let button=ui.add_enabled(ready, Button::new(tr(title)).wrap()).on_hover_ui(|ui|{
            ui.set_max_width((self.settings.ui.font_size*22.).min(ui.ctx().content_rect().width()*0.8));
            ui.label(tr("Use raw layer transparency as a selection without changing the painting layer."));
            for id in ids {
                if let Some(i)=self.session.doc.layer_index(*id) {
                    ui.weak(self.target_layer_title(i));
                }
            }
        });
        if !button.clicked() {
            return None;
        }
        ui.close();
        Some(crate::application::Action::new(
            "selection.layer_alpha",
            json!({"layer_ids":ids}),
        ))
    }

    pub(super) fn layer_pixel_hint(&self, ui: &mut Ui) {
        ui.strong(tr("Paint Layer Pixels"));
        let keys = &self.settings.keys;
        for (i, c) in keys.commands().enumerate() {
            if let Kind::Hold(Hold::LayerPixels(_)) = c.kind {
                let binding = keys.label(i);
                if !binding.is_empty() {
                    ui.label(format!("{binding}  ·  {}", localize(c.title)));
                }
            }
        }
    }

    /// The modifiers on release may no longer be held. Capture only the
    /// pressed widget, then publish once on click, never on a drag or a MOVE.
    pub(super) fn painted_pixel_click(
        &mut self,
        ui: &Ui,
        response: &Response,
        id: u64,
        pending: &mut Vec<crate::application::Action>,
    ) -> bool {
        if !response.clicked() && !response.is_pointer_button_down_on() {
            return false;
        }
        let key = response.id.with("layer-alpha-press");
        let press = ui.input(|input| {
            input
                .events
                .iter()
                .enumerate()
                .rev()
                .find_map(|(i, event)| match event {
                    Event::PointerButton {
                        pressed: true,
                        button: PointerButton::Primary,
                        modifiers,
                        pos,
                    } if response.rect.contains(*pos) => {
                        let held = self.holds_at_press(input, *modifiers, &input.events[i + 1..]);
                        Some(held.layer_pixels.map(|mode| Press {
                            mode,
                            revision: self.session.revision,
                        }))
                    }
                    _ => None,
                })
        });
        if let Some(press) = press {
            ui.data_mut(|d| {
                if let Some(press) = press {
                    d.insert_temp(key, press)
                } else {
                    d.remove::<Press>(key)
                }
            });
        }
        if !response.clicked() {
            return false;
        }
        let Some(press) = ui.data_mut(|d| {
            let press = d.get_temp::<Press>(key);
            d.remove::<Press>(key);
            press
        }) else {
            return false;
        };
        if self.backend_contact_active()
            || self.input_owned
            || self.drawing
            || self.panning.is_some()
        {
            self.status = "Lift the pen before selecting painted pixels.".into();
            return true;
        }
        if press.revision != self.session.revision {
            self.status = "The artwork changed. Click the thumbnail again.".into();
            return true;
        }
        let mut action = crate::application::Action::new(
            "selection.layer_alpha",
            json!({"layer_ids":[id],"mode":press.mode}),
        );
        action.expected_revision = Some(press.revision);
        pending.push(action);
        true
    }
}
