use std::collections::HashMap;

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
///
/// The measurement values live in `LCR_SAMPLE_RESULT` but the sampling dates live in the
/// related `LCR_SAMPLE` table; both are keyed by `SAMPLE_ID`, so we fetch both and join.
pub fn fetch_lcr_samples() -> Result<Vec<LcrSample>> {
    let result_url = format!(
        "https://data.epa.gov/efservice/LCR_SAMPLE_RESULT/PWSID/{DMWW_PWSID}/XML"
    );
    eprintln!("  GET {result_url}");
    let result_body = get_with_retry(&result_url, 3)
        .context("fetching SDWIS LCR sample results")?;

    // Sampling dates come from the parent LCR_SAMPLE table.
    let dates = match fetch_lcr_dates() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("  WARNING: could not fetch LCR sampling dates: {e}");
            HashMap::new()
        }
    };

    Ok(parse_lcr_results_xml(&result_body, &dates))
}

/// Fetch the `LCR_SAMPLE` table and build a `SAMPLE_ID -> sampling_end_date` map.
fn fetch_lcr_dates() -> Result<HashMap<String, String>> {
    let url = format!("https://data.epa.gov/efservice/LCR_SAMPLE/PWSID/{DMWW_PWSID}/XML");
    eprintln!("  GET {url}");
    let body = get_with_retry(&url, 3).context("fetching SDWIS LCR sample dates")?;
    Ok(parse_lcr_dates_xml(&body))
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
    /// Sampling-period end date (YYYY-MM-DD), joined from the LCR_SAMPLE table.
    /// Empty if no matching date was found.
    pub sampling_end_date: String,
}

fn lcr_contaminant_name(code: &str) -> &str {
    match code {
        "PB90" => "Lead (90th percentile)",
        "CU90" => "Copper (90th percentile)",
        _ => "Unknown",
    }
}

/// Extract the text content of `<tag>...</tag>` from a flat XML block.
fn xml_tag(block: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    block
        .find(&open)
        .and_then(|start| {
            let val_start = start + open.len();
            block[val_start..]
                .find(&close)
                .map(|end| block[val_start..val_start + end].trim().to_string())
        })
        .unwrap_or_default()
}

/// Parse the `LCR_SAMPLE` table into a `SAMPLE_ID -> sampling_end_date` map.
/// Dates are truncated from `YYYY-MM-DD HH:MM:SS` to `YYYY-MM-DD`.
fn parse_lcr_dates_xml(raw: &str) -> HashMap<String, String> {
    let mut dates = HashMap::new();
    for block in raw.split("<lcr_sample>").skip(1) {
        let end = block.find("</lcr_sample>").unwrap_or(block.len());
        let block = &block[..end];
        let sample_id = xml_tag(block, "SAMPLE_ID");
        let date = xml_tag(block, "SAMPLING_END_DATE");
        let date = date.split(' ').next().unwrap_or("").to_string();
        if !sample_id.is_empty() {
            dates.insert(sample_id, date);
        }
    }
    dates
}

/// Parse `LCR_SAMPLE_RESULT` rows, joining each to its sampling date by `SAMPLE_ID`.
fn parse_lcr_results_xml(raw: &str, dates: &HashMap<String, String>) -> Vec<LcrSample> {
    let mut samples = Vec::new();

    for block in raw.split("<lcr_sample_result>").skip(1) {
        let end = block.find("</lcr_sample_result>").unwrap_or(block.len());
        let block = &block[..end];

        let measure_str = xml_tag(block, "SAMPLE_MEASURE");
        let measure: f64 = match measure_str.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };

        let code = xml_tag(block, "CONTAMINANT_CODE");
        let sample_id = xml_tag(block, "SAMPLE_ID");
        let sampling_end_date = dates.get(&sample_id).cloned().unwrap_or_default();
        samples.push(LcrSample {
            pwsid: xml_tag(block, "PWSID"),
            contaminant_name: lcr_contaminant_name(&code).to_string(),
            contaminant_code: code,
            sample_measure: measure,
            unit: xml_tag(block, "UNIT_OF_MEASURE"),
            sample_id,
            sampling_end_date,
        });
    }

    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESULT_XML: &str = r#"<?xml version="1.0"?>
<lcr_sample_resultList>
  <lcr_sample_result>
    <PWSID>IA7727031</PWSID>
    <SAMPLE_ID>IA43403</SAMPLE_ID>
    <CONTAMINANT_CODE>PB90</CONTAMINANT_CODE>
    <SAMPLE_MEASURE>0E-9</SAMPLE_MEASURE>
    <UNIT_OF_MEASURE>mg/L</UNIT_OF_MEASURE>
  </lcr_sample_result>
  <lcr_sample_result>
    <PWSID>IA7727031</PWSID>
    <SAMPLE_ID>IA43633</SAMPLE_ID>
    <CONTAMINANT_CODE>PB90</CONTAMINANT_CODE>
    <SAMPLE_MEASURE>0.012</SAMPLE_MEASURE>
    <UNIT_OF_MEASURE>mg/L</UNIT_OF_MEASURE>
  </lcr_sample_result>
</lcr_sample_resultList>"#;

    const SAMPLE_XML: &str = r#"<?xml version="1.0"?>
<lcr_sampleList>
  <lcr_sample>
    <PWSID>IA7727031</PWSID>
    <SAMPLE_ID>IA43403</SAMPLE_ID>
    <SAMPLING_END_DATE>2017-12-31 00:00:00</SAMPLING_END_DATE>
  </lcr_sample>
  <lcr_sample>
    <PWSID>IA7727031</PWSID>
    <SAMPLE_ID>IA43633</SAMPLE_ID>
    <SAMPLING_END_DATE>2018-06-30 00:00:00</SAMPLING_END_DATE>
  </lcr_sample>
</lcr_sampleList>"#;

    #[test]
    fn test_lcr_join_dates() {
        let dates = parse_lcr_dates_xml(SAMPLE_XML);
        assert_eq!(dates.get("IA43403").map(String::as_str), Some("2017-12-31"));

        let samples = parse_lcr_results_xml(RESULT_XML, &dates);
        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0].sample_id, "IA43403");
        assert_eq!(samples[0].sampling_end_date, "2017-12-31");
        assert!((samples[0].sample_measure - 0.0).abs() < f64::EPSILON);
        assert_eq!(samples[1].sampling_end_date, "2018-06-30");
        assert!((samples[1].sample_measure - 0.012).abs() < 1e-9);
    }

    #[test]
    fn test_lcr_missing_date() {
        let dates = HashMap::new();
        let samples = parse_lcr_results_xml(RESULT_XML, &dates);
        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0].sampling_end_date, "");
    }
}
