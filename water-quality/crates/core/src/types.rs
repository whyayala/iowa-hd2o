use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The data source a record originated from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    UsgsNwis,
    Wqp,
    Sdwis,
    /// Central Iowa Water Works — curated finished-water (treated) readings.
    Ciww,
    /// DMWW annual Consumer Confidence Report — curated treated-water values.
    DmwwCcr,
}

/// Whether this measurement is from raw (untreated) or treated water.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaterType {
    /// Raw/source water — measured in the river, lake, or stream before treatment
    Raw,
    /// Treated/finished water — measured after treatment at a public water system
    Treated,
    /// Unknown or not classifiable
    Unknown,
}

/// Recognized water-quality characteristics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Characteristic {
    Nitrate,
    Ph,
    Turbidity,
    Discharge,
    Phosphorus,
}

impl Characteristic {
    /// Canonical unit string for this characteristic.
    pub fn unit(&self) -> &'static str {
        match self {
            Characteristic::Nitrate => "mg/L",
            Characteristic::Ph => "unitless",
            Characteristic::Turbidity => "NTU",
            Characteristic::Discharge => "cfs",
            Characteristic::Phosphorus => "mg/L",
        }
    }

    /// EPA Maximum Contaminant Level, if one exists.
    pub fn mcl(&self) -> Option<f64> {
        match self {
            Characteristic::Nitrate => Some(10.0),
            _ => None,
        }
    }

    /// Display name for the UI.
    pub fn display_name(&self) -> &'static str {
        match self {
            Characteristic::Nitrate => "Nitrate (as N)",
            Characteristic::Ph => "pH",
            Characteristic::Turbidity => "Turbidity",
            Characteristic::Discharge => "Discharge",
            Characteristic::Phosphorus => "Phosphorus",
        }
    }
}

/// A single normalized water-quality observation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub source: Source,
    pub water_type: WaterType,
    pub site_id: String,
    pub site_name: String,
    pub timestamp: DateTime<Utc>,
    pub characteristic: Characteristic,
    pub value: f64,
    pub unit: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

/// A SDWIS compliance violation for a public water system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdwisViolation {
    pub pwsid: String,
    pub pws_name: String,
    pub contaminant_code: String,
    pub contaminant_name: String,
    pub violation_code: String,
    pub violation_category: String,
    pub compliance_begin: String,
    pub compliance_end: String,
    pub is_health_based: bool,
}

/// Monthly aggregation of records for a single characteristic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyRollup {
    pub year_month: String, // "2026-01"
    pub characteristic: Characteristic,
    pub mean: f64,
    pub min: f64,
    pub max: f64,
    pub count: usize,
}

/// A gap in a time series, identified by two bounding timestamps.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gap {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub duration_hours: f64,
}

/// A record flagged for exceeding a threshold.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThresholdFlag {
    pub record: Record,
    pub threshold: f64,
}

/// Trait for source-specific parsers. Each source implements this to convert
/// raw API response text into normalized Records.
pub trait SourceParser {
    fn parse(&self, raw: &str) -> Result<Vec<Record>, crate::parsers::ParseError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_source_serde_roundtrip() {
        for (src, expected) in [
            (Source::UsgsNwis, "\"usgs_nwis\""),
            (Source::Wqp, "\"wqp\""),
            (Source::Sdwis, "\"sdwis\""),
            (Source::Ciww, "\"ciww\""),
            (Source::DmwwCcr, "\"dmww_ccr\""),
        ] {
            let json = serde_json::to_string(&src).unwrap();
            assert_eq!(json, expected);
            let back: Source = serde_json::from_str(&json).unwrap();
            assert_eq!(back, src);
        }
    }

    #[test]
    fn test_water_type_treated_serde() {
        assert_eq!(serde_json::to_string(&WaterType::Treated).unwrap(), "\"treated\"");
    }
}
