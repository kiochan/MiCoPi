//! Read-only, document-independent stroke samples. Desktop cards keep the
//! owned request on one bounded worker. Automation uses the same typed call.
use super::native::NativePlugin;
use crate::application::{codec, ActionError, ActionResult, Parameters, Session, ToolKind};
use micopi_plugin_api as abi;
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(crate) enum Source<'a> {
    Current,
    Tool(&'a str),
    Preset(u64),
}

pub(crate) struct Request {
    provider: Arc<NativePlugin>,
    handler: u32,
    tool_id: String,
    parameters: Parameters,
}

impl Request {
    pub(crate) fn prepare(
        s: &Session,
        source: Source<'_>,
        overrides: Option<&Value>,
    ) -> Result<Self, ActionError> {
        let (tool_id, mut parameters) = match source {
            Source::Current => (s.selected_tool.as_str(), s.parameters.clone()),
            Source::Tool(id) => {
                let tool = s
                    .registry
                    .tools
                    .get(id)
                    .ok_or_else(|| ActionError::new("unknown_tool", id))?;
                let p = if tool.parameters.is_null() {
                    s.parameters.clone()
                } else {
                    s.parameters.patched(&tool.parameters)?
                };
                (tool.id.as_str(), p)
            }
            Source::Preset(id) => {
                let item = s.preset_library().get(id).ok_or_else(|| {
                    ActionError::new("unknown_preset", "The user preset does not exist")
                })?;
                if s.registry.contribution_owner("tools", &item.tool_id)
                    != Some(item.owner.as_str())
                {
                    return Err(ActionError::new(
                        "preset_provider",
                        "The preset's registered tool is unavailable",
                    ));
                }
                (
                    item.tool_id.as_str(),
                    item.parameters
                        .apply_to(&s.parameters)
                        .map_err(|e| ActionError::new("brush_presets", e))?,
                )
            }
        };
        let tool = s
            .registry
            .tools
            .get(tool_id)
            .ok_or_else(|| ActionError::new("unknown_tool", tool_id))?;
        let base = match tool.kind {
            ToolKind::Brush => "brush",
            ToolKind::Eraser => "eraser",
            _ => {
                return Err(ActionError::new(
                    "brush_preview",
                    "Select a Brush or Eraser to preview a stroke",
                ))
            }
        };
        let (provider, handler) = s
            .registry
            .native_tools
            .get(tool_id)
            .or_else(|| s.registry.native_tools.get(base))
            .and_then(|(owner, handler)| {
                s.registry.native_plugins.get(owner).map(|p| (p, *handler))
            })
            .ok_or_else(|| {
                ActionError::new(
                    "tool_plugin_missing",
                    "The selected tool's native provider is unavailable",
                )
            })?;
        if !provider.supports_stroke_preview() {
            return Err(ActionError::new(
                "tool_options_unsupported",
                "Tool DLL cannot preview brush strokes",
            ));
        }
        if let Some(patch) = overrides {
            parameters = parameters.patched(patch)?;
        }
        // Normalize large brushes to the card. Only one tip is shown, so the
        // preview cannot be doubled or shifted out of frame by document axes.
        parameters.radius = (2. * parameters.radius.sqrt()).clamp(1.5, 12.);
        parameters.symmetry = Default::default();
        parameters.symmetry_x = 0.5;
        parameters.symmetry_y = 0.5;
        Ok(Self {
            provider: provider.clone(),
            handler,
            tool_id: tool_id.to_owned(),
            parameters,
        })
    }

    pub(crate) fn render(&self) -> Result<Vec<u8>, ActionError> {
        self.provider.preview_stroke(self.handler, &self.parameters)
    }
}

pub(crate) fn query(s: &Session, args: Value) -> ActionResult {
    let source = match (
        args["tool_id"].as_str(),
        super::bounded_integer(&args["preset_id"]),
    ) {
        (None, None) => Source::Current,
        (Some(id), None) => Source::Tool(id),
        (None, Some(id)) => Source::Preset(id),
        _ => {
            return Err(ActionError::new(
                "invalid_arguments",
                "Choose either a tool or a saved preset",
            ))
        }
    };
    super::brush_presets::token(s, &args)?;
    let request = Request::prepare(s, source, args.get("overrides"))?;
    let pixels = request.render()?;
    Ok(json!({
        "width":abi::STROKE_PREVIEW_WIDTH,"height":abi::STROKE_PREVIEW_HEIGHT,"format":"a8",
        "tool_id":request.tool_id,"radius":request.parameters.radius,
        "data":codec::base64(&pixels)
    }))
}
