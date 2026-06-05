use anyhow::{Context, Result};
use wq_core::parsers::usgs_nwis::parse_nwis_json;
use wq_core::types::Record;

use super::get_with_retry;

/// All USGS parameter codes we care about.
const PARAM_CODES: &str = "00060,99133,00400,63680,00665";

/// Fetch instantaneous (real-time, ~15 min interval) values from USGS NWIS.
/// Returns data for the last `days` days.
pub fn fetch_instantaneous(site: &str, days: u32) -> Result<Vec<Record>> {
    let url = format!(
        "https://waterservices.usgs.gov/nwis/iv/?sites={site}&parameterCd={PARAM_CODES}&period=P{days}D&format=json"
    );
    eprintln!("  GET {url}");
    let body = get_with_retry(&url, 3)
        .context("fetching USGS instantaneous values")?;

    // Validate we got the expected schema before parsing
    if !body.contains("\"timeSeries\"") {
        anyhow::bail!(
            "USGS IV response does not contain expected timeSeries key. First 500 chars: {}",
            &body[..body.len().min(500)]
        );
    }

    let records = parse_nwis_json(&body)
        .context("parsing USGS NWIS instantaneous values")?;
    Ok(records)
}

/// Fetch daily values from USGS NWIS for the trailing 12 months.
pub fn fetch_daily(site: &str) -> Result<Vec<Record>> {
    let url = format!(
        "https://waterservices.usgs.gov/nwis/dv/?sites={site}&parameterCd={PARAM_CODES}&period=P365D&format=json"
    );
    eprintln!("  GET {url}");
    let body = get_with_retry(&url, 3)
        .context("fetching USGS daily values")?;

    if !body.contains("\"timeSeries\"") {
        anyhow::bail!(
            "USGS DV response does not contain expected timeSeries key. First 500 chars: {}",
            &body[..body.len().min(500)]
        );
    }

    let records = parse_nwis_json(&body)
        .context("parsing USGS NWIS daily values")?;
    Ok(records)
}
