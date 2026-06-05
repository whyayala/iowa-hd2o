use anyhow::{Context, Result};
use wq_core::parsers::sdwis::parse_sdwis_violations_xml;
use wq_core::types::SdwisViolation;

use super::get_with_retry;

/// DMWW Public Water System ID in EPA SDWIS.
const DMWW_PWSID: &str = "IA7727031";
const DMWW_NAME: &str = "DES MOINES WATER WORKS";

/// Fetch the DMWW system record from EPA Envirofacts to confirm it exists.
pub fn verify_system() -> Result<()> {
    let url = format!(
        "https://data.epa.gov/efservice/WATER_SYSTEM/PWSID/{DMWW_PWSID}/XML"
    );
    eprintln!("  GET {url}");
    let body = get_with_retry(&url, 3)
        .context("fetching SDWIS water system record")?;

    if !body.contains(DMWW_PWSID) {
        anyhow::bail!(
            "SDWIS response does not contain expected PWSID {DMWW_PWSID}. Response: {}",
            &body[..body.len().min(500)]
        );
    }

    Ok(())
}

/// Fetch compliance violations for DMWW from EPA Envirofacts SDWIS.
pub fn fetch_violations() -> Result<Vec<SdwisViolation>> {
    let url = format!(
        "https://data.epa.gov/efservice/VIOLATION/PWSID/{DMWW_PWSID}/XML"
    );
    eprintln!("  GET {url}");
    let body = get_with_retry(&url, 3)
        .context("fetching SDWIS violations")?;

    let violations = parse_sdwis_violations_xml(&body, DMWW_NAME)
        .context("parsing SDWIS violations XML")?;
    Ok(violations)
}

/// Fetch LCR (Lead and Copper Rule) sample results for DMWW.
/// These are treated-water compliance samples.
pub fn fetch_lcr_samples() -> Result<Vec<LcrSample>> {
    let url = format!(
        "https://data.epa.gov/efservice/LCR_SAMPLE_RESULT/PWSID/{DMWW_PWSID}/XML"
    );
    eprintln!("  GET {url}");
    let body = get_with_retry(&url, 3)
        .context("fetching SDWIS LCR samples")?;

    parse_lcr_xml(&body)
}

/// A Lead and Copper Rule sample result (treated water at the tap).
#[derive(Debug, Clone, serde::Serialize)]
pub struct LcrSample {
    pub pwsid: String,
    pub sample_id: String,
    pub contaminant_code: String,
    pub contaminant_name: String,
    pub sample_measure: f64,
    pub unit: String,
}

fn lcr_contaminant_name(code: &str) -> &str {
    match code {
        "PB90" => "Lead (90th percentile)",
        "CU90" => "Copper (90th percentile)",
        _ => "Unknown",
    }
}

fn parse_lcr_xml(raw: &str) -> Result<Vec<LcrSample>> {
    let mut samples = Vec::new();

    for block in raw.split("<lcr_sample_result>").skip(1) {
        let end = block.find("</lcr_sample_result>").unwrap_or(block.len());
        let block = &block[..end];

        let get = |tag: &str| -> String {
            let open = format!("<{tag}>");
            let close = format!("</{tag}>");
            block
                .find(&open)
                .and_then(|start| {
                    let val_start = start + open.len();
                    block[val_start..].find(&close).map(|end| {
                        block[val_start..val_start + end].trim().to_string()
                    })
                })
                .unwrap_or_default()
        };

        let measure_str = get("SAMPLE_MEASURE");
        let measure: f64 = match measure_str.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };

        let code = get("CONTAMINANT_CODE");
        samples.push(LcrSample {
            pwsid: get("PWSID"),
            sample_id: get("SAMPLE_ID"),
            contaminant_name: lcr_contaminant_name(&code).to_string(),
            contaminant_code: code,
            sample_measure: measure,
            unit: get("UNIT_OF_MEASURE"),
        });
    }

    Ok(samples)
}
