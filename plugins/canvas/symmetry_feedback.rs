//! Nominal document-space symmetry feedback, independent of native pixel work.
use super::*;
impl Editor {
    pub(super) fn paint_symmetry_guides(&self, painter: &Painter, color: Color32) {
        let p = &self.session.parameters;
        if p.symmetry.is_off()
            || self.area_mode != 0
            || !matches!(self.tool, Tool::Brush | Tool::Eraser)
            || self.liquify.is_some()
        {
            return;
        }
        self.paint_document_symmetry_axes(
            painter,
            color,
            (
                p.symmetry.axes(),
                p.symmetry_x * self.session.doc.width as f32,
                p.symmetry_y * self.session.doc.height as f32,
            ),
        );
    }
    pub(in crate::desktop) fn paint_document_symmetry_axes(
        &self,
        painter: &Painter,
        color: Color32,
        axes: (u32, f32, f32),
    ) {
        let width = self.session.doc.width as f32;
        let height = self.session.doc.height as f32;
        let clip = painter.with_clip_rect(painter.clip_rect().intersect(self.image_rect));
        for (bit, a, b) in [
            (1, pos2(axes.1, 0.), pos2(axes.1, height)),
            (2, pos2(0., axes.2), pos2(width, axes.2)),
        ] {
            if axes.0 & bit != 0 {
                let points = [
                    self.document_screen_position(a),
                    self.document_screen_position(b),
                ];
                clip.line_segment(points, Stroke::new(1., color.gamma_multiply(0.55)));
            }
        }
    }
    pub(super) fn symmetry_cursor_centers(&self, p: Pos2) -> ([(Pos2, f32, u32); 4], usize) {
        let parameters = &self.session.parameters;
        let original = self.document_position(p);
        let axes = parameters.symmetry.axes();
        let mut output = [(p, 0., 0); 4];
        let view_axes =
            u32::from(self.session.view.mirror_x) | (u32::from(self.session.view.mirror_y) << 1);
        let mut count = 0;
        let symmetric_tip = parameters.tip_shape == crate::application::TipShape::Round
            && parameters.tip_roundness == 1.
            || parameters.tip_angle.rem_euclid(90.) == 0.
            || parameters.tip_shape == crate::application::TipShape::Square
                && parameters.tip_roundness == 1.
                && parameters.tip_angle.rem_euclid(45.) == 0.;
        for arm in 0u32..4 {
            if arm & !axes != 0 {
                continue;
            }
            let q = pos2(
                if arm & 1 != 0 {
                    2. * parameters.symmetry_x * self.session.doc.width as f32 - original.x
                } else {
                    original.x
                },
                if arm & 2 != 0 {
                    2. * parameters.symmetry_y * self.session.doc.height as f32 - original.y
                } else {
                    original.y
                },
            );
            let native_odd = arm == 1 || arm == 2;
            let angle = if native_odd && !symmetric_tip {
                -parameters.tip_angle
            } else {
                parameters.tip_angle
            };
            let angle = if self.session.view.mirror_x != self.session.view.mirror_y {
                -angle
            } else {
                angle
            };
            let center = self.document_screen_position(q);
            if !output[..count]
                .iter()
                .any(|&(point, rotation, _)| point == center && rotation == angle)
            {
                output[count] = (center, angle, arm ^ view_axes);
                count += 1;
            }
        }
        (output, count)
    }
    pub(super) fn paint_symmetry_cursors(
        &self,
        ctx: &Context,
        painter: &Painter,
        p: Pos2,
        radius: f32,
    ) {
        let parameters = &self.session.parameters;
        let (centers, count) = self.symmetry_cursor_centers(p);
        let bitmap = super::super::brush::tip_outline::Outline::cached(ctx, parameters);
        for (center, angle, axes) in &centers[..count] {
            if let Some(bitmap) = &bitmap {
                bitmap.draw(painter, *center, radius, *axes);
                continue;
            }
            let contour = super::super::brush::tip_geometry::cached(
                ctx,
                if *angle == parameters.tip_angle {
                    "brush-tip-cursor"
                } else {
                    "brush-tip-cursor-reflected"
                },
                parameters.tip_shape,
                parameters.tip_roundness,
                *angle,
                radius,
            );
            contour.outline(
                painter,
                *center,
                radius,
                Stroke::new(2.5, Color32::from_white_alpha(230)),
            );
            contour.outline(
                painter,
                *center,
                radius,
                Stroke::new(1., Color32::from_black_alpha(220)),
            );
        }
    }
}
