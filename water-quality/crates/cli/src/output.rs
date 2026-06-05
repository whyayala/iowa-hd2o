use anyhow::{Context, Result};
use std::path::Path;

use wq_core::types::Record;

/// Write any serializable value as pretty-printed JSON.
pub fn write_json<T: serde::Serialize>(data: &T, path: &Path) -> Result<()> {
    let json = serde_json::to_string_pretty(data)
        .context("serializing to JSON")?;
    std::fs::write(path, json)
        .with_context(|| format!("writing {}", path.display()))?;
    eprintln!("  Wrote {}", path.display());
    Ok(())
}

/// Write records as a flat CSV file.
pub fn write_csv(records: &[Record], path: &Path) -> Result<()> {
    let mut wtr = csv::Writer::from_path(path)
        .with_context(|| format!("creating CSV writer for {}", path.display()))?;

    // Write header
    wtr.write_record([
        "source",
        "water_type",
        "site_id",
        "site_name",
        "timestamp",
        "characteristic",
        "value",
        "unit",
        "lat",
        "lon",
    ])?;

    for r in records {
        let source = serde_json::to_value(&r.source)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();
        let water_type = serde_json::to_value(&r.water_type)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();
        let characteristic = serde_json::to_value(&r.characteristic)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();

        wtr.write_record([
            &source,
            &water_type,
            &r.site_id,
            &r.site_name,
            &r.timestamp.to_rfc3339(),
            &characteristic,
            &r.value.to_string(),
            &r.unit,
            &r.lat.map(|v| v.to_string()).unwrap_or_default(),
            &r.lon.map(|v| v.to_string()).unwrap_or_default(),
        ])?;
    }

    wtr.flush()?;
    eprintln!("  Wrote {}", path.display());
    Ok(())
}
