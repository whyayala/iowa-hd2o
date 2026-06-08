mod ciww;
mod fetch;
mod output;

use anyhow::{Context, Result};
use clap::Parser;
use std::path::PathBuf;

use wq_core::normalize::normalize;
use wq_core::aggregate::monthly_rollup;

#[derive(Parser)]
#[command(name = "wq", about = "Des Moines Water Quality Data Puller")]
struct Cli {
    /// Data source to fetch: usgs, wqp, sdwis, ciww, or all (default)
    #[arg(long, default_value = "all")]
    source: String,

    /// Output directory for JSON/CSV files
    #[arg(long, default_value = "web")]
    output_dir: PathBuf,

    /// USGS site ID
    #[arg(long, default_value = "05484500")]
    site: String,

    /// Number of days for recent data (USGS instantaneous values)
    #[arg(long, default_value = "14")]
    recent_days: u32,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    std::fs::create_dir_all(&cli.output_dir)
        .context("creating output directory")?;

    let mut all_records = Vec::new();
    let mut recent_records = Vec::new();
    let mut treated_records = Vec::new();

    let sources: Vec<&str> = match cli.source.as_str() {
        "all" => vec!["usgs", "wqp", "sdwis", "ciww"],
        other => vec![other],
    };

    for source in &sources {
        match *source {
            "usgs" => {
                eprintln!("Fetching USGS NWIS instantaneous values for site {}...", cli.site);
                match fetch::usgs::fetch_instantaneous(&cli.site, cli.recent_days) {
                    Ok(records) => {
                        eprintln!("  -> {} records from USGS IV", records.len());
                        recent_records.extend(records.clone());
                        all_records.extend(records);
                    }
                    Err(e) => {
                        eprintln!("  ERROR fetching USGS IV: {e}");
                        std::process::exit(1);
                    }
                }

                eprintln!("Fetching USGS NWIS daily values for site {} (12 months)...", cli.site);
                match fetch::usgs::fetch_daily(&cli.site) {
                    Ok(records) => {
                        eprintln!("  -> {} records from USGS DV", records.len());
                        all_records.extend(records);
                    }
                    Err(e) => {
                        eprintln!("  ERROR fetching USGS DV: {e}");
                        std::process::exit(1);
                    }
                }
            }
            "wqp" => {
                eprintln!("Fetching WQP results for Polk County (US:19:153)...");
                match fetch::wqp::fetch_results() {
                    Ok(records) => {
                        eprintln!("  -> {} records from WQP", records.len());
                        all_records.extend(records);
                    }
                    Err(e) => {
                        eprintln!("  ERROR fetching WQP: {e}");
                        std::process::exit(1);
                    }
                }
            }
            "sdwis" => {
                eprintln!("Fetching SDWIS compliance data for DMWW (IA7727031)...");
                match fetch::sdwis::verify_system() {
                    Ok(()) => eprintln!("  -> DMWW system record verified"),
                    Err(e) => {
                        eprintln!("  WARNING: could not verify DMWW system: {e}");
                    }
                }

                match fetch::sdwis::fetch_violations() {
                    Ok(violations) => {
                        eprintln!("  -> {} violations from SDWIS", violations.len());
                        let viol_path = cli.output_dir.join("violations.json");
                        output::write_json(&violations, &viol_path)
                            .context("writing violations.json")?;
                    }
                    Err(e) => {
                        eprintln!("  WARNING: failed to fetch SDWIS violations: {e}");
                    }
                }

                match fetch::sdwis::fetch_lcr_samples() {
                    Ok(samples) => {
                        eprintln!("  -> {} LCR samples from SDWIS (treated water)", samples.len());
                        let lcr_path = cli.output_dir.join("lcr_samples.json");
                        output::write_json(&samples, &lcr_path)
                            .context("writing lcr_samples.json")?;
                    }
                    Err(e) => {
                        eprintln!("  WARNING: failed to fetch SDWIS LCR samples: {e}");
                    }
                }
            }
            "ciww" => {
                eprintln!("Loading curated CIWW/CCR treated-water nitrate (Fleur Drive + McMullen)...");
                let records = ciww::treated_nitrate_records();
                eprintln!("  -> {} curated treated-water records", records.len());
                treated_records.extend(records);
            }
            other => {
                eprintln!("Unknown source: {other}. Use usgs, wqp, sdwis, ciww, or all.");
                std::process::exit(1);
            }
        }
    }

    // Normalize all records. Treated (CIWW/CCR) records are kept in a SEPARATE dataset:
    // monthly_rollup buckets by (characteristic, year-month) only, so mixing treated nitrate
    // into all_records would corrupt the raw-water historical rollup.
    eprintln!("Normalizing {} total records...", all_records.len());
    let all_records = normalize(all_records);
    let recent_records = normalize(recent_records);
    let treated_records = normalize(treated_records);
    eprintln!("  -> {} records after normalization", all_records.len());

    // Compute monthly rollups
    let rollups = monthly_rollup(&all_records);
    eprintln!("  -> {} monthly rollup buckets", rollups.len());

    // Write outputs
    let out = &cli.output_dir;

    output::write_json(&all_records, &out.join("records.json"))
        .context("writing records.json")?;
    output::write_json(&recent_records, &out.join("recent.json"))
        .context("writing recent.json")?;
    output::write_json(&rollups, &out.join("monthly.json"))
        .context("writing monthly.json")?;
    output::write_csv(&all_records, &out.join("records.csv"))
        .context("writing records.csv")?;

    // Treated (finished) water — kept isolated from the raw dataset above.
    if !treated_records.is_empty() {
        output::write_json(&treated_records, &out.join("treated.json"))
            .context("writing treated.json")?;
    }

    eprintln!("Done. Output written to {}/", out.display());
    Ok(())
}
