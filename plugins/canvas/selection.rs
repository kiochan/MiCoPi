//! Cached document-space selection feedback. Never change coverage or exported pixels.
use super::*;
use crate::{application::SelectionDisplay, engine::selection::Mask};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};

#[cfg(test)]
#[path = "selection_preview_tests.rs"]
mod tests;

const MAX_SIDE: usize = 1024;
const INLINE_PIXELS: usize = 256 * 256;

#[derive(Clone)]
struct Source {
    mask: Mask,
    display: SelectionDisplay,
}

impl Source {
    fn matches(&self, mask: &Mask, mode: SelectionDisplay) -> bool {
        // Both views own immutable Arcs. Do not compare 16 million samples
        // while waiting for a replacement outline.
        self.display == mode && std::ptr::eq(self.mask.coverage(), mask.coverage())
    }
}

struct Ready {
    source: Source,
    image: ColorImage,
    empty: bool,
}

struct Job {
    source: Source,
    ctx: Context,
    viewport: ViewportId,
}

struct Worker {
    input: SyncSender<Job>,
    output: Receiver<Ready>,
    busy: bool,
}

impl Worker {
    fn start() -> Option<Self> {
        let (input, jobs) = mpsc::sync_channel::<Job>(1);
        let (results, output) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("selection-preview".into())
            .spawn(move || {
                while let Ok(job) = jobs.recv() {
                    let ready = render(job.source);
                    if results.send(ready).is_err() {
                        break;
                    }
                    job.ctx.request_repaint_of(job.viewport);
                }
            })
            .ok()?;
        Some(Self {
            input,
            output,
            busy: false,
        })
    }
}

#[derive(Default)]
pub(super) struct Cache {
    worker: Option<Worker>,
    shown: Option<(Source, TextureHandle, bool)>,
}

impl Cache {
    pub(super) fn texture(&self) -> Option<&TextureHandle> {
        self.shown.as_ref().map(|(_, texture, _)| texture)
    }

    pub(super) fn empty(&self) -> bool {
        self.shown.as_ref().is_some_and(|(_, _, empty)| *empty)
    }

    fn upload(&mut self, ctx: &Context, ready: Ready) {
        let texture = ctx.load_texture("selection-preview", ready.image, TextureOptions::NEAREST);
        self.shown = Some((ready.source, texture, ready.empty));
    }

    fn refresh(&mut self, ctx: &Context, mask: Option<&Mask>, mode: SelectionDisplay) {
        if let Some(worker) = self.worker.as_mut().filter(|w| w.busy) {
            match worker.output.try_recv() {
                Ok(ready) => {
                    worker.busy = false;
                    if mask.is_some_and(|mask| ready.source.matches(mask, mode)) {
                        self.upload(ctx, ready);
                        return;
                    }
                }
                Err(TryRecvError::Disconnected) => self.worker = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        let Some(mask) = mask.filter(|_| mode != SelectionDisplay::Hidden) else {
            self.shown = None;
            return;
        };
        if self
            .shown
            .as_ref()
            .is_some_and(|(source, _, _)| source.matches(mask, mode))
        {
            return;
        }
        // Never paint stale coverage on a new selection, transformed preview
        // or replacement document, even while the worker is finishing.
        self.shown = None;
        if mask.coverage().len() > INLINE_PIXELS {
            if self.worker.is_none() {
                self.worker = Worker::start();
            }
            if let Some(worker) = &mut self.worker {
                if worker.busy {
                    // The latest requested mask lives on the editor. Submit it
                    // only after the previous job exits, without a backlog.
                    ctx.request_repaint_after(Duration::from_millis(32));
                    return;
                }
                let job = Job {
                    source: Source {
                        mask: mask.clone(),
                        display: mode,
                    },
                    ctx: ctx.clone(),
                    viewport: ctx.viewport_id(),
                };
                if worker.input.try_send(job).is_ok() {
                    worker.busy = true;
                    return;
                }
                self.worker = None;
            }
        }
        self.upload(
            ctx,
            render(Source {
                mask: mask.clone(),
                display: mode,
            }),
        );
    }
}

impl Editor {
    pub(super) fn selection_badge(
        &self,
        ui: &mut Ui,
        colors: &theme::Colors,
    ) -> Option<&'static str> {
        use SelectionDisplay::*;
        let mode = self.session.selection_display();
        let empty = self.selection_cache.empty();
        let label = match mode {
            Hidden => "Edges hidden",
            _ if empty => "Empty selection",
            Overlay => "Mask preview",
            Outline => "Selection",
        };
        let color = if empty || mode != Outline {
            colors.blush
        } else {
            colors.accent
        };
        let response = ui
            .add(
                Button::new(tr(RichText::new(localize(label)).small().color(color)))
                    .truncate()
                    .fill(color.gamma_multiply(0.13)),
            )
            .on_hover_ui(|ui| {
                ui.label(tr(if empty {
                    "This selection blocks all painting. Deselect to paint anywhere."
                } else if mode == Hidden {
                    "Painting is still clipped. Click to show the outline."
                } else {
                    "Red marks protected pixels. Click to switch between the preview and outline."
                }));
                for (id, label) in [
                    (
                        "plugin.view.selection_overlay",
                        "Toggle Selection Mask Preview",
                    ),
                    (
                        "plugin.view.selection_edges",
                        "Show or Hide Selection Edges",
                    ),
                    ("selection.deselect", "Deselect"),
                ] {
                    let keys = &self.settings.keys;
                    if let Some(index) = keys.commands().position(|c| c.id == id) {
                        ui.horizontal(|ui| {
                            ui.label(tr(label));
                            theme::keycaps(ui, &keys.label(index));
                        });
                    }
                }
            });
        let mut command = response.clicked().then_some(if mode == Hidden {
            "view.selection_edges"
        } else {
            "view.selection_overlay"
        });
        response.context_menu(|ui| {
            for (id, label) in [
                ("view.selection_overlay", "Toggle Selection Mask Preview"),
                ("view.selection_edges", "Show or Hide Selection Edges"),
                ("selection.deselect", "Deselect"),
            ] {
                if ui.button(tr(label)).clicked() {
                    command = Some(id);
                    ui.close();
                }
            }
        });
        command
    }

    pub(super) fn refresh_selection(&mut self, ctx: &Context) {
        let mask = self.transform_mask().cloned();
        self.selection_cache
            .refresh(ctx, mask.as_ref(), self.session.selection_display());
    }
}

fn render(source: Source) -> Ready {
    let (dw, dh) = source.mask.dimensions();
    let ratio = (MAX_SIDE as f32 / dw.max(dh) as f32).min(1.);
    let (w, h) = (
        (dw as f32 * ratio).round().max(1.) as usize,
        (dh as f32 * ratio).round().max(1.) as usize,
    );
    let coverage = source.mask.coverage();
    let overlay = source.display == SelectionDisplay::Overlay;
    let mut peak = 0u8;
    let mut samples = Vec::with_capacity(w * h);
    if (w, h) == (dw, dh) {
        for &a in coverage {
            peak = peak.max(a);
            samples.push([a, a]);
        }
    } else {
        // Every source pixel contributes. A range retains narrow lines and
        // holes at a reduced scale. The overlay uses average coverage.
        let columns: Vec<_> = (0..=w).map(|x| x * dw / w).collect();
        for y in 0..h {
            let (top, bottom) = (y * dh / h, (y + 1) * dh / h);
            for column in columns.windows(2) {
                let (left, right) = (column[0], column[1]);
                let (mut lo, mut hi, mut sum) = (255u8, 0u8, 0usize);
                for row in top..bottom {
                    for &a in &coverage[row * dw + left..row * dw + right] {
                        lo = lo.min(a);
                        hi = hi.max(a);
                        sum += a as usize;
                    }
                }
                peak = peak.max(hi);
                let n = (bottom - top) * (right - left);
                samples.push(if overlay {
                    [((sum + n / 2) / n) as u8, hi]
                } else {
                    [lo, hi]
                });
            }
        }
    }
    let pixels = if overlay {
        let tint: [Color32; 256] = std::array::from_fn(|i| {
            Color32::from_rgba_unmultiplied(244, 49, 85, ((255 - i) * 142 / 255) as u8)
        });
        samples.iter().map(|a| tint[a[0] as usize]).collect()
    } else {
        // Normal masks retain their 50% contour. A wholly translucent
        // stroke still has a visible outline at half its peak coverage.
        let edge = if peak >= 128 {
            128
        } else {
            peak.div_ceil(2).max(1)
        };
        let mut pixels = vec![Color32::TRANSPARENT; w * h];
        for (i, &[lo, hi]) in samples.iter().enumerate() {
            if hi < edge {
                continue;
            }
            let (x, y) = (i % w, i / w);
            if lo < edge
                || x == 0
                || y == 0
                || x + 1 == w
                || y + 1 == h
                || samples[i - 1][1] < edge
                || samples[i + 1][1] < edge
                || samples[i - w][1] < edge
                || samples[i + w][1] < edge
            {
                pixels[i] = if (x / 4 + y / 4) % 2 == 0 {
                    Color32::WHITE
                } else {
                    Color32::BLACK
                };
            }
        }
        pixels
    };
    Ready {
        source,
        image: ColorImage::new([w, h], pixels),
        empty: peak == 0,
    }
}
