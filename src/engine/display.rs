//! Opaque paper for presentation only. Document, export and replay pixels stay straight RGBA.
pub(crate) const PAPER: u32 = 0xfffd_fdfd;

#[inline]
pub(crate) fn checker(src: u32, x: usize, y: usize) -> u32 {
    let a = src >> 24;
    if a == 255 {
        return src;
    }
    let bg = if ((x / 12) ^ (y / 12)) & 1 == 0 {
        PAPER
    } else {
        0xfff3_f5f7
    };
    if a == 0 {
        return bg;
    }
    // Both paper colors are opaque, so source-over has a constant denominator.
    // Keep the same integer rounding as document::over for every channel.
    let channel = |shift: u32| {
        let s = (src >> shift) & 255;
        let d = (bg >> shift) & 255;
        ((s * a + d * (255 - a) + 127) / 255) << shift
    };
    0xff00_0000 | channel(16) | channel(8) | channel(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_checker_matches_straight_alpha_over_at_both_cell_boundaries() {
        for (x, y, paper) in [
            (11, 0, 0xfffd_fdfd),
            (12, 0, 0xfff3_f5f7),
            (23, 12, 0xfffd_fdfd),
            (24, 23, 0xfff3_f5f7),
        ] {
            for a in 0..=255 {
                for c in 0..=255 {
                    let src = (a << 24) | (c << 16) | ((255 - c) << 8) | (c ^ 0x5a);
                    assert_eq!(checker(src, x, y), crate::engine::over(paper, src));
                }
            }
        }
    }
}
