//! A little pen stroke for preview cards. The only writable storage lent to
//! painting is this call's scratch image. No live instance or undo tiles.
use crate::{configure, State};
use micopi_plugin_api as abi;
use std::ffi::c_void;

const W: usize = abi::STROKE_PREVIEW_WIDTH;
const H: usize = abi::STROKE_PREVIEW_HEIGHT;
const TILE: usize = 64;
const STEPS: u32 = 48;
const _: () = assert!(H <= TILE);

struct Swatch {
    pixels: Vec<u32>,
    // All three intersected tiles share the same uniform, immutable origin.
    origin: &'static [u32; TILE * TILE],
}
static PAPER: [u32; TILE * TILE] = [0; TILE * TILE];
static INK: [u32; TILE * TILE] = [0xff000000; TILE * TILE];

impl Swatch {
    fn view(&mut self, r: &abi::Region) -> Option<abi::Pixels> {
        let (x, y, w, h) = (
            r.x as usize,
            r.y as usize,
            r.width as usize,
            r.height as usize,
        );
        if w == 0 || h == 0 || x.checked_add(w)? > W || y.checked_add(h)? > H {
            return None;
        }
        Some(abi::Pixels {
            data: self.pixels[y * W + x..].as_mut_ptr(),
            len: (h - 1) * W + w,
            width: r.width,
            height: r.height,
            stride: W as u32,
            origin_x: r.x,
            origin_y: r.y,
        })
    }

    fn host(&mut self) -> abi::ToolHostStroke {
        abi::ToolHostStroke {
            base: abi::ToolHostA8 {
                base: abi::ToolHost {
                    abi_version: abi::TOOL_ABI_VERSION,
                    struct_size: std::mem::size_of::<abi::ToolHostStroke>() as u32,
                    context: (self as *mut Self).cast(),
                    pixels,
                    pick: reject,
                },
                a8: None,
            },
            features: abi::TOOL_HOST_ORIGIN_RGBA,
            tile_side: TILE as u32,
            pixels_origin: Some(with_origin),
            a8_origin: None,
        }
    }
}

unsafe extern "C" fn reject(_: *mut c_void, _: f32, _: f32, _: *mut u32) -> i32 {
    abi::ERROR
}

unsafe extern "C" fn pixels(
    context: *mut c_void,
    region: abi::Region,
    transform: Option<abi::Transform>,
    user: *mut c_void,
) -> i32 {
    let Some(transform) = transform else {
        return abi::ERROR;
    };
    let Some(mut out) = (*context.cast::<Swatch>()).view(&region) else {
        return abi::ERROR;
    };
    transform(user, &mut out)
}

unsafe extern "C" fn with_origin(
    context: *mut c_void,
    region: abi::Region,
    transform: Option<abi::OriginTransform>,
    user: *mut c_void,
) -> i32 {
    let Some(transform) = transform else {
        return abi::ERROR;
    };
    let swatch = &mut *context.cast::<Swatch>();
    if swatch.view(&region).is_none() {
        return abi::ERROR;
    }
    let mut x = region.x as usize;
    let end = x + region.width as usize;
    while x < end {
        let next = end.min((x / TILE + 1) * TILE);
        let width = (next - x) as u32;
        let part = abi::Region {
            x: x as u32,
            y: region.y,
            width,
            height: region.height,
        };
        let Some(mut out) = swatch.view(&part) else {
            return abi::ERROR;
        };
        let origin = abi::OriginPixels {
            data: swatch.origin.as_ptr(),
            len: width as usize * region.height as usize,
            width,
            height: region.height,
            stride: width,
            origin_x: part.x,
            origin_y: part.y,
        };
        if transform(user, &origin, &mut out) != abi::OK {
            return abi::ERROR;
        }
        x = next;
    }
    abi::OK
}

// One repeatable gesture. A polynomial S avoids platform-dependent trig in
// the input samples. Nonzero endpoints also show size and opacity floors.
fn sample(i: u32) -> abi::ToolSample {
    let t = i as f32 / STEPS as f32;
    let weight = 4. * t * (1. - t);
    let x = 14. + (W as f32 - 28.) * t;
    let y = H as f32 * 0.5 + 19. * weight * (1. - 2. * t);
    let phase = match i {
        0 => abi::DOWN,
        STEPS => abi::UP,
        _ => abi::MOVE,
    };
    abi::ToolSample {
        phase,
        flags: abi::PEN,
        x,
        y,
        pressure: 0.04 + 0.96 * weight,
        time: 8 * i,
        view_x: x,
        view_y: y,
        width: W as u32,
        height: H as u32,
        zoom: 1.,
    }
}

pub(super) unsafe extern "C" fn render(
    handler: u32,
    parameters: *const abi::ToolParameters,
    options: *const abi::ToolOptions,
    output: *mut u8,
    len: usize,
) -> i32 {
    if !matches!(handler, 1 | 2)
        || parameters.is_null()
        || options.is_null()
        || output.is_null()
        || len != W * H
        || (output as usize).checked_add(len).is_none()
    {
        return abi::ERROR;
    }
    let p = parameters.read_unaligned();
    if !(0.5..=12.).contains(&p.radius)
        || !(0. ..=1.).contains(&p.opacity)
        || !(0. ..=1.).contains(&p.hardness)
        || !(0. ..=1.).contains(&p.stabilizer)
        || !(0. ..=1.).contains(&p.minimum_radius)
        || !(0.25..=4.).contains(&p.pressure_gamma)
        || p.flags & !(abi::PRESSURE_SIZE | abi::PRESSURE_OPACITY) != 0
        || p.color > 0xffffff
    {
        return abi::ERROR;
    }
    let header = options.cast::<abi::Header>().read_unaligned();
    if header.struct_size >= std::mem::size_of::<abi::ToolOptionsExt>() as u32 {
        let flags = options.cast::<abi::ToolOptionsExt>().read_unaligned().flags;
        if flags
            & (abi::TOOL_OPTION_SELECTION
                | abi::TOOL_OPTION_ALPHA_LOCK
                | abi::TOOL_OPTION_A8_TARGET
                | abi::TOOL_OPTION_SYMMETRY)
            != 0
        {
            return abi::ERROR;
        }
    }
    let mut state = State::default();
    if configure((&mut state as *mut State).cast(), options) != abi::OK {
        return abi::ERROR;
    }
    let erase = handler == 2;
    let origin = if erase { &INK } else { &PAPER };
    let mut swatch = Swatch {
        pixels: vec![origin[0]; W * H],
        origin,
    };
    let host = swatch.host();
    for i in 0..=STEPS {
        let mut out = abi::ToolOutput::default();
        if state.input(
            handler,
            sample(i),
            (i == 0).then_some(p),
            &host.base.base,
            &mut out,
        ) != abi::OK
        {
            return abi::ERROR;
        }
    }
    // A failed option or contact never partially publishes into the caller.
    for (dst, pixel) in std::slice::from_raw_parts_mut(output, len)
        .iter_mut()
        .zip(swatch.pixels)
    {
        let alpha = (pixel >> 24) as u8;
        *dst = if erase { 255 - alpha } else { alpha };
    }
    abi::OK
}

#[cfg(test)]
#[path = "stroke_preview_tests.rs"]
mod tests;
