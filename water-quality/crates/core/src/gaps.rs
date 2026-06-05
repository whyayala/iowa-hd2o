use crate::types::{Characteristic, Gap, Record, ThresholdFlag};
use chrono::Duration;
use std::collections::HashMap;

/// Detect gaps in time-series data.
///
/// A gap is defined as a period longer than `max_gap` between consecutive
/// readings for the same characteristic. Records must be sorted by timestamp.
pub fn detect_gaps(records: &[Record], max_gap: Duration) -> Vec<Gap> {
    // Group records by characteristic, then find gaps within each group
    let mut by_char: HashMap<Characteristic, Vec<&Record>> = HashMap::new();
    for r in records {
        by_char.entry(r.characteristic).or_default().push(r);
    }

    let mut gaps = Vec::new();
    for (_char, mut recs) in by_char {
        recs.sort_by_key(|r| r.timestamp);
        for window in recs.windows(2) {
            let dt = window[1].timestamp - window[0].timestamp;
            if dt > max_gap {
                gaps.push(Gap {
                    start: window[0].timestamp,
                    end: window[1].timestamp,
                    duration_hours: dt.num_minutes() as f64 / 60.0,
                });
            }
        }
    }

    gaps.sort_by_key(|g| g.start);
    gaps
}

/// Flag records that exceed a threshold for their characteristic.
pub fn flag_threshold_exceedances(records: &[Record]) -> Vec<ThresholdFlag> {
    records
        .iter()
        .filter_map(|r| {
            r.characteristic.mcl().and_then(|mcl| {
                if r.value > mcl {
                    Some(ThresholdFlag {
                        record: r.clone(),
                        threshold: mcl,
                    })
                } else {
                    None
                }
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Source, WaterType};
    use chrono::{Duration, TimeZone, Utc};

    fn make_record(hour: u32, value: f64) -> Record {
        Record {
            source: Source::UsgsNwis,
            water_type: WaterType::Raw,
            site_id: "test".into(),
            site_name: "Test".into(),
            timestamp: Utc.with_ymd_and_hms(2026, 5, 1, hour, 0, 0).unwrap(),
            characteristic: Characteristic::Nitrate,
            value,
            unit: "mg/L".into(),
            lat: None,
            lon: None,
        }
    }

    #[test]
    fn test_detect_gaps() {
        let records = vec![
            make_record(0, 5.0),
            make_record(1, 5.1),
            // 6-hour gap
            make_record(7, 5.2),
            make_record(8, 5.3),
        ];
        let gaps = detect_gaps(&records, Duration::hours(2));
        assert_eq!(gaps.len(), 1);
        assert!((gaps[0].duration_hours - 6.0).abs() < 0.01);
    }

    #[test]
    fn test_no_gaps() {
        let records = vec![
            make_record(0, 5.0),
            make_record(1, 5.1),
            make_record(2, 5.2),
        ];
        let gaps = detect_gaps(&records, Duration::hours(2));
        assert!(gaps.is_empty());
    }

    #[test]
    fn test_threshold_flags() {
        let records = vec![
            make_record(0, 5.0),
            make_record(1, 10.5), // Over 10 mg/L MCL
            make_record(2, 9.9),
            make_record(3, 11.0), // Over
        ];
        let flags = flag_threshold_exceedances(&records);
        assert_eq!(flags.len(), 2);
        assert!((flags[0].record.value - 10.5).abs() < 0.001);
        assert!((flags[1].record.value - 11.0).abs() < 0.001);
    }
}
