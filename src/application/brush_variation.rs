//! Contact-frozen, reproducible Brush and Eraser variation.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BrushVariation {
    pub size: f32,
    pub opacity: f32,
    pub angle: f32,
    pub scatter: f32,
    pub color: f32,
    #[serde(deserialize_with = "seed")]
    pub seed: u32,
}

fn seed<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let value = f64::deserialize(d)?;
    if !(0. ..=u32::MAX as f64).contains(&value) || value.fract() != 0. {
        return Err(serde::de::Error::custom(
            "Variation seed must be an unsigned 32-bit integer",
        ));
    }
    Ok(value as u32)
}
impl BrushVariation {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn schema() -> Value {
        json!({
            "type":"object",
            "properties":{
                "size":{"type":"number","minimum":0,"maximum":1,"default":0},
                "opacity":{"type":"number","minimum":0,"maximum":1,"default":0},
                "angle":{"type":"number","minimum":0,"maximum":180,"default":0},
                "scatter":{"type":"number","minimum":0,"maximum":2,"default":0},
                "color":{"type":"number","minimum":0,"maximum":1,"default":0},
                "seed":{"type":"integer","minimum":0,"maximum":4294967295u64,"default":0}
            },
            "additionalProperties":false,
            "description":"Replace the variation group. Unspecified fields reset to zero. Scatter uses radii, angle uses degrees and color mixes toward the background swatch."
        })
    }
}
pub(crate) fn disabled(value: &bool) -> bool {
    !*value
}
