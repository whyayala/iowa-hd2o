use crate::types::{Characteristic, Record};

/// Known sentinel / impossible values that should be treated as missing.
const SENTINEL_VALUES: &[f64] = &[-999999.0, -9999.0, -999.0, -99.0];

/// Returns true if the value looks like a sentinel / missing marker.
fn is_sentinel(v: f64) -> bool {
    SENTINEL_VALUES.iter().any(|s| (v - s).abs() < f64::EPSILON)
}

/// Normalize a batch of records: fix units, drop sentinels, drop NaN/Inf.
pub fn normalize(records: Vec<Record>) -> Vec<Record> {
    records
        .into_iter()
        .filter(|r| {
            // Drop NaN, Inf, and sentinel values.
            if !r.value.is_finite() || is_sentinel(r.value) {
                return false;
            }
            // Nitrate can never physically be zero or negative — the lab/sensor
            // detection limit is above zero, so a 0 mg/L reading is an artifact
            // (e.g. a non-detect reported as 0). These skew the mean and the
            // min–max band downward, so drop them.
            if r.characteristic == Characteristic::Nitrate && r.value <= 0.0 {
                return false;
            }
            true
        })
        .map(|mut r| {
            // Ensure the unit string matches the canonical unit for the characteristic.
            r.value = convert_units(r.characteristic, &r.unit, r.value);
            r.unit = r.characteristic.unit().to_string();
            r
        })
        .collect()
}

/// Convert a value to the canonical unit for a given characteristic.
/// Returns the value unchanged if already in canonical units or if the
/// source unit is unrecognized (we log but don't fail).
fn convert_units(characteristic: Characteristic, source_unit: &str, value: f64) -> f64 {
    let su = source_unit.to_lowercase();
    match characteristic {
        Characteristic::Nitrate | Characteristic::Phosphorus => {
            // Canonical: mg/L
            if su.contains("ug/l") || su.contains("µg/l") || su.contains("ug/L") {
                value / 1000.0
            } else {
                value
            }
        }
        Characteristic::Turbidity => {
            // Canonical: NTU. FNU is functionally equivalent for our purposes.
            value
        }
        Characteristic::Discharge => {
            // Canonical: cfs (ft3/s). Convert from m3/s if needed.
            if su.contains("m3/s") || su.contains("cms") {
                value * 35.3147
            } else {
                value
            }
        }
        Characteristic::Ph => value, // unitless
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Source, WaterType};
    use chrono::Utc;

    fn make_record(characteristic: Characteristic, value: f64, unit: &str) -> Record {
        Record {
            source: Source::UsgsNwis,
            water_type: WaterType::Raw,
            site_id: "test".into(),
            site_name: "Test Site".into(),
            timestamp: Utc::now(),
            characteristic,
            value,
            unit: unit.into(),
            lat: None,
            lon: None,
        }
    }

    #[test]
    fn test_sentinel_removal() {
        let records = vec![
            make_record(Characteristic::Nitrate, 5.0, "mg/L"),
            make_record(Characteristic::Nitrate, -999999.0, "mg/L"),
            make_record(Characteristic::Nitrate, 3.2, "mg/L"),
        ];
        let normalized = normalize(records);
        assert_eq!(normalized.len(), 2);
    }

    #[test]
    fn test_zero_nitrate_removed() {
        let records = vec![
            make_record(Characteristic::Nitrate, 0.0, "mg/L"),   // dropped
            make_record(Characteristic::Nitrate, -0.5, "mg/L"),  // dropped (non-physical)
            make_record(Characteristic::Nitrate, 0.1, "mg/L"),   // kept
            make_record(Characteristic::Nitrate, 5.0, "mg/L"),   // kept
        ];
        let normalized = normalize(records);
        assert_eq!(normalized.len(), 2);
        assert!(normalized.iter().all(|r| r.value > 0.0));
    }

    #[test]
    fn test_zero_kept_for_non_nitrate() {
        // A 0 reading for other characteristics (e.g. discharge) is physically valid.
        let records = vec![make_record(Characteristic::Discharge, 0.0, "cfs")];
        let normalized = normalize(records);
        assert_eq!(normalized.len(), 1);
    }

    #[test]
    fn test_nan_removal() {
        let records = vec![
            make_record(Characteristic::Nitrate, f64::NAN, "mg/L"),
            make_record(Characteristic::Nitrate, 5.0, "mg/L"),
        ];
        let normalized = normalize(records);
        assert_eq!(normalized.len(), 1);
    }

    #[test]
    fn test_ug_to_mg_conversion() {
        let records = vec![make_record(Characteristic::Nitrate, 5000.0, "ug/L")];
        let normalized = normalize(records);
        assert!((normalized[0].value - 5.0).abs() < 0.001);
        assert_eq!(normalized[0].unit, "mg/L");
    }

    #[test]
    fn test_m3s_to_cfs_conversion() {
        let records = vec![make_record(Characteristic::Discharge, 1.0, "m3/s")];
        let normalized = normalize(records);
        assert!((normalized[0].value - 35.3147).abs() < 0.01);
    }
}
