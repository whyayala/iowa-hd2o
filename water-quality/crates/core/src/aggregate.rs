use std::collections::BTreeMap;

use chrono_tz::America::Chicago;

use crate::types::{Characteristic, MonthlyRollup, Record};

/// Aggregate records into monthly rollups grouped by characteristic.
///
/// Groups by (characteristic, year-month in Central time), then computes
/// mean, min, max, and count for each bucket.
pub fn monthly_rollup(records: &[Record]) -> Vec<MonthlyRollup> {
    // BTreeMap for sorted output by (characteristic, year_month)
    let mut buckets: BTreeMap<(Characteristic, String), Vec<f64>> = BTreeMap::new();

    for r in records {
        // Convert timestamp to Central time to determine the calendar month
        let central = r.timestamp.with_timezone(&Chicago);
        let ym = central.format("%Y-%m").to_string();
        buckets
            .entry((r.characteristic, ym))
            .or_default()
            .push(r.value);
    }

    buckets
        .into_iter()
        .map(|((characteristic, year_month), values)| {
            let count = values.len();
            let sum: f64 = values.iter().sum();
            let mean = sum / count as f64;
            let min = values.iter().cloned().fold(f64::INFINITY, f64::min);
            let max = values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);

            MonthlyRollup {
                year_month,
                characteristic,
                mean,
                min,
                max,
                count,
            }
        })
        .collect()
}

/// Filter rollups to a single characteristic.
pub fn rollups_for_characteristic(
    rollups: &[MonthlyRollup],
    characteristic: Characteristic,
) -> Vec<&MonthlyRollup> {
    rollups
        .iter()
        .filter(|r| r.characteristic == characteristic)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Source, WaterType};
    use chrono::{TimeZone, Utc};

    fn make_record(month: u32, day: u32, value: f64) -> Record {
        let ts = Chicago
            .with_ymd_and_hms(2026, month, day, 12, 0, 0)
            .unwrap()
            .with_timezone(&Utc);
        Record {
            source: Source::UsgsNwis,
            water_type: WaterType::Raw,
            site_id: "05484500".into(),
            site_name: "Test".into(),
            timestamp: ts,
            characteristic: Characteristic::Nitrate,
            value,
            unit: "mg/L".into(),
            lat: None,
            lon: None,
        }
    }

    #[test]
    fn test_monthly_rollup() {
        let records = vec![
            make_record(1, 5, 4.0),
            make_record(1, 10, 6.0),
            make_record(1, 15, 8.0),
            make_record(2, 1, 12.0),
            make_record(2, 15, 10.0),
        ];

        let rollups = monthly_rollup(&records);
        assert_eq!(rollups.len(), 2);

        // January
        assert_eq!(rollups[0].year_month, "2026-01");
        assert!((rollups[0].mean - 6.0).abs() < 0.001);
        assert!((rollups[0].min - 4.0).abs() < 0.001);
        assert!((rollups[0].max - 8.0).abs() < 0.001);
        assert_eq!(rollups[0].count, 3);

        // February
        assert_eq!(rollups[1].year_month, "2026-02");
        assert!((rollups[1].mean - 11.0).abs() < 0.001);
        assert!((rollups[1].min - 10.0).abs() < 0.001);
        assert!((rollups[1].max - 12.0).abs() < 0.001);
        assert_eq!(rollups[1].count, 2);
    }

    #[test]
    fn test_filter_by_characteristic() {
        let rollups = vec![
            MonthlyRollup {
                year_month: "2026-01".into(),
                characteristic: Characteristic::Nitrate,
                mean: 5.0,
                min: 3.0,
                max: 7.0,
                count: 10,
            },
            MonthlyRollup {
                year_month: "2026-01".into(),
                characteristic: Characteristic::Ph,
                mean: 7.2,
                min: 6.8,
                max: 7.6,
                count: 5,
            },
        ];

        let nitrate = rollups_for_characteristic(&rollups, Characteristic::Nitrate);
        assert_eq!(nitrate.len(), 1);
        assert_eq!(nitrate[0].characteristic, Characteristic::Nitrate);
    }
}
