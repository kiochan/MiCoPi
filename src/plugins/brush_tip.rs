//! Tip authoring shares the same provider and state as brush.set and presets.
use crate::application::{ActionError, ActionResult, Pointer, PointerPhase, Session, ToolKind};
use serde_json::{json, Value};
pub(crate) fn schema() -> Value {
    json!({"type":"object","properties":{"delta_degrees":{"type":"number","minimum":-180,"maximum":180,"description":"Clockwise document-space change; wraps to [-180,180)."}},"required":["delta_degrees"],"additionalProperties":false})
}
pub(crate) fn provider(s: &Session) -> Result<&super::native::NativePlugin, ActionError> {
    let tool = s.registry.tools.get(&s.selected_tool).ok_or_else(|| {
        ActionError::new(
            "unknown_tool",
            "The selected registered tool is unavailable",
        )
    })?;
    let base = match tool.kind {
        ToolKind::Brush => "brush",
        ToolKind::Eraser => "eraser",
        _ => {
            return Err(ActionError::new(
                "brush_tip",
                "Select a Brush or Eraser to edit its tip",
            ))
        }
    };
    s.registry
        .native_tools
        .get(&s.selected_tool)
        .or_else(|| s.registry.native_tools.get(base))
        .and_then(|(owner, _)| s.registry.native_plugins.get(owner))
        .map(|p| p.as_ref())
        .ok_or_else(|| {
            ActionError::new(
                "tool_plugin_missing",
                "The selected tool's native provider is unavailable",
            )
        })
}

pub(crate) fn place_symmetry(s: &mut Session) -> ActionResult {
    if s.runtime != "desktop" {
        return Err(ActionError::new(
            "ui_unavailable",
            "Axis placement needs a canvas window. Use brush.set with symmetry_x and symmetry_y.",
        ));
    }
    if s.stroke.active() || s.pointer_checkpoint.is_some() || s.doc.history_group_active() {
        return Err(ActionError::new(
            "stroke_active",
            "Lift the pen before placing symmetry axes.",
        ));
    }
    if !matches!(s.tool, ToolKind::Brush | ToolKind::Eraser) || !provider(s)?.supports_symmetry() {
        return Err(ActionError::new(
            "symmetry_unavailable",
            "Select a Brush or Eraser that supports symmetry.",
        ));
    }
    if s.ui_effects.len() >= 128 {
        return Err(ActionError::new(
            "presentation_queue_full",
            "Wait for queued presentation commands before retrying",
        ));
    }
    s.ui_effects.push_back(
        json!({"id":"brush.symmetry.place", "document_identity":s.doc.identity,
        "revision":s.revision}),
    );
    Ok(json!({"queued":true}))
}

pub(crate) fn capture(s: &mut Session, args: Value) -> ActionResult {
    use micopi_plugin_api as abi;
    if s.stroke.active() || s.pointer_checkpoint.is_some() || s.doc.history_group_active() {
        return Err(ActionError::new(
            "stroke_active",
            "Finish the current contact before capturing a brush tip",
        ));
    }
    let source = args["source"].as_str().unwrap_or("alpha");
    let mode = match source {
        "alpha" => abi::TIP_CAPTURE_ALPHA,
        "ink" => abi::TIP_CAPTURE_INK,
        "selection" if s.doc.selection().current.is_some() => abi::TIP_CAPTURE_SELECTION,
        "selection" => {
            return Err(ActionError::new(
                "no_selection",
                "Select an area before capturing a selection tip",
            ))
        }
        _ => {
            return Err(ActionError::new(
                "invalid_arguments",
                "Unknown brush tip source",
            ))
        }
    };
    let provider = provider(s)?;
    let mut next = s.parameters.clone();
    next.tip_shape = crate::application::TipShape::Square;
    next.tip_angle = 0.;
    next.tip_roundness = 1.;
    next.hardness = 1.;
    provider.validate_preset_parameters(&next)?;
    next.tip_bitmap = provider.capture_tip(s, mode)?;
    s.parameters = next;
    Ok(json!({"tip_bitmap":s.parameters.tip_bitmap,"source":source,"revision":s.revision}))
}

pub(crate) fn execute(s: &mut Session, args: Value) -> ActionResult {
    let native = provider(s)?;
    let mut next = s.parameters.clone();
    next.tip_angle = ((f64::from(next.tip_angle) + args["delta_degrees"].as_f64().unwrap() + 180.)
        .rem_euclid(360.)
        - 180.) as f32;
    if next.tip_angle >= 180. {
        next.tip_angle = -180.;
    }
    native.validate_preset_parameters(&next)?;
    if s.pointer_checkpoint.is_some() && !s.stroke.active() {
        return Err(ActionError::new(
            "stroke_active",
            "Wait for pending input before rotating the brush tip",
        ));
    }
    if let Some(last) = s.stroke.last_sample() {
        s.pointer(Pointer {
            phase: PointerPhase::Up,
            ..last
        })?;
    }
    next.color = s.parameters.color.clone();
    next.background_color = s.parameters.background_color.clone();
    s.parameters = next;
    Ok(json!({"parameters":s.parameter_state(),"revision":s.revision}))
}
