# Session: 2026-06-04 — Project Context Gathering

## Project Overview

**Des Moines Water Quality Data Puller** — retrieves, normalizes, and visualizes water quality data for the Des Moines Water Works (DMWW) service area.

### Primary Goal

Monitor nitrate levels in both **surface (raw) water** and **treated (finished) water** going in and coming out of Des Moines Water Works. The architecture should accommodate future expansion to other regions of Iowa.

### Why Nitrate

- Nitrate from agricultural fertilizer runoff is the headline contaminant in central Iowa rivers.
- DMWW operates the world's largest nitrate-removal facility — costing millions per year.
- Source water routinely exceeds the EPA MCL of 10 mg/L during spring runoff, but DMWW has zero nitrate MCL violations on its compliance record.
- Tracking both raw and treated water shows how hard the treatment system is working.

## Tech Stack & Architecture

Rust Cargo workspace with three crates plus a static web frontend:

```
water-quality/
├── Cargo.toml            # workspace
├── crates/
│   ├── core/             # pure logic, no I/O — shared by CLI and WASM
│   ├── cli/              # native binary: HTTP fetching, file output
│   └── wasm/             # browser module: data shaping for the web page
└── web/                  # index.html + JS (Chart.js), imports wasm package
```

- **core**: Normalized record type, parsers (USGS NWIS JSON, WQP CSV/JSON), normalization, monthly rollup (`{ year_month, mean, min, max, count }`), gap detection, threshold flagging. No I/O — compiles to both native and wasm.
- **cli**: HTTP client (ureq/reqwest), env var token reading, calls core for parse/normalize/aggregate, writes JSON + CSV into `web/`. Build with `cargo build --release`.
- **wasm**: `#[wasm_bindgen]` entry points over JSON-string boundary. Build with `wasm-pack build --target web`.
- **web**: Static frontend with Chart.js. Two views: Recent (14-day sensor line) and Historical (12-month mean + min-max band).

## Data Sources

### Active Sources

| Source | Type | Water Type | API Key | What It Provides |
|--------|------|------------|---------|------------------|
| **USGS NWIS** | Real-time sensors | Raw (untreated) | No | 15-min interval readings + daily values for Raccoon River at Van Meter (site `05484500`) |
| **EPA WQP** | Historical lab samples | Raw (untreated) | No | Lab grab-samples for Polk County (`US:19:153`) — nitrate, pH, turbidity, phosphorus |
| **EPA SDWIS** | Compliance data | Treated (finished) | No | Violations, LCR lead/copper tap samples for DMWW (`PWSID: IA7727031`) |

### Potential Future Sources

- **IIHR IWQIS** — University of Iowa real-time nitrate sensor network (no confirmed public API)
- **Iowa DNR** — State ambient monitoring (most data already flows into WQP)

### Key Identifiers

- Iowa FIPS: `19`, Polk County FIPS: `153`
- USGS site: `05484500` (Raccoon River at Van Meter)
- DMWW PWSID: `IA7727031`
- USGS parameter codes: `00060` (discharge), `99133` (nitrate), `00400` (pH), `63680` (turbidity), `00665` (phosphorus)

## Raw vs. Treated Water Distinction

This is critical for interpreting the dashboard correctly:

- **Raw water** (USGS, WQP): Water in the river before treatment. Nitrate routinely exceeds 10 mg/L during spring runoff. Shown as time-series lines and shaded bands on charts.
- **Treated water** (SDWIS): Water after treatment, delivered to taps. Always below 10 mg/L MCL. Shown in a compliance table below charts.
- The EPA MCL threshold line (10 mg/L) on charts applies to treated water — source water above 10 mg/L does NOT mean a violation.

## CLI Outputs

Written to `web/` by default:
- `records.json` — all normalized records
- `recent.json` — recent sensor data (last 14 days)
- `monthly.json` — monthly rollups (mean, min, max, count)
- `records.csv` — flat CSV of all records

## Ground Rules

1. Verify every API endpoint before relying on it — fail loudly on unexpected responses
2. No secrets in code — use env vars (e.g., `USGS_API_TOKEN`)
3. Polite HTTP client — descriptive User-Agent, backoff on 429/503, cache during dev
4. Defensive parsing — normalize units explicitly, handle nulls and sentinel values

## Web Dashboard

- Two views: **Recent** (14-day sensor time series) and **Historical** (12-month rollup)
- One characteristic per chart, switchable via selector (default: nitrate)
- Nitrate shows 10 mg/L EPA MCL threshold line
- Gaps > 2 hours are not interpolated — line breaks where sensor was offline
- All timestamps normalized to America/Chicago (Central)
- Legible in both light and dark mode

## Design Considerations for Future Expansion

- The project may expand to other Iowa regions beyond Polk County / DMWW
- Data model and query scopes should be designed to accommodate multiple sites and water systems
- Nitrate is the primary focus but the system already supports pH, turbidity, discharge, and phosphorus
