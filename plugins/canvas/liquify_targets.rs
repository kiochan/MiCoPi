//! A reversible list of candidates, separate from the current correction.
//! The field, history and preview remain usable if an addition is rejected.
use super::*;

pub(super) struct Review {
    ids: Vec<u64>,
    error: String,
}

impl Review {
    pub(super) fn new(draft: &Draft) -> Self {
        Self {
            ids: draft.native.request.layer_ids.clone(),
            error: String::new(),
        }
    }
    fn changed(&self, draft: &Draft) -> bool {
        let current = &draft.native.request.layer_ids;
        self.ids.len() != current.len() || self.ids.iter().any(|id| !current.contains(id))
    }
}

impl Editor {
    pub(super) fn liquify_target_review(&self, ui: &mut Ui, d: &mut Draft, idle: bool) {
        let Some(mut review) = d.targets.take() else {
            return;
        };
        let stale = !source_matches(d, &self.session);
        let doc = &self.session.doc;
        let a = &self.settings.ui;
        let mut confirm = false;
        ui.strong(tr("Choose Liquify Layers"));
        if stale {
            ui.label(tr(if d.native.same_canvas(&self.session) {
                "Artwork changed. Go back to refresh the current layers first."
            } else {
                "Liquify source changed; cancel and reopen."
            }));
        } else {
            ui.add(
                Label::new(tr(
                    "Keep the current strokes and preview them on the checked layers.",
                ))
                .wrap(),
            );
            ui.add_enabled_ui(idle, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.layer_target_additions(ui, &mut review.ids) {
                        review.error.clear();
                    }
                    if ui
                        .add_enabled(!review.ids.is_empty(), Button::new(tr("Clear")))
                        .clicked()
                    {
                        review.ids.clear();
                        review.error.clear();
                    }
                });
                ui.separator();
                ScrollArea::vertical()
                    .id_salt(("liquify-layer-review", doc.identity))
                    .max_height((a.control_height * 8.).min(ui.ctx().content_rect().height() * 0.4))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                        for index in (0..doc.layers.len()).rev() {
                            let id = doc.layer_id(index);
                            let mut checked = review.ids.contains(&id);
                            let available = self.liquify_target_available(index);
                            let name = self.target_layer_title(index);
                            let title = if available {
                                RichText::new(name)
                            } else {
                                RichText::new(name).color(ui.visuals().warn_fg_color)
                            };
                            // Expansion may include a locked owner. It remains
                            // visible and removable instead of silently skipped.
                            let check = ui
                                .push_id(id, |ui| {
                                    ui.add_enabled(
                                        checked || available,
                                        Checkbox::new(&mut checked, title),
                                    )
                                })
                                .inner;
                            #[cfg(test)]
                            ui.data_mut(|data| {
                                data.insert_temp(Id::new(("liquify-target", id)), check.rect)
                            });
                            if check.changed() {
                                review.error.clear();
                                if checked {
                                    review.ids.push(id);
                                } else {
                                    review.ids.retain(|v| *v != id);
                                }
                            }
                            if !available {
                                let why = if !doc.layer_visible(index) {
                                    "Layer is hidden"
                                } else if doc.pixel_locked(index) {
                                    "Layer pixels are locked"
                                } else {
                                    "Layer position is locked"
                                };
                                check.on_disabled_hover_text(tr(why)).on_hover_text(tr(why));
                            }
                        }
                    });
            });
            let eligible = !review.ids.is_empty()
                && review.ids.iter().all(|id| {
                    doc.layer_index(*id)
                        .is_some_and(|index| self.liquify_target_available(index))
                });
            if !review.error.is_empty() {
                ui.add(Label::new(localize(&review.error)).wrap());
            } else if !eligible && !review.ids.is_empty() {
                ui.add(Label::new(tr("Uncheck hidden or locked layers to continue.")).wrap());
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.weak(tr(format!("{} selected", review.ids.len())));
                let apply = ui.add_enabled(
                    idle && eligible && review.changed(d),
                    Button::new(tr("Update Preview")).wrap(),
                );
                #[cfg(test)]
                ui.data_mut(|data| {
                    data.insert_temp(Id::new("liquify-target-update"), apply.rect);
                    data.insert_temp(Id::new("liquify-target-update-enabled"), apply.enabled());
                });
                confirm = apply.clicked();
            });
        }
        let cancel = ui.button(tr("Back"));
        #[cfg(test)]
        ui.data_mut(|data| data.insert_temp(Id::new("liquify-target-back"), cancel.rect));
        let mut back = cancel.clicked();
        if confirm && !back {
            match d.native.retarget_layers(&self.session, review.ids.clone()) {
                Ok(changed) => {
                    if changed {
                        d.preview_error.clear();
                        d.apply_error.clear();
                        d.interrupted = false;
                        d.dirty = true;
                        d.last_preview = Instant::now() - Duration::from_secs(1);
                    }
                    back = true;
                }
                Err(error) => review.error = error,
            }
        }
        if back {
            ui.ctx().request_repaint();
        } else {
            d.targets = Some(review);
        }
    }
}
