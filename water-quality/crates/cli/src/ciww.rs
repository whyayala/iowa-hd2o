//! Curated treated (finished) water nitrate data for the DMWW service area.
//!
//! ⚠️ THIS IS A MANUALLY CURATED DATASET, NOT A LIVE API. ⚠️
//!
//! Treated-water nitrate is not exposed by any machine-readable public API. The two
//! available sources are both human-facing prose / image PDFs, so per CLAUDE.md's guidance
//! the fragile data is isolated here, clearly labeled, with provenance recorded.
//!
//! Sources & provenance (captured 2026-06-08):
//!
//! 1. Central Iowa Water Works (CIWW) "Stage III Daily Updates"
//!    <https://ciww.gov/stage-iii-daily-updates/>
//!    Daily finished-water nitrate (mg/L as N) for the two DMWW treatment plants —
//!    Fleur Drive and L.D. McMullen — published as narrative paragraphs during watering-
//!    restriction (Stage III) periods. The readings below were transcribed from that page
//!    for the June–July 2025 high-nitrate season. CIWW is the regional consolidation DMWW
//!    now belongs to; these are the finished-water numbers DMWW produces.
//!
//! 2. DMWW annual Consumer Confidence Reports (CCR / Water Quality Reports)
//!    e.g. <https://cms9files.revize.com/desmoineswater/2024DMWWCCR.pdf>
//!    The detected-contaminants tables are embedded *images*, so they cannot be parsed
//!    programmatically — values must be transcribed by hand. Only verified figures are
//!    seeded below; extend `ccr_annual_highs()` as more CCRs are transcribed.
//!
//! To refresh: re-read the CIWW Stage III page (and the latest CCR PDF), transcribe new
//! dated readings into the tables below, and re-run `wq --source ciww`.

use chrono::{NaiveDate, TimeZone, Utc};
use chrono_tz::America::Chicago;
use wq_core::types::{Characteristic, Record, Source, WaterType};

const FLEUR_ID: &str = "FLEUR";
const FLEUR_NAME: &str = "Fleur Drive Treatment Plant";
const MCMULLEN_ID: &str = "MCMULLEN";
const MCMULLEN_NAME: &str = "L.D. McMullen Treatment Plant";

/// CIWW daily finished-water nitrate readings, transcribed from the Stage III daily
/// updates page (June–July 2025). Tuple = (date, Fleur Drive mg/L, McMullen mg/L).
/// `None` means that plant's value was not listed for that date.
const CIWW_DAILY: &[(&str, Option<f64>, Option<f64>)] = &[
    ("2025-06-18", Some(8.05), None),
    ("2025-06-19", Some(8.05), Some(8.29)),
    ("2025-06-20", Some(8.11), Some(7.93)),
    ("2025-06-21", Some(7.60), Some(8.09)),
    ("2025-06-22", Some(8.19), Some(7.98)),
    ("2025-06-23", Some(8.24), Some(8.00)),
    ("2025-06-24", Some(8.01), Some(8.00)),
    ("2025-06-25", Some(7.83), Some(7.27)),
    ("2025-06-26", Some(7.81), Some(7.38)),
    ("2025-06-27", Some(8.68), Some(6.43)),
    ("2025-06-28", Some(8.39), Some(6.58)),
    ("2025-06-29", Some(7.90), Some(6.89)),
    ("2025-06-30", Some(7.21), Some(7.21)),
    ("2025-07-01", Some(7.51), Some(7.25)),
    ("2025-07-02", Some(7.41), Some(7.57)),
    ("2025-07-03", Some(7.71), Some(7.57)),
    ("2025-07-04", Some(7.83), Some(7.51)),
    ("2025-07-07", Some(7.14), Some(6.98)),
    ("2025-07-08", Some(7.56), Some(6.93)),
    ("2025-07-09", Some(7.47), Some(6.84)),
    ("2025-07-10", Some(7.74), Some(6.78)),
    ("2025-07-11", Some(8.19), Some(6.70)),
    ("2025-07-12", Some(7.95), Some(6.84)),
    ("2025-07-13", Some(7.56), Some(5.87)),
    ("2025-07-14", Some(7.74), Some(6.66)),
    ("2025-07-15", Some(7.73), Some(6.96)),
    ("2025-07-16", Some(7.77), Some(7.22)),
    ("2025-07-17", Some(7.30), Some(7.15)),
    ("2025-07-18", Some(7.36), Some(8.19)),
    ("2025-07-19", Some(7.52), Some(8.00)),
    ("2025-07-20", Some(7.53), Some(6.15)),
    ("2025-07-21", Some(7.02), Some(5.85)),
    ("2025-07-22", Some(7.01), Some(5.84)),
    ("2025-07-23", Some(7.75), Some(6.01)),
    ("2025-07-25", Some(6.97), Some(7.89)),
    ("2025-07-26", Some(6.97), Some(7.89)),
    ("2025-07-27", Some(6.84), Some(8.08)),
    ("2025-07-28", Some(7.37), Some(8.38)),
    ("2025-07-30", Some(7.48), Some(8.68)),
];

/// Verified CCR / seasonal annual-high finished-water nitrate markers.
/// Tuple = (representative date, plant site_id, plant name, mg/L, note).
/// Seeded with verified values only; extend as more CCR PDFs are transcribed.
const CCR_ANNUAL_HIGHS: &[(&str, &str, &str, f64)] = &[
    // 2024 Fleur Drive seasonal high (Iowa Capital Dispatch analysis of CIWW data).
    ("2024-07-01", FLEUR_ID, FLEUR_NAME, 8.97),
];

/// Build a single treated-nitrate Record at noon Central on the given date.
fn treated_record(source: Source, date: &str, site_id: &str, site_name: &str, value: f64) -> Option<Record> {
    let naive = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?.and_hms_opt(12, 0, 0)?;
    let timestamp = Chicago.from_local_datetime(&naive).earliest()?.with_timezone(&Utc);
    Some(Record {
        source,
        water_type: WaterType::Treated,
        site_id: site_id.to_string(),
        site_name: site_name.to_string(),
        timestamp,
        characteristic: Characteristic::Nitrate,
        value,
        unit: "mg/L".to_string(),
        lat: None,
        lon: None,
    })
}

/// All curated treated-nitrate records: CIWW daily plant readings + CCR annual highs.
pub fn treated_nitrate_records() -> Vec<Record> {
    let mut records = Vec::new();

    for &(date, fleur, mcmullen) in CIWW_DAILY {
        if let Some(v) = fleur {
            if let Some(r) = treated_record(Source::Ciww, date, FLEUR_ID, FLEUR_NAME, v) {
                records.push(r);
            }
        }
        if let Some(v) = mcmullen {
            if let Some(r) = treated_record(Source::Ciww, date, MCMULLEN_ID, MCMULLEN_NAME, v) {
                records.push(r);
            }
        }
    }

    for &(date, site_id, site_name, value) in CCR_ANNUAL_HIGHS {
        if let Some(r) = treated_record(Source::DmwwCcr, date, site_id, site_name, value) {
            records.push(r);
        }
    }

    records
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_treated_records_built() {
        let records = treated_nitrate_records();
        // Most CIWW days have both plants; plus the CCR marker.
        assert!(records.len() > 60, "expected many treated records, got {}", records.len());

        // Every record is treated nitrate in mg/L.
        for r in &records {
            assert_eq!(r.water_type, WaterType::Treated);
            assert_eq!(r.characteristic, Characteristic::Nitrate);
            assert_eq!(r.unit, "mg/L");
            assert!(r.value > 0.0 && r.value < 15.0);
        }

        // Both plants and both sources are represented.
        assert!(records.iter().any(|r| r.site_id == FLEUR_ID && r.source == Source::Ciww));
        assert!(records.iter().any(|r| r.site_id == MCMULLEN_ID && r.source == Source::Ciww));
        assert!(records.iter().any(|r| r.source == Source::DmwwCcr));
    }
}
