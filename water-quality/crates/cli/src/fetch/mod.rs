pub mod sdwis;
pub mod usgs;
pub mod wqp;

use anyhow::{bail, Result};
use std::time::Duration;

const USER_AGENT: &str = "wq-cli/0.1 (Des Moines Water Quality Data Puller; contact: water-quality-tool@example.com)";

/// Make an HTTP GET request with retry/backoff for 429/503.
pub fn get_with_retry(url: &str, max_retries: u32) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into();

    let mut attempt = 0;
    loop {
        let result = agent.get(url).call();

        match result {
            Ok(resp) => {
                let status = resp.status();
                if status == 200 {
                    let body = resp.into_body().read_to_string()?;
                    return Ok(body);
                } else if (status == 429 || status == 503) && attempt < max_retries {
                    let wait = Duration::from_secs(2u64.pow(attempt));
                    eprintln!("  HTTP {status}, retrying in {}s...", wait.as_secs());
                    std::thread::sleep(wait);
                    attempt += 1;
                    continue;
                } else {
                    let body = resp.into_body().read_to_string().unwrap_or_default();
                    bail!("HTTP {status} from {url}: {body}");
                }
            }
            Err(e) => {
                if attempt < max_retries {
                    let wait = Duration::from_secs(2u64.pow(attempt));
                    eprintln!("  Request error: {e}, retrying in {}s...", wait.as_secs());
                    std::thread::sleep(wait);
                    attempt += 1;
                    continue;
                }
                bail!("Request failed after {max_retries} retries: {e}");
            }
        }
    }
}
