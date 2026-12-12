//! Read-only hover feedback. The canvas has already refreshed the composite.
//! Sample seven document pixels across regardless of zoom or viewport DPI.
use super::*;

const SIDE: usize = 7;

fn placement(bounds: Rect, at: Pos2, size: Vec2, gap: f32) -> Option<Rect> {
    if size.x > bounds.width() || size.y > bounds.height() {
        return None;
    }
    let desired = at - vec2(size.x * 0.5, size.y + gap);
    let clamped = desired.max(bounds.min).min(bounds.max - size);
    [
        pos2(at.x + gap, clamped.y),
        pos2(at.x - gap - size.x, clamped.y),
        pos2(clamped.x, at.y - gap - size.y),
        pos2(clamped.x, at.y + gap),
    ]
    .into_iter()
    .map(|min| Rect::from_min_size(min, size))
    .find(|rect| bounds.contains_rect(*rect))
}

fn empty_swatch(painter: &Painter, rect: Rect) {
    let size = vec2(rect.width() / 5., rect.height() / 2.);
    let mut mesh = Mesh::default();
    for row in 0..2 {
        for col in 0..5 {
            mesh.add_colored_rect(
                Rect::from_min_size(
                    rect.min + vec2(size.x * col as f32, size.y * row as f32),
                    size,
                ),
                Color32::from_gray(if (row + col) % 2 == 0 { 215 } else { 167 }),
            );
        }
    }
    painter.add(Shape::mesh(mesh));
}

impl Editor {
    pub(super) fn paint_eyedropper_preview(&self, painter: &Painter, pos: Pos2, c: &theme::Colors) {
        let doc = &self.session.doc;
        let q = self.document_position(pos);
        if doc.render_error.is_some()
            || doc.needs_display_update()
            || !q.is_finite()
            || q.x < 0.
            || q.y < 0.
            || q.x >= doc.width as f32
            || q.y >= doc.height as f32
        {
            return;
        }
        let (x, y) = (q.x as usize, q.y as usize);
        let sample = doc.composite[y * doc.width + x];
        let transparent = sample >> 24 == 0;
        let a = &self.settings.ui;
        let pad = (a.panel_padding * 0.7).round().max(3.);
        let gap = a.item_spacing * 0.75;
        let label = if transparent {
            localize("Transparent").to_string()
        } else {
            format!("#{:06X}", sample & 0x00ff_ffff)
        };
        let text = painter.layout_no_wrap(label, FontId::proportional(a.small_font_size), c.text);
        let cell = ((a.control_height * 3.).max(text.size().x) / SIDE as f32).ceil();
        let width = cell * SIDE as f32;
        let swatch = (a.control_height * 0.68).round();
        let compact = vec2(width + pad * 2., pad * 2. + swatch + gap + text.size().y);
        let full = compact + vec2(0., width + gap);
        let bounds = painter.clip_rect().shrink(gap);
        let offset = a.control_height * 0.82;
        let large = placement(bounds, pos, full, offset);
        let Some(card) = large.or_else(|| placement(bounds, pos, compact, offset)) else {
            return;
        };
        let panel = Color32::from_rgb(c.raised.r(), c.raised.g(), c.raised.b());
        painter.rect(
            card,
            a.corner_radius,
            panel,
            Stroke::new(1., c.border),
            StrokeKind::Inside,
        );
        let mut origin = card.min + Vec2::splat(pad);
        if large.is_some() {
            let square = Rect::from_min_size(origin, Vec2::splat(width));
            painter.rect_filled(square, 0, c.stage);
            let mut mesh = Mesh::default();
            mesh.vertices.reserve(SIDE * SIDE * 4);
            mesh.indices.reserve(SIDE * SIDE * 6);
            let source = |center: usize, index: usize, mirrored: bool| {
                let offset = index as isize - (SIDE / 2) as isize;
                center.checked_add_signed(if mirrored { -offset } else { offset })
            };
            for row in 0..SIDE {
                let Some(sy) =
                    source(y, row, self.session.view.mirror_y).filter(|v| *v < doc.height)
                else {
                    continue;
                };
                for col in 0..SIDE {
                    let Some(sx) =
                        source(x, col, self.session.view.mirror_x).filter(|v| *v < doc.width)
                    else {
                        continue;
                    };
                    let pixel = doc.composite[sy * doc.width + sx];
                    let display = crate::engine::display::checker(pixel, sx, sy);
                    let min = origin + vec2(col as f32, row as f32) * cell;
                    mesh.add_colored_rect(
                        Rect::from_min_size(min, Vec2::splat(cell)),
                        theme::rgb(display),
                    );
                }
            }
            painter.add(Shape::mesh(mesh));
            let center = Rect::from_center_size(square.center(), Vec2::splat(cell));
            painter.rect_stroke(
                center.expand(1.),
                0,
                Stroke::new(1., Color32::BLACK),
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                center,
                0,
                Stroke::new(1., Color32::WHITE),
                StrokeKind::Inside,
            );
            origin.y += width + gap;
        }
        let band = Rect::from_min_size(origin, vec2(width, swatch));
        let current = Rect::from_min_max(band.min, pos2(band.center().x, band.max.y));
        let candidate = Rect::from_min_max(pos2(band.center().x, band.min.y), band.max);
        let [red, green, blue] = self.ink;
        painter.rect_filled(current, 0, Color32::from_rgb(red, green, blue));
        if transparent {
            empty_swatch(painter, candidate);
        } else {
            // The picker keeps straight RGB even when the artwork has partial alpha.
            painter.rect_filled(candidate, 0, theme::rgb(sample));
        }
        painter.rect_stroke(band, 0, Stroke::new(1., c.border), StrokeKind::Inside);
        painter.galley(
            pos2(band.center().x - text.size().x * 0.5, band.bottom() + gap),
            text,
            c.text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_fit_near_all_edges_without_covering_the_sample() {
        let bounds = Rect::from_min_size(pos2(40., 70.), vec2(330., 275.));
        for x in [40., 71., 205., 350., 370.] {
            for y in [70., 201., 344.] {
                let pos = pos2(x, y);
                let r = placement(bounds, pos, vec2(105., 148.), 20.).unwrap();
                assert!(bounds.contains_rect(r));
                assert!(!r.expand(18.).contains(pos));
            }
        }
        let narrow = Rect::from_min_size(Pos2::ZERO, vec2(118., 170.));
        let at = narrow.center();
        assert!(placement(narrow, at, vec2(105., 148.), 20.).is_none());
        assert!(placement(narrow, at, vec2(105., 46.), 20.).is_some());
        assert!(placement(narrow, at, vec2(130., 46.), 20.).is_none());
    }
}
