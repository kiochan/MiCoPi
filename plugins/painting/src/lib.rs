//! All point filtering, pressure dynamics, dab spacing and brush rasterization live
//! in this DLL. The host supplies only scoped pixels, history and color sampling.
mod a8_affine;
mod a8_sampler;
mod affine;
mod geometry;
mod input;
mod liquify;
mod liquify_field;
mod movement;
mod pattern;
mod projective;
mod raster;
mod resample;
mod selection;
mod stroke;
mod stroke_preview;
mod symmetry;
mod tip;
mod tip_sources;
mod trim;
mod variation;
use input::{Dynamics, Sample, Stabilizer};
use micopi_plugin_api as abi;
use raster::Raster;
use std::ffi::c_void;
#[derive(Clone, Copy)]
pub struct Brush {
    pub radius: f32,
    pub opacity: f32,
    pub hardness: f32,
    pub color: u32,
    pub erase: bool,
}
struct State {
    selection: abi::Coverage,
    alpha_locked: bool,
    a8_target: bool,
    filter: Stabilizer,
    contact: Option<Contact>,
    spacing: f32,
    minimum_opacity: f32,
    flow: f32,
    stroke_opacity: bool,
    stroke_cache: stroke::Coverage,
    tip: tip::Tip,
    symmetry: symmetry::Symmetry,
    pattern: pattern::Pattern,
    variation: Option<variation::Variation>,
    pressure_curve: Option<abi::PressureResponse>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            selection: Default::default(),
            alpha_locked: false,
            a8_target: false,
            filter: Default::default(),
            contact: None,
            spacing: 0.11,
            minimum_opacity: 0.,
            flow: 1.,
            stroke_opacity: false,
            stroke_cache: Default::default(),
            tip: Default::default(),
            symmetry: Default::default(),
            pattern: Default::default(),
            variation: None,
            pressure_curve: None,
        }
    }
}
struct Contact {
    handler: u32,
    parameters: abi::ToolParameters,
    pen: bool,
    erase: bool,
    last: abi::ToolSample,
    raster: Raster,
    minimum_opacity: f32,
    pressure_curve: Option<abi::PressureResponse>,
}
impl Contact {
    fn brush(&self, pressure: f32) -> Brush {
        let p = self.parameters;
        let brush = Brush {
            radius: p.radius,
            opacity: p.opacity,
            hardness: p.hardness,
            color: p.color,
            erase: self.erase,
        };
        if self.pen {
            Dynamics {
                size: p.flags & abi::PRESSURE_SIZE != 0,
                opacity: p.flags & abi::PRESSURE_OPACITY != 0,
                gamma: p.pressure_gamma,
                minimum: p.minimum_radius,
                minimum_opacity: self.minimum_opacity,
            }
            .apply_response(brush, pressure, self.pressure_curve.as_ref())
        } else {
            brush
        }
    }
    fn flush_tip(&mut self, filter: &mut Stabilizer, host: &abi::ToolHost) {
        if let Some(sample) = filter.finish() {
            self.raster
                .line(host, sample.x, sample.y, self.brush(sample.pressure));
        }
    }

    fn paint_sample(&mut self, filter: &mut Stabilizer, host: &abi::ToolHost, p: abi::ToolSample) {
        // Drivers commonly clear pressure on Up. An in-contact zero Move,
        // however, ends the ink trail without splitting history or Flow.
        let pressure = if p.phase == abi::UP && p.pressure == 0. {
            self.last.pressure
        } else {
            p.pressure
        };
        if self.pen && pressure == 0. {
            self.flush_tip(filter, host);
            return;
        }
        if self.pen && filter.adaptive() && self.last.phase == abi::DOWN && self.last.pressure == 0.
        {
            // A hover-like Down must not leave a ramp from the empty origin.
            filter.reset(Sample {
                x: p.x,
                y: p.y,
                pressure,
                time: p.time,
            });
            self.raster.begin(host, p.x, p.y, self.brush(pressure));
            return;
        }
        let sample = filter.push(
            Sample {
                x: p.x,
                y: p.y,
                pressure,
                time: p.time,
            },
            self.parameters.stabilizer,
        );
        let brush = self.brush(sample.pressure);
        if self.pen && self.last.phase == abi::MOVE && self.last.pressure == 0. {
            // Restart at the new location without interpolating across air.
            self.raster.begin(host, sample.x, sample.y, brush);
        } else {
            self.raster.line(host, sample.x, sample.y, brush);
        }
    }
}
impl State {
    fn input(
        &mut self,
        handler: u32,
        p: abi::ToolSample,
        parameters: Option<abi::ToolParameters>,
        host: &abi::ToolHost,
        out: &mut abi::ToolOutput,
    ) -> i32 {
        match p.phase {
            abi::DOWN => {
                if self.contact.is_some() || !(1..=5).contains(&handler) {
                    return abi::ERROR;
                }
                if (handler == 1 || handler == 2)
                    && !self.selection.data.is_null()
                    && (p.width, p.height) != (self.selection.width, self.selection.height)
                {
                    return abi::ERROR;
                }
                let Some(parameters) = parameters else {
                    return abi::ERROR;
                };
                if handler == 3 {
                    let mut color = parameters.color;
                    let status = unsafe { (host.pick)(host.context, p.x, p.y, &mut color) };
                    if status == abi::OK {
                        out.flags = abi::COLOR_CHANGED;
                        out.color = color;
                    }
                    return status;
                }
                if handler == 5 {
                    let zoom = (p.zoom
                        * if p.flags & abi::ERASER != 0 {
                            1. / 1.25
                        } else {
                            1.25
                        })
                    .clamp(0.02, 32.);
                    *out = abi::ToolOutput {
                        flags: abi::VIEW_CHANGED,
                        zoom,
                        pan_dx: (p.width as f32 / 2. - p.x) * (zoom - p.zoom),
                        pan_dy: (p.height as f32 / 2. - p.y) * (zoom - p.zoom),
                        ..Default::default()
                    };
                    return abi::OK;
                }
                let capped = (handler == 1 || handler == 2) && self.stroke_opacity;
                if capped
                    && (!stroke::supported(host, self.a8_target)
                        || self.stroke_cache.begin(p.width, p.height).is_err())
                {
                    return abi::ERROR;
                }
                let mut contact = Contact {
                    handler,
                    parameters,
                    pen: p.flags & abi::PEN != 0,
                    erase: handler == 2 || p.flags & abi::ERASER != 0,
                    last: p,
                    minimum_opacity: self.minimum_opacity,
                    pressure_curve: self.pressure_curve,
                    raster: Raster {
                        selection: self.selection,
                        alpha_locked: self.alpha_locked,
                        a8_value: self.a8_target.then(|| {
                            let color = parameters.color;
                            ((54 * ((color >> 16) & 255)
                                + 183 * ((color >> 8) & 255)
                                + 19 * (color & 255)
                                + 128)
                                >> 8) as u8
                        }),
                        spacing: self.spacing,
                        flow: self.flow,
                        tip: self.tip,
                        symmetry: self.symmetry.resolve(p.width, p.height),
                        pattern: self.pattern.clone(),
                        variation: self.variation,
                        stroke: if capped {
                            Some(std::mem::take(&mut self.stroke_cache))
                        } else {
                            None
                        },
                        width: p.width,
                        height: p.height,
                        ..Default::default()
                    },
                };
                if handler != 4 {
                    let sample = self.filter.reset(Sample {
                        x: p.x,
                        y: p.y,
                        pressure: p.pressure,
                        time: p.time,
                    });
                    contact
                        .raster
                        .begin(host, sample.x, sample.y, contact.brush(sample.pressure));
                } else {
                    out.flags |= abi::VIEW_CHANGED;
                    out.zoom = p.zoom;
                }
                self.contact = Some(contact);
            }
            abi::MOVE | abi::UP => {
                if let Some(contact) = &mut self.contact {
                    if contact.handler != handler {
                        return abi::ERROR;
                    }
                    if handler == 4 {
                        out.flags = abi::VIEW_CHANGED;
                        out.zoom = p.zoom;
                        out.pan_dx = p.view_x - contact.last.view_x;
                        out.pan_dy = p.view_y - contact.last.view_y;
                    } else {
                        contact.paint_sample(&mut self.filter, host, p);
                    }
                    contact.last = p;
                }
                if p.phase == abi::UP {
                    let status = self.finish(host);
                    if status != abi::OK {
                        return status;
                    }
                }
            }
            abi::CANCEL => {
                let status = self.finish(host);
                if status != abi::OK {
                    return status;
                }
            }
            _ => return abi::ERROR,
        }
        if let Some(contact) = &self.contact {
            if contact.raster.failed {
                return abi::ERROR;
            }
            out.flags |= if contact.handler == 4 {
                abi::PANNING
            } else {
                abi::DRAWING
            };
        }
        abi::OK
    }
    fn finish(&mut self, host: &abi::ToolHost) -> i32 {
        let mut status = abi::OK;
        if let Some(mut contact) = self.contact.take() {
            if contact.handler != 4 {
                contact.flush_tip(&mut self.filter, host);
            }
            if contact.raster.failed {
                status = abi::ERROR;
            }
            if let Some(mut coverage) = contact.raster.stroke.take() {
                coverage.release();
                self.stroke_cache = coverage;
            }
        }
        self.filter.cancel();
        status
    }
}
unsafe extern "C" fn create() -> *mut c_void {
    Box::into_raw(Box::new(State::default())).cast()
}
unsafe extern "C" fn destroy(state: *mut c_void) {
    if !state.is_null() {
        drop(Box::from_raw(state.cast::<State>()));
    }
}
unsafe extern "C" fn pointer(
    state: *mut c_void,
    handler: u32,
    sample: *const abi::ToolSample,
    parameters: *const abi::ToolParameters,
    host: *const abi::ToolHost,
    out: *mut abi::ToolOutput,
) -> i32 {
    if state.is_null() || sample.is_null() || host.is_null() || out.is_null() {
        return abi::ERROR;
    }
    let host = &*host;
    if host.abi_version != abi::TOOL_ABI_VERSION
        || host.struct_size < std::mem::size_of::<abi::ToolHost>() as u32
    {
        return abi::ERROR;
    }
    let state = &mut *state.cast::<State>();
    *out = abi::ToolOutput::default();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if state.a8_target && (handler == 1 || handler == 2) && raster::a8_loan(host).is_none() {
            return abi::ERROR;
        }
        state.input(
            handler,
            *sample,
            parameters.as_ref().copied(),
            host,
            &mut *out,
        )
    }));
    match result {
        Ok(abi::OK) => abi::OK,
        _ => {
            state.contact = None;
            state.filter.cancel();
            abi::ERROR
        }
    }
}
unsafe extern "C" fn describe() -> abi::Bytes {
    abi::Bytes::borrowed(b"{\"id\":\"painting\"}")
}
static PLUGIN: abi::PluginApi = abi::PluginApi {
    abi_version: abi::ABI_VERSION,
    struct_size: std::mem::size_of::<abi::PluginApi>() as u32,
    describe: Some(describe),
    create: None,
    destroy: None,
    invoke: None,
};
static TOOLS: abi::ToolApi = abi::ToolApi {
    abi_version: abi::TOOL_ABI_VERSION,
    struct_size: std::mem::size_of::<abi::ToolApi>() as u32,
    create: Some(create),
    destroy: Some(destroy),
    pointer: Some(pointer),
};
#[no_mangle]
pub extern "C" fn micopi_plugin_v1() -> *const abi::PluginApi {
    &PLUGIN
}
#[no_mangle]
pub extern "C" fn micopi_tools_v1() -> *const abi::ToolApi {
    &TOOLS
}

unsafe extern "C" fn configure(state: *mut c_void, options: *const abi::ToolOptions) -> i32 {
    if state.is_null() || options.is_null() {
        return abi::ERROR;
    }
    let header = std::ptr::read_unaligned(options.cast::<abi::Header>());
    if header.abi_version != 1
        || header.struct_size < std::mem::size_of::<abi::ToolOptions>() as u32
    {
        return abi::ERROR;
    }
    let flags = if header.struct_size >= std::mem::size_of::<abi::ToolOptionsExt>() as u32 {
        std::ptr::read_unaligned(options.cast::<abi::ToolOptionsExt>()).flags
    } else {
        0
    };
    if (header.struct_size > std::mem::size_of::<abi::ToolOptions>() as u32
        && header.struct_size < std::mem::size_of::<abi::ToolOptionsExt>() as u32)
        || flags
            & !(abi::TOOL_OPTION_ALPHA_LOCK
                | abi::TOOL_OPTION_SELECTION
                | abi::TOOL_OPTION_A8_TARGET
                | abi::TOOL_OPTION_STROKE_OPACITY
                | abi::TOOL_OPTION_TIP_GEOMETRY
                | abi::TOOL_OPTION_SYMMETRY
                | abi::TOOL_OPTION_PATTERN
                | abi::TOOL_OPTION_DYNAMICS
                | abi::TOOL_OPTION_PRESSURE_CURVE)
            != 0
        || flags & (abi::TOOL_OPTION_ALPHA_LOCK | abi::TOOL_OPTION_A8_TARGET)
            == (abi::TOOL_OPTION_ALPHA_LOCK | abi::TOOL_OPTION_A8_TARGET)
    {
        return abi::ERROR;
    }
    let complete_symmetry =
        header.struct_size >= std::mem::size_of::<abi::ToolOptionsSymmetry>() as u32;
    if (flags & abi::TOOL_OPTION_SYMMETRY != 0 && !complete_symmetry)
        || (header.struct_size > std::mem::size_of::<abi::ToolOptionsTip>() as u32
            && !complete_symmetry)
    {
        return abi::ERROR;
    }
    let symmetry = if complete_symmetry {
        let extended = std::ptr::read_unaligned(options.cast::<abi::ToolOptionsSymmetry>());
        let Some(value) =
            symmetry::Symmetry::new(extended.axes, extended.anchor_x, extended.anchor_y)
        else {
            return abi::ERROR;
        };
        if extended.reserved != 0
            || (flags & abi::TOOL_OPTION_SYMMETRY == 0 && value != symmetry::Symmetry::default())
        {
            return abi::ERROR;
        }
        value
    } else {
        symmetry::Symmetry::default()
    };
    let complete_stroke =
        header.struct_size >= std::mem::size_of::<abi::ToolOptionsStroke>() as u32;
    let complete_tip = header.struct_size >= std::mem::size_of::<abi::ToolOptionsTip>() as u32;
    if (flags & abi::TOOL_OPTION_TIP_GEOMETRY != 0 && !complete_tip)
        || (header.struct_size > std::mem::size_of::<abi::ToolOptionsStroke>() as u32
            && !complete_tip)
    {
        return abi::ERROR;
    }
    if (flags & abi::TOOL_OPTION_STROKE_OPACITY != 0 && !complete_stroke)
        || (header.struct_size > std::mem::size_of::<abi::ToolOptionsSelection>() as u32
            && !complete_stroke)
    {
        return abi::ERROR;
    }
    let flow = if complete_stroke {
        let extended = std::ptr::read_unaligned(options.cast::<abi::ToolOptionsStroke>());
        if !extended.flow.is_finite()
            || !(0. ..=1.).contains(&extended.flow)
            || extended.reserved != 0
        {
            return abi::ERROR;
        }
        extended.flow
    } else {
        1.
    };
    let tip = if complete_tip {
        let extended = std::ptr::read_unaligned(options.cast::<abi::ToolOptionsTip>());
        if extended.reserved != 0
            || (flags & abi::TOOL_OPTION_TIP_GEOMETRY == 0
                && (extended.tip_shape != abi::TIP_ROUND
                    || extended.roundness != 1.
                    || extended.angle != 0.))
        {
            return abi::ERROR;
        }
        let Some(tip) = tip::Tip::new(extended.tip_shape, extended.roundness, extended.angle)
        else {
            return abi::ERROR;
        };
        tip
    } else {
        tip::Tip::default()
    };
    let mask = if flags & abi::TOOL_OPTION_SELECTION != 0 {
        if header.struct_size < std::mem::size_of::<abi::ToolOptionsSelection>() as u32 {
            return abi::ERROR;
        }
        let mask = std::ptr::read_unaligned(options.cast::<abi::ToolOptionsSelection>()).selection;
        if !selection::valid(&mask) || mask.data.is_null() {
            return abi::ERROR;
        }
        mask
    } else {
        abi::Coverage::default()
    };
    let curve_enabled = flags & abi::TOOL_OPTION_PRESSURE_CURVE != 0;
    let pressure_curve =
        if header.struct_size >= std::mem::size_of::<abi::ToolOptionsPressureCurve>() as u32 {
            let op = std::ptr::read_unaligned(options.cast::<abi::ToolOptionsPressureCurve>());
            if op.reserved != 0 || (!curve_enabled && op.points != [0; 3]) {
                return abi::ERROR;
            }
            if curve_enabled {
                let Some(curve) = abi::PressureResponse::from_percent(op.points) else {
                    return abi::ERROR;
                };
                Some(curve)
            } else {
                None
            }
        } else if curve_enabled
            || header.struct_size > std::mem::size_of::<abi::ToolOptionsDynamics>() as u32
        {
            return abi::ERROR;
        } else {
            None
        };
    let (variation, adaptive) =
        if header.struct_size >= std::mem::size_of::<abi::ToolOptionsDynamics>() as u32 {
            let op = std::ptr::read_unaligned(options.cast::<abi::ToolOptionsDynamics>());
            let Ok(value) =
                variation::Variation::from_options(&op, flags & abi::TOOL_OPTION_DYNAMICS != 0)
            else {
                return abi::ERROR;
            };
            (value, op.stabilizer_mode == abi::STABILIZER_ADAPTIVE)
        } else if flags & abi::TOOL_OPTION_DYNAMICS != 0
            || header.struct_size > std::mem::size_of::<abi::ToolOptionsPattern>() as u32
        {
            return abi::ERROR;
        } else {
            (None, false)
        };
    let pattern_options =
        if header.struct_size >= std::mem::size_of::<abi::ToolOptionsPattern>() as u32 {
            Some(std::ptr::read_unaligned(
                options.cast::<abi::ToolOptionsPattern>(),
            ))
        } else if flags & abi::TOOL_OPTION_PATTERN != 0
            || header.struct_size > std::mem::size_of::<abi::ToolOptionsSymmetry>() as u32
        {
            return abi::ERROR;
        } else {
            None
        };
    let options = std::ptr::read_unaligned(options);
    if !options.spacing.is_finite()
        || !(0.01..=2.).contains(&options.spacing)
        || !options.minimum_opacity.is_finite()
        || !(0. ..=1.).contains(&options.minimum_opacity)
    {
        return abi::ERROR;
    }
    let state = &mut *state.cast::<State>();
    if state.contact.is_some() {
        return abi::ERROR;
    }
    let pattern = if let Some(op) = pattern_options {
        let Some(pattern) = state
            .pattern
            .prepare(&op, flags & abi::TOOL_OPTION_PATTERN != 0)
        else {
            return abi::ERROR;
        };
        pattern
    } else {
        pattern::Pattern::default()
    };
    state.pattern = pattern;
    state.variation = variation;
    state.pressure_curve = pressure_curve;
    state.filter.set_adaptive(adaptive);
    state.spacing = options.spacing;
    state.minimum_opacity = options.minimum_opacity;
    state.flow = flow;
    state.stroke_opacity = flags & abi::TOOL_OPTION_STROKE_OPACITY != 0;
    state.alpha_locked = flags & abi::TOOL_OPTION_ALPHA_LOCK != 0;
    state.a8_target = flags & abi::TOOL_OPTION_A8_TARGET != 0;
    state.selection = mask;
    state.tip = tip;
    state.symmetry = symmetry;
    abi::OK
}
static OPTIONS: abi::ToolOptionsApiExt = abi::ToolOptionsApiExt {
    base: abi::ToolOptionsApi {
        abi_version: 1,
        struct_size: std::mem::size_of::<abi::ToolOptionsApiExt>() as u32,
        configure: Some(configure),
    },
    features: abi::TOOL_OPTION_ALPHA_LOCK
        | abi::TOOL_OPTION_SELECTION
        | abi::TOOL_OPTION_A8_TARGET
        | abi::TOOL_OPTION_STROKE_OPACITY
        | abi::TOOL_OPTION_TIP_GEOMETRY
        | abi::TOOL_OPTION_SYMMETRY
        | abi::TOOL_OPTION_PATTERN
        | abi::TOOL_OPTION_DYNAMICS
        | abi::TOOL_OPTION_PRESSURE_CURVE,
};
#[no_mangle]
pub extern "C" fn micopi_tool_options_v1() -> *const abi::ToolOptionsApi {
    &OPTIONS.base
}

#[cfg(test)]
mod a8_tests;
#[cfg(test)]
mod option_tests {
    use super::*;
    fn options() -> abi::ToolOptions {
        abi::ToolOptions {
            abi_version: 1,
            struct_size: std::mem::size_of::<abi::ToolOptions>() as u32,
            spacing: 0.5,
            minimum_opacity: 0.4,
        }
    }
    fn contact() -> Contact {
        Contact {
            handler: 1,
            parameters: abi::ToolParameters {
                radius: 10.,
                opacity: 0.8,
                hardness: 1.,
                color: 0xff0000,
                stabilizer: 0.,
                pressure_gamma: 1.,
                minimum_radius: 0.08,
                flags: abi::PRESSURE_OPACITY,
            },
            pen: true,
            erase: false,
            last: unsafe { std::mem::zeroed() },
            raster: Default::default(),
            minimum_opacity: 0.4,
            pressure_curve: None,
        }
    }
    #[test]
    fn pressure_floor_respects_zero_full_and_mouse_pressure() {
        let mut c = contact();
        assert_eq!(c.brush(0.).opacity, 0.);
        assert!((c.brush(0.5).opacity - 0.56).abs() < 1e-6);
        assert_eq!(c.brush(1.).opacity, 0.8);
        c.pen = false;
        assert_eq!(c.brush(0.1).opacity, 0.8);
    }
    #[test]
    fn pressure_curve_replaces_gamma_and_keeps_physical_zero_distinct_from_a_soft_floor() {
        let mut c = contact();
        c.parameters.pressure_gamma = 4.;
        c.parameters.flags |= abi::PRESSURE_SIZE;
        c.pressure_curve = abi::PressureResponse::from_percent([0, 60, 90]);
        assert_eq!(c.brush(0.).opacity, 0.);
        assert!((c.brush(0.25).opacity - 0.32).abs() < 1e-6);
        assert!((c.brush(0.25).radius - 0.8).abs() < 1e-6);
        assert!((c.brush(0.5).opacity - 0.8 * (0.4 + 0.6 * 0.6)).abs() < 1e-6);
        assert!((c.brush(0.5).radius - 10. * (0.08 + 0.92 * 0.6)).abs() < 1e-6);
        c.pen = false;
        assert_eq!(c.brush(0.1).radius, 10.);
    }

    #[test]
    fn option_abi_validates_header_ranges_and_contact_ownership() {
        let mut state = State::default();
        let pointer = (&mut state as *mut State).cast();
        let valid = options();
        assert_eq!(unsafe { configure(pointer, &valid) }, abi::OK);
        assert_eq!(state.spacing, 0.5);
        for i in 0..5 {
            let mut bad = valid;
            match i {
                0 => bad.struct_size = 8,
                1 => bad.abi_version = 2,
                2 => bad.spacing = f32::NAN,
                3 => bad.spacing = 0.,
                _ => bad.minimum_opacity = 1.1,
            }
            assert_eq!(unsafe { configure(pointer, &bad) }, abi::ERROR);
            assert_eq!(state.spacing, 0.5);
        }
        assert_eq!(unsafe { configure(pointer, std::ptr::null()) }, abi::ERROR);
        state.contact = Some(contact());
        assert_eq!(unsafe { configure(pointer, &valid) }, abi::ERROR);
    }
    #[test]
    fn additive_lock_options_accept_legacy_prefix_and_reject_unknown_flags() {
        let mut state = State::default();
        let ptr = (&mut state as *mut State).cast();
        let mut extended = abi::ToolOptionsExt {
            base: abi::ToolOptions {
                struct_size: std::mem::size_of::<abi::ToolOptionsExt>() as u32,
                ..options()
            },
            flags: abi::TOOL_OPTION_ALPHA_LOCK,
        };
        assert_eq!(unsafe { configure(ptr, &extended.base) }, abi::OK);
        assert!(state.alpha_locked);
        extended.flags = 8;
        assert_eq!(unsafe { configure(ptr, &extended.base) }, abi::ERROR);
        assert!(state.alpha_locked);
        extended.flags = abi::TOOL_OPTION_SELECTION;
        assert_eq!(unsafe { configure(ptr, &extended.base) }, abi::ERROR);
        assert_eq!(unsafe { configure(ptr, &options()) }, abi::OK);
        assert!(!state.alpha_locked);
        extended.base.struct_size = 17;
        assert_eq!(unsafe { configure(ptr, &extended.base) }, abi::ERROR);
    }
    #[test]
    fn selection_options_validate_complete_tail_and_reset_legacy_calls() {
        let mut state = State::default();
        let ptr = (&mut state as *mut State).cast();
        let coverage = [255u8, 128, 0, 255];
        let mut options = abi::ToolOptionsSelection {
            base: abi::ToolOptionsExt {
                base: abi::ToolOptions {
                    struct_size: std::mem::size_of::<abi::ToolOptionsSelection>() as u32,
                    ..options()
                },
                flags: abi::TOOL_OPTION_SELECTION,
            },
            selection: abi::Coverage {
                data: coverage.as_ptr(),
                len: 4,
                width: 2,
                height: 2,
                stride: 2,
            },
        };
        assert_eq!(unsafe { configure(ptr, &options.base.base) }, abi::OK);
        assert_eq!(state.selection.data, coverage.as_ptr());
        options.selection.len = 3;
        assert_eq!(unsafe { configure(ptr, &options.base.base) }, abi::ERROR);
        assert_eq!(state.selection.len, 4);
        assert_eq!(unsafe { configure(ptr, &self::options()) }, abi::OK);
        assert!(state.selection.data.is_null());
    }
}
