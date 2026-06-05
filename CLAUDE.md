# CLAUDE.md — Des Moines Water Quality Data Puller

## Objective

Build a tool that retrieves water quality data for the Des Moines Water Works
(DMWW) service area and its source waters, normalizes it, and outputs it in a
machine-readable form (JSON and/or CSV). Prioritize sources that expose real,
documented APIs over scraping.

DMWW draws source water primarily from the **Raccoon River** and **Des Moines
River**, with nitrate (from agricultural runoff) as the headline contaminant of
interest. Treated-water compliance data is regulatory and lives in EPA systems,
not on a DMWW API.

## Tech stack & architecture

Build this in **Rust** as a single Cargo **workspace** with three crates. The
point of Rust here is not raw speed — the data volumes are tiny and the work is
I/O-bound — it's writing the domain logic once and running it in two places: a
native CLI and a browser wasm module. Let code reuse, not performance, drive the
design.

```
water-quality/
├── Cargo.toml            # workspace
├── crates/
│   ├── core/             # pure logic, no I/O — shared by both binaries
│   ├── cli/              # native binary: does all HTTP + file I/O
│   └── wasm/             # browser module: data shaping for the page
└── web/                  # index.html + JS, imports the wasm package
```

**`core` (library, no I/O).** All the real logic lives here so it can be shared
and unit-tested in isolation: the normalized record type
(`{ source, site_id, site_name, timestamp, characteristic, value, unit, lat, lon }`),
parsers for USGS NWIS JSON and WQP CSV/JSON, normalization (units, nulls,
sentinel values), the monthly rollup producing
`{ year_month, mean, min, max, count }`, and gap detection plus threshold
flagging. This crate must not touch the network or filesystem — no `reqwest`, no
`std::fs`. That constraint is exactly what lets it compile to both native and
wasm.

**`cli` (native binary, owns all I/O).** Depends on `core`. Does the HTTP
fetching, reads any tokens from env vars (see ground rules), calls `core` to
parse/normalize/aggregate, and writes the JSON + CSV outputs into `web/`. Build
it natively with `cargo build --release` — **do not target wasm for the CLI.**
wasm outside the browser (WASI) has immature networking and would fight you for
no benefit.
- HTTP client: `ureq` (blocking, lightweight — fine for sequential fetches), or
  `reqwest` if you later want async/concurrent fetches.
- CSV: the `csv` crate. JSON: `serde` + `serde_json`. Timestamps/timezone:
  `chrono` + `chrono-tz` for the America/Chicago conversion.

**`wasm` (browser module).** Depends on `core`. Exposes a few `#[wasm_bindgen]`
functions to JS — e.g. `aggregate_monthly(raw_json: &str) -> String` and
transform/gap-flag helpers. Build with **`wasm-pack build --target web`**, which
emits an ES module the page can `import` directly with no bundler.
- **Data boundary: pass JSON strings.** Serialize/deserialize with `serde_json`
  on the Rust side and `JSON.parse` / `JSON.stringify` on the JS side. It's the
  lowest-friction interop; graduate to `serde-wasm-bindgen` later only if needed.
- Include `console_error_panic_hook` and install it once on init so Rust panics
  surface as readable browser-console errors rather than opaque traps.

**I/O boundary rule.** wasm in the browser has no direct network or filesystem
access; all I/O routes through JS. So the flow is: `cli` fetches the public APIs
offline and writes static JSON into `web/`; the page `fetch()`es those local JSON
files and passes them to the `wasm` module for shaping; `wasm` returns clean
series; JS hands them to the charting library. Keeping the network in the CLI
also **sidesteps CORS** — fetching USGS/EPA directly from browser JS may be
blocked, since those APIs may not send permissive CORS headers.

## Critical ground rules

1. **Verify every endpoint before relying on it.** The URL shapes and query
   conventions below were accurate as of early 2026 but change. Make a single
   probe request against each source first, confirm the response schema, and
   fail loudly with the actual HTTP status and response body if it doesn't match.
   Do not silently assume a 200.
2. **No secrets in code.** Most sources below need no key. Where a token is
   required (USGS new API), read it from an environment variable
   (`USGS_API_TOKEN`); never hardcode.
3. **Be a polite client.** Add a descriptive `User-Agent`, respect rate limits,
   back off on 429/503, and cache responses locally during development so you're
   not hammering public services on every run.
4. **Parse defensively.** These APIs return inconsistent nulls, sentinel values,
   and mixed units. Normalize units explicitly; don't trust them to be uniform.

## Key identifiers (use these as defaults)

- Iowa state FIPS code: `19`
- Polk County FIPS (contains Des Moines): `153`
- Raccoon River at Van Meter USGS site: `05484500` (primary upstream source-water gauge)
- USGS parameter codes:
  - `00060` — discharge (cfs)
  - `99133` — nitrate + nitrite as N, in-situ optical sensor (mg/L)
  - `00400` — pH
  - `63680` — turbidity
  - `00665` — phosphorus

Confirm these site/parameter codes are still live via the USGS site service
before building around them.

## Data sources (in priority order)

### 1. EPA Water Quality Portal (WQP) — primary historical source

- Base: `https://www.waterqualitydata.us`
- No API key. Returns CSV or JSON (`mimeType=csv` / `mimeType=json`).
- Aggregates USGS, EPA, and state/tribal lab data.
- Enumerate sites first via `/data/Station/search`, then pull results via
  `/data/Result/search`.
- Scope to the DMWW area with `countycode=US:19:153` and filter by
  `characteristicName` (e.g. `Nitrate`, `pH`, `Phosphorus`, `Atrazine`,
  `Turbidity`).
- Example:
  ```
  https://www.waterqualitydata.us/data/Result/search?countycode=US:19:153&characteristicName=Nitrate&mimeType=csv&zip=no
  ```

### 2. USGS NWIS / Water Data — real-time river sensors

- Legacy (no key, returns clean JSON): `https://waterservices.usgs.gov`
  - Instantaneous values:
    ```
    https://waterservices.usgs.gov/nwis/iv/?sites=05484500&parameterCd=00060,99133&format=json
    ```
  - Also `/nwis/dv/` for daily values and `/nwis/site/` for site metadata.
- Newer OGC-style API: `https://api.waterdata.usgs.gov` — may require a free
  token; prefer the legacy endpoints unless you specifically need the new one.
- Pipe JSON through a clean extraction step (this data nests deeply under
  `value.timeSeries`).

### 3. EPA SDWIS via Envirofacts / ECHO — regulated drinking-water compliance

- This is the programmatic substitute for DMWW's treated-water numbers (which
  are otherwise published only as annual PDF reports).
- Envirofacts REST: `https://data.epa.gov/efservice/...`
- ECHO Safe Drinking Water Act data: `https://echodata.epa.gov`
- Resolve the DMWW public water system by its PWSID first, then query
  violations / sample results for that system.

### 4. IIHR Iowa Water Quality Information System (IWQIS) — Iowa real-time network

- University of Iowa IIHR Hydroscience & Engineering runs a dense real-time
  nitrate sensor network across Iowa, including the Raccoon River.
- Search "IWQIS" / iowawis for the current portal. Has data export; a formally
  documented public API may or may not exist — probe and adapt. Treat as a
  bonus high-resolution nitrate source if reachable.

### 5. Iowa DNR ambient monitoring

- State monitoring data, much of which also flows into the WQP. Use the WQP path
  first; only hit Iowa DNR directly if you find gaps.

## DMWW directly

DMWW does **not** publish a known dedicated public REST API. They release an
annual Water Quality Report (Consumer Confidence Report) as a PDF and have
web pages with nitrate/source-water info. Do not build around scraping their
site unless the API sources above leave a real gap; if you must, isolate it
behind a clearly-labeled `dmww_scrape` module and document the fragility.

## Visualization & web frontend

Render the data as interactive charts on a single static webpage served from
`web/`. No backend — the page `fetch()`es the static JSON the `cli` wrote, passes
it to the `wasm` module for shaping (monthly rollup, gap flags, threshold
checks), and the `wasm` module returns clean series. Rendering stays in JS: use a
lightweight charting library loaded from a CDN (e.g. Chart.js or Plotly). The
division is deliberate — `wasm` owns data→series, JS owns series→pixels. Don't
pull in a heavy JS framework unless there's a reason.

Ship two views, switchable via tabs or a toggle:

1. **Recent view** — most recent reading back to 14 days ago. Feed this from the
   high-resolution USGS real-time sensor data (15-min/hourly) and render it as a
   single continuous time-series line. This is the "what's the water like right
   now / lately" view. Optionally overlay sparse WQP lab grab-samples as discrete
   point markers on top of the sensor line.
2. **Historical view** — trailing 12 months, aggregated by calendar month. For
   each month plot the **mean as the line and the min–max as a shaded band**
   behind it. Do NOT reduce a month to a single average alone — a plain monthly
   mean hides short spikes (e.g. a spring runoff event that briefly exceeded the
   limit), which for nitrate is the most important thing to see. Carry the sample
   count per month so thin months can be flagged.

Rules that apply to both charts:

- **One characteristic per chart**, chosen via a selector. Units don't share an
  axis (nitrate mg/L, pH unitless, turbidity NTU, discharge cfs, phosphorus
  mg/L). Default the selector to **nitrate**.
- **Draw regulatory threshold reference lines** where they exist — for nitrate,
  a horizontal line at the EPA MCL of **10 mg/L** — so out-of-range values are
  obvious at a glance.
- **Do not interpolate across data gaps.** Break the line where the sensor was
  offline or no samples exist; never connect a straight segment across a multi-
  day hole, which would imply readings that don't exist.
- **Normalize all timestamps to America/Chicago (Central)** and label the time
  axis with the zone.
- Label axes with units, and keep the design legible in both light and dark
  backgrounds.

Note the resolution mismatch between sources is intentional: the recent view is
sensor-driven (dense), the historical view is aggregation-driven (monthly
rollups of sensor and/or lab data). Don't try to force one source to serve both.

## Suggested deliverable

- A Cargo workspace laid out as above (`core`, `cli`, `wasm` crates + `web/`).
- `core`: the normalized record type, per-source parsers behind a common trait
  (e.g. `trait Source { fn parse(&self, raw: &str) -> Result<Vec<Record>> }`),
  the normalization layer, and the monthly-aggregation step producing
  `{ year_month, mean, min, max, count }`. Unit-tested against saved sample
  payloads from each API.
- `cli`: one fetcher per source, a `--source` flag to run them individually plus
  a combined default run, and writers for JSON (full + monthly rollup) and CSV
  (flattened), output into `web/`.
- `wasm`: `#[wasm_bindgen]` entry points over a JSON-string boundary, plus the
  panic-hook init.
- `web/index.html` (+ JS/CSS) implementing the two views, importing the
  `wasm-pack --target web` package and feeding its output to the chart library.
- README documenting the build steps (`cargo build --release` for the CLI,
  `wasm-pack build --target web` for the module), how to run the puller, how to
  serve the page locally, which sources are keyless vs. keyed, and any endpoints
  you had to correct from this file.

## Definition of done

A single command pulls recent Raccoon River nitrate from USGS NWIS and recent
lab results for Polk County from the WQP, merges them into one normalized
dataset, computes the monthly rollup, and writes JSON + CSV — exiting non-zero
with a clear message if any source's schema didn't match expectations. Opening
the webpage shows both views for nitrate: a 14-day sensor line and a 12-month
mean-with-band, each with the 10 mg/L threshold line drawn, gaps left unconnected,
and a selector to switch characteristic.