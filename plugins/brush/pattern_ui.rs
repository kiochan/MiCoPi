//! Small, cached coverage swatches. Sampling and painting both use the selected DLL.
use super::*;
use crate::application::{Texture, TipBitmap, TipShape};
use crate::configuration::brush_presets::PresetParameters;
use micopi_plugin_api as abi;
use serde_json::json;

#[derive(Clone, PartialEq)]
pub(super) struct Swatch {
    bitmap: TipBitmap,
    shape: TipShape,
    roundness: f32,
    angle: f32,
    hardness: f32,
    texture: Texture,
    scale: u32,
    depth: f32,
}

impl Swatch {
    fn current(editor: &Editor) -> Self {
        let p = &editor.session.parameters;
        Self {
            bitmap: p.tip_bitmap.clone(),
            shape: p.tip_shape,
            roundness: p.tip_roundness,
            angle: p.tip_angle,
            hardness: editor.hardness,
            texture: p.texture,
            scale: p.texture_scale,
            depth: p.texture_depth,
        }
    }
    pub(super) fn preset(p: &PresetParameters) -> Self {
        Self {
            bitmap: p.tip_bitmap.clone(),
            shape: p.tip_shape,
            roundness: p.tip_roundness,
            angle: p.tip_angle,
            hardness: p.hardness,
            texture: p.texture,
            scale: p.texture_scale,
            depth: p.texture_depth,
        }
    }
    fn request(&self) -> abi::TipPreview {
        abi::TipPreview {
            tip_bitmap: self.bitmap.as_abi(),
            tip_shape: self.shape.as_abi(),
            roundness: self.roundness,
            angle: self.angle,
            hardness: self.hardness,
            texture: self.texture.as_abi(),
            texture_scale: self.scale,
            texture_depth: self.depth,
            reserved: 0,
        }
    }
    pub(super) fn render(
        &self,
        ctx: &Context,
        provider: &crate::plugins::native::NativePlugin,
    ) -> Option<TextureHandle> {
        let tile = provider.tip_preview(&self.request())?;
        let pixels = tile.into_iter().map(Color32::from_white_alpha).collect();
        let image = ColorImage::new([abi::TIP_PREVIEW_SIDE; 2], pixels);
        Some(ctx.load_texture("brush-tip-coverage", image, TextureOptions::LINEAR))
    }
    fn cached(
        &self,
        ctx: &Context,
        provider: &crate::plugins::native::NativePlugin,
    ) -> Option<TextureHandle> {
        let id = Id::new("brush-tip-coverage");
        let provider_id = provider as *const _ as usize;
        if let Some((key, owner, handle)) =
            ctx.data_mut(|d| d.get_temp::<(Self, usize, Option<TextureHandle>)>(id))
        {
            if &key == self && owner == provider_id {
                return handle;
            }
        }
        let handle = self.render(ctx, provider);
        ctx.data_mut(|data| data.insert_temp(id, (self.clone(), provider_id, handle.clone())));
        handle
    }
}

pub(super) fn show(painter: &Painter, texture: &TextureHandle, rect: Rect, tint: Color32) {
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        tint,
    );
}

fn texture_choice(ui: &mut Ui, current: &mut Texture, width: f32) -> Response {
    ComboBox::from_id_salt("brush-grain")
        .width(width)
        .truncate()
        .selected_text(tr(current.title()))
        .show_ui(ui, |ui| {
            for option in Texture::ALL {
                let response = ui.selectable_value(current, option, tr(option.title()));
                #[cfg(test)]
                ui.data_mut(|d| {
                    d.insert_temp(
                        Id::new(("brush-grain", option.title())),
                        (response.rect, response.enabled()),
                    )
                });
                let _ = response;
            }
        })
        .response
}

fn sample_menu(ui: &mut Ui, sources: bool, selected: bool) -> Option<&'static str> {
    ui.add(
        Label::new(
            tr("An active selection frames the sample. The original drawing stays untouched.")
                .weak(),
        )
        .wrap(),
    );
    ui.separator();
    for (source, title, hint) in [
        (
            "alpha",
            "Layer Alpha",
            "Use the opacity of marks on a transparent layer.",
        ),
        (
            "ink",
            "Dark Ink",
            "Turn dark lines on a light background into a tip.",
        ),
        (
            "selection",
            "Selection Shape",
            "Use the selection itself, including soft edges.",
        ),
    ] {
        let available = sources && (source != "selection" || selected);
        let button = ui
            .add_enabled(available, Button::new(tr(title)))
            .on_hover_text(tr(hint));
        #[cfg(test)]
        ui.data_mut(|d| {
            d.insert_temp(
                Id::new(("brush-sample", source)),
                (button.rect, button.enabled()),
            )
        });
        if button.clicked() {
            ui.close();
            return Some(source);
        }
    }
    None
}

impl Editor {
    pub(super) fn brush_pattern_ui(&mut self, ui: &mut Ui) {
        let a = &self.settings.ui;
        let colors = theme::Colors::new(a);
        let side = (a.control_height * 2. + a.item_spacing).min(ui.available_width() * 0.38);
        let fill = if ui.is_enabled() {
            colors.accent
        } else {
            colors.muted
        };
        let swatch = Swatch::current(self);
        let provider = if matches!(self.tool, Tool::Brush | Tool::Eraser) {
            crate::plugins::brush_tip::provider(&self.session).ok()
        } else {
            None
        };
        let enabled = !self.backend_contact_active();
        let pattern = provider.is_some_and(|p| p.supports_pattern());
        let sources = provider.is_some_and(|p| p.supports_tip_sources());
        let texture = provider
            .filter(|_| sources)
            .and_then(|p| swatch.cached(ui.ctx(), p));
        let rounding = a.corner_radius;
        let gap = a.item_spacing;
        let mut choice = swatch.texture;
        let mut capture = None;
        let mut clear = false;
        ui.horizontal(|ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            ui.painter().rect_filled(rect, rounding, colors.raised);
            if let Some(ref handle) = texture {
                show(ui.painter(), handle, rect, fill);
                #[cfg(test)]
                ui.data_mut(|d| d.insert_temp(Id::new("brush-tip-swatch-id"), handle.id()));
            } else {
                let radius = side * 0.30;
                super::tip_geometry::cached(
                    ui.ctx(),
                    "brush-tip-swatch",
                    swatch.shape,
                    swatch.roundness,
                    swatch.angle,
                    radius,
                )
                .filled(
                    &ui.painter().with_clip_rect(rect),
                    rect.center(),
                    radius,
                    fill,
                );
            }
            response.on_hover_text(tr("Single dab at full pressure, before opacity and flow."));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = gap;
                let width = ui.available_width().max(1.);
                ui.set_max_width(width);
                let combo = ui
                    .add_enabled_ui(enabled && pattern, |ui| {
                        texture_choice(ui, &mut choice, width)
                    })
                    .inner;
                #[cfg(test)]
                ui.data_mut(|d| {
                    d.insert_temp(Id::new("brush-grain"), (combo.rect, combo.enabled()))
                });
                combo.on_hover_text(tr("Brush Texture"));
                let sampled = !swatch.bitmap.is_empty();
                let menu = ui
                    .add_enabled_ui(enabled && (sources || sampled), |ui| {
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                        ui.menu_button(tr("Sample tip"), |ui| {
                            ui.set_max_width(a.font_size * 17.);
                            ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                            capture = sample_menu(
                                ui,
                                sources,
                                self.session.doc.selection().current.is_some(),
                            );
                            if sampled {
                                ui.separator();
                                let button = ui.button(tr("Clear Sampled Tip"));
                                #[cfg(test)]
                                ui.data_mut(|d| {
                                    d.insert_temp(
                                        Id::new(("brush-sample", "clear")),
                                        (button.rect, button.enabled()),
                                    )
                                });
                                if button.clicked() {
                                    clear = true;
                                    ui.close();
                                }
                            }
                        })
                        .response
                    })
                    .inner;
                #[cfg(test)]
                ui.data_mut(|d| {
                    d.insert_temp(Id::new("brush-sample"), (menu.rect, menu.enabled()))
                });
                menu.on_hover_text(tr("Create a brush tip from the active layer or selection."));
            });
        });
        if let Some(source) = capture {
            self.core("brush.tip.capture", json!({"source":source}));
        } else if clear {
            self.core("brush.tip.clear", json!({}));
        }
        let mut scale = swatch.scale as f32;
        let mut depth = swatch.depth;
        if !choice.is_none() {
            ui.add_enabled_ui(enabled && pattern, |ui| {
                parameter(ui, "Grain Scale", &mut scale, 1. ..=8., "×", false, false);
                parameter(ui, "Grain Depth", &mut depth, 0. ..=1., "%", true, false);
            });
        }
        let scale = scale.round() as u32;
        if choice != swatch.texture || scale != swatch.scale || depth != swatch.depth {
            let (scale, depth) = if choice.is_none() {
                (1, 1.)
            } else {
                (scale, depth)
            };
            self.core(
                "brush.set",
                json!({"texture":choice,"texture_scale":scale,"texture_depth":depth}),
            );
        }
    }
}
