//! Lazy pressure sweeps. One bounded worker per egui context. Each card owns
//! its result independently, so a late preview cannot replace a newer one.
use super::*;
use crate::{
    application::Parameters,
    plugins::brush_preview::{Request, Source},
};
use micopi_plugin_api as abi;
use std::sync::{
    mpsc::{sync_channel, SyncSender, TrySendError},
    Arc, Mutex, OnceLock, Weak,
};

const QUEUE_LIMIT: usize = 8;
const RETRY: std::time::Duration = std::time::Duration::from_millis(32);

#[derive(Default)]
pub(super) struct Ticket {
    // Transfer the image once. The UI never waits for the worker and only the
    // UI thread uploads to the graphics context. None is a cached failure.
    completed: Mutex<Option<ColorImage>>,
    uploaded: OnceLock<Option<TextureHandle>>,
}

impl Ticket {
    fn failed() -> Arc<Self> {
        let ticket = Arc::new(Self::default());
        let _ = ticket.uploaded.set(None);
        ticket
    }
    pub(super) fn texture(&self, ctx: &Context, idle: bool) -> Option<&TextureHandle> {
        if self.uploaded.get().is_none() && idle {
            let image = self.completed.try_lock().ok()?.take()?;
            let _ = self.uploaded.set(Some(ctx.load_texture(
                "brush-stroke-preview",
                image,
                TextureOptions::LINEAR,
            )));
        }
        self.uploaded.get()?.as_ref()
    }
}

struct Job {
    request: Request,
    reply: Weak<Ticket>,
    ctx: Context,
    viewport: ViewportId,
}
impl Job {
    fn run(self) {
        if self.reply.strong_count() == 0 {
            return;
        }
        let result = self.request.render(None);
        let Some(ticket) = self.reply.upgrade() else {
            return;
        };
        if let Ok(sample) = result {
            let pixels = sample
                .pixels
                .into_iter()
                .map(Color32::from_white_alpha)
                .collect();
            let image = ColorImage::new(
                [abi::STROKE_PREVIEW_WIDTH, abi::STROKE_PREVIEW_HEIGHT],
                pixels,
            );
            *ticket.completed.lock().unwrap() = Some(image);
        } else {
            let _ = ticket.uploaded.set(None);
        }
        self.ctx.request_repaint_of(self.viewport);
    }
}

#[derive(Clone)]
struct Worker(Option<SyncSender<Job>>);
impl Worker {
    fn start() -> Self {
        let (send, recv) = sync_channel::<Job>(QUEUE_LIMIT);
        let started = std::thread::Builder::new()
            .name("micopi-brush-previews".into())
            .spawn(move || {
                while let Ok(job) = recv.recv() {
                    job.run();
                }
            });
        Self(started.ok().map(|_| send))
    }
    fn for_context(ctx: &Context) -> Self {
        ctx.data_mut(|data| {
            data.get_temp_mut_or_insert_with(Id::new("brush-preview-worker"), Self::start)
                .clone()
        })
    }
    fn queue(&self, ctx: &Context, request: Request) -> Option<Arc<Ticket>> {
        let Some(send) = &self.0 else {
            return Some(Ticket::failed());
        };
        let ticket = Arc::new(Ticket::default());
        let job = Job {
            request,
            reply: Arc::downgrade(&ticket),
            ctx: ctx.clone(),
            viewport: ctx.viewport_id(),
        };
        match send.try_send(job) {
            Ok(()) => Some(ticket),
            Err(TrySendError::Full(_)) => {
                ctx.request_repaint_after(RETRY);
                None
            }
            Err(TrySendError::Disconnected(_)) => Some(Ticket::failed()),
        }
    }
}

fn submit(editor: &Editor, ctx: &Context, source: Source<'_>) -> Option<Arc<Ticket>> {
    let Ok(request) = Request::capture(&editor.session, source) else {
        return Some(Ticket::failed());
    };
    Worker::for_context(ctx).queue(ctx, request)
}

pub(super) fn idle(editor: &Editor, ui: &Ui) -> bool {
    !editor.backend_contact_active()
        && !editor.command_sync_blocked()
        && !ui.input(|i| i.pointer.any_down())
}

// Keep the shape of the tip intact on both narrow cards and wide displays.
pub(super) fn fit(rect: Rect) -> Rect {
    let height = rect.height().min(rect.width() * 0.25).max(0.);
    Rect::from_center_size(rect.center(), vec2(height * 4., height))
}

// Saved cards live exactly as long as their library token. A new View drops
// the previous generation, including any weakly queued work.
pub(super) fn saved<'a>(
    editor: &Editor,
    ui: &Ui,
    id: u64,
    slot: &'a OnceLock<Arc<Ticket>>,
    idle: bool,
) -> Option<&'a TextureHandle> {
    if idle && slot.get().is_none() {
        let _ = slot.set(submit(editor, ui.ctx(), Source::Preset(id))?);
    }
    slot.get()?.texture(ui.ctx(), idle)
}

struct Entry {
    parameters: Parameters,
    ticket: Arc<Ticket>,
}

// Coverage excludes swatches and document axes. A built-in preset explicitly
// replacing size or texture must not be redrawn on unrelated slider changes.
fn same_coverage(old: &Parameters, new: &Parameters, patch: &serde_json::Value) -> bool {
    macro_rules! same {
        ($($field:ident),+) => { $( (old.$field==new.$field || patch.get(stringify!($field)).is_some()) )&&+ }
    }
    same!(
        radius,
        opacity,
        hardness,
        spacing,
        flow,
        opacity_mode,
        pressure_size,
        pressure_opacity,
        pressure_gamma,
        minimum_radius,
        minimum_opacity,
        stabilizer,
        adaptive_stabilizer,
        tip_shape,
        tip_angle,
        tip_roundness,
        tip_bitmap,
        texture,
        texture_scale,
        texture_depth,
        variation
    ) && (old.pressure_curve == new.pressure_curve
        || patch.get("pressure_curve").is_some()
        || patch.get("pressure_gamma").is_some())
}

fn entry(
    editor: &Editor,
    ctx: &Context,
    tool: Option<&crate::plugins::ToolDefinition>,
    idle: bool,
) -> Option<Arc<Entry>> {
    let (id, source, patch) = match tool {
        Some(t) => (
            Id::new(("brush-preview-tool", &t.id)),
            Source::Tool(&t.id),
            &t.parameters,
        ),
        None => (
            Id::new(("brush-preview-current", &editor.session.selected_tool)),
            Source::Current,
            &serde_json::Value::Null,
        ),
    };
    let previous = ctx.data_mut(|data| data.get_temp::<Arc<Entry>>(id));
    if !idle
        || previous
            .as_ref()
            .is_some_and(|p| same_coverage(&p.parameters, &editor.session.parameters, patch))
    {
        return previous;
    }
    let ticket = submit(editor, ctx, source)?;
    let next = Arc::new(Entry {
        parameters: editor.session.parameters.clone(),
        ticket,
    });
    ctx.data_mut(|data| data.insert_temp(id, next.clone()));
    Some(next)
}

pub(super) fn paint(
    editor: &Editor,
    ui: &Ui,
    tool: Option<&crate::plugins::ToolDefinition>,
    rect: Rect,
    tint: Color32,
    idle: bool,
) -> bool {
    if !ui.is_rect_visible(rect) || !rect.is_positive() {
        return false;
    }
    let Some(slot) = entry(editor, ui.ctx(), tool, idle) else {
        return false;
    };
    let Some(texture) = slot.ticket.texture(ui.ctx(), idle) else {
        return false;
    };
    super::pattern_ui::show(ui.painter(), texture, fit(rect), tint);
    true
}

pub(super) fn current(editor: &Editor, ui: &mut Ui) {
    if editor.area_mode != 0
        || !matches!(editor.tool, Tool::Brush | Tool::Eraser)
        || !crate::plugins::brush_tip::provider(&editor.session)
            .is_ok_and(|p| p.supports_stroke_preview())
    {
        return;
    }
    let a = &editor.settings.ui;
    let colors = theme::Colors::new(a);
    let height = (ui.available_width() * 0.25).min(a.control_height * 2.);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    ui.painter()
        .rect_filled(rect, a.corner_radius, colors.raised);
    if editor.session.parameters.opacity == 0. || editor.session.parameters.flow == 0. {
        let label = if editor.session.parameters.opacity == 0. {
            "Opacity is zero"
        } else {
            "Flow is zero"
        };
        ui.painter().with_clip_rect(rect).text(
            rect.center(),
            Align2::CENTER_CENTER,
            crate::i18n::text(label),
            FontId::proportional(a.small_font_size),
            colors.muted,
        );
    } else {
        paint(editor, ui, None, rect, colors.accent, idle(editor, ui));
    }
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(Id::new("brush-preview-strip"), rect));
    response.on_hover_text(tr("Current stroke at preview scale. Shows pressure, grain and spacing without changing your canvas."));
}

#[cfg(test)]
#[path = "stroke_cards_tests.rs"]
mod tests;
