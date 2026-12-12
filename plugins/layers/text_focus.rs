//! One-shot field focus shared by the docked and detached Layers panel.
use super::*;

#[derive(Clone, Copy)]
struct Request {
    field: Id,
    revision: u64,
}

fn request_key() -> Id {
    Id::new("layers-field-request")
}

pub(super) fn search_key(identity: u64) -> Id {
    Id::new(("layer-search", identity))
}

impl Studio {
    pub(in crate::desktop) fn receive_layer_focus(&mut self, ctx: &Context, effect: &Value) {
        if effect["document_identity"].as_u64() != Some(self.editor.session.doc.identity)
            || effect["revision"].as_u64() != Some(self.editor.session.revision)
            || self.painting_active()
            || self.editor.panning.is_some()
        {
            return;
        }
        self.show_layer_fields(ctx);
        self.editor
            .request_layer_text(ctx, effect["id"] == "layer.find");
    }

    pub(in crate::desktop) fn show_layer_fields(&mut self, ctx: &Context) {
        self.focus_panel(Panel::Layers);
        let Some((surface, _, _)) = self.dock.find_tab(&Panel::Layers) else {
            return;
        };
        let viewport = if surface.is_main() || ctx.embed_viewports() {
            ViewportId::ROOT
        } else {
            ViewportId::from_hash_of(("micopi-plugin-viewport", surface.0))
        };
        if viewport != ctx.viewport_id() || !ctx.input(|input| input.focused) {
            ctx.send_viewport_cmd_to(viewport, ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(viewport, ViewportCommand::Focus);
        }
        ctx.request_repaint_of(viewport);
    }
}

impl Editor {
    pub(super) fn request_layer_text(&self, ctx: &Context, search: bool) {
        let doc = &self.session.doc;
        let field = if search {
            search_key(doc.identity)
        } else if let Some(id) = self.focused_group_ui(ctx) {
            Id::new(("group-name", doc.identity, id))
        } else if let Some(id) = self.focused_adjustment_ui(ctx) {
            Id::new(("adjustment-name", doc.identity, id))
        } else {
            Id::new(("layer-name", doc.identity, doc.layer_id(doc.active)))
        };
        ctx.data_mut(|d| {
            d.insert_temp(
                request_key(),
                Request {
                    field,
                    revision: self.session.revision,
                },
            )
        });
        ctx.request_repaint();
    }

    pub(in crate::desktop) fn prepare_layer_field(&self, ui: &Ui, id: Id, text: &str) -> bool {
        // Some IMEs emit Enter or Escape alongside their composition event.
        // Keep the text editor focused and let it process only the IME event.
        if ui.memory(|m| m.has_focus(id) || m.had_focus_last_frame(id))
            && ui.input(|i| {
                (i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape))
                    && i.events.iter().any(|e| matches!(e, Event::Ime(_)))
            })
        {
            ui.input_mut(|i| {
                i.events.retain(|e| {
                    !matches!(
                        e,
                        Event::Key {
                            key: Key::Enter | Key::Escape,
                            pressed: true,
                            ..
                        }
                    )
                })
            });
            ui.memory_mut(|m| m.request_focus(id));
        }
        let requested = ui
            .data_mut(|d| d.get_temp::<Request>(request_key()))
            .is_some_and(|request| {
                request.field == id && request.revision == self.session.revision
            });
        if !requested
            || !ui.is_enabled()
            || self.backend_contact_active()
            || self.input_owned
            || self.drawing
            || self.panning.is_some()
        {
            return false;
        }
        use egui::text::{CCursor, CCursorRange};
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(text.chars().count()),
        )));
        TextEdit::store_state(ui.ctx(), id, state);
        ui.memory_mut(|m| m.request_focus(id));
        true
    }

    pub(super) fn end_layer_focus_pass(&self, ctx: &Context) {
        ctx.data_mut(|d| d.remove::<Request>(request_key()));
    }
}

// Escape can release focus at the beginning of a pass.
pub(super) fn field_key(ui: &Ui, response: &Response, key: Key) -> bool {
    (response.has_focus() || response.lost_focus()) && ui.input(|input| input.key_pressed(key))
}

#[derive(Clone)]
struct SourceName(String);

fn forget_name(ctx: &Context, key: Id) {
    ctx.data_mut(|d| {
        d.remove::<String>(key);
        d.remove::<SourceName>(key);
    });
}

impl Editor {
    pub(in crate::desktop) fn adjustment_name_field(
        &self,
        ui: &mut Ui,
        id: u64,
        value: &mut String,
        original: &str,
    ) {
        let key = Id::new(("adjustment-name", self.session.doc.identity, id));
        let focus = self.prepare_layer_field(ui, key, value);
        let response = ui.add(
            TextEdit::singleline(value)
                .id(key)
                .char_limit(120)
                .desired_width(f32::INFINITY)
                .hint_text(crate::i18n::text("Adjustment Name")),
        );
        if focus {
            response.scroll_to_me(Some(Align::Center));
        }
        #[cfg(test)]
        ui.data_mut(|data| data.insert_temp(key, response.rect));
        let saved = key.with("focus-value");
        if response.gained_focus() {
            ui.data_mut(|d| d.insert_temp(saved, original.to_owned()));
        }
        if field_key(ui, &response, Key::Escape) {
            if let Some(name) = ui.data_mut(|d| d.remove_temp::<String>(saved)) {
                *value = name;
            }
            response.surrender_focus();
        } else if response.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(saved));
        }
    }

    pub(super) fn remember_layer_draft(&self, ctx: &Context, id: u64, name: &str) {
        let doc = &self.session.doc;
        let Some(index) = doc.layer_index(id) else {
            return;
        };
        let key = Id::new(("layer-name", doc.identity, id));
        ctx.data_mut(|d| {
            d.insert_temp(key, name.to_owned());
            d.insert_temp(key, SourceName(doc.custom_layer_name(index).to_owned()));
        });
    }

    pub(super) fn layer_name_ui(
        &self,
        ui: &mut Ui,
        index: usize,
        pending: &mut Vec<crate::application::Action>,
    ) {
        let doc = &self.session.doc;
        let id = doc.layer_id(index);
        let key = Id::new(("layer-name", doc.identity, id));
        let original = doc.custom_layer_name(index);
        let current = if original.is_empty() {
            localize(format!("Layer {:02}", index + 1))
        } else {
            doc.layer_name(index)
        };
        let (stored, source) =
            ui.data_mut(|d| (d.get_temp::<String>(key), d.get_temp::<SourceName>(key)));
        let stale = source.is_some_and(|source| source.0 != original);
        let mut draft = stored.unwrap_or_else(|| current.clone());
        let focus = self.prepare_layer_field(ui, key, &draft);
        let response = ui.add(
            TextEdit::singleline(&mut draft)
                .id(key)
                .char_limit(120)
                .desired_width(f32::INFINITY)
                .hint_text(crate::i18n::text("Layer Name")),
        );
        if focus {
            response.scroll_to_me(Some(Align::Center));
        }
        if field_key(ui, &response, Key::Escape) {
            response.surrender_focus();
            forget_name(ui.ctx(), key);
            return;
        }
        if stale {
            if response.changed() {
                ui.data_mut(|d| d.insert_temp(key, draft));
            }
            ui.colored_label(
                ui.visuals().warn_fg_color,
                tr("Layer changed externally. Reload its name before applying."),
            );
            if ui.small_button(tr("Reload Layer Name")).clicked() {
                forget_name(ui.ctx(), key);
            }
        } else if response.lost_focus() {
            if draft != current && !draft.trim().is_empty() {
                pending.insert(
                    0,
                    crate::application::Action::new(
                        "layer.rename",
                        json!({"layer_id":id,"name":draft}),
                    ),
                );
            }
            forget_name(ui.ctx(), key);
        } else if response.changed() {
            self.remember_layer_draft(ui.ctx(), id, &draft);
        }
    }
}
