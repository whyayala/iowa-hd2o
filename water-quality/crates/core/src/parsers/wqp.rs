use crate::types::{Characteristic, Record, Source, SourceParser, WaterType};
use super::ParseError;
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};

/// Map WQP characteristicName values to our enum.
fn characteristic_from_wqp_name(name: &str) -> Option<Characteristic> {
    let lower = name.to_lowercase();
    if lower.contains("nitrate") || lower.contains("nitrite") {
        Some(Characteristic::Nitrate)
    } else if lower == "ph" || lower.starts_with("ph,") {
        Some(Characteristic::Ph)
    } else if lower.contains("turbidity") {
        Some(Characteristic::Turbidity)
    } else if lower.contains("phosphorus") || lower.contains("phosphate") {
        Some(Characteristic::Phosphorus)
    } else if lower.contains("stream flow") || lower.contains("discharge") || lower.contains("flow") {
        Some(Characteristic::Discharge)
    } else {
        None
    }
}

pub struct WqpCsvParser;

impl SourceParser for WqpCsvParser {
    fn parse(&self, raw: &str) -> Result<Vec<Record>, ParseError> {
        parse_wqp_csv(raw)
    }
}

pub struct WqpJsonParser;

impl SourceParser for WqpJsonParser {
    fn parse(&self, raw: &str) -> Result<Vec<Record>, ParseError> {
        parse_wqp_json(raw)
    }
}

/// Parse WQP CSV result data.
///
/// Expected columns include (among many others):
/// - MonitoringLocationIdentifier
/// - MonitoringLocationName (may not be in Result; often need Station data)
/// - ActivityStartDate (YYYY-MM-DD)
/// - ActivityStartTime/Time (HH:MM:SS)
/// - ActivityStartTime/TimeZoneCode
/// - CharacteristicName
/// - ResultMeasureValue
/// - ResultMeasure/MeasureUnitCode
/// - LatitudeMeasure / LongitudeMeasure (may be absent in Result search)
pub fn parse_wqp_csv(raw: &str) -> Result<Vec<Record>, ParseError> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(raw.as_bytes());

    let headers = reader.headers()?.clone();
    let mut records = Vec::new();

    // Find column indices
    let col = |name: &str| -> Option<usize> {
        headers.iter().position(|h| h == name)
    };

    let site_id_col = col("MonitoringLocationIdentifier");
    let date_col = col("ActivityStartDate");
    let time_col = col("ActivityStartTime/Time");
    let tz_col = col("ActivityStartTime/TimeZoneCode");
    let char_col = col("CharacteristicName");
    let value_col = col("ResultMeasureValue");
    let unit_col = col("ResultMeasure/MeasureUnitCode");
    let lat_col = col("LatitudeMeasure");
    let lon_col = col("LongitudeMeasure");

    // CharacteristicName and ResultMeasureValue are required
    let char_idx = char_col.ok_or_else(|| {
        ParseError::Schema("missing CharacteristicName column".into())
    })?;
    let value_idx = value_col.ok_or_else(|| {
        ParseError::Schema("missing ResultMeasureValue column".into())
    })?;

    for result in reader.records() {
        let row = result?;

        let char_name = row.get(char_idx).unwrap_or("");
        let characteristic = match characteristic_from_wqp_name(char_name) {
            Some(c) => c,
            None => continue,
        };

        let value_str = row.get(value_idx).unwrap_or("");
        let value: f64 = match value_str.parse() {
            Ok(v) => v,
            Err(_) => continue, // Skip non-numeric (blanks, qualifiers, etc.)
        };

        let site_id = site_id_col
            .and_then(|i| row.get(i))
            .unwrap_or("unknown")
            .to_string();

        let date_str = date_col.and_then(|i| row.get(i)).unwrap_or("");
        let time_str = time_col.and_then(|i| row.get(i)).unwrap_or("00:00:00");
        let _tz_str = tz_col.and_then(|i| row.get(i)).unwrap_or("CST");

        let timestamp = parse_wqp_datetime(date_str, time_str);
        let timestamp = match timestamp {
            Some(ts) => ts,
            None => continue,
        };

        let unit = unit_col
            .and_then(|i| row.get(i))
            .unwrap_or(characteristic.unit())
            .to_string();

        let lat = lat_col
            .and_then(|i| row.get(i))
            .and_then(|s| s.parse::<f64>().ok());
        let lon = lon_col
            .and_then(|i| row.get(i))
            .and_then(|s| s.parse::<f64>().ok());

        records.push(Record {
            source: Source::Wqp,
            water_type: WaterType::Raw,
            site_id,
            site_name: String::new(), // WQP Result searches don't always include this
            timestamp,
            characteristic,
            value,
            unit,
            lat,
            lon,
        });
    }

    Ok(records)
}

/// Parse WQP JSON result data (array of objects).
pub fn parse_wqp_json(raw: &str) -> Result<Vec<Record>, ParseError> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(raw)?;
    let mut records = Vec::new();

    for row in &rows {
        let char_name = row
            .get("CharacteristicName")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let characteristic = match characteristic_from_wqp_name(char_name) {
            Some(c) => c,
            None => continue,
        };

        let value: f64 = match row.get("ResultMeasureValue") {
            Some(v) => {
                if let Some(n) = v.as_f64() {
                    n
                } else if let Some(s) = v.as_str() {
                    match s.parse() {
                        Ok(n) => n,
                        Err(_) => continue,
                    }
                } else {
                    continue;
                }
            }
            None => continue,
        };

        let site_id = row
            .get("MonitoringLocationIdentifier")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();

        let date_str = row
            .get("ActivityStartDate")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let time_str = row
            .get("ActivityStartTime/Time")
            .and_then(|v| v.as_str())
            .unwrap_or("00:00:00");

        let timestamp = match parse_wqp_datetime(date_str, time_str) {
            Some(ts) => ts,
            None => continue,
        };

        let unit = row
            .get("ResultMeasure/MeasureUnitCode")
            .and_then(|v| v.as_str())
            .unwrap_or(characteristic.unit())
            .to_string();

        let lat = row
            .get("LatitudeMeasure")
            .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));
        let lon = row
            .get("LongitudeMeasure")
            .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));

        records.push(Record {
            source: Source::Wqp,
            water_type: WaterType::Raw,
            site_id,
            site_name: String::new(),
            timestamp,
            characteristic,
            value,
            unit,
            lat,
            lon,
        });
    }

    Ok(records)
}

/// Parse a WQP date + time into a UTC DateTime.
/// WQP dates are YYYY-MM-DD, times are HH:MM:SS.
/// We assume Central time when no timezone is explicitly given,
/// but store in UTC.
fn parse_wqp_datetime(date_str: &str, time_str: &str) -> Option<DateTime<Utc>> {
    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").ok()?;
    let time = NaiveTime::parse_from_str(time_str, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(time_str, "%H:%M"))
        .unwrap_or(NaiveTime::from_hms_opt(0, 0, 0).unwrap());
    let naive = NaiveDateTime::new(date, time);
    // Assume Central time and convert to UTC
    use chrono_tz::America::Chicago;
    use chrono::TimeZone;
    let central = Chicago.from_local_datetime(&naive).earliest()?;
    Some(central.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_WQP_CSV: &str = r#"MonitoringLocationIdentifier,ActivityStartDate,ActivityStartTime/Time,ActivityStartTime/TimeZoneCode,CharacteristicName,ResultMeasureValue,ResultMeasure/MeasureUnitCode,LatitudeMeasure,LongitudeMeasure
USGS-05484500,2026-01-15,10:30:00,CST,Nitrate,7.5,mg/l,41.5328,-93.9522
USGS-05484500,2026-01-16,11:00:00,CST,Nitrate,8.1,mg/l,41.5328,-93.9522
USGS-05484500,2026-01-16,11:00:00,CST,pH,7.8,None,41.5328,-93.9522
USGS-05484500,2026-01-17,09:15:00,CST,Nitrate,,mg/l,41.5328,-93.9522"#;

    #[test]
    fn test_parse_wqp_csv() {
        let records = parse_wqp_csv(SAMPLE_WQP_CSV).unwrap();
        // 3 valid records (1 nitrate blank skipped)
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].characteristic, Characteristic::Nitrate);
        assert!((records[0].value - 7.5).abs() < 0.001);
        assert_eq!(records[0].site_id, "USGS-05484500");
        assert_eq!(records[2].characteristic, Characteristic::Ph);
    }

    #[test]
    fn test_parse_wqp_json() {
        let json = r#"[
            {
                "MonitoringLocationIdentifier": "USGS-05484500",
                "ActivityStartDate": "2026-02-01",
                "ActivityStartTime/Time": "08:00:00",
                "CharacteristicName": "Nitrate",
                "ResultMeasureValue": "6.3",
                "ResultMeasure/MeasureUnitCode": "mg/l",
                "LatitudeMeasure": "41.5328",
                "LongitudeMeasure": "-93.9522"
            }
        ]"#;
        let records = parse_wqp_json(json).unwrap();
        assert_eq!(records.len(), 1);
        assert!((records[0].value - 6.3).abs() < 0.001);
    }

    #[test]
    fn test_characteristic_mapping() {
        assert_eq!(
            characteristic_from_wqp_name("Nitrate"),
            Some(Characteristic::Nitrate)
        );
        assert_eq!(
            characteristic_from_wqp_name("Inorganic nitrogen (nitrate and nitrite)"),
            Some(Characteristic::Nitrate)
        );
        assert_eq!(
            characteristic_from_wqp_name("pH"),
            Some(Characteristic::Ph)
        );
        assert_eq!(
            characteristic_from_wqp_name("Turbidity"),
            Some(Characteristic::Turbidity)
        );
        assert_eq!(
            characteristic_from_wqp_name("Phosphorus"),
            Some(Characteristic::Phosphorus)
        );
        assert_eq!(characteristic_from_wqp_name("Color"), None);
    }
}
