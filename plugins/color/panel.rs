//! Feature-owned presentation adapter; document changes use shared actions.
use super::panels::section;
use super::*;

#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct RecentInks {
    colors: [[u8; 3]; 8],
    len: usize,
}

impl RecentInks {
    pub(super) fn remember(&mut self, ink: [u8; 3]) {
        let index = self.colors[..self.len]
            .iter()
            .position(|&old| old == ink)
            .unwrap_or_else(|| {
                self.len = (self.len + 1).min(self.colors.len());
                self.len - 1
            });
        self.colors[..=index].rotate_right(1);
        self.colors[0] = ink;
    }
}

fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !matches!(digits.len(), 3 | 6) || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(digits, 16).ok()?;
    let bits = if digits.len() == 3 { 4 } else { 8 };
    Some([2, 1, 0].map(|i| {
        let component = (rgb >> (i * bits)) as u8;
        if bits == 4 {
            (component & 15) * 17
        } else {
            component
        }
    }))
}

fn swatch(ui: &mut Ui, rgb: [u8; 3], side: f32, selected: bool) -> Response {
    let (r, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    ui.painter()
        .rect_filled(r, 3., Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    if selected || response.hovered() {
        ui.painter().rect_stroke(
            r,
            3.,
            Stroke::new(1.5, ui.visuals().text_color()),
            StrokeKind::Inside,
        );
    }
    response.on_hover_ui(|ui| {
        ui.monospace(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
        ui.weak(tr("Right-click to set the background color."));
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_input_handles_pasted_and_short_colors_without_accepting_partial_edits() {
        assert_eq!(parse_hex(" #a1B2c3 "), Some([161, 178, 195]));
        assert_eq!(parse_hex("abc"), Some([170, 187, 204]));
        assert_eq!(parse_hex("#F08"), Some([255, 0, 136]));
        for invalid in [
            "",
            "#",
            "ab",
            "#abcde",
            "#11223344",
            "+11223",
            "蓝色",
            "#ggg",
        ] {
            assert_eq!(parse_hex(invalid), None);
        }
    }

    #[test]
    fn recent_inks_are_unique_and_bounded_to_eight_slots() {
        let mut recent = RecentInks::default();
        recent.remember([0; 3]);
        recent.remember([0; 3]);
        assert_eq!(recent.len, 1);
        for i in 1..=8 {
            recent.remember([i; 3]);
        }
        recent.remember([3; 3]);
        assert_eq!(recent.len, 8);
        assert_eq!(recent.colors.map(|c| c[0]), [3, 8, 7, 6, 5, 4, 2, 1]);
    }
}

impl Editor {
    // Keep an incomplete hex draft separate from brush.set and the color wheel.
    fn hex_color_field(&mut self, ui: &mut Ui) {
        let id = ui.make_persistent_id("foreground-hex");
        let draft = ui.data_mut(|d| d.get_temp::<([u8; 3], String)>(id));
        let mut text = draft
            .filter(|(ink, _)| *ink == self.ink)
            .map(|(_, text)| text)
            .unwrap_or_else(|| {
                format!("#{:02X}{:02X}{:02X}", self.ink[0], self.ink[1], self.ink[2])
            });
        let cancel = ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.key_pressed(Key::Escape));
        let response = ui.add(
            TextEdit::singleline(&mut text)
                .id(id)
                .font(TextStyle::Monospace)
                .char_limit(32)
                .desired_width(ui.available_width().min(90.)),
        );
        if cancel || response.lost_focus() {
            ui.data_mut(|d| d.remove::<([u8; 3], String)>(id));
            if !cancel {
                if let Some(rgb) = parse_hex(&text) {
                    self.ink = rgb;
                }
            }
        } else if response.has_focus() {
            if parse_hex(&text).is_none() {
                ui.painter().hline(
                    response.rect.x_range(),
                    response.rect.bottom(),
                    Stroke::new(1., ui.visuals().error_fg_color),
                );
            }
            ui.data_mut(|d| d.insert_temp(id, (self.ink, text)));
        }
        response.on_hover_text("#RGB / #RRGGBB");
    }
    fn ink_row(&mut self, ui: &mut Ui, row: &[[u8; 3]], side: f32) {
        ui.horizontal(|ui| {
            for &ink in row {
                let response = swatch(ui, ink, side, ink == self.ink);
                if response.clicked() {
                    self.ink = ink;
                } else if response.secondary_clicked() {
                    self.background_ink = ink;
                }
            }
        });
    }
    pub(super) fn color_ui(&mut self, ui: &mut Ui) {
        let gap = self.settings.ui.section_spacing;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(38., 30.), Sense::hover());
            ui.painter().rect_filled(
                r.translate(vec2(7., 4.)),
                4.,
                Color32::from_rgb(
                    self.background_ink[0],
                    self.background_ink[1],
                    self.background_ink[2],
                ),
            );
            ui.painter().rect_stroke(
                r.translate(vec2(7., 4.)),
                4.,
                Stroke::new(1., ui.visuals().widgets.noninteractive.bg_stroke.color),
                StrokeKind::Inside,
            );
            ui.painter().rect_filled(
                r,
                4.,
                Color32::from_rgb(self.ink[0], self.ink[1], self.ink[2]),
            );
            ui.add_space(8.);
            self.hex_color_field(ui);
        });
        ui.add_space(gap * 0.5);
        self.color_wheel(ui);
        let colors = [
            0x252830u32,
            0xffffff,
            0x929aa8,
            0xefe3cf,
            0xe66b72,
            0xed9b62,
            0xe8ca76,
            0xb1c978,
            0x75b89b,
            0x71bcc5,
            0x7699d4,
            0x9990d3,
            0xc68cc2,
            0x8c5854,
            0x6d7b62,
            0x465e77,
        ]
        .map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        let swatch_gap = self.settings.ui.item_spacing * 0.5;
        let columns =
            (((ui.available_width() + swatch_gap) / (14. + swatch_gap)) as usize).clamp(1, 8);
        let side = ((ui.available_width() + swatch_gap) / columns as f32 - swatch_gap)
            .clamp(1., self.settings.ui.control_height);
        if self.recent_inks.len > 0 {
            section(ui, "Recent Colors", gap);
            let recent = self.recent_inks.colors;
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(swatch_gap);
                for row in recent[..self.recent_inks.len].chunks(columns) {
                    self.ink_row(ui, row, side);
                }
            });
        }
        section(ui, "Swatches", gap);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(swatch_gap);
            for row in colors.chunks(columns) {
                self.ink_row(ui, row, side);
            }
        });
        CollapsingHeader::new(tr("RGB Values"))
            .id_salt("rgb-channels")
            .show(ui, |ui| {
                for (i, name) in ["R", "G", "B"].into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(tr(name));
                        ui.add(Slider::new(&mut self.ink[i], 0..=255));
                    });
                }
            });
    }
    fn color_wheel(&mut self, ui: &mut Ui) {
        use crate::engine::color::{hsv, square, to_hsv, wheel};
        let color = u32::from_be_bytes([0, self.ink[0], self.ink[1], self.ink[2]]);
        let (h, mut saturation, mut value) = to_hsv(color);
        if self.color_last != self.ink && saturation > 0.001 {
            self.color_hue = h;
        }
        let size = ui.available_width().min(160.).max(128.).round() as usize;
        let (slot, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), size as f32), Sense::hover());
        let r = Rect::from_center_size(slot.center(), Vec2::splat(size as f32));
        let response = ui.interact(r, ui.id().with("hsv-wheel"), Sense::click_and_drag());
        let (offset, side) = square(size as i32);
        if let Some(p) = response
            .interact_pointer_pos()
            .filter(|_| response.is_pointer_button_down_on() || response.clicked())
        {
            let d = p - r.center();
            let ring = *self
                .wheel_drag
                .get_or_insert(d.length() > size as f32 * 0.5 - 20.);
            if ring {
                self.color_hue = (d.y.atan2(d.x) / std::f32::consts::TAU).rem_euclid(1.);
            } else {
                saturation = ((p.x - r.left() - offset as f32) / (side - 1) as f32).clamp(0., 1.);
                value = 1. - ((p.y - r.top() - offset as f32) / (side - 1) as f32).clamp(0., 1.);
            }
            let rgb = hsv(self.color_hue, saturation, value);
            self.ink = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
        }
        if !response.is_pointer_button_down_on() {
            self.wheel_drag = None;
        }
        self.color_last = self.ink;
        let bg = theme::Colors::new(&self.settings.ui).panel;
        let background = u32::from_be_bytes([0, bg.r(), bg.g(), bg.b()]);
        let key = (size, (self.color_hue * 65535.) as u32, background);
        if self.wheel_key != Some(key) {
            let mut pixels = vec![];
            wheel(&mut pixels, size, self.color_hue, background);
            let image = ColorImage::new(
                [size, size],
                pixels.into_iter().map(|p| theme::rgb(p)).collect(),
            );
            if let Some(texture) = &mut self.wheel_texture {
                texture.set(image, TextureOptions::LINEAR);
            } else {
                self.wheel_texture = Some(ui.ctx().load_texture(
                    "color-wheel",
                    image,
                    TextureOptions::LINEAR,
                ));
            }
            self.wheel_key = Some(key);
        }
        ui.painter().image(
            self.wheel_texture.as_ref().unwrap().id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        let angle = self.color_hue * std::f32::consts::TAU;
        let hue_point = r.center() + vec2(angle.cos(), angle.sin()) * (size as f32 * 0.5 - 9.);
        let sv_point = r.min
            + vec2(
                offset as f32 + saturation * (side - 1) as f32,
                offset as f32 + (1. - value) * (side - 1) as f32,
            );
        for p in [hue_point, sv_point] {
            ui.painter()
                .circle_stroke(p, 4., Stroke::new(2., Color32::WHITE));
            ui.painter()
                .circle_stroke(p, 5., Stroke::new(1., Color32::BLACK));
        }
    }
}
