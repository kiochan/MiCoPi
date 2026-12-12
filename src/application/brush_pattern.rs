//! Immutable, portable brush sources. Only the painting DLL rasterizes dabs.
use micopi_plugin_api as abi;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::Arc;

const AREA: usize = abi::TIP_BITMAP_SIDE * abi::TIP_BITMAP_SIDE;
const ENCODED: usize = AREA.div_ceil(3) * 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Texture {
    #[default]
    None,
    Paper,
    Canvas,
    Dots,
}
impl Texture {
    pub const ALL: [Self; 4] = [Self::None, Self::Paper, Self::Canvas, Self::Dots];
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::None => "Smooth",
            Self::Paper => "Paper",
            Self::Canvas => "Weave",
            Self::Dots => "Dots",
        }
    }
    pub(crate) fn as_abi(self) -> u32 {
        match self {
            Self::None => abi::TEXTURE_NONE,
            Self::Paper => abi::TEXTURE_PAPER,
            Self::Canvas => abi::TEXTURE_CANVAS,
            Self::Dots => abi::TEXTURE_DOTS,
        }
    }
}
pub(crate) fn unit_scale() -> u32 {
    1
}
pub(crate) fn is_unit_scale(value: &u32) -> bool {
    *value == 1
}
pub(crate) fn deserialize_scale<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<u32, D::Error> {
    // Schema integer values can arrive as e.g. 2.0 from a node or slider.
    let value = f64::deserialize(deserializer)?;
    if !(1. ..=8.).contains(&value) || value.fract() != 0. {
        return Err(serde::de::Error::custom(
            "Texture scale must be an integer from 1 to 8",
        ));
    }
    Ok(value as u32)
}
pub(crate) fn full_depth() -> f32 {
    1.
}
pub(crate) fn is_full_depth(value: &f32) -> bool {
    *value == 1.
}

#[derive(Debug)]
struct Source {
    encoded: String,
    pixels: Box<[u8]>,
}
/// Share both representations between session snapshots, presets and GUI frames.
/// No filenames, filesystem access or decoding at pen down.
#[derive(Clone, Debug, Default)]
pub struct TipBitmap(Option<Arc<Source>>);
impl TipBitmap {
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }
    pub fn pixels(&self) -> &[u8] {
        self.0.as_ref().map_or(&[], |s| s.pixels.as_ref())
    }
    pub fn encoded(&self) -> &str {
        self.0.as_ref().map_or("", |s| s.encoded.as_str())
    }
    pub(crate) fn as_abi(&self) -> abi::Bytes {
        if self.is_empty() {
            abi::Bytes {
                data: std::ptr::null(),
                len: 0,
            }
        } else {
            abi::Bytes::borrowed(self.pixels())
        }
    }
    pub(crate) fn from_pixels(pixels: Vec<u8>) -> Result<Self, super::ActionError> {
        if pixels.len() != AREA || !pixels.iter().any(|&v| v != 0) {
            return Err(super::ActionError::new(
                "empty_brush_tip",
                "The sampled brush tip is empty",
            ));
        }
        Ok(Self(Some(Arc::new(Source {
            encoded: super::codec::base64(&pixels),
            pixels: pixels.into_boxed_slice(),
        }))))
    }
    fn decode(encoded: String) -> Result<Self, &'static str> {
        if encoded.is_empty() {
            return Ok(Self::default());
        }
        let invalid = "Tip bitmap requires a nonblank 64 × 64 A8 image in canonical Base64";
        if encoded.len() != ENCODED || !encoded.ends_with("==") {
            return Err(invalid);
        }
        let pixels = super::codec::decode_base64(&encoded, ENCODED).ok_or(invalid)?;
        if pixels.len() != AREA || !pixels.iter().any(|&v| v != 0) {
            return Err(invalid);
        }
        Ok(Self(Some(Arc::new(Source {
            encoded,
            pixels: pixels.into_boxed_slice(),
        }))))
    }
}
impl PartialEq for TipBitmap {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a.pixels == b.pixels,
            _ => false,
        }
    }
}
impl Eq for TipBitmap {}
impl Serialize for TipBitmap {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.encoded())
    }
}
impl<'de> Deserialize<'de> for TipBitmap {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::decode(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}
