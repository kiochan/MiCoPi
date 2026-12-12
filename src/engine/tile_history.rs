//! Exchange a saved 64px tile and report the changed bounds in canvas coordinates.
//! History holds packed edge tiles. The live surface always uses the document stride.
use super::TILE;

pub(super) fn exchange<T: Eq>(
    surface: &mut [T],
    saved: &mut [T],
    width: usize,
    height: usize,
    tile: usize,
) -> Option<[usize; 4]> {
    let columns = width.div_ceil(TILE);
    let x = tile % columns * TILE;
    let y = tile / columns * TILE;
    let w = TILE.min(width - x);
    debug_assert_eq!(saved.len(), w * TILE.min(height - y));
    let (mut left, mut top, mut right, mut bottom) = (w, TILE, 0, 0);
    for (dy, old) in saved.chunks_exact_mut(w).enumerate() {
        let start = (y + dy) * width + x;
        let row = &mut surface[start..start + w];
        if row == old {
            continue;
        }
        // Once the bounds span the tile, additional changed rows need no
        // per-pixel search. Sparse marks typically touch very few rows.
        if left > 0 {
            if let Some(i) = row[..left]
                .iter()
                .zip(&old[..left])
                .position(|(a, b)| a != b)
            {
                left = i;
            }
        }
        if right < w {
            if let Some(i) = row[right..]
                .iter()
                .zip(&old[right..])
                .rposition(|(a, b)| a != b)
            {
                right += i + 1;
            }
        }
        top = top.min(dy);
        bottom = dy + 1;
        row.swap_with_slice(old);
    }
    (bottom > 0).then_some([x + left, y + top, x + right, y + bottom])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Document;

    #[test]
    fn packed_edge_tile_exchange_is_reversible_and_bounds_all_changed_samples() {
        let mut seed = 0x9413u32;
        for (width, height) in [(1usize, 1usize), (1, 66), (79, 1), (64, 64), (131, 135)] {
            let cols = width.div_ceil(TILE);
            for tile in 0..cols * height.div_ceil(TILE) {
                let (x, y) = (tile % cols * TILE, tile / cols * TILE);
                let w = (width - x).min(TILE);
                let h = (height - y).min(TILE);
                for count in [0, 1, 2, 8, 77, w * h] {
                    let mut before = vec![0u8; width * height];
                    let mut changed = vec![0u8; w * h];
                    let mut rect = [width, height, 0, 0];
                    for j in 0..count {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        let k = if count == w * h {
                            j
                        } else {
                            seed as usize % (w * h)
                        };
                        let (px, py) = (x + k % w, y + k / w);
                        rect = [
                            rect[0].min(px),
                            rect[1].min(py),
                            rect[2].max(px + 1),
                            rect[3].max(py + 1),
                        ];
                        changed[k] = 211;
                        before[py * width + px] = 211;
                    }
                    let mut live = before.clone();
                    let mut old = vec![0; w * h];
                    let expected = (count != 0).then_some(rect);
                    assert_eq!(exchange(&mut live, &mut old, width, height, tile), expected);
                    assert_eq!(old, changed);
                    assert!(live.iter().all(|v| *v == 0));
                    assert_eq!(exchange(&mut live, &mut old, width, height, tile), expected);
                    assert_eq!(before, live);
                    assert!(old.iter().all(|v| *v == 0));
                }
            }
        }
    }

    #[test]
    fn mirrored_undo_and_rollback_preserve_distant_regions_and_untouched_loans() {
        let mut doc = Document::new(193, 129);
        doc.take_display_damage(false);
        doc.begin_plugin_stroke();
        for (x, y) in [(1, 2), (192, 128), (74, 82)] {
            assert!(doc.prepare_plugin_region(x, y, 1, 1));
            if x != 74 {
                doc.layers[0].pixels[y * 193 + x] = 0x80247539;
            }
        }
        doc.finish();
        doc.take_display_damage(false);
        let painted = doc.composite.clone();
        for undo in [true, false] {
            doc.replay_surface.clear();
            doc.replay_tiles.clear();
            if undo {
                doc.undo();
            } else {
                doc.redo();
            }
            assert_eq!(doc.replay_composite_tile_count(), 2);
            assert_eq!(
                doc.take_display_damage(false).regions(),
                &[[1, 2, 2, 3], [192, 128, 193, 129]]
            );
            assert_eq!(
                doc.replay_tiles.iter().copied().collect::<Vec<_>>(),
                [(0, 0), (0, 11)]
            );
            assert_eq!(doc.replay_surface.take_tiles(193), [0, 11]);
            if undo {
                assert!(doc.composite.iter().all(|value| *value == 0));
            } else {
                assert_eq!(doc.composite, painted);
            }
        }
        doc.begin_plugin_stroke();
        assert!(doc.prepare_plugin_region(70, 38, 6, 6));
        doc.layers[0].pixels[40 * 193 + 71] = 0xff778899;
        doc.take_display_damage(false);
        doc.replay_surface.clear();
        doc.rollback_plugin_stroke();
        assert_eq!(
            doc.take_display_damage(false).regions(),
            &[[71, 40, 72, 41]]
        );
        assert_eq!(doc.replay_surface.take_tiles(193), [1]);
        assert_eq!(doc.composite, painted);
    }

    #[test]
    fn full_size_owner_staging_and_grouped_undo_keep_disjoint_changes_sparse() {
        let (w, h) = (258, 133);
        let mut doc = Document::new(w, h);
        doc.try_add_layer().unwrap();
        doc.take_display_damage(false);
        doc.replay_surface.clear();
        doc.begin_history_group().unwrap();
        for (layer, index) in [(0, 2), (1, w * h - 1)] {
            let mut plane = vec![0; w * h];
            plane[index] = 0xff123456;
            assert!(doc.replace_layer_region(layer, 0, 0, w, h, &plane));
        }
        doc.end_history_group().unwrap();
        assert_eq!(
            doc.take_display_damage(false).regions(),
            &[[0, 0, 64, 64], [256, 128, 258, 133]]
        );
        assert_eq!(doc.replay_surface.take_tiles(w), [0, 14]);
        let result = doc.composite.clone();
        for undo in [true, false] {
            if undo {
                doc.undo();
            } else {
                doc.redo();
            }
            let changes = doc.take_display_damage(false);
            let mut regions = changes.regions().to_vec();
            regions.sort_unstable();
            assert_eq!(regions, [[2, 0, 3, 1], [257, 132, 258, 133]]);
            assert_eq!(doc.replay_surface.take_tiles(w), [0, 14]);
            let partial = doc.composite.clone();
            doc.invalidate();
            doc.take_display_damage(false);
            doc.replay_surface.clear();
            assert_eq!(doc.composite, partial);
        }
        assert_eq!(doc.composite, result);
    }
}
