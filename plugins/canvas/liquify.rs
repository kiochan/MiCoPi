//! Cached whole-owner Liquify controls and typed canvas input adapter.
use super::*;
use crate::desktop::preview_image::{DisplayCache, Upload};
use crate::platform::windows::desktop_bridge::PenPhase;
use crate::plugins::liquify::{self, Direction, Push, Request};

#[path = "liquify_controls.rs"]
mod controls;
#[path = "liquify_preview.rs"]
mod preview;
#[path = "liquify_targets.rs"]
mod targets;

pub(super) struct Draft {
    native: liquify::Draft,
    radius: f32,
    strength: f32,
    pressure: bool,
    previous: Option<(Pos2, u32)>,
    interrupted: bool,
    texture: Option<TextureHandle>,
    display: DisplayCache,
    dirty: bool,
    last_preview: Instant,
    preview_cost: Duration,
    error: String,
    preview_error: String,
    apply_error: String,
    refresh_error: String,
    targets: Option<targets::Review>,
    symmetry: (u32, f32, f32),
}
fn source_matches(d: &Draft, s: &crate::application::Session) -> bool {
    d.native.request.document_identity == s.doc.identity
        && d.native.request.document_revision == s.revision
}
fn arms(base: Push, axes: (u32, f32, f32)) -> ([Push; 4], usize) {
    let mut result = [base; 4];
    let mut n = 1;
    if axes.0 & micopi_plugin_api::SYMMETRY_X != 0 {
        result[n] = Push {
            x: 2. * axes.1 - base.x,
            dx: -base.dx,
            ..base
        };
        n += 1;
    }
    if axes.0 & micopi_plugin_api::SYMMETRY_Y != 0 {
        for i in 0..n {
            result[n + i] = Push {
                y: 2. * axes.2 - result[i].y,
                dy: -result[i].dy,
                ..result[i]
            };
        }
        n *= 2;
    }
    (result, n)
}
impl Editor {
    pub(super) fn liquify_drawing_ready(&self) -> bool {
        self.liquify
            .as_ref()
            .is_some_and(|d| d.editable(&self.session) && !d.native.step_limit_reached())
    }
    pub(super) fn liquify_contact_active(&self) -> bool {
        self.liquify
            .as_ref()
            .is_some_and(|draft| draft.previous.is_some())
    }
    pub(super) fn receive_liquify(&mut self, effect: &serde_json::Value) {
        // A queued open from a second caller must not replace work in progress,
        // including a failed Apply or a draft with only Redo left.
        if self.liquify.as_ref().is_some_and(|d| {
            d.previous.is_some()
                || d.targets.is_some()
                || d.native.history_pending()
                || !d.native.request.steps.is_empty()
                || d.native.can_step(Direction::Redo)
        }) {
            self.status = "Apply or cancel the current Liquify draft first.".into();
            return;
        }
        let parsed = serde_json::from_value::<Request>(effect["request"].clone());
        match parsed
            .map_err(|e| e.to_string())
            .and_then(|r| liquify::Draft::begin(&self.session, r))
            .and_then(liquify::Draft::enable_history)
        {
            Ok(native) => {
                self.transform = None;
                self.command_form = None;
                self.liquify = Some(Draft {
                    native,
                    radius: self.radius.max(4.).min(2048.),
                    strength: 0.6,
                    pressure: true,
                    previous: None,
                    interrupted: false,
                    texture: None,
                    display: DisplayCache::default(),
                    dirty: true,
                    last_preview: Instant::now() - Duration::from_secs(1),
                    preview_cost: Duration::ZERO,
                    error: String::new(),
                    preview_error: String::new(),
                    apply_error: String::new(),
                    refresh_error: String::new(),
                    targets: None,
                    symmetry: (
                        self.session.parameters.symmetry.axes(),
                        self.session.parameters.symmetry_x * self.session.doc.width as f32,
                        self.session.parameters.symmetry_y * self.session.doc.height as f32,
                    ),
                });
            }
            Err(e) => self.status = e,
        }
    }
    pub(super) fn liquify_texture(&self) -> Option<&TextureHandle> {
        self.liquify
            .as_ref()
            .filter(|d| {
                source_matches(d, &self.session) && d.error.is_empty() && d.preview_error.is_empty()
            })?
            .texture
            .as_ref()
    }
    pub(super) fn liquify_input(
        &mut self,
        ui: &Ui,
        bounds: Rect,
        layer: LayerId,
        events: &[Event],
    ) {
        let Some(mut d) = self.liquify.take() else {
            return;
        };
        let ctx = ui.ctx();
        let ppp = ctx.pixels_per_point();
        let backend_contact = self.backend_contact_active();
        let on_canvas = |p: Pos2| bounds.contains(p) && ctx.layer_id_at(p) == Some(layer);
        let packets = std::mem::take(&mut self.packets);
        let has_pen = packets.iter().any(|p| {
            matches!(
                p.phase,
                PenPhase::Down | PenPhase::Move | PenPhase::Up | PenPhase::Cancel | PenPhase::Leave
            )
        });
        let mut sample = |phase: u8, p: Pos2, pressure: f32, time: u32, editor: &mut Editor| {
            if phase == 3 {
                d.previous = None;
                return;
            }
            editor.pen_hover = Some(p);
            if backend_contact || !d.editable(&editor.session) {
                d.previous = None;
                return;
            }
            let q = editor.document_position(p);
            if phase == 0 {
                if on_canvas(p) && !d.native.step_limit_reached() {
                    d.interrupted = false;
                    d.native.start_gesture();
                    d.previous = Some((q, time));
                }
                return;
            }
            if let Some((old, t)) = d.previous {
                if d.interrupted || d.native.step_limit_reached() {
                    if phase == 2 {
                        d.previous = None;
                    }
                    return;
                }
                let dt = time.wrapping_sub(t).clamp(1, 100) as f32;
                let stabilization = editor.session.parameters.stabilizer.clamp(0., 1.);
                let alpha = 1. - (stabilization * 0.95).powf(dt / 16.);
                let q = old + (q - old) * alpha;
                let delta = q - old;
                // Native admission measures a rounded f32 step in f64. Avoid
                // rejecting an exact-radius diagonal due to the quotient.
                let mut count = (delta.length() / d.radius).ceil().max(1.) as usize;
                let step = delta / count as f32;
                if count <= 64 && f64::from(step.x).hypot(f64::from(step.y)) > f64::from(d.radius) {
                    count += 1;
                }
                if count > 64 || !q.is_finite() {
                    d.interrupted = true;
                    if phase == 2 {
                        d.previous = None;
                    }
                    return;
                }
                if delta.length_sq() > 0.000001 {
                    for i in 0..count {
                        if d.native.step_limit_reached() {
                            break;
                        }
                        let at = old + delta * ((i + 1) as f32 / count as f32);
                        let p = Push {
                            x: at.x,
                            y: at.y,
                            dx: delta.x / count as f32,
                            dy: delta.y / count as f32,
                            radius: d.radius,
                            strength: d.strength
                                * if d.pressure {
                                    pressure.clamp(0., 1.)
                                } else {
                                    1.
                                },
                        };
                        let (pushes, n) = arms(p, d.symmetry);
                        match d.native.push_deferred(&editor.session, &pushes[..n]) {
                            Ok(changed) => {
                                d.dirty |= changed;
                                if changed {
                                    d.preview_error.clear();
                                    d.apply_error.clear();
                                }
                            }
                            Err(e) => {
                                d.error = e;
                                break;
                            }
                        }
                    }
                }
                d.previous = if phase == 2 { None } else { Some((q, time)) };
            }
        };
        if has_pen {
            for p in &packets {
                let phase = match p.phase {
                    PenPhase::Down => 0,
                    PenPhase::Move => 1,
                    PenPhase::Up => 2,
                    PenPhase::Cancel | PenPhase::Leave => 3,
                    _ => continue,
                };
                sample(phase, pos2(p.x, p.y) / ppp, p.pressure, p.time, self);
            }
        } else {
            let time = ui.input(|i| (i.time * 1000.) as u32);
            for e in events {
                match e {
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        ..
                    } => sample(if *pressed { 0 } else { 2 }, *pos, 1., time, self),
                    Event::PointerMoved(p) => sample(1, *p, 1., time, self),
                    Event::WindowFocused(false) | Event::PointerGone => {
                        sample(3, Pos2::ZERO, 1., time, self)
                    }
                    _ => {}
                }
            }
        }
        let mut packets = packets;
        packets.clear();
        self.packets = packets;
        if !backend_contact && d.dirty && d.editable(&self.session) {
            if let Err(e) = d.native.flush(&self.session) {
                d.error = e;
            }
        }
        self.liquify = Some(d);
    }
    fn liquify_cursor_centers(&self, p: Pos2) -> Option<([Pos2; 4], usize)> {
        let d = self
            .liquify
            .as_ref()
            .filter(|d| d.editable(&self.session))?;
        let q = self.document_position(p);
        let (reflected, count) = arms(
            Push {
                x: q.x,
                y: q.y,
                dx: 0.,
                dy: 0.,
                radius: d.radius,
                strength: d.strength,
            },
            d.symmetry,
        );
        let mut centers = [Pos2::ZERO; 4];
        let mut length = 0;
        for arm in &reflected[..count] {
            let center = self.document_screen_position(pos2(arm.x, arm.y));
            if !centers[..length].contains(&center) {
                centers[length] = center;
                length += 1;
            }
        }
        Some((centers, length))
    }
    pub(super) fn liquify_cursor(&self, painter: &Painter, color: Color32) {
        let Some(d) = self
            .liquify
            .as_ref()
            .filter(|d| d.editable(&self.session) && !d.native.step_limit_reached())
        else {
            return;
        };
        self.paint_document_symmetry_axes(painter, color, d.symmetry);
        if let Some(p) = self
            .pen_hover
            .or(self.mouse_position)
            .filter(|p| self.canvas.contains(*p))
        {
            if let Some((centers, count)) = self.liquify_cursor_centers(p) {
                for center in &centers[..count] {
                    painter.circle_stroke(
                        *center,
                        d.radius * self.zoom,
                        Stroke::new(2.5, Color32::from_white_alpha(230)),
                    );
                    painter.circle_stroke(*center, d.radius * self.zoom, Stroke::new(1., color));
                }
            }
        }
    }
    pub(super) fn liquify_window(&mut self, ctx: &Context) {
        let Some(mut d) = self.liquify.take() else {
            return;
        };
        let a = self.settings.ui.clone();
        let c = theme::Colors::new(&a);
        let stale = !source_matches(&d, &self.session);
        let backend_contact = self.backend_contact_active();
        d.poll_history(&self.session, ctx);
        let idle = !backend_contact && d.previous.is_none() && !d.native.history_pending();
        let mut open = true;
        let mut apply = false;
        let mut refresh = false;
        let mut reset = false;
        let mut history = None;
        let mut cancel = false;
        let reviewing = d.targets.is_some();
        let frame = Frame::window(&ctx.style()).inner_margin(Margin::same(a.panel_padding as i8));
        let width = (a.control_height * 13.).min(
            (ctx.content_rect().width() - a.outer_padding * 2. - frame.total_margin().sum().x)
                .max(a.control_height * 6.),
        );
        Window::new(tr("Multi-layer Liquify"))
            .id(Id::new("multi-layer-liquify"))
            .open(&mut open)
            .collapsible(false)
            .default_width(width)
            .min_width(width)
            .max_width(width)
            .frame(frame)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(a.item_spacing, a.item_spacing);
                if reviewing {
                    self.liquify_target_review(ui, &mut d, idle && !stale);
                    return;
                }
                ui.label(tr("Drag on the canvas to reshape the captured layers."));
                ui.label(tr("Whole layers; pixel selection is preserved."));
                CollapsingHeader::new(format!(
                    "{} · {}",
                    localize("Layers"),
                    d.native.request.layer_ids.len()
                ))
                .id_salt("liquify-captured-targets")
                .default_open(true)
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .max_height(a.control_height * 4.)
                        .show(ui, |ui| {
                            for id in &d.native.request.layer_ids {
                                if let Some(index) = self
                                    .session
                                    .doc
                                    .layer_index(*id)
                                    .filter(|_| d.native.same_canvas(&self.session))
                                {
                                    // Layer names are artist content, not localization keys.
                                    ui.label(self.session.doc.layer_name(index));
                                } else {
                                    ui.weak(format!("#{id}"));
                                }
                            }
                        });
                    ui.weak(tr(
                        "Linked masks follow their layers; unlinked masks stay in place.",
                    ));
                    let edit = ui.add_enabled(
                        idle && d.editable(&self.session),
                        Button::new(tr("Change Layers…")),
                    );
                    #[cfg(test)]
                    ctx.data_mut(|data| {
                        data.insert_temp(Id::new("liquify-edit-layers"), edit.rect)
                    });
                    if edit.clicked() {
                        d.targets = Some(targets::Review::new(&d));
                        ctx.request_repaint();
                    }
                });
                ui.add(
                    Slider::new(&mut d.radius, d.native.request.spacing as f32..=2048.)
                        .logarithmic(true)
                        .text(tr("Radius")),
                );
                ui.add(Slider::new(&mut d.strength, 0. ..=1.).text(tr("Strength")));
                ui.checkbox(&mut d.pressure, tr("Pressure controls strength"));
                ui.label(format!(
                    "{}: {}",
                    localize("Stabilization"),
                    (self.session.parameters.stabilizer * 100.).round()
                ));
                if stale && d.native.same_canvas(&self.session) {
                    ui.add(
                        Label::new(tr(
                            "Artwork changed. Refresh to preview these strokes on the same layers.",
                        ))
                        .wrap(),
                    );
                    let retry =
                        ui.add_enabled(idle, Button::new(tr("Refresh Preview Source")).wrap());
                    #[cfg(test)]
                    ctx.data_mut(|data| {
                        data.insert_temp(Id::new("liquify-refresh-source"), retry.rect);
                        data.insert_temp(
                            Id::new("liquify-refresh-source-enabled"),
                            retry.enabled(),
                        );
                    });
                    refresh = retry.clicked();
                    if !d.refresh_error.is_empty() {
                        ui.add(Label::new(localize(&d.refresh_error)).wrap());
                    }
                } else if stale {
                    ui.colored_label(c.accent, tr("Liquify source changed; cancel and reopen."));
                } else if d.native.step_limit_reached() {
                    ui.colored_label(
                        c.accent,
                        tr("Liquify limit reached. Apply or undo a stroke to continue."),
                    );
                } else if d.interrupted {
                    ui.weak(tr(
                        "Large pointer jump ignored. Lift and start a new stroke.",
                    ));
                }
                if !d.error.is_empty() {
                    ui.colored_label(c.accent, tr(&d.error));
                }
                if !d.apply_error.is_empty() {
                    ui.add(Label::new(localize(&d.apply_error)).wrap());
                }
                if !d.preview_error.is_empty() || d.native.is_released() {
                    if !d.preview_error.is_empty() {
                        ui.add(Label::new(localize(&d.preview_error)).wrap());
                    }
                    let retry = ui.add_enabled(
                        !stale && idle && d.error.is_empty(),
                        Button::new(tr("Retry Preview")),
                    );
                    #[cfg(test)]
                    ctx.data_mut(|data| {
                        data.insert_temp(Id::new("liquify-preview-retry"), retry.rect)
                    });
                    if retry.clicked() {
                        d.preview_error.clear();
                        d.dirty = true;
                        d.last_preview = Instant::now() - Duration::from_millis(100);
                    }
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    history = self.liquify_history_buttons(ui, &d, idle && !stale);
                    let reset_button = ui.add_enabled(!stale && idle, Button::new(tr("Reset")));
                    reset = reset_button.clicked();
                    let cancel_button = ui.button(tr("Cancel"));
                    if cancel_button.clicked() {
                        cancel = true;
                    }
                    let apply_button = ui.add_enabled(
                        !stale
                            && d.error.is_empty()
                            && (d.preview_error.is_empty() || !d.apply_error.is_empty())
                            && !d.native.request.steps.is_empty()
                            && idle,
                        Button::new(tr(if d.apply_error.is_empty() {
                            "Apply"
                        } else {
                            "Retry Apply"
                        })),
                    );
                    apply = apply_button.clicked();
                    #[cfg(test)]
                    ctx.data_mut(|data| {
                        data.insert_temp(Id::new("liquify-reset"), reset_button.rect);
                        data.insert_temp(Id::new("liquify-cancel"), cancel_button.rect);
                        data.insert_temp(Id::new("liquify-apply"), apply_button.rect);
                        data.insert_temp(Id::new("liquify-reset-enabled"), reset_button.enabled());
                        data.insert_temp(Id::new("liquify-apply-enabled"), apply_button.enabled());
                    });
                });
                if d.native.history_pending() {
                    ui.weak(tr("Updating Liquify stroke…"));
                }
            });
        if refresh && open && !cancel {
            match d.native.refresh_source(&self.session) {
                Ok(()) => {
                    if !d.apply_error.is_empty() && self.status == d.apply_error {
                        self.status.clear();
                    }
                    d.preview_error.clear();
                    d.apply_error.clear();
                    d.refresh_error.clear();
                    d.error.clear();
                    d.interrupted = false;
                    d.dirty = true;
                    d.last_preview = Instant::now() - Duration::from_secs(1);
                    // This pass still treats Apply as stale. Always refresh the
                    // full image before exposing the new source to the canvas.
                    d.refresh_preview(&self.session, ctx);
                }
                Err(error) => d.refresh_error = error,
            }
            self.liquify = Some(d);
            ctx.request_repaint();
            return;
        }
        if let Some(direction) = history {
            d.request_history(&self.session, direction, ctx);
        }
        if reset {
            match d.native.reset(&self.session) {
                Ok(()) => {
                    d.previous = None;
                    d.interrupted = false;
                    d.error.clear();
                    d.preview_error.clear();
                    d.apply_error.clear();
                    d.dirty = true;
                    d.last_preview = Instant::now() - Duration::from_millis(100);
                }
                Err(e) => d.error = e,
            }
        }
        if apply {
            let action = d.native.request.apply_action();
            d.native.release_working_set();
            d.display = DisplayCache::default();
            // Retain only an already-current GPU preview, never its CPU image
            // or a throttled image from an earlier gesture state.
            if d.dirty {
                d.texture = None;
            }
            d.dirty = false;
            self.pen_hover = None;
            if self.core_at_revision(&action.action, action.args, action.expected_revision) {
                if !d.apply_error.is_empty() && self.status == d.apply_error {
                    self.status.clear();
                }
                self.sync_from_session();
            } else {
                d.apply_error = self.status.clone();
                self.liquify = Some(d);
                ctx.request_repaint();
            }
            return;
        }
        if !open || cancel {
            self.pen_hover = None;
            return;
        }
        if d.dirty
            && !stale
            && d.error.is_empty()
            && d.preview_error.is_empty()
            && !backend_contact
            && !d.native.history_pending()
        {
            d.refresh_preview(&self.session, ctx);
        }
        self.liquify = Some(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn studio() -> Studio {
        let mut app = crate::desktop::tests::studio();
        app.editor.session = crate::application::Session::new(
            crate::plugins::Registry::load(
                &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"),
            )
            .unwrap(),
        )
        .unwrap();
        app.editor.session.runtime = "desktop";
        assert!(app
            .editor
            .core("canvas.new", json!({"width":12,"height":8})));
        assert!(app.editor.core("native.checkerboard", json!({"cell":2})));
        assert!(app.editor.core("layer.duplicate", json!({"layer_id":1})));
        app.editor.sync_from_session();
        app
    }
    fn open(app: &mut Studio) {
        let s = &app.editor.session;
        let effect = json!({"request":{"document_identity":s.doc.identity,"document_revision":s.revision,"layer_ids":[2,1],"spacing":1}});
        app.editor.receive_liquify(&effect);
        assert!(app.editor.liquify.is_some());
    }
    fn deform(app: &mut Studio) {
        let d = app.editor.liquify.as_mut().unwrap();
        d.native
            .push(
                &app.editor.session,
                &[Push {
                    x: 5.,
                    y: 4.,
                    dx: 1.,
                    dy: 0.5,
                    radius: 4.,
                    strength: 0.8,
                }],
            )
            .unwrap();
        d.dirty = true;
        d.last_preview = Instant::now() - Duration::from_secs(1);
    }
    fn frame(app: &mut Studio, ctx: &Context, size: Vec2, events: Vec<Event>) {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                focused: true,
                ..Default::default()
            },
            |ctx| app.editor.liquify_window(ctx),
        );
    }
    fn click(app: &mut Studio, ctx: &Context, id: impl std::hash::Hash) {
        let pos = ctx
            .data_mut(|d| d.get_temp::<Rect>(Id::new(id)).unwrap())
            .center();
        for pressed in [true, false] {
            frame(
                app,
                ctx,
                vec2(1000., 800.),
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }
    #[test]
    fn layer_review_keeps_pending_ink_and_undo_separate_from_document_selection() {
        let mut app = studio();
        assert!(app.editor.core("layer.add", json!({})));
        assert!(app
            .editor
            .core("layer.links.set", json!({"layer_ids":[1,3],"linked":true})));
        let ctx = Context::default();
        theme::fonts(&ctx);
        let warm = |app: &mut Studio| {
            for _ in 0..3 {
                frame(app, &ctx, vec2(1000., 800.), vec![]);
            }
        };
        let selection = app.editor.session.doc.selected_layer_ids();
        let rev = app.editor.session.revision;
        let history = app.editor.session.doc.history_bytes();
        open(&mut app);
        deform(&mut app);
        warm(&mut app);
        let before = json!(app.editor.liquify.as_ref().unwrap().native.request);
        click(&mut app, &ctx, "liquify-edit-layers");
        warm(&mut app);
        assert!(!app.editor.liquify_drawing_ready());
        click(&mut app, &ctx, ("liquify-target", 2u64));
        app.editor.actions.push(Action::Cancel);
        app.run_actions(&ctx);
        assert!(app.editor.liquify_drawing_ready());
        assert_eq!(
            json!(app.editor.liquify.as_ref().unwrap().native.request),
            before
        );
        warm(&mut app);
        click(&mut app, &ctx, "liquify-edit-layers");
        warm(&mut app);
        click(&mut app, &ctx, ("liquify-target", 2u64));
        warm(&mut app);
        click(&mut app, &ctx, "target-add-linked");
        warm(&mut app);
        assert_eq!(
            ctx.data_mut(|d| d.get_temp::<bool>(Id::new("liquify-target-update-enabled"))),
            Some(true)
        );
        click(&mut app, &ctx, "liquify-target-update");
        warm(&mut app);
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.targets.is_none() && d.preview_error.is_empty());
        assert_eq!(d.native.request.layer_ids, vec![1, 3]);
        assert_eq!(json!(d.native.request.steps), before["steps"]);
        assert_eq!(app.editor.session.doc.selected_layer_ids(), selection);
        assert_eq!(app.editor.session.revision, rev);
        assert_eq!(app.editor.session.doc.history_bytes(), history);
        app.editor.actions.push(Action::Cancel);
        app.run_actions(&ctx);
        assert!(app.editor.liquify.is_none());
        assert_eq!(app.editor.session.revision, rev);
    }

    #[test]
    fn liquify_controls_reset_cancel_apply_and_reuse_texture_without_source_edits() {
        let mut app = studio();
        let ctx = Context::default();
        theme::fonts(&ctx);
        let before: Vec<_> = app
            .editor
            .session
            .doc
            .layers
            .iter()
            .map(|l| l.pixels.clone())
            .collect();
        let rev = app.editor.session.revision;
        open(&mut app);
        deform(&mut app);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        let texture = app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .texture
            .as_ref()
            .unwrap()
            .id();
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        assert_eq!(
            app.editor
                .liquify
                .as_ref()
                .unwrap()
                .texture
                .as_ref()
                .unwrap()
                .id(),
            texture
        );
        assert_eq!(app.editor.session.revision, rev);
        assert_eq!(
            app.editor
                .session
                .doc
                .layers
                .iter()
                .map(|l| l.pixels.clone())
                .collect::<Vec<_>>(),
            before
        );
        click(&mut app, &ctx, "liquify-reset");
        assert!(app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .native
            .request
            .steps
            .is_empty());
        click(&mut app, &ctx, "liquify-cancel");
        assert!(app.editor.liquify.is_none());
        assert_eq!(app.editor.session.revision, rev);
        open(&mut app);
        deform(&mut app);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        click(&mut app, &ctx, "liquify-apply");
        assert!(app.editor.liquify.is_none());
        assert_eq!(app.editor.session.revision, rev + 1);
        assert!(app.editor.core("history.undo", json!({})));
        assert_eq!(
            app.editor
                .session
                .doc
                .layers
                .iter()
                .map(|l| l.pixels.clone())
                .collect::<Vec<_>>(),
            before
        );
    }
    #[test]
    fn reflected_liquify_arms_reflect_displacement_and_keep_strength() {
        let base = Push {
            x: 3.,
            y: 2.,
            dx: 1.5,
            dy: -0.5,
            radius: 8.,
            strength: 0.7,
        };
        let (p, n) = arms(
            base,
            (
                micopi_plugin_api::SYMMETRY_X | micopi_plugin_api::SYMMETRY_Y,
                10.,
                8.,
            ),
        );
        assert_eq!(n, 4);
        assert_eq!((p[1].x, p[1].dx, p[1].dy), (17., -1.5, -0.5));
        assert_eq!((p[2].y, p[2].dy), (14., 0.5));
        assert_eq!((p[3].x, p[3].y, p[3].dx, p[3].dy), (17., 14., -1.5, 0.5));
        assert!(p.iter().all(|p| p.strength == 0.7));
    }
    #[test]
    fn failed_liquify_apply_keeps_only_intent_and_retry_publishes_one_undoable_outcome() {
        let mut app = studio();
        assert!(app.editor.core(
            "group.create",
            json!({"name":"Owners","members":[{"kind":"layer","id":1},{"kind":"layer","id":2}]})
        ));
        let renderer =
            crate::desktop::apply_failure::FailOnceRenderer::install(&mut app.editor.session);
        let ctx = Context::default();
        theme::fonts(&ctx);
        open(&mut app);
        deform(&mut app);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        let expected = app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .native
            .preview(&app.editor.session)
            .unwrap();
        let intent = json!(app.editor.liquify.as_ref().unwrap().native.request);
        let texture = app.editor.liquify_texture().unwrap().id();
        let before: Vec<_> = app
            .editor
            .session
            .doc
            .layers
            .iter()
            .map(|l| l.pixels.clone())
            .collect();
        let surface = app.editor.session.doc.composite.clone();
        let public = app.editor.session.state();
        let history = app.editor.session.doc.history_bytes();
        let entries = app
            .editor
            .session
            .replay_journal(false)
            .unwrap()
            .entries
            .len();
        let revision = app.editor.session.revision;
        renderer.arm();
        click(&mut app, &ctx, "liquify-apply");
        assert_eq!(renderer.failures.get(), 1);
        let d = app
            .editor
            .liquify
            .as_ref()
            .expect("Failed Apply must keep the gesture");
        assert!(d.native.is_released());
        assert_eq!(json!(d.native.request), intent);
        assert!(!d.apply_error.is_empty());
        assert_eq!(d.texture.as_ref().unwrap().id(), texture);
        assert!(!d.display.has_cpu_image() && !d.dirty);
        assert_eq!(app.editor.liquify_texture().unwrap().id(), texture);
        assert!(!app.editor.liquify_drawing_ready());
        assert_eq!(app.editor.session.state(), public);
        assert_eq!(app.editor.session.doc.composite, surface);
        assert_eq!(app.editor.session.doc.history_bytes(), history);
        crate::desktop::apply_failure::assert_action_event(
            &mut app.editor.session,
            entries,
            "canvas.liquify",
            false,
        );
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        assert!(app.editor.liquify.as_ref().unwrap().native.is_released());
        // Preview recovery is explicit and must reproduce the exact old gesture.
        click(&mut app, &ctx, "liquify-preview-retry");
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(!d.native.is_released());
        assert_eq!(json!(d.native.request), intent);
        assert_eq!(d.native.preview(&app.editor.session).unwrap(), expected);
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        // Release again on another failed Apply, then retry publication directly
        // without rebuilding a second UI image working set.
        renderer.arm();
        click(&mut app, &ctx, "liquify-apply");
        assert_eq!(renderer.failures.get(), 2);
        assert!(app.editor.liquify.as_ref().unwrap().native.is_released());
        crate::desktop::apply_failure::assert_action_event(
            &mut app.editor.session,
            entries + 1,
            "canvas.liquify",
            false,
        );
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        renderer.arm();
        click(&mut app, &ctx, "liquify-preview-retry");
        assert_eq!(renderer.failures.get(), 3);
        assert!(!app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .preview_error
            .is_empty());
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        assert_eq!(
            ctx.data_mut(|data| data.get_temp::<bool>(Id::new("liquify-apply-enabled"))),
            Some(true)
        );
        click(&mut app, &ctx, "liquify-apply");
        assert!(app.editor.liquify.is_none());
        assert_eq!(app.editor.session.revision, revision + 1);
        assert!(app.editor.status.is_empty());
        assert_eq!(app.editor.session.doc.composite, expected);
        crate::desktop::apply_failure::assert_action_event(
            &mut app.editor.session,
            entries + 2,
            "canvas.liquify",
            true,
        );
        assert!(app.editor.core("history.undo", json!({})));
        assert_eq!(
            app.editor
                .session
                .doc
                .layers
                .iter()
                .map(|l| l.pixels.clone())
                .collect::<Vec<_>>(),
            before
        );
        assert!(app.editor.core("history.redo", json!({})));
        assert_eq!(app.editor.session.doc.composite, expected);
        assert_eq!(
            app.editor
                .session
                .apply(crate::application::Action::new("replay.verify", json!({})))
                .unwrap()["result"]["valid"],
            true
        );
    }

    #[test]
    fn failed_liquify_apply_cannot_implicitly_rebase_or_retry_a_changed_source() {
        let mut app = studio();
        assert!(app.editor.core(
            "group.create",
            json!({"name":"Owners","members":[{"kind":"layer","id":1},{"kind":"layer","id":2}]})
        ));
        let renderer =
            crate::desktop::apply_failure::FailOnceRenderer::install(&mut app.editor.session);
        let ctx = Context::default();
        theme::fonts(&ctx);
        open(&mut app);
        deform(&mut app);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        deform(&mut app);
        // Model a throttled image deterministically; the GPU image now belongs
        // to the previous transcript and must not survive failed publication.
        app.editor.liquify.as_mut().unwrap().last_preview =
            Instant::now() + Duration::from_secs(60);
        renderer.arm();
        click(&mut app, &ctx, "liquify-apply");
        assert!(app.editor.liquify.as_ref().unwrap().texture.is_none());
        let intent = json!(app.editor.liquify.as_ref().unwrap().native.request);
        assert!(app.editor.core(
            "layer.rename",
            json!({"layer_id":1,"name":"Changed source"})
        ));
        let public = app.editor.session.state();
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        assert_eq!(
            ctx.data_mut(|data| data.get_temp::<bool>(Id::new("liquify-apply-enabled"))),
            Some(false)
        );
        click(&mut app, &ctx, "liquify-apply");
        click(&mut app, &ctx, "liquify-preview-retry");
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.native.is_released());
        assert_eq!(json!(d.native.request), intent);
        assert_eq!(app.editor.session.state(), public);
        assert_eq!(renderer.failures.get(), 1);
        click(&mut app, &ctx, "liquify-cancel");
        assert!(app.editor.liquify.is_none());
        assert_eq!(app.editor.session.state(), public);
    }
    #[test]
    fn explicit_refresh_keeps_a_failed_apply_transcript_and_requires_a_separate_apply() {
        let mut app = studio();
        assert!(app.editor.core(
            "group.create",
            json!({"name":"Owners","members":[{"kind":"layer","id":1},{"kind":"layer","id":2}]})
        ));
        let renderer =
            crate::desktop::apply_failure::FailOnceRenderer::install(&mut app.editor.session);
        let ctx = Context::default();
        theme::fonts(&ctx);
        open(&mut app);
        deform(&mut app);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        let intent = json!(app.editor.liquify.as_ref().unwrap().native.request);
        let before = app.editor.session.doc.composite.clone();
        renderer.arm();
        click(&mut app, &ctx, "liquify-apply");
        assert_eq!(renderer.failures.get(), 1);
        assert!(app
            .editor
            .core("layer.rename", json!({"layer_id":1,"name":"Inks"})));
        let revision = app.editor.session.revision;
        let public = app.editor.session.state();
        let history = app.editor.session.doc.history_bytes();
        // Opening another correction from an attached client cannot drop the draft.
        open(&mut app);
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.native.is_released());
        assert_eq!(json!(d.native.request), intent);
        assert!(!d.apply_error.is_empty());
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        click(&mut app, &ctx, "liquify-refresh-source");
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(
            source_matches(d, &app.editor.session),
            "{}",
            d.refresh_error
        );
        assert!(d.refresh_error.is_empty() && d.apply_error.is_empty());
        assert!(d.preview_error.is_empty() && d.error.is_empty());
        assert!(!d.native.is_released() && !d.dirty);
        assert!(app.editor.liquify_texture().is_some());
        assert_eq!(json!(d.native.request.steps), intent["steps"]);
        assert_eq!(json!(d.native.request.layer_ids), intent["layer_ids"]);
        assert_eq!(app.editor.session.state(), public);
        assert_eq!(app.editor.session.doc.history_bytes(), history);
        assert_eq!(app.editor.session.doc.composite, before);
        let expected = d.native.preview(&app.editor.session).unwrap();
        assert_ne!(expected, before);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        click(&mut app, &ctx, "liquify-apply");
        assert!(app.editor.liquify.is_none());
        assert_eq!(app.editor.session.revision, revision + 1);
        assert_eq!(app.editor.session.doc.composite, expected);
        assert!(app.editor.core("history.undo", json!({})));
        assert_eq!(app.editor.session.doc.composite, before);
        assert_eq!(app.editor.session.doc.layer_name(0), "Inks");
    }

    #[test]
    fn liquify_preview_failure_retries_cached_deformation_without_discarding_or_idle_loop() {
        let mut app = studio();
        assert!(app.editor.core("group.create",json!({"name":"Grouped owners","members":[{"kind":"layer","id":1},{"kind":"layer","id":2}]})));
        assert!(app.editor.session.doc.requires_renderer());
        let ctx = Context::default();
        theme::fonts(&ctx);
        open(&mut app);
        deform(&mut app);
        let revision = app.editor.session.revision;
        let history = app.editor.session.doc.history_bytes();
        let pixels: Vec<_> = app
            .editor
            .session
            .doc
            .layers
            .iter()
            .map(|l| l.pixels.clone())
            .collect();
        let expected = app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .native
            .preview(&app.editor.session)
            .unwrap();
        let transcript = app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .native
            .request
            .steps
            .as_ptr();
        let steps = json!(app.editor.liquify.as_ref().unwrap().native.request.steps);
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        let texture = app.editor.liquify_texture().unwrap().id();
        let renderer = app.editor.session.doc.renderer.take();
        {
            let d = app.editor.liquify.as_mut().unwrap();
            d.dirty = true;
            d.last_preview = Instant::now() - Duration::from_secs(1);
        }
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.error.is_empty() && !d.preview_error.is_empty());
        assert!(app.editor.liquify_texture().is_none());
        app.editor.session.doc.renderer = renderer;
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        assert!(!app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .preview_error
            .is_empty());
        assert_eq!(
            ctx.data_mut(|data| data.get_temp::<bool>(Id::new("liquify-apply-enabled"))),
            Some(false)
        );
        click(&mut app, &ctx, "liquify-preview-retry");
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.error.is_empty() && d.preview_error.is_empty() && !d.dirty);
        assert_eq!(d.native.request.steps.as_ptr(), transcript);
        assert_eq!(json!(d.native.request.steps), steps);
        assert_eq!(d.native.preview(&app.editor.session).unwrap(), expected);
        assert_eq!(app.editor.liquify_texture().unwrap().id(), texture);
        {
            let d = app.editor.liquify.as_mut().unwrap();
            d.texture = None;
            d.preview_error = "Preview texture unavailable".into();
        }
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        click(&mut app, &ctx, "liquify-preview-retry");
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.preview_error.is_empty());
        assert!(app.editor.liquify_texture().is_some());
        assert_eq!(d.native.request.steps.as_ptr(), transcript);
        assert_eq!(app.editor.session.revision, revision);
        assert_eq!(app.editor.session.doc.history_bytes(), history);
        assert_eq!(
            app.editor
                .session
                .doc
                .layers
                .iter()
                .map(|l| l.pixels.clone())
                .collect::<Vec<_>>(),
            pixels
        );
    }
    #[test]
    fn liquify_footer_preserves_local_and_backend_contacts_without_poisoning_the_draft() {
        use crate::application::{Pointer, PointerPhase, ToolKind};
        let mut app = studio();
        let ctx = Context::default();
        theme::fonts(&ctx);
        open(&mut app);
        deform(&mut app);
        let steps = json!(app.editor.liquify.as_ref().unwrap().native.request.steps);
        let revision = app.editor.session.revision;
        let pixels = app.editor.session.doc.layers[0].pixels.clone();
        let original_point = (pos2(4., 3.), 100);
        app.editor.liquify.as_mut().unwrap().previous = Some(original_point);
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        for id in ["liquify-reset-enabled", "liquify-apply-enabled"] {
            assert_eq!(
                ctx.data_mut(|data| data.get_temp::<bool>(Id::new(id))),
                Some(false)
            );
        }
        click(&mut app, &ctx, "liquify-reset");
        click(&mut app, &ctx, "liquify-apply");
        assert_eq!(
            app.editor.liquify.as_ref().unwrap().previous,
            Some(original_point)
        );
        assert_eq!(
            json!(app.editor.liquify.as_ref().unwrap().native.request.steps),
            steps
        );
        app.editor.liquify.as_mut().unwrap().previous = None;
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        for id in ["liquify-reset-enabled", "liquify-apply-enabled"] {
            assert_eq!(
                ctx.data_mut(|data| data.get_temp::<bool>(Id::new(id))),
                Some(true)
            );
        }
        let pointer = Pointer {
            phase: PointerPhase::Down,
            x: 5.,
            y: 4.,
            pressure: 0.4,
            time: 200,
            pen: true,
            eraser: false,
            tool_override: Some(ToolKind::Hand),
            view_x: Some(50.),
            view_y: Some(40.),
        };
        app.editor.session.pointer(pointer).unwrap();
        assert!(app.editor.backend_contact_active());
        let public = app.editor.session.state();
        // Backend input advances the source revision. A stale/private draft
        // must neither run the idle-only compositor nor finish that contact.
        {
            let d = app.editor.liquify.as_mut().unwrap();
            d.dirty = true;
            d.last_preview = Instant::now() - Duration::from_secs(1);
        }
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        assert_eq!(
            ctx.data_mut(|data| data.get_temp::<bool>(Id::new("liquify-refresh-source-enabled"))),
            Some(false)
        );
        click(&mut app, &ctx, "liquify-refresh-source");
        click(&mut app, &ctx, "liquify-reset");
        click(&mut app, &ctx, "liquify-apply");
        assert!(app.editor.backend_contact_active());
        assert_eq!(app.editor.session.state(), public);
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.dirty && d.error.is_empty());
        assert_eq!(json!(d.native.request.steps), steps);
        app.editor
            .session
            .pointer(Pointer {
                phase: PointerPhase::Up,
                time: 216,
                ..pointer
            })
            .unwrap();
        frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.error.is_empty());
        assert!(d.dirty);
        assert!(!source_matches(d, &app.editor.session));
        for id in ["liquify-reset-enabled", "liquify-apply-enabled"] {
            assert_eq!(
                ctx.data_mut(|data| data.get_temp::<bool>(Id::new(id))),
                Some(false)
            );
        }
        assert_eq!(app.editor.session.revision, revision + 2);
        assert_eq!(app.editor.session.doc.layers[0].pixels, pixels);
        assert!(app.editor.liquify_texture().is_none());
        click(&mut app, &ctx, "liquify-cancel");
        assert!(app.editor.liquify.is_none());
        open(&mut app);
        assert!(source_matches(
            app.editor.liquify.as_ref().unwrap(),
            &app.editor.session
        ));
    }

    #[test]
    fn native_liquify_input_keeps_pressure_view_mapping_and_committed_canvas_idle() {
        use crate::platform::windows::desktop_bridge::PenSample;
        for mirrored in [false, true] {
            let mut app = studio();
            app.editor.session.parameters.stabilizer = 0.;
            app.editor.session.view.mirror_x = mirrored;
            app.editor.session.view.mirror_y = mirrored;
            open(&mut app);
            app.editor.zoom = 10.;
            app.editor.image_rect = Rect::from_min_size(Pos2::ZERO, vec2(120., 80.));
            let before = app.editor.session.doc.layers[0].pixels.clone();
            let revision = app.editor.session.revision;
            let ctx = Context::default();
            let bounds = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
            let run = |app: &mut Studio| {
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(bounds),
                        focused: true,
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default().show(ctx, |ui| {
                            app.editor.liquify_input(ui, bounds, ui.layer_id(), &[]);
                        });
                    },
                );
            };
            run(&mut app);
            for (phase, x, pressure, time) in [
                (PenPhase::Down, 20., 0.25, 100),
                (PenPhase::Move, 30., 0.25, 116),
                (PenPhase::Up, 30., 0., 132),
            ] {
                app.editor.packets.push(PenSample {
                    phase,
                    x,
                    y: 20.,
                    pressure,
                    eraser: false,
                    time,
                });
            }
            run(&mut app);
            let d = app.editor.liquify.as_ref().unwrap();
            assert!(d.error.is_empty(), "{}", d.error);
            assert!(d.previous.is_none());
            assert_eq!(d.native.request.steps.len(), 1);
            let p = d.native.request.steps[0][0];
            assert!((p.strength - 0.15).abs() < 0.00001);
            assert_eq!(p.dx, if mirrored { -1. } else { 1. });
            assert_eq!(app.editor.session.doc.layers[0].pixels, before);
            assert_eq!(app.editor.session.revision, revision);
            assert!(!app.editor.session.stroke.active());
        }
    }
    #[test]
    fn liquify_cursor_centers_use_captured_axes_deduplicate_and_follow_view_mirrors() {
        let mut app = studio();
        open(&mut app);
        app.editor.image_rect = Rect::from_min_size(pos2(30., 40.), vec2(24., 16.));
        app.editor.zoom = 2.;
        app.editor.liquify.as_mut().unwrap().symmetry = (
            micopi_plugin_api::SYMMETRY_X | micopi_plugin_api::SYMMETRY_Y,
            4.,
            3.,
        );
        let pixels = app.editor.session.doc.layers[0].pixels.clone();
        let revision = app.editor.session.revision;
        for mirror_x in [false, true] {
            for mirror_y in [false, true] {
                app.editor.session.view.mirror_x = mirror_x;
                app.editor.session.view.mirror_y = mirror_y;
                let at = app.editor.document_screen_position(pos2(2., 1.));
                let (centers, count) = app.editor.liquify_cursor_centers(at).unwrap();
                assert_eq!(count, 4);
                for (actual, point) in
                    centers
                        .iter()
                        .zip([pos2(2., 1.), pos2(6., 1.), pos2(2., 5.), pos2(6., 5.)])
                {
                    assert_eq!(*actual, app.editor.document_screen_position(point));
                }
                let axis = app.editor.document_screen_position(pos2(4., 3.));
                assert_eq!(app.editor.liquify_cursor_centers(axis).unwrap().1, 1);
            }
        }
        assert_eq!(app.editor.session.revision, revision);
        assert_eq!(app.editor.session.doc.layers[0].pixels, pixels);
        app.editor.liquify.as_mut().unwrap().error = "Invalid draft".into();
        assert!(app.editor.liquify_cursor_centers(Pos2::ZERO).is_none());
        app.editor.liquify.as_mut().unwrap().error.clear();
        assert!(app.editor.core(
            "layer.rename",
            json!({"layer_id":1,"name":"Changed source"})
        ));
        assert!(app.editor.liquify_cursor_centers(Pos2::ZERO).is_none());
    }

    fn finish_history(app: &mut Studio, ctx: &Context) {
        let until = Instant::now() + Duration::from_secs(8);
        while app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .native
            .history_pending()
        {
            assert!(
                Instant::now() < until,
                "timed out waiting for the local field"
            );
            std::thread::sleep(Duration::from_millis(1));
            frame(app, ctx, vec2(1000., 800.), vec![]);
        }
        let d = app.editor.liquify.as_ref().unwrap();
        assert!(d.preview_error.is_empty(), "{}", d.preview_error);
    }

    #[test]
    fn liquify_local_buttons_and_rebound_shortcuts_never_undo_document_history() {
        use crate::ui::keymap::Chord;
        let mut app = studio();
        app.editor.register_commands();
        let keymap = &mut app.editor.settings.keys;
        let undo = keymap.commands().position(|c| c.id == "edit.undo").unwrap();
        *keymap = keymap
            .changed(undo, vec![Chord::parse("Ctrl+Alt+Z").unwrap()])
            .unwrap();
        let ctx = Context::default();
        theme::fonts(&ctx);
        theme::apply(&ctx, &app.editor.settings.ui);
        let keyboard = Context::default();
        let key = |app: &mut Studio, key: Key, modifiers: Modifiers| {
            let _ = keyboard.run(
                RawInput {
                    focused: true,
                    events: [true, false]
                        .into_iter()
                        .map(|pressed| Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed,
                            repeat: false,
                            modifiers,
                        })
                        .collect(),
                    modifiers,
                    ..Default::default()
                },
                |ctx| {
                    app.editor.shortcuts(ctx);
                    app.run_actions(ctx);
                },
            );
        };
        let rebound = Modifiers {
            ctrl: true,
            alt: true,
            ..Modifiers::NONE
        };
        let revision = app.editor.session.revision;
        let events = app
            .editor
            .session
            .replay_journal(false)
            .unwrap()
            .entries
            .len();
        let history = app.editor.session.doc.history_bytes();
        let brush = app.editor.radius;
        open(&mut app);
        app.editor.blocked = true;
        key(&mut app, Key::Z, rebound);
        assert_eq!(app.editor.session.revision, revision);
        let initial = app.editor.liquify.as_ref().unwrap().radius;
        key(&mut app, Key::CloseBracket, Modifiers::NONE);
        assert!(app.editor.liquify.as_ref().unwrap().radius > initial);
        assert_eq!(app.editor.radius, brush);
        deform(&mut app);
        deform(&mut app);
        app.editor.liquify.as_mut().unwrap().native.start_gesture();
        deform(&mut app);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec2(1000., 800.), vec![]);
        }
        let steps = |app: &Studio| {
            app.editor
                .liquify
                .as_ref()
                .unwrap()
                .native
                .request
                .steps
                .len()
        };
        assert_eq!(steps(&app), 3);
        key(&mut app, Key::Z, Modifiers::CTRL);
        assert!(!app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .native
            .history_pending());
        key(&mut app, Key::Z, rebound);
        finish_history(&mut app, &ctx);
        assert_eq!(steps(&app), 2);
        click(&mut app, &ctx, "liquify-undo");
        finish_history(&mut app, &ctx);
        assert_eq!(steps(&app), 0);
        click(&mut app, &ctx, "liquify-redo");
        finish_history(&mut app, &ctx);
        assert_eq!(steps(&app), 2);
        key(
            &mut app,
            Key::Z,
            Modifiers {
                ctrl: true,
                shift: true,
                ..Modifiers::NONE
            },
        );
        finish_history(&mut app, &ctx);
        assert_eq!(steps(&app), 3);
        app.editor.liquify.as_mut().unwrap().previous = Some((pos2(5., 4.), 100));
        app.editor
            .actions
            .extend([Action::Undo, Action::UiCommand(5), Action::SmallerBrush]);
        app.run_actions(&keyboard);
        assert!(app.editor.liquify_contact_active());
        assert!(!app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .native
            .history_pending());
        app.editor.liquify.as_mut().unwrap().previous = None;
        click(&mut app, &ctx, "liquify-reset");
        assert_eq!(steps(&app), 0);
        key(&mut app, Key::Z, rebound);
        assert_eq!(app.editor.session.revision, revision);
        assert_eq!(app.editor.session.doc.history_bytes(), history);
        assert_eq!(
            app.editor
                .session
                .replay_journal(false)
                .unwrap()
                .entries
                .len(),
            events
        );
    }

    #[test]
    fn separate_pen_gestures_keep_joint_mirror_steps_together_across_frames() {
        use crate::platform::windows::desktop_bridge::PenSample;
        let mut app = studio();
        app.editor.session.parameters.stabilizer = 0.;
        open(&mut app);
        app.editor.zoom = 10.;
        app.editor.image_rect = Rect::from_min_size(Pos2::ZERO, vec2(120., 80.));
        let draft = app.editor.liquify.as_mut().unwrap();
        draft.symmetry = (micopi_plugin_api::SYMMETRY_X, 6., 4.);
        draft.radius = 3.;
        let ctx = Context::default();
        theme::fonts(&ctx);
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
        let run = |app: &mut Studio| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(bounds),
                    focused: true,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        app.editor.liquify_input(ui, bounds, ui.layer_id(), &[]);
                    });
                },
            );
        };
        run(&mut app);
        for (phase, x, pressure, time) in [
            (PenPhase::Down, 20., 0.4, 100),
            (PenPhase::Move, 30., 0.4, 110),
            (PenPhase::Move, 40., 0.7, 120),
            (PenPhase::Up, 40., 0., 130),
            (PenPhase::Down, 25., 0.8, 140),
            (PenPhase::Move, 30., 0.8, 150),
            (PenPhase::Up, 30., 0., 160),
        ] {
            app.editor.packets.push(PenSample {
                phase,
                x,
                y: 30.,
                pressure,
                eraser: false,
                time,
            });
            if time == 110 || time == 160 {
                run(&mut app);
            }
        }
        let initial = json!(app.editor.liquify.as_ref().unwrap().native.request.steps);
        assert_eq!(initial.as_array().unwrap().len(), 3);
        assert_eq!(initial[0].as_array().unwrap().len(), 2);
        app.editor.run_liquify_shortcut(Action::Undo, &ctx);
        finish_history(&mut app, &ctx);
        let d = app.editor.liquify.as_ref().unwrap();
        assert_eq!(
            json!(d.native.request.steps),
            json!([initial[0], initial[1]])
        );
        app.editor.run_liquify_shortcut(Action::Redo, &ctx);
        finish_history(&mut app, &ctx);
        assert_eq!(
            json!(app.editor.liquify.as_ref().unwrap().native.request.steps),
            initial
        );
    }

    #[test]
    fn jump_and_step_limits_preserve_the_apply_path_and_allow_local_undo() {
        let mut app = studio();
        app.editor.session.parameters.stabilizer = 0.;
        let revision = app.editor.session.revision;
        open(&mut app);
        app.editor.zoom = 1.;
        app.editor.image_rect = Rect::from_min_size(Pos2::ZERO, vec2(12., 8.));
        let ctx = Context::default();
        theme::fonts(&ctx);
        theme::apply(&ctx, &app.editor.settings.ui);
        let size = vec2(1000., 800.);
        deform(&mut app);
        let d = app.editor.liquify.as_mut().unwrap();
        d.radius = 1.;
        d.previous = Some((pos2(5., 4.), 100));
        let end = pos2(640., 300.);
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                focused: true,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    app.editor.liquify_input(
                        ui,
                        ui.max_rect(),
                        ui.layer_id(),
                        &[
                            Event::PointerMoved(end),
                            Event::PointerButton {
                                pos: end,
                                button: PointerButton::Primary,
                                pressed: false,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                });
            },
        );
        let enabled = || {
            ctx.data_mut(|d| d.get_temp::<bool>(Id::new("liquify-apply-enabled")))
                .unwrap()
        };
        // The first pass of a newly opened egui window only measures it.
        // Read actual button admission once it has an interactive layout.
        for _ in 0..3 {
            frame(&mut app, &ctx, size, vec![]);
        }
        let d = app.editor.liquify.as_mut().unwrap();
        assert!(d.interrupted && d.error.is_empty() && d.previous.is_none());
        assert!(d.preview_error.is_empty(), "{}", d.preview_error);
        assert_eq!(d.native.request.steps.len(), 1);
        assert!(enabled());
        d.native.reset(&app.editor.session).unwrap();
        // One exact node moves alternately left and right. Every push changes
        // the field while the transcript reaches the real capacity.
        for n in 0..8192 {
            if n == 0 || n == 8191 {
                d.native.start_gesture();
            }
            let arm = Push {
                x: 5.,
                y: 4.,
                dx: if n % 2 == 0 { 1. } else { -1. },
                dy: 0.,
                radius: 1.,
                strength: 1.,
            };
            assert!(d.native.push_deferred(&app.editor.session, &[arm]).unwrap());
        }
        d.native.flush(&app.editor.session).unwrap();
        assert!(d.native.step_limit_reached());
        assert!(!app.editor.liquify_drawing_ready());
        frame(&mut app, &ctx, size, vec![]);
        assert!(enabled());
        app.editor.run_liquify_shortcut(Action::Undo, &ctx);
        finish_history(&mut app, &ctx);
        assert!(app.editor.liquify_drawing_ready());
        assert_eq!(
            app.editor
                .liquify
                .as_ref()
                .unwrap()
                .native
                .request
                .steps
                .len(),
            8191
        );
        assert_eq!(app.editor.session.revision, revision);
    }

    #[test]
    fn liquify_footer_fits_english_cjk_and_configured_spacing() {
        crate::i18n::load_test_catalogs();
        for language in crate::i18n::Language::ALL {
            crate::i18n::set_language(language);
            for width in [360., 1000.] {
                let mut app = studio();
                app.editor.settings.ui.item_spacing = 10.;
                app.editor.settings.ui.panel_padding = 16.;
                open(&mut app);
                let ctx = Context::default();
                theme::fonts(&ctx);
                theme::apply(&ctx, &app.editor.settings.ui);
                for _ in 0..3 {
                    frame(&mut app, &ctx, vec2(width, 900.), vec![]);
                }
                for id in [
                    "liquify-undo",
                    "liquify-redo",
                    "liquify-reset",
                    "liquify-cancel",
                    "liquify-apply",
                ] {
                    let rect = ctx.data_mut(|d| d.get_temp::<Rect>(Id::new(id)).unwrap());
                    assert!(
                        rect.left() >= 0.
                            && rect.right() <= width + 1.
                            && rect.top() >= 0.
                            && rect.bottom() <= 900.,
                        "{language:?}/{width}/{id}: {rect:?}"
                    );
                }
            }
        }
        crate::i18n::set_language(crate::i18n::Language::English);
    }

    #[test]
    fn liquify_uploads_only_changed_display_bounds_and_reset_refreshes_immediately() {
        let mut app = studio();
        let ctx = Context::default();
        theme::fonts(&ctx);
        open(&mut app);
        let draw = |app: &mut Studio| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 800.))),
                    focused: true,
                    ..Default::default()
                },
                |ctx| app.editor.liquify_window(ctx),
            )
        };
        for _ in 0..3 {
            drop(draw(&mut app));
        }
        let texture = app
            .editor
            .liquify
            .as_ref()
            .unwrap()
            .texture
            .as_ref()
            .unwrap()
            .id();
        {
            let d = app.editor.liquify.as_mut().unwrap();
            d.dirty = true;
            d.last_preview = Instant::now() - Duration::from_secs(1);
        }
        let unchanged = draw(&mut app);
        assert!(unchanged
            .textures_delta
            .set
            .iter()
            .all(|(id, _)| *id != texture));
        drop(unchanged);
        deform(&mut app);
        let changed = draw(&mut app);
        let delta = &changed
            .textures_delta
            .set
            .iter()
            .find(|(id, _)| *id == texture)
            .unwrap()
            .1;
        assert!(delta.pos.is_some());
        assert!(delta.image.width() * delta.image.height() < 12 * 8);
        drop(changed);
        for _ in 0..2 {
            drop(draw(&mut app));
        }
        click(&mut app, &ctx, "liquify-reset");
        {
            let d = app.editor.liquify.as_mut().unwrap();
            let source = d.native.preview(&app.editor.session).unwrap();
            assert!(matches!(
                d.display.prepare(&source, [12, 8]).unwrap(),
                Upload::Unchanged
            ));
        }
        let pixels = app.editor.session.doc.layers[0].pixels.clone();
        assert!(app
            .editor
            .core("layer.rename", json!({"layer_id":1,"name":"New name"})));
        let d = app.editor.liquify.as_mut().unwrap();
        d.dirty = true;
        d.last_preview = Instant::now() - Duration::from_secs(1);
        let stale = draw(&mut app);
        assert!(stale
            .textures_delta
            .set
            .iter()
            .all(|(id, _)| *id != texture));
        assert!(app.editor.liquify_texture().is_none());
        assert_eq!(app.editor.session.doc.layers[0].pixels, pixels);
    }
}
