use super::*;
use SelectionDisplay::*;

fn image(w: usize, h: usize, coverage: Vec<u8>, display: SelectionDisplay) -> Ready {
    render(Source {
        mask: Mask::new(w, h, coverage).unwrap(),
        display,
    })
}

#[test]
fn dim_marks_get_a_contour_without_changing_normal_half_coverage() {
    for peak in [1, 32, 89, 127, 128, 255] {
        let mut bytes = vec![0; 5 * 3];
        bytes[7] = peak;
        let output = image(5, 3, bytes.clone(), Outline);
        assert!(!output.empty);
        assert_eq!(output.source.mask.coverage(), bytes);
        let marked: Vec<_> = output
            .image
            .pixels
            .iter()
            .enumerate()
            .filter(|(_, color)| **color != Color32::TRANSPARENT)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(marked, [7]);
    }
    let pixels = image(5, 1, vec![0, 126, 127, 128, 200], Outline)
        .image
        .pixels;
    assert!(pixels[..3].iter().all(|p| *p == Color32::TRANSPARENT));
    assert!(pixels[3..].iter().all(|p| *p != Color32::TRANSPARENT));
    let blank = image(5, 3, vec![0; 15], Outline);
    assert!(blank.empty);
    assert!(blank
        .image
        .pixels
        .iter()
        .all(|p| *p == Color32::TRANSPARENT));
}

#[test]
fn reducing_a_mask_keeps_single_pixel_ink_and_holes_and_averages_protection() {
    let (w, h) = (2048, 12);
    for bg in [0u8, 255] {
        let mut bytes = vec![bg; w * h];
        bytes[5 * w + 1001] = 255 - bg;
        let outline = image(w, h, bytes.clone(), Outline);
        assert_eq!(outline.image.size, [1024, 6]);
        assert_ne!(outline.image.pixels[2 * 1024 + 500], Color32::TRANSPARENT);
        assert_eq!(outline.image.pixels[2 * 1024 + 502], Color32::TRANSPARENT);
        let overlay = image(w, h, bytes, Overlay);
        let alpha = overlay.image.pixels[2 * 1024 + 500].a();
        assert_eq!(alpha, if bg == 0 { 106 } else { 35 });
    }
    let ramp = image(3, 1, vec![0, 128, 255], Overlay);
    assert_eq!(
        ramp.image.pixels.iter().map(|p| p.a()).collect::<Vec<_>>(),
        [142, 70, 0]
    );
    let mut last = vec![0; 3073];
    last[3072] = 37;
    let thin = image(3073, 1, last, Outline);
    assert_eq!(thin.image.size, [1024, 1]);
    assert_ne!(thin.image.pixels[1023], Color32::TRANSPARENT);
}

#[test]
fn selection_cache_reuses_one_texture_and_never_resurrects_a_stale_request() {
    let mut cache = Cache::default();
    let ctx = Context::default();
    let old = Mask::new(514, 129, vec![171; 514 * 129]).unwrap();
    let current = Mask::new(257, 257, vec![88; 257 * 257]).unwrap();
    cache.refresh(&ctx, Some(&old), Outline);
    cache.refresh(&ctx, Some(&current), Hidden);
    assert!(cache.texture().is_none());
    let start = Instant::now();
    loop {
        cache.refresh(&ctx, Some(&current), Overlay);
        if let Some(texture) = cache.texture() {
            assert_eq!(texture.size(), [257, 257]);
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(2));
    }
    let id = cache.texture().unwrap().id();
    for _ in 0..10 {
        cache.refresh(&ctx, Some(&current.clone()), Overlay);
    }
    assert_eq!(cache.texture().unwrap().id(), id);
    cache.refresh(&ctx, Some(&old), Outline);
    cache.refresh(&ctx, None, Outline);
    assert!(cache.texture().is_none());
    let small = Mask::new(3, 1, vec![0; 3]).unwrap();
    cache.refresh(&ctx, Some(&small), Outline);
    assert!(cache.empty());
    assert_eq!(cache.texture().unwrap().size(), [3, 1]);
    while cache.worker.as_ref().is_some_and(|worker| worker.busy) {
        cache.refresh(&ctx, Some(&small), Outline);
        assert_eq!(cache.texture().unwrap().size(), [3, 1]);
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(2));
    }
}
