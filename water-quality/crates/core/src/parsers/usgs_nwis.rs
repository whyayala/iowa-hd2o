use crate::types::{Characteristic, Record, Source, SourceParser, WaterType};
use super::ParseError;
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use chrono_tz::America::Chicago;
use serde_json::Value;

/// Maps USGS parameter codes to our Characteristic enum.
fn param_code_to_characteristic(code: &str) -> Option<Characteristic> {
    match code {
        "00060" => Some(Characteristic::Discharge),
        "99133" => Some(Characteristic::Nitrate),
        "00400" => Some(Characteristic::Ph),
        "63680" => Some(Characteristic::Turbidity),
        "00665" => Some(Characteristic::Phosphorus),
        _ => None,
    }
}

/// Extracts the USGS parameter code from a variable code string.
/// USGS variable codes look like "USGS:05484500:00060:00000" — we want the
/// third segment, or sometimes the variable has a `variableCode[0].value`.
fn extract_param_code(variable: &Value) -> Option<String> {
    variable
        .get("variableCode")
        .and_then(|vc| vc.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.get("value"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// Extracts the unit from the USGS variable description.
fn extract_unit(variable: &Value) -> String {
    variable
        .get("unit")
        .and_then(|u| u.get("unitCode"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string()
}

pub struct UsgsNwisParser;

impl SourceParser for UsgsNwisParser {
    fn parse(&self, raw: &str) -> Result<Vec<Record>, ParseError> {
        parse_nwis_json(raw)
    }
}

/// Parse USGS NWIS JSON (instantaneous or daily values).
///
/// The response nests data under `value.timeSeries[]`. Each time series has:
/// - `sourceInfo` with site metadata
/// - `variable` with parameter code and unit
/// - `values[].value[]` with `{ value, dateTime }` pairs
pub fn parse_nwis_json(raw: &str) -> Result<Vec<Record>, ParseError> {
    let root: Value = serde_json::from_str(raw)?;

    let time_series = root
        .get("value")
        .and_then(|v| v.get("timeSeries"))
        .and_then(|ts| ts.as_array())
        .ok_or_else(|| ParseError::Schema(
            "missing value.timeSeries array".into(),
        ))?;

    let mut records = Vec::new();

    for ts in time_series {
        // Extract site info
        let source_info = ts.get("sourceInfo").ok_or_else(|| {
            ParseError::Schema("missing sourceInfo".into())
        })?;
        let site_code = source_info
            .get("siteCode")
            .and_then(|sc| sc.as_array())
            .and_then(|arr| arr.first())
            .and_then(|v| v.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let site_name = source_info
            .get("siteName")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown Site");
        let lat = source_info
            .get("geoLocation")
            .and_then(|g| g.get("geogLocation"))
            .and_then(|g| g.get("latitude"))
            .and_then(|v| v.as_f64());
        let lon = source_info
            .get("geoLocation")
            .and_then(|g| g.get("geogLocation"))
            .and_then(|g| g.get("longitude"))
            .and_then(|v| v.as_f64());

        // Extract variable info
        let variable = ts.get("variable").ok_or_else(|| {
            ParseError::Schema("missing variable".into())
        })?;
        let param_code = extract_param_code(variable).unwrap_or_default();
        let characteristic = match param_code_to_characteristic(&param_code) {
            Some(c) => c,
            None => continue, // Skip unknown parameters
        };
        let unit = extract_unit(variable);

        // Extract values
        let values_array = ts
            .get("values")
            .and_then(|v| v.as_array())
            .ok_or_else(|| ParseError::Schema("missing values array".into()))?;

        for values_entry in values_array {
            let value_list = values_entry
                .get("value")
                .and_then(|v| v.as_array())
                .unwrap_or(&Vec::new())
                .clone();

            for val_obj in &value_list {
                let value_str = val_obj
                    .get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let value: f64 = match value_str.parse() {
                    Ok(v) => v,
                    Err(_) => continue, // Skip non-numeric values
                };

                let datetime_str = val_obj
                    .get("dateTime")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let timestamp: DateTime<Utc> =
                    match DateTime::parse_from_rfc3339(datetime_str) {
                        Ok(dt) => dt.with_timezone(&Utc),
                        Err(_) => {
                            // Try ISO 8601 with offset but non-RFC3339 format
                            if let Ok(dt) = datetime_str.parse::<DateTime<Utc>>() {
                                dt
                            } else if let Ok(naive) = NaiveDateTime::parse_from_str(
                                datetime_str,
                                "%Y-%m-%dT%H:%M:%S%.f",
                            ) {
                                // USGS daily values: naive datetime, assume Central time
                                match Chicago.from_local_datetime(&naive).earliest() {
                                    Some(ct) => ct.with_timezone(&Utc),
                                    None => continue,
                                }
                            } else {
                                continue;
                            }
                        }
                    };

                records.push(Record {
                    source: Source::UsgsNwis,
                    water_type: WaterType::Raw,
                    site_id: site_code.to_string(),
                    site_name: site_name.to_string(),
                    timestamp,
                    characteristic,
                    value,
                    unit: unit.clone(),
                    lat,
                    lon,
                });
            }
        }
    }

    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal USGS NWIS JSON response for testing.
    const SAMPLE_NWIS: &str = r#"{
        "value": {
            "timeSeries": [
                {
                    "sourceInfo": {
                        "siteName": "Raccoon River at Van Meter",
                        "siteCode": [{"value": "05484500"}],
                        "geoLocation": {
                            "geogLocation": {
                                "latitude": 41.5328,
                                "longitude": -93.9522
                            }
                        }
                    },
                    "variable": {
                        "variableCode": [{"value": "99133"}],
                        "unit": {"unitCode": "mg/l"}
                    },
                    "values": [
                        {
                            "value": [
                                {"value": "5.2", "dateTime": "2026-05-01T12:00:00.000-05:00"},
                                {"value": "5.5", "dateTime": "2026-05-01T12:15:00.000-05:00"},
                                {"value": "11.3", "dateTime": "2026-05-01T12:30:00.000-05:00"}
                            ]
                        }
                    ]
                }
            ]
        }
    }"#;

    #[test]
    fn test_parse_nwis_json() {
        let records = parse_nwis_json(SAMPLE_NWIS).unwrap();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].site_id, "05484500");
        assert_eq!(records[0].characteristic, Characteristic::Nitrate);
        assert!((records[0].value - 5.2).abs() < 0.001);
        assert_eq!(records[0].site_name, "Raccoon River at Van Meter");
        assert!((records[0].lat.unwrap() - 41.5328).abs() < 0.001);
    }

    #[test]
    fn test_parse_empty_response() {
        let json = r#"{"value": {"timeSeries": []}}"#;
        let records = parse_nwis_json(json).unwrap();
        assert!(records.is_empty());
    }

    #[test]
    fn test_parse_bad_schema() {
        let json = r#"{"something": "else"}"#;
        let result = parse_nwis_json(json);
        assert!(result.is_err());
    }
}
