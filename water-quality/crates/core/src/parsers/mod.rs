pub mod sdwis;
pub mod usgs_nwis;
pub mod wqp;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("CSV parse error: {0}")]
    Csv(#[from] csv::Error),

    #[error("unexpected schema: {0}")]
    Schema(String),

    #[error("timestamp parse error: {0}")]
    Timestamp(String),
}
