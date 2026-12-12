//! Shared sampling controls for the tool bar and Brush panel.
use super::*;
use serde_json::json;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Active,
    Visible,
    Ink(u64),
}

impl Editor {
    fn new_flats_button(&mut self, ui: &mut Ui, compact: bool) {
        let doc = &self.session.doc;
        let pinned = self.session.line_art_reference();
        let ink = pinned.unwrap_or_else(|| doc.layer_id(doc.active));
        let response = ui.add_enabled(
            !self.backend_contact_active() && doc.can_add_layer() && doc.layer_index(ink).is_some(),
            Button::new(tr("New Flats Layer")),
        );
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(Id::new(("new-flats", compact)), response.rect));
        let response = response.on_hover_ui(|ui| {
            ui.strong(self.source_name(ink));
            ui.label(tr(
                "Use this layer as line art and add a blank layer underneath.",
            ));
        });
        if response.clicked() {
            if compact {
                ui.close();
            }
            self.core(
                "layer.add",
                json!({"below_layer_id":ink,"pin_line_art":true}),
            );
        }
    }

    fn source_name(&self, id: u64) -> String {
        let Some(index) = self.session.doc.layer_index(id) else {
            return localize("Missing Line Art").into_owned();
        };
        let name = if self.session.doc.custom_layer_name(index).is_empty() {
            localize(format!("Layer {:02}", index + 1))
        } else {
            self.session.doc.layer_name(index)
        };
        format!("{name}  ·  #{id}")
    }

    pub(in crate::desktop) fn sampling_source_ui(
        &mut self,
        ui: &mut Ui,
        merged: &mut bool,
        compact: bool,
        fill: bool,
    ) {
        let pinned = self.session.line_art_reference();
        let source = match pinned {
            Some(id) => Source::Ink(id),
            None if *merged => Source::Visible,
            None => Source::Active,
        };
        let mut next = source;
        let width = if compact {
            self.settings.ui.font_size * 12.
        } else {
            ui.available_width()
        };
        let title = match source {
            Source::Active => localize("Active Layer").into_owned(),
            Source::Visible => localize("Sample Merged").into_owned(),
            Source::Ink(id) => self.source_name(id),
        };
        let response = ComboBox::from_id_salt(("sample-source", compact, fill))
            .width(width)
            .truncate()
            .selected_text(title.clone())
            .show_ui(ui, |ui| {
                ui.set_max_width(width);
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                ui.selectable_value(&mut next, Source::Active, tr("Active Layer"));
                ui.selectable_value(&mut next, Source::Visible, tr("Sample Merged"));
                ui.separator();
                ui.weak(tr("Line Art Reference"));
                for index in (0..self.session.doc.layers.len()).rev() {
                    let id = self.session.doc.layer_id(index);
                    let name = self.source_name(id);
                    let enabled = !fill || index != self.session.doc.active;
                    let response = ui.add_enabled(
                        enabled,
                        Button::selectable(source == Source::Ink(id), name.clone()),
                    );
                    if response.clicked() {
                        next = Source::Ink(id);
                        ui.close();
                    }
                    response.on_hover_text(name).on_disabled_hover_text(tr(
                        "Choose a different layer to paint below the line art.",
                    ));
                }
                if compact && fill {
                    ui.separator();
                    self.new_flats_button(ui, true);
                }
            })
            .response;
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(Id::new(("sample-source", compact, fill)), response.rect));
        response.on_hover_text(format!(
            "{}\n{}",
            title,
            localize("A line art reference is shared by Fill and Magic Wand.")
        ));
        if next != source {
            match next {
                Source::Ink(id) => {
                    self.core("painting.reference.set", json!({"layer_id":id}));
                }
                _ => {
                    if pinned.is_none() || self.core("painting.reference.clear", json!({})) {
                        *merged = next == Source::Visible;
                    }
                }
            }
        }
        if let Some(id) = self.session.line_art_reference() {
            let warning = match self.session.doc.layer_index(id) {
                None => Some("The line art layer no longer exists. Choose another reference."),
                Some(index) if fill && index == self.session.doc.active => {
                    Some("Choose a different layer to paint below the line art.")
                }
                _ => None,
            };
            if let Some(warning) = warning {
                ui.add(Label::new(tr(warning).color(ui.visuals().warn_fg_color)).wrap());
            }
        }
    }

    pub(in crate::desktop) fn fill_controls(&mut self, ui: &mut Ui, compact: bool) {
        let mut options = self.session.fill_options();
        let before = options;
        let supports = |field: &str| {
            self.session
                .registry
                .actions
                .get("layer.fill")
                .and_then(|a| a.input_schema.as_ref())
                .and_then(|schema| schema["properties"].get(field))
                .is_some()
        };
        let (reference, merged, gaps, follow, behind) = (
            supports("sample_layer_id"),
            supports("sample_merged"),
            supports("close_gap"),
            supports("follow_ends"),
            supports("behind"),
        );
        if !compact {
            ui.label(tr(if options.contiguous {
                "Click the canvas to fill a connected area."
            } else {
                "Click the canvas to fill matching colors across this layer."
            }));
        }
        if reference || self.session.line_art_reference().is_some() {
            self.sampling_source_ui(ui, &mut options.sample_merged, compact, true);
            if reference && !compact {
                self.new_flats_button(ui, false);
            }
        } else if merged {
            ui.checkbox(&mut options.sample_merged, tr("Sample Merged"));
        }
        let number = |ui: &mut Ui, title: &str, drag: DragValue<'_>| {
            ui.horizontal(|ui| {
                ui.weak(tr(title));
                ui.add(drag);
            })
            .response
        };
        number(
            ui,
            if compact {
                "Tolerance"
            } else {
                "Fill Tolerance"
            },
            DragValue::new(&mut options.tolerance).range(0..=255),
        );
        ui.checkbox(
            &mut options.contiguous,
            tr(if compact {
                "Contiguous"
            } else {
                "Contiguous Fill"
            }),
        );
        if behind {
            let mut enabled = self.session.fill_behind();
            if ui
                .checkbox(&mut enabled, tr("Fill Behind"))
                .on_hover_text(tr(
                    "Place color underneath existing paint, including soft edges.",
                ))
                .changed()
            {
                self.core(
                    if enabled {
                        "painting.fill.behind"
                    } else {
                        "painting.fill.over"
                    },
                    json!({}),
                );
            }
            if enabled && self.session.doc.alpha_locked(self.session.doc.active) {
                ui.add(
                    Label::new(
                        tr("Unlock layer transparency before filling behind existing paint.")
                            .color(ui.visuals().warn_fg_color),
                    )
                    .wrap(),
                );
            }
        }
        if gaps {
            ui.add_enabled_ui(options.contiguous, |ui| {
                number(
                    ui,
                    "Close Gaps",
                    DragValue::new(&mut options.close_gap)
                        .range(0..=8)
                        .suffix(" px"),
                )
                .on_hover_text(tr("Stop fill at short breaks. Set to 0 to turn off."));
            });
            if follow {
                let mut enabled = self.session.follow_line_ends();
                let response=ui.add_enabled(options.contiguous && options.close_gap>0,
                    Checkbox::new(&mut enabled,tr("Follow Line Ends")))
                    .on_disabled_hover_text(tr("Enable Contiguous Fill and set Close Gaps above zero."))
                    .on_hover_text(tr("Connect facing tips across offset lines and corners. Turn off to bridge straight breaks only."));
                if response.changed() {
                    self.core(
                        if enabled {
                            "painting.gaps.follow"
                        } else {
                            "painting.gaps.straight"
                        },
                        json!({}),
                    );
                }
            }
        }
        number(
            ui,
            "Fill Expansion",
            DragValue::new(&mut options.expand)
                .range(-32..=32)
                .suffix(" px"),
        );
        number(
            ui,
            "Fill Feather",
            DragValue::new(&mut options.feather)
                .range(0..=32)
                .suffix(" px"),
        );
        if !compact {
            ui.weak(tr(
                "Positive expands; negative contracts. Feather softens both sides.",
            ));
        }
        if options != before {
            self.core("painting.fill.options", json!(options));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_flats_button_targets_the_pin_and_the_next_click_only_colors_that_layer() {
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
        assert!(editor.core("canvas.new", json!({"width":12,"height":8})));
        assert!(editor.core("native.checkerboard", json!({"cell":3})));
        let ink = editor.session.doc.layers[0].pixels.clone();
        assert!(editor.core("layer.set", json!({"pixel_locked":true})));
        assert!(editor.core("painting.reference.active", json!({})));
        assert!(editor.core("layer.add", json!({})));
        editor.area_mode = 1;
        let ctx = Context::default();
        theme::fonts(&ctx);
        theme::apply(&ctx, &editor.settings.ui);
        let mut point = Pos2::ZERO;
        let before = editor.session.revision;
        for i in 0..4 {
            let events = if i < 2 {
                vec![]
            } else {
                vec![
                    Event::PointerMoved(point),
                    Event::PointerButton {
                        pos: point,
                        button: PointerButton::Primary,
                        pressed: i == 2,
                        modifiers: Modifiers::NONE,
                    },
                ]
            };
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(210., 720.))),
                    focused: true,
                    events,
                    time: Some(i as f64 * 0.03),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| editor.fill_controls(ui, false));
                },
            );
            point = ctx
                .data_mut(|d| d.get_temp::<Rect>(Id::new(("new-flats", false))))
                .unwrap()
                .center();
        }
        assert_eq!(editor.session.revision, before + 1, "{}", editor.status);
        assert_eq!(editor.session.doc.active, 0);
        assert_eq!(editor.session.line_art_reference(), Some(1));
        editor.opacity = 1.;
        assert!(editor.core("brush.set", json!({"color":"#1055cc"})));
        assert!(editor.area_down(pos2(0.5, 0.5)));
        let layers = &editor.session.doc.layers;
        assert_eq!(layers[0].pixels.iter().filter(|&&p| p != 0).count(), 9);
        assert_eq!(layers[1].pixels, ink);
        assert!(layers[2].pixels.iter().all(|&p| p == 0));
        assert!(editor.core("painting.fill.behind", json!({})));
        let mut options = editor.session.fill_options();
        options.expand = 1;
        assert!(editor.core("painting.fill.options", json!(options)));
        assert!(editor.core("brush.set", json!({"color":"#f05a70"})));
        assert!(editor.area_down(pos2(0.5, 0.5)));
        assert_eq!(editor.session.doc.layers[0].pixels[0], 0xff1055cc);
        assert_eq!(editor.session.doc.layers[0].pixels[3], 0xfff05a70);
        assert!(editor.core("painting.fill.over", json!({})));
        assert!(editor.area_down(pos2(0.5, 0.5)));
        assert_eq!(editor.session.doc.layers[0].pixels[0], 0xfff05a70);
    }

    #[test]
    fn line_art_picker_limits_long_names_and_renders_all_languages_without_editing() {
        crate::i18n::load_test_catalogs();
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
        assert!(editor.core("canvas.new", json!({"width":12,"height":8})));
        assert!(editor.core(
            "layer.rename",
            json!({"layer_id":1,"name":"Ink · 上色参考 레이어 線画".repeat(4)})
        ));
        assert!(editor.core("painting.reference.active", json!({})));
        assert!(editor.core("layer.add", json!({})));
        let before = editor.session.state();
        let ctx = Context::default();
        theme::fonts(&ctx);
        theme::apply(&ctx, &editor.settings.ui);
        for language in crate::i18n::Language::ALL {
            crate::i18n::set_language(language);
            for width in [176., 260., 560.] {
                for _ in 0..2 {
                    let _ = ctx.run(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.))),
                            ..Default::default()
                        },
                        |ctx| {
                            CentralPanel::default().show(ctx, |ui| editor.fill_controls(ui, false));
                        },
                    );
                }
                let rect = ctx
                    .data_mut(|d| d.get_temp::<Rect>(Id::new(("sample-source", false, true))))
                    .unwrap();
                assert!(
                    rect.left() >= 0. && rect.right() <= width + 0.5,
                    "{language:?}/{width}: {rect:?}"
                );
                let button = ctx
                    .data_mut(|d| d.get_temp::<Rect>(Id::new(("new-flats", false))))
                    .unwrap();
                assert!(
                    button.left() >= 0. && button.right() <= width + 0.5,
                    "{language:?}/{width}: {button:?}"
                );
                assert!(button.top() >= rect.bottom());
            }
        }
        crate::i18n::set_language(crate::i18n::Language::English);
        assert_eq!(editor.session.state(), before);
    }
}
