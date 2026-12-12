//! Host validation/history for selection commands; the DLL owns geometry/color kernels.
use crate::application::{ActionError, ActionResult, Operation, Session};
use serde_json::Value;

/// Validate explicit sampling before an edit can finish a contact or stage
/// pixels. Resolve the ID again at each native loan in case of nested actions.
pub(super) fn reference_index(s: &Session, id: u64, for_fill: bool) -> Result<usize, ActionError> {
    let index = s.doc.layer_index(id).ok_or_else(|| {
        ActionError::new(
            "reference_missing",
            "The line art layer no longer exists. Choose another reference.",
        )
    })?;
    if for_fill && index == s.doc.active {
        return Err(ActionError::new(
            "reference_is_target",
            "Choose a different layer to paint below the line art.",
        ));
    }
    Ok(index)
}

pub(super) fn sampling_reference(
    s: &Session,
    args: &Value,
    for_fill: bool,
) -> Result<Option<usize>, ActionError> {
    let Some(value) = args.get("sample_layer_id") else {
        return Ok(None);
    };
    if args["sample_merged"] == true {
        return Err(ActionError::new(
            "invalid_arguments",
            "Choose either Sample Merged or a line art layer.",
        ));
    }
    let id = super::bounded_integer(value)
        .filter(|id| *id != 0)
        .ok_or_else(|| ActionError::new("invalid_arguments", "Invalid reference layer ID"))?;
    reference_index(s, id, for_fill).map(Some)
}

fn selection_mode(args: &Value) -> u32 {
    match args["mode"].as_str().unwrap_or("replace") {
        "add" => 1,
        "subtract" => 2,
        "intersect" => 3,
        _ => 0,
    }
}

fn alpha_sources(s: &Session, args: &Value) -> Result<Vec<usize>, ActionError> {
    if s.stroke.active() || s.pointer_checkpoint.is_some() || s.doc.history_group_active() {
        return Err(ActionError::new(
            "stroke_active",
            "Lift the pen before selecting painted pixels.",
        ));
    }
    let Some(value) = args.get("layer_ids") else {
        return Ok(vec![s.doc.active]);
    };
    let invalid = || {
        ActionError::new(
            "invalid_arguments",
            "Choose one or more distinct raster layers.",
        )
    };
    let ids = value
        .as_array()
        .filter(|v| (1..=crate::engine::MAX_LAYERS).contains(&v.len()))
        .ok_or_else(invalid)?;
    let mut indices = Vec::with_capacity(ids.len());
    for item in ids {
        let id = super::bounded_integer(item)
            .filter(|id| *id != 0)
            .ok_or_else(invalid)?;
        let index = s
            .doc
            .layer_index(id)
            .ok_or_else(|| ActionError::new("invalid_layer", "Layer ID does not exist"))?;
        if indices.contains(&index) {
            return Err(invalid());
        }
        indices.push(index);
    }
    Ok(indices)
}

pub(crate) fn execute(s: &mut Session, op: Operation, args: Value) -> ActionResult {
    use Operation::*;
    if op == ReadSelection {
        return Ok(serde_json::to_value(s.doc.selection())?);
    }
    let old = s.doc.selection().clone();
    let mut sampled = None;
    let current = match op {
        SelectLayerAlpha => {
            let indices = alpha_sources(s, &args)?;
            let mask = super::native::selection_alpha(s, &indices, selection_mode(&args))?;
            sampled = Some(indices);
            Some(mask)
        }
        ExpandSelection | ContractSelection | FeatherSelection | SmoothSelection => {
            if old.current.is_none() {
                return Err(ActionError::new(
                    "selection_empty",
                    "An active selection is required",
                ));
            }
            let options = micopi_plugin_api::SelectionEdges {
                kind: match op {
                    ExpandSelection => 0,
                    ContractSelection => 1,
                    FeatherSelection => 2,
                    _ => 3,
                },
                radius: args["radius"].as_u64().unwrap() as u32,
                edge: if args["edge"] == "zero" { 1 } else { 0 },
            };
            Some(
                super::native::selection_edges(s, &options)
                    .map_err(|e| ActionError::new("selection_edges", e))?,
            )
        }
        SelectColor | GrowSelection | SimilarSelection => {
            let reference = sampling_reference(s, &args, false)?;
            let merged = reference.is_none()
                && args["sample_merged"]
                    .as_bool()
                    .unwrap_or(s.selection_defaults.sample_merged);
            let kind = match op {
                SelectColor => 0,
                GrowSelection => 1,
                _ => 2,
            };
            let x = args["x"].as_u64().unwrap_or(0) as u32;
            let y = args["y"].as_u64().unwrap_or(0) as u32;
            if kind == 0 && (x as usize >= s.doc.width || y as usize >= s.doc.height) {
                return Err(ActionError::new(
                    "invalid_arguments",
                    "Color selection seed is outside the canvas",
                ));
            }
            if kind > 0
                && old
                    .current
                    .as_ref()
                    .is_none_or(|m| !m.coverage().iter().any(|v| *v > 0))
            {
                return Err(ActionError::new(
                    "selection_empty",
                    "Grow and Similar require a nonempty selection",
                ));
            }
            let options = micopi_plugin_api::SelectionColor {
                kind,
                mode: if kind > 0 { 1 } else { selection_mode(&args) },
                x,
                y,
                tolerance: args["tolerance"]
                    .as_u64()
                    .unwrap_or(s.selection_defaults.tolerance as u64)
                    as u32,
                contiguous: args["contiguous"]
                    .as_bool()
                    .unwrap_or(s.selection_defaults.contiguous) as u32,
            };
            let raster = (!merged).then(|| reference.unwrap_or(s.doc.active));
            s.finish_stroke();
            Some(
                super::native::selection_color(s, &options, raster)
                    .map_err(|e| ActionError::new("selection_color", e))?,
            )
        }
        Deselect => None,
        Reselect => Some(old.previous.clone().ok_or_else(|| {
            ActionError::new("selection_empty", "No previous selection to restore")
        })?),
        _ => {
            let mut shape = micopi_plugin_api::SelectionShape {
                kind: 3,
                mode: 0,
                bounds: [0.; 4],
                points: std::ptr::null(),
                count: 0,
            };
            let mut points = Vec::new();
            if op == InvertSelection {
                shape.kind = 4;
            }
            if op == SelectionShape {
                shape.mode = selection_mode(&args);
                shape.kind = match args["kind"].as_str().unwrap() {
                    "rectangle" => 0,
                    "ellipse" => 1,
                    _ => 2,
                };
                if shape.kind == 2 {
                    points = serde_json::from_value(args["points"].clone()).map_err(|_| {
                        ActionError::new(
                            "invalid_arguments",
                            "Polygon selection requires coordinate pairs",
                        )
                    })?;
                    shape.points = points.as_ptr();
                    shape.count = points.len();
                } else {
                    let width = args["width"].as_f64().filter(|v| *v > 0.).ok_or_else(|| {
                        ActionError::new("invalid_arguments", "Selection width must be positive")
                    })?;
                    let height = args["height"].as_f64().filter(|v| *v > 0.).ok_or_else(|| {
                        ActionError::new("invalid_arguments", "Selection height must be positive")
                    })?;
                    shape.bounds = [
                        args["x"].as_f64().unwrap_or(0.) as f32,
                        args["y"].as_f64().unwrap_or(0.) as f32,
                        width as f32,
                        height as f32,
                    ];
                }
            }
            // Validate/rasterize before publishing selection metadata. The local
            // point buffer remains alive throughout the synchronous DLL call.
            let result = super::native::selection_shape(s, &shape)
                .map_err(|e| ActionError::new("selection_geometry", e));
            drop(points);
            Some(result?)
        }
    };
    s.finish_stroke();
    let previous = old.current.clone().or(old.previous);
    s.doc
        .set_selection(crate::engine::selection::SelectionState { current, previous })
        .map_err(|e| ActionError::new("selection", e))?;
    if s.doc.selection().current.is_none() {
        s.reset_selection_display();
    }
    if let Some(indices) = sampled {
        return Ok(serde_json::json!({
            "layer_ids":indices.into_iter().map(|i|s.doc.layer_id(i)).collect::<Vec<_>>(),
            "mode":args["mode"].as_str().unwrap_or("replace"),
            "revision":s.revision
        }));
    }
    Ok(s.state())
}
