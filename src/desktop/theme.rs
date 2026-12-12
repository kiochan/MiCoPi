use super::{localize, settings::Appearance, tr};
use eframe::egui::{self, *};

#[cfg(test)]
mod glyph_tests {
    use super::*;
    #[test]
    fn empty_docking_tabs_emit_no_visible_capsules_under_custom_headers() {
        struct EmptyTabs;
        impl egui_dock::TabViewer for EmptyTabs {
            type Tab = u8;
            fn title(&mut self, _: &mut u8) -> WidgetText {
                "".into()
            }
            fn id(&mut self, tab: &mut u8) -> Id {
                Id::new(("passive-tab", *tab))
            }
            fn ui(&mut self, _: &mut Ui, _: &mut u8) {}
        }
        for name in ["graphite", "light", "warm"] {
            for glass in [false, true] {
                let ctx = Context::default();
                let mut a = Appearance::default();
                a.theme = name.into();
                apply(&ctx, &a);
                let key = backdrop_key(&ctx);
                ctx.data_mut(|d| d.insert_temp(key, glass));
                let style = crate::desktop::native_windows::dock_style(&ctx, &a);
                let mut dock = egui_dock::DockState::new(vec![0u8, 1]);
                let output = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 250.))),
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default().frame(Frame::new()).show(ctx, |ui| {
                            egui_dock::DockArea::new(&mut dock)
                                .style(style.clone())
                                .show_close_buttons(false)
                                .show_leaf_close_all_buttons(false)
                                .show_leaf_collapse_buttons(false)
                                .show_inside(ui, &mut EmptyTabs);
                        });
                    },
                );
                // Inspect the real library paint output, not just our style
                // fields. Empty labels still allocate narrow tab rectangles.
                fn check(shape: &Shape, height: f32) {
                    match shape {
                        Shape::Vec(items) => items.iter().for_each(|s| check(s, height)),
                        Shape::Rect(r) if r.rect.max.y <= height + 2. && r.rect.width() < 120. => {
                            assert_eq!(r.fill.a(), 0, "passive tab fill leaked");
                            assert!(
                                r.stroke.width == 0. || r.stroke.color.a() == 0,
                                "passive tab outline leaked"
                            );
                        }
                        _ => {}
                    }
                }
                for shape in output.shapes {
                    check(&shape.shape, a.tab_height);
                }
            }
        }
    }
    #[test]
    fn unsupported_backdrop_is_opaque_and_material_never_tints_artwork_or_text() {
        let ctx = Context::default();
        let mut a = Appearance::default();
        for theme in ["graphite", "light", "warm"] {
            a.theme = theme.into();
            let opaque = Colors::new(&a);
            // Missing HWND/capability must not leave an unblurred transparent UI.
            sync_backdrop(&ctx, &a, None);
            assert_eq!(Colors::for_context(&ctx, &a).panel, opaque.panel);
            let key = backdrop_key(&ctx);
            ctx.data_mut(|d| d.insert_temp(key, true));
            let glass = Colors::for_context(&ctx, &a);
            assert!(glass.panel.a() < 255 && glass.background.a() < 255);
            assert!(glass.stage.a() < glass.panel.a());
            assert_eq!(glass.text, opaque.text);
            assert_eq!(glass.raised, opaque.raised);
            assert_eq!(glass.border.a(), 255);
            assert_eq!(glass.title_fill(), glass.header);
            let dock = crate::desktop::native_windows::dock_style(&ctx, &a);
            assert_eq!(dock.tab_bar.bg_fill, Color32::TRANSPARENT);
            assert_eq!(dock.tab.active.bg_fill, Color32::TRANSPARENT);
            assert_eq!(dock.tab.tab_body.bg_fill, glass.panel);
            a.window_blur = false;
            let disabled = Colors::for_context(&ctx, &a);
            assert_eq!(disabled.background, opaque.background);
            assert_eq!(disabled.panel, opaque.panel);
            assert_eq!(disabled.stage, opaque.stage);
            assert_eq!(disabled.title_fill(), opaque.background);
            assert_eq!(
                crate::desktop::native_windows::dock_style(&ctx, &a)
                    .tab_bar
                    .bg_fill,
                opaque.header
            );
            a.window_blur = true;
        }
    }
    #[test]
    fn embedded_material_subset_covers_theme_and_layer_controls() {
        let ctx = Context::default();
        let mut definitions = FontDefinitions::default();
        definitions.font_data.insert(
            "Material".into(),
            FontData::from_static(include_bytes!(
                "../../assets/material-symbols/MiCoPiSymbols.ttf"
            ))
            .into(),
        );
        definitions
            .families
            .insert(FontFamily::Name("Material".into()), vec!["Material".into()]);
        ctx.set_fonts(definitions);
        let _ = ctx.run(RawInput::default(), |ctx| {
            ctx.fonts_mut(|fonts| {
                let font = FontId::new(18., FontFamily::Name("Material".into()));
                for source in [
                    include_str!("theme.rs"),
                    include_str!("../../plugins/layers/panel.rs"),
                    include_str!("../../plugins/layers/groups.rs"),
                    include_str!("../../plugins/compositing/groups_view.rs"),
                ] {
                    for tail in source.split("\\u{").skip(1) {
                        let Some((hex, _)) = tail.split_once('}') else {
                            continue;
                        };
                        let Ok(code) = u32::from_str_radix(hex, 16) else {
                            continue;
                        };
                        if (0xe000..=0xf8ff).contains(&code) {
                            let glyph = char::from_u32(code).unwrap();
                            assert!(
                                fonts.has_glyph(&font, glyph),
                                "Material subset is missing U+{code:04X}"
                            );
                            assert!(
                                fonts.glyph_width(&font, glyph) > 0.,
                                "Material glyph U+{code:04X} has no width"
                            );
                        }
                    }
                }
            });
        });
    }
}

#[derive(Clone, Copy)]
pub struct Colors {
    pub background: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// Accent tuned for text and thin strokes on panel surfaces.
    pub accent_text: Color32,
    /// Second identity hue (warm peach) used sparingly next to the accent.
    pub blush: Color32,
    /// Backdrop behind the artwork, slightly recessed from the workspace.
    pub stage: Color32,
    pub shadow: Color32,
    /// Group-row band, set apart from the panel body below it.
    pub header: Color32,
    pub dark: bool,
}
pub fn rgb(value: u32) -> Color32 {
    Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}
impl Colors {
    /// Only native-backed workspace surfaces are translucent. Artwork, widgets
    /// and popups retain their opaque color/contrast contracts.
    pub fn for_context(ctx: &Context, a: &Appearance) -> Self {
        let mut colors = Self::new(a);
        let key = backdrop_key(ctx);
        if a.window_blur && ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) {
            let tint = |c: Color32, opacity: f32| {
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (opacity * 255.).round() as u8)
            };
            colors.background = tint(colors.background, a.surface_opacity * 0.12);
            colors.panel = tint(colors.panel, a.surface_opacity);
            colors.header = tint(colors.header, a.surface_opacity * 0.85);
            colors.stage = tint(colors.stage, a.surface_opacity * 0.65);
            colors.border = colors
                .border
                .lerp_to_gamma(Color32::WHITE, if colors.dark { 0.2 } else { 0.1 });
        }
        colors
    }
    pub fn title_fill(&self) -> Color32 {
        if self.background.a() < 255 {
            self.header
        } else {
            self.background
        }
    }
    pub fn new(a: &Appearance) -> Self {
        let dark = a.theme == "graphite";
        let (background, panel, raised, border, text, muted, stage, blush) = match a.theme.as_str()
        {
            "light" => (
                0xe8e4ee, 0xfcfbfe, 0xf1eef6, 0xe2dcea, 0x2e2738, 0x7b7088, 0xdedae6, 0xf0a98f,
            ),
            "warm" => (
                0xebe3da, 0xfdf9f4, 0xf5eee6, 0xe8ddd0, 0x43362f, 0x8a776b, 0xe1d7cb, 0xe59a7e,
            ),
            _ => (
                0x18171d, 0x24222b, 0x2f2c37, 0x3a3644, 0xf1edf6, 0xa198ae, 0x131217, 0xf2b49c,
            ),
        };
        let accent =
            rgb(u32::from_str_radix(a.accent.trim_start_matches('#'), 16).unwrap_or(0xb8a2e4));
        Self {
            background: rgb(background),
            panel: rgb(panel),
            raised: rgb(raised),
            border: rgb(border),
            text: rgb(text),
            muted: rgb(muted),
            accent,
            accent_text: if dark {
                accent.lerp_to_gamma(rgb(text), 0.15)
            } else {
                accent.lerp_to_gamma(rgb(text), 0.42)
            },
            blush: rgb(blush),
            stage: rgb(stage),
            shadow: if dark {
                Color32::from_black_alpha(110)
            } else {
                Color32::from_rgba_unmultiplied(60, 40, 80, 30)
            },
            header: if dark {
                rgb(panel).lerp_to_gamma(rgb(background), 0.45)
            } else {
                rgb(panel).lerp_to_gamma(rgb(raised), 0.8)
            },
            dark,
        }
    }
    /// A soft tint of the accent over the panel surface.
    pub fn tint(&self, amount: f32) -> Color32 {
        self.panel.lerp_to_gamma(self.accent, amount)
    }
}
fn backdrop_key(ctx: &Context) -> Id {
    Id::new(("native-backdrop", ctx.viewport_id()))
}
pub fn sync_backdrop(ctx: &Context, a: &Appearance, native: Option<&super::Native>) -> bool {
    let active = native.is_some_and(|n| n.backdrop(a.window_blur, a.theme == "graphite"));
    let key = backdrop_key(ctx);
    let status = native.and_then(|n| n.material_status());
    let status_key = key.with("observed-status");
    ctx.data_mut(|d| {
        let changed =
            d.get_temp::<Option<crate::platform::windows::desktop_bridge::MaterialStatus>>(
                status_key,
            ) != Some(status);
        if changed {
            d.insert_temp(status_key, status);
        }
        d.insert_temp(key, active);
        changed
    })
}
pub fn apply(ctx: &Context, a: &Appearance) {
    // Style is stored per egui theme. Pin the configured appearance before
    // installing it so a later OS-theme event cannot select an unstyled variant.
    ctx.set_theme(if a.theme == "graphite" {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    let c = Colors::new(a);
    let mut style = Style {
        visuals: if a.theme == "graphite" {
            Visuals::dark()
        } else {
            Visuals::light()
        },
        ..Style::default()
    };
    style.spacing.item_spacing = vec2(a.item_spacing, a.item_spacing);
    style.spacing.button_padding = vec2(
        a.panel_padding * 0.75,
        (a.control_height - a.font_size - 2.).max(0.) * 0.5,
    );
    style.spacing.interact_size = vec2(a.control_height, a.control_height);
    style.spacing.slider_width = 112.;
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    style.spacing.scroll.bar_width = (a.item_spacing * 0.75).clamp(3., 8.);
    style.spacing.slider_rail_height = 3.;
    style.spacing.combo_width = 120.;
    style.spacing.menu_margin = Margin::same(a.panel_padding as i8);
    style.spacing.window_margin = Margin::same(a.panel_padding as i8);
    style.spacing.icon_width = a.icon_size.min(22.);
    style.visuals.override_text_color = Some(c.text);
    style.visuals.weak_text_color = Some(c.muted);
    style.visuals.handle_shape = egui::style::HandleShape::Circle;
    style.visuals.slider_trailing_fill = true;
    style.visuals.panel_fill = c.panel;
    style.visuals.window_fill = c.panel;
    style.visuals.window_stroke = Stroke::new(1., c.border);
    let radius = CornerRadius::same(a.corner_radius as u8);
    let large = CornerRadius::same((a.corner_radius * 1.5) as u8);
    style.visuals.window_corner_radius = large;
    style.visuals.menu_corner_radius = large;
    style.visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 32,
        spread: 0,
        color: c.shadow,
    };
    style.visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: c.shadow,
    };
    style.visuals.extreme_bg_color = if c.dark { c.background } else { c.raised };
    style.visuals.text_edit_bg_color = Some(style.visuals.extreme_bg_color);
    style.visuals.faint_bg_color = c.raised;
    style.visuals.selection.bg_fill = c.tint(if c.dark { 0.3 } else { 0.24 });
    style.visuals.selection.stroke = Stroke::new(1., c.accent_text);
    style.visuals.hyperlink_color = c.accent_text;
    for v in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        v.corner_radius = radius;
        v.bg_stroke = Stroke::NONE;
        v.bg_fill = c.raised;
        v.weak_bg_fill = c.raised;
        v.fg_stroke = Stroke::new(1., c.text);
        v.expansion = 0.;
    }
    // Slider rails and checkbox wells read as quiet grooves; handles carry the accent.
    style.visuals.widgets.inactive.bg_fill = c.border;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.2, c.text);
    style.visuals.widgets.hovered.bg_fill = c.border.lerp_to_gamma(c.accent, 0.25);
    style.visuals.widgets.hovered.weak_bg_fill = c.raised.lerp_to_gamma(c.border, 0.6);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.4, c.text);
    style.visuals.widgets.active.bg_fill = c.tint(0.34);
    style.visuals.widgets.active.weak_bg_fill = c.tint(0.26);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.6, c.text);
    style.visuals.widgets.open.weak_bg_fill = c.tint(0.18);
    style.visuals.widgets.noninteractive.bg_fill = c.background;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., c.border);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1., c.muted);
    style.visuals.widgets.noninteractive.corner_radius = radius;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(a.font_size));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(a.font_size));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(a.small_font_size));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(a.font_size + 3.));
    style.animation_time = 0.12;
    ctx.set_style(style);
}

/// Quiet chrome actions share the configured hit size, with a subtle hover surface.
pub fn chrome_button(ui: &mut Ui, rect: Rect) -> Response {
    let response = ui.put(rect, Button::new("").frame(false));
    if response.hovered() || response.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            rect,
            ui.visuals().widgets.inactive.corner_radius,
            ui.visuals().widgets.hovered.bg_fill,
        );
    }
    response
}
pub fn fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let paths: &[&str] = match crate::i18n::current() {
        crate::i18n::Language::Japanese => &[
            "C:/Windows/Fonts/YuGothM.ttc",
            "C:/Windows/Fonts/meiryo.ttc",
            "C:/Windows/Fonts/msyh.ttc",
        ],
        crate::i18n::Language::Korean => &[
            "C:/Windows/Fonts/malgun.ttf",
            "C:/Windows/Fonts/gulim.ttc",
            "C:/Windows/Fonts/msyh.ttc",
        ],
        _ => &[
            "C:/Windows/Fonts/msyh.ttc",
            "C:/Windows/Fonts/msyh.ttf",
            "C:/Windows/Fonts/simhei.ttf",
        ],
    };
    for path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("Chinese".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push("Chinese".into());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("Chinese".into());
            break;
        }
    }
    // Segoe UI gives Latin text a calmer, native rhythm; CJK falls through to the
    // localized face above. A semibold face carries titles and the active tab.
    let latin = |name: &str| std::fs::read(format!("C:/Windows/Fonts/{name}")).ok();
    let proportional = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut strong = proportional.clone();
    if let Some(bytes) = latin("segoeui.ttf") {
        fonts
            .font_data
            .insert("Latin".into(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "Latin".into());
        strong.insert(0, "Latin".into());
    }
    if let Some(bytes) = latin("seguisb.ttf") {
        fonts
            .font_data
            .insert("LatinStrong".into(), FontData::from_owned(bytes).into());
        strong.insert(0, "LatinStrong".into());
    }
    fonts
        .families
        .insert(FontFamily::Name(STRONG.into()), strong);
    fonts.font_data.insert(
        "Material".into(),
        FontData::from_static(include_bytes!(
            "../../assets/material-symbols/MiCoPiSymbols.ttf"
        ))
        .into(),
    );
    fonts
        .families
        .insert(FontFamily::Name("Material".into()), vec!["Material".into()]);
    ctx.set_fonts(fonts);
}
const STRONG: &str = "Strong";
/// One radius for every panel card, its group row and the canvas stage.
pub fn card_radius(a: &Appearance) -> u8 {
    (a.corner_radius + 2.).clamp(0., 255.) as u8
}
/// Semibold text for titles; falls back to the body face before fonts are installed.
pub fn strong(ctx: &Context, size: f32) -> FontId {
    let family = FontFamily::Name(STRONG.into());
    if ctx.fonts(|f| f.families().contains(&family)) {
        FontId::new(size, family)
    } else {
        FontId::proportional(size)
    }
}
/// A rounded rectangle filled with a diagonal two-color gradient.
pub fn gradient_rect(painter: &Painter, rect: Rect, radius: f32, from: Color32, to: Color32) {
    let radius = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.);
    let mut points = vec![];
    for (corner, start) in [
        (pos2(rect.right() - radius, rect.bottom() - radius), 0.),
        (pos2(rect.left() + radius, rect.bottom() - radius), 90.),
        (pos2(rect.left() + radius, rect.top() + radius), 180.),
        (pos2(rect.right() - radius, rect.top() + radius), 270.),
    ] {
        for step in 0..=6 {
            let angle = (start + step as f32 * 15f32).to_radians();
            points.push(corner + vec2(angle.cos(), angle.sin()) * radius);
        }
    }
    let span = (rect.width() + rect.height()).max(1.);
    let color = |p: Pos2| {
        let t = ((p.x - rect.left()) + (p.y - rect.top())) / span;
        from.lerp_to_gamma(to, t.clamp(0., 1.))
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), color(rect.center()));
    for p in &points {
        mesh.colored_vertex(*p, color(*p));
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}
pub fn icon(code: char, size: f32) -> RichText {
    RichText::new(localize(code.to_string()))
        .font(FontId::new(size, FontFamily::Name("Material".into())))
}
pub fn action_icon(id: u32) -> char {
    match id {
        1 => '\u{e89c}',
        2 => '\u{eaf3}',
        3 => '\u{e161}',
        7 => '\u{eb60}',
        4 => '\u{f090}',
        5 => '\u{e166}',
        6 | 10166 | 10168 | 10171 => '\u{e15a}',
        10167 | 10172 => '\u{e166}',
        10169 | 10170 | 10173 | 10174 | 10184 | 10185 | 10186 => '\u{e3c2}',
        10 => '\u{e3ae}',
        11 => '\u{e6d0}',
        12 => '\u{e3b8}',
        13 => '\u{e764}',
        14 | 85 => '\u{e8ff}',
        86 => '\u{e900}',
        40 => '\u{ea10}',
        42 => '\u{e145}',
        43 => '\u{e14a}',
        93 => '\u{e312}',
        95 => '\u{ef7a}',
        10110 => '\u{e40a}',
        61 => '\u{e53b}',
        _ => '\u{e429}',
    }
}
pub fn keycaps(ui: &mut Ui, label: &str) {
    use crate::ui::keymap::{Chord, ALT, CTRL, SHIFT, WHEEL};
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for (i, alias) in label
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .enumerate()
        {
            if i > 0 {
                ui.weak(tr("/"));
            }
            let Ok(chord) = Chord::parse(alias) else {
                ui.small(tr(alias));
                continue;
            };
            let mut parts: Vec<RichText> = vec![];
            if chord.mods & CTRL != 0 {
                parts.push(RichText::new(localize("Ctrl")).small());
            }
            if chord.mods & ALT != 0 {
                parts.push(RichText::new(localize("Alt")).small());
            }
            if chord.mods & SHIFT != 0 {
                parts.push(icon('\u{e5f2}', 14.));
            }
            let sym = match chord.key {
                13 => Some('\u{e31b}'),
                9 => Some('\u{e31c}'),
                32 => Some('\u{e256}'),
                8 => Some('\u{e14a}'),
                37 => Some('\u{e5c4}'),
                38 => Some('\u{e5d8}'),
                39 => Some('\u{e5c8}'),
                40 => Some('\u{e5db}'),
                WHEEL => Some('\u{e323}'),
                _ => None,
            };
            if let Some(sym) = sym {
                parts.push(icon(sym, 14.));
            } else if chord.key == 192 {
                parts.push(RichText::new("`").small());
            } else if chord.key != 0 {
                parts.push(
                    RichText::new(localize(
                        Chord {
                            key: chord.key,
                            mods: 0,
                        }
                        .text(),
                    ))
                    .small(),
                );
            }
            for (index, part) in parts.into_iter().enumerate() {
                if index > 0 {
                    ui.weak(tr("+"));
                }
                Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                    .corner_radius(3)
                    .inner_margin(Margin::symmetric(5, 2))
                    .show(ui, |ui| {
                        ui.label(tr(part));
                    });
            }
        }
    });
}
