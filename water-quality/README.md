# Des Moines Water Quality Data Puller

Retrieves, normalizes, and visualizes water quality data for the Des Moines Water Works (DMWW) service area, focusing on the Raccoon River and Polk County monitoring stations.

## Architecture

```
water-quality/
├── crates/
│   ├── core/   # Pure logic: types, parsers, normalization, aggregation (no I/O)
│   ├── cli/    # Native binary: HTTP fetching, file output
│   └── wasm/   # Browser module: data shaping for the web page
└── web/        # Static frontend: Chart.js visualizations
```

## Data Sources

| Source | Key Required | Water | Description |
|--------|-------------|-------|-------------|
| **USGS NWIS** (waterservices.usgs.gov) | No | Raw | Real-time sensor data (15-min intervals) and daily values for Raccoon River at Van Meter (site 05484500) |
| **EPA WQP** (waterqualitydata.us) | No | Raw | Historical lab results for Polk County (US:19:153) — nitrate, pH, turbidity, phosphorus |
| **EPA SDWIS** (data.epa.gov) | No | Treated | DMWW (PWSID IA7727031) compliance violations + Lead/Copper Rule 90th-percentile tap samples (now with sampling dates) |
| **CIWW / CCR** (curated) | No | Treated | Finished-water nitrate for the Fleur Drive & L.D. McMullen plants, transcribed from CIWW's daily updates + annual CCR. Curated, not a live API — see `crates/cli/src/ciww.rs` |

## Build

### CLI (native binary)

```sh
cargo build --release
```

The binary is at `target/release/wq`.

### WASM (browser module)

```sh
wasm-pack build crates/wasm --target web --out-dir ../../web/pkg
```

## Usage

### Fetch data

```sh
# Fetch all sources (default)
./target/release/wq

# Fetch only USGS data
./target/release/wq --source usgs

# Fetch only WQP data
./target/release/wq --source wqp

# Load only the curated treated-water (CIWW/CCR) nitrate dataset
./target/release/wq --source ciww

# Custom site and output directory
./target/release/wq --site 05484500 --output-dir web --recent-days 14
```

Output files (written to `web/` by default):
- `records.json` — all normalized **raw**-water records
- `recent.json` — recent sensor data (last 14 days)
- `monthly.json` — monthly rollups (mean, min, max, count)
- `records.csv` — flat CSV of all raw records
- `treated.json` — **treated**/finished-water nitrate (CIWW + CCR), kept separate from the raw dataset so the raw monthly rollup isn't polluted
- `violations.json`, `lcr_samples.json` — DMWW compliance data (EPA SDWIS)

### View the dashboard

Serve the `web/` directory with any static file server:

```sh
cd web && python3 -m http.server 8000
```

Then open http://localhost:8000. The page has three views:

1. **Recent** — 14-day sensor time series (gaps > 2 hours are not interpolated)
2. **Historical** — 12-month rollup with mean line and min-max shaded band
3. **Treated / Compliance** — finished-water nitrate for the Fleur Drive & McMullen plants (with the raw river overlaid for contrast and the 10 mg/L MCL line), a lead (LCR) chart against the 0.015 mg/L action level, and a compliance-violations timeline

Use the characteristic selector to switch between nitrate, pH, turbidity, discharge, and phosphorus. Nitrate shows a 10 mg/L EPA MCL threshold line.

## USGS Parameter Codes

| Code | Characteristic |
|------|---------------|
| 00060 | Discharge (cfs) |
| 99133 | Nitrate + nitrite as N (mg/L) |
| 00400 | pH |
| 63680 | Turbidity (NTU) |
| 00665 | Phosphorus (mg/L) |

## Environment Variables

- `USGS_API_TOKEN` — optional token for the newer USGS API (api.waterdata.usgs.gov). Not needed for the legacy endpoints used by default.

## Tests

```sh
cargo test
```

15 unit tests cover parsing, normalization, aggregation, gap detection, and threshold flagging.
