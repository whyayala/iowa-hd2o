use anyhow::{Context, Result};
use wq_core::parsers::wqp::parse_wqp_csv;
use wq_core::types::Record;

use super::get_with_retry;

/// Characteristics to pull from WQP.
const CHARACTERISTICS: &[&str] = &["Nitrate", "pH", "Phosphorus", "Turbidity"];

/// Fetch WQP result data for Polk County, Iowa (US:19:153).
/// Pulls each characteristic separately to keep response sizes manageable
/// and to isolate failures.
pub fn fetch_results() -> Result<Vec<Record>> {
    let mut all_records = Vec::new();

    for char_name in CHARACTERISTICS {
        eprintln!("  Fetching WQP results for {char_name}...");
        let url = format!(
            "https://www.waterqualitydata.us/data/Result/search?countycode=US:19:153&characteristicName={char_name}&mimeType=csv&zip=no&sorted=no&startDateLo=01-01-2025"
        );
        eprintln!("  GET {url}");

        let body = match get_with_retry(&url, 3) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("  WARNING: failed to fetch WQP {char_name}: {e}");
                continue;
            }
        };

        // Validate CSV header
        if !body.contains("CharacteristicName") {
            anyhow::bail!(
                "WQP response for {char_name} does not look like expected CSV. First 500 chars: {}",
                &body[..body.len().min(500)]
            );
        }

        let records = parse_wqp_csv(&body)
            .with_context(|| format!("parsing WQP CSV for {char_name}"))?;
        eprintln!("    -> {} records", records.len());
        all_records.extend(records);
    }

    Ok(all_records)
}
