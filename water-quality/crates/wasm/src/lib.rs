use wasm_bindgen::prelude::*;

use wq_core::aggregate::monthly_rollup;
use wq_core::gaps::{detect_gaps, flag_threshold_exceedances};
use wq_core::normalize::normalize;
use wq_core::types::Record;

/// Initialize the WASM module. Call once on page load.
/// Installs the panic hook so Rust panics appear as readable console errors.
#[wasm_bindgen]
pub fn init() {
    console_error_panic_hook::set_once();
}

/// Normalize raw records JSON and return cleaned JSON.
/// Input: JSON array of Record objects.
/// Output: JSON array of normalized Record objects.
#[wasm_bindgen]
pub fn normalize_records(raw_json: &str) -> Result<String, JsValue> {
    let records: Vec<Record> = serde_json::from_str(raw_json)
        .map_err(|e| JsValue::from_str(&format!("JSON parse error: {e}")))?;
    let normalized = normalize(records);
    serde_json::to_string(&normalized)
        .map_err(|e| JsValue::from_str(&format!("JSON serialize error: {e}")))
}

/// Compute monthly rollups from a JSON array of Record objects.
/// Returns JSON array of MonthlyRollup objects.
#[wasm_bindgen]
pub fn aggregate_monthly(raw_json: &str) -> Result<String, JsValue> {
    let records: Vec<Record> = serde_json::from_str(raw_json)
        .map_err(|e| JsValue::from_str(&format!("JSON parse error: {e}")))?;
    let normalized = normalize(records);
    let rollups = monthly_rollup(&normalized);
    serde_json::to_string(&rollups)
        .map_err(|e| JsValue::from_str(&format!("JSON serialize error: {e}")))
}

/// Detect gaps in the time series. Returns JSON array of Gap objects.
/// `max_gap_hours` is the minimum gap duration (in hours) to report.
#[wasm_bindgen]
pub fn find_gaps(raw_json: &str, max_gap_hours: f64) -> Result<String, JsValue> {
    let records: Vec<Record> = serde_json::from_str(raw_json)
        .map_err(|e| JsValue::from_str(&format!("JSON parse error: {e}")))?;
    let max_gap = chrono::Duration::minutes((max_gap_hours * 60.0) as i64);
    let gaps = detect_gaps(&records, max_gap);
    serde_json::to_string(&gaps)
        .map_err(|e| JsValue::from_str(&format!("JSON serialize error: {e}")))
}

/// Flag records exceeding regulatory thresholds.
/// Returns JSON array of ThresholdFlag objects.
#[wasm_bindgen]
pub fn check_thresholds(raw_json: &str) -> Result<String, JsValue> {
    let records: Vec<Record> = serde_json::from_str(raw_json)
        .map_err(|e| JsValue::from_str(&format!("JSON parse error: {e}")))?;
    let flags = flag_threshold_exceedances(&records);
    serde_json::to_string(&flags)
        .map_err(|e| JsValue::from_str(&format!("JSON serialize error: {e}")))
}

/// Filter records to a single characteristic.
/// Returns JSON array of Record objects matching the given characteristic name
/// (e.g. "nitrate", "ph", "turbidity", "discharge", "phosphorus").
#[wasm_bindgen]
pub fn filter_by_characteristic(raw_json: &str, characteristic: &str) -> Result<String, JsValue> {
    let records: Vec<Record> = serde_json::from_str(raw_json)
        .map_err(|e| JsValue::from_str(&format!("JSON parse error: {e}")))?;

    let target: wq_core::Characteristic = serde_json::from_str(&format!("\"{characteristic}\""))
        .map_err(|e| JsValue::from_str(&format!("Unknown characteristic '{characteristic}': {e}")))?;

    let filtered: Vec<&Record> = records
        .iter()
        .filter(|r| r.characteristic == target)
        .collect();

    serde_json::to_string(&filtered)
        .map_err(|e| JsValue::from_str(&format!("JSON serialize error: {e}")))
}

/// Filter monthly rollups to a single characteristic.
#[wasm_bindgen]
pub fn filter_rollups_by_characteristic(rollups_json: &str, characteristic: &str) -> Result<String, JsValue> {
    let rollups: Vec<wq_core::MonthlyRollup> = serde_json::from_str(rollups_json)
        .map_err(|e| JsValue::from_str(&format!("JSON parse error: {e}")))?;

    let target: wq_core::Characteristic = serde_json::from_str(&format!("\"{characteristic}\""))
        .map_err(|e| JsValue::from_str(&format!("Unknown characteristic '{characteristic}': {e}")))?;

    let filtered: Vec<&wq_core::MonthlyRollup> = rollups
        .iter()
        .filter(|r| r.characteristic == target)
        .collect();

    serde_json::to_string(&filtered)
        .map_err(|e| JsValue::from_str(&format!("JSON serialize error: {e}")))
}
