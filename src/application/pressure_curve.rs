//! Pressure calibration shared by active tools, portable presets and settings.
use micopi_plugin_api::PressureResponse;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Value};

/// Three output percentages at 25%, 50%, and 75% pen pressure.
/// An empty array restores the legacy gamma response.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PressureCurve(Option<[u8; 3]>);

impl PressureCurve {
    #[cfg(feature = "desktop")]
    pub(crate) fn gamma_points(gamma: f32) -> [u8; 3] {
        [0.25_f32, 0.5, 0.75].map(|p| (100. * p.powf(gamma)).round() as u8)
    }
    pub fn from_points(points: [u8; 3]) -> Option<Self> {
        let [a, b, c] = points;
        (a <= b && b <= c && c <= 100).then_some(Self(Some(points)))
    }
    pub fn points(self) -> Option<[u8; 3]> {
        self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }
    pub(crate) fn response(self) -> Option<PressureResponse> {
        self.0
            .and_then(|points| PressureResponse::from_percent(points.map(u32::from)))
    }
    pub(crate) fn schema() -> Value {
        json!({
            "type":"array","maxItems":3,
            "items":{"type":"integer","minimum":0,"maximum":100},
            "description":"Three nondecreasing output percentages at 25%, 50% and 75% pressure. An empty array returns to pressure_gamma."
        })
    }
}
impl Serialize for PressureCurve {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Some(points) => points.serialize(serializer),
            None => serializer.collect_seq(std::iter::empty::<u8>()),
        }
    }
}

impl<'de> Deserialize<'de> for PressureCurve {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Points;
        impl<'de> serde::de::Visitor<'de> for Points {
            type Value = PressureCurve;
            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(
                    "an empty array or three nondecreasing pressure percentages from 0 to 100",
                )
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                use serde::de::Error;
                let mut points = [0u8; 3];
                for (i, p) in points.iter_mut().enumerate() {
                    let Some(v) = seq.next_element::<f64>()? else {
                        if i == 0 {
                            return Ok(PressureCurve::default());
                        }
                        return Err(A::Error::invalid_length(i, &self));
                    };
                    if !(0. ..=100.).contains(&v) || v.fract() != 0. {
                        return Err(A::Error::custom(
                            "Pressure points must be whole percentages from 0 to 100",
                        ));
                    }
                    *p = v as u8;
                }
                if seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
                    return Err(A::Error::invalid_length(4, &self));
                }
                PressureCurve::from_points(points)
                    .ok_or_else(|| A::Error::custom("Pressure points must not decrease"))
            }
        }
        deserializer.deserialize_seq(Points)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pressure_shape_is_bounded_and_legacy_settings_stay_compact() {
        for value in [
            json!([0, 1]),
            json!([10, 20, 30, 40]),
            json!([-1, 2, 3]),
            json!([70, 68, 99]),
            json!([20.2, 60, 80]),
            json!([0, 70, 101]),
            Value::Null,
        ] {
            assert!(serde_json::from_value::<PressureCurve>(value).is_err());
        }
        let custom: PressureCurve = serde_json::from_value(json!([12.0, 45, 92])).unwrap();
        assert_eq!(json!(custom), json!([12, 45, 92]));
        assert_eq!(custom.response().unwrap().sample(0.5), 0.45);
        let empty: PressureCurve = serde_json::from_value(json!([])).unwrap();
        assert!(empty.is_empty());
        assert_eq!(json!(empty), json!([]));
        assert!(json!(crate::application::Parameters::default())
            .get("pressure_curve")
            .is_none());
    }
}
