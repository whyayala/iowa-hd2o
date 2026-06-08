# Session: 2026-06-08 — Charting Post-Treatment (Treated) Water Quality

## Goal

Add a view that charts water quality **after treatment**, surfacing the headline DMWW
story: how the treatment plants hold finished-water nitrate under the 10 mg/L MCL even
when the source rivers blow past it. Previously the dashboard only showed **raw** source
water (all 6,195 records were `water_type: raw`); treated data existed only as a static
compliance table.

## What was built

A third tab — **Treated / Compliance** — alongside Recent and Historical, containing:

1. **Finished-water nitrate by plant** — one line each for Fleur Drive and L.D. McMullen
   (CIWW daily readings), the raw source-water nitrate overlaid faintly for contrast, the
   10 mg/L EPA MCL line, and the prior-year CCR high as a horizontal reference line.
2. **Lead (LCR) chart** — 90th-percentile tap samples over time against the 0.015 mg/L
   action level (plus the existing detail table, now with sampling dates).
3. **Violations timeline** — SDWIS compliance violations as floating bars (begin→end),
   colored health-based vs. monitoring (plus the existing detail table).

### Files touched
- `crates/core/src/types.rs` — added `Source::Ciww` and `Source::DmwwCcr`.
- `crates/core/src/normalize.rs` — drop non-physical nitrate (see below).
- `crates/cli/src/ciww.rs` *(new)* — curated treated-nitrate dataset.
- `crates/cli/src/fetch/sdwis.rs` — join LCR sampling dates.
- `crates/cli/src/main.rs` — `ciww` source + writes `treated.json`.
- `web/index.html` — the new tab, charts, and aggregation/time-zone logic.
- `web/encyclopedia.html`, `README.md` — docs + `#ciww` provenance entry.

## Key architecture decision: treated data is isolated in `treated.json`

`core::aggregate::monthly_rollup` buckets only by `(characteristic, year_month)` — it does
**not** consider `water_type`. If treated nitrate were merged into `records.json` /
`all_records`, it would silently combine with raw nitrate in the historical rollup and
corrupt the raw view. So treated records are normalized and written to a **separate
`treated.json`**, and the treated tab loads that directly. This required zero changes to
the rollup logic and no wasm rebuild for the treated path (its filtering/shaping is done
in JS).

---

## Why certain data is omitted

### 1. Zero-and-below nitrate readings are dropped (in `normalize`)
Nitrate can never physically be 0 mg/L or negative — the lab/sensor detection limit is
above zero, so a `0.0` reading is an artifact (a non-detect reported as zero). In the
current pull, **339 of 2,983** nitrate records were exactly `0.0`, **all from EPA WQP lab
samples** (none from the USGS sensor). Left in, they drag down both the mean and — more
damagingly — the **min of the min–max band**, making spring-runoff spikes look less
significant than they are. The filter (`value <= 0.0`) is scoped to **nitrate only**; a
genuinely-zero discharge or other reading is still valid and kept. Done in `core` so both
the CLI and wasm paths enforce it.

### 2. Treated nitrate is not pulled from a live API (it's curated)
There is **no machine-readable public API** for DMWW finished-water nitrate:
- **CIWW "Stage III Daily Updates"** publishes daily finished-water nitrate for both
  plants, but as **narrative prose**, only during high-nitrate season.
- **Annual CCR PDFs** give one high/range per year, but the tables are embedded
  **images** — not parseable.

Per the project's ground rules ("isolate fragile scraping behind a clearly-labeled module
and document the fragility"), the values are **manually transcribed** into
`crates/cli/src/ciww.rs` with source URLs, a capture date (2026-06-08), and refresh
instructions. They are emitted as `treated` records (sources `ciww`/`dmww_ccr`). The
~40 daily readings cover the June–July 2025 high-nitrate season.

### 3. The CCR annual high is drawn off the time axis
The CCR value is a **season-wide maximum**, not tied to a specific day. The verified
figure (2024 Fleur Drive high, 8.97 mg/L) sits ~11 months before the June–July 2025 daily
data. Plotted as a point on the time axis, it stretched the x-axis and crushed the recent
daily readings into the right edge. It is instead rendered as a **labeled dashed
horizontal reference line** spanning the visible data range — visually comparable without
distorting the axis, and it scales if more CCR years are added.

---

## Why we average over time intervals (per view)

The raw sources are intentionally mixed-resolution: dense sensor data, plus lab grab
samples that cluster (WQP logged **14–20 samples on some single days**). Plotting every
point makes the line spiky and hard to read, and forces visually mismatched cadences when
comparing series. So each view averages into buckets sized to its purpose:

| View | Bucket | Why |
|------|--------|-----|
| **Recent (14 days)** | 6-hour mean (min–max band) | Sensor data is 15-min; 6-hour smooths noise while keeping intraday detail. Band preserves spikes. |
| **Historical (12 months)** | Bi-weekly mean (min–max band) | A plain monthly mean hides short runoff spikes — the most important nitrate signal — so we keep the band and a finer-than-monthly cadence. |
| **Treated raw overlay** | **Daily mean** | Chosen to **match the daily resolution of the treated plant data** it's plotted against. Hourly (the first attempt) left the raw line spiky on dense lab-sample days and read at a different cadence than the once-per-day treated lines. Daily makes the source-vs-treated comparison clean and like-for-like. |

In all cases we **do not interpolate across gaps**: lines break where there's no data
(> 3 days on the treated chart, > 12 hours on Recent), so missing periods never read as
straight-line readings that don't exist.

---

## Strict America/Chicago (Central) time everywhere

All bucketing was pinned to Central, not the viewer's local zone, so bucket boundaries,
the bi-weekly 1st/15th split, and every date marker are identical for any viewer:
- `aggregateHourly`, `aggregateDaily`, `aggregateBiweekly` derive calendar parts from
  `luxon.DateTime.fromJSDate(..., { zone: 'America/Chicago' })`.
- A `centralDate('YYYY-MM-DD')` helper parses bare date strings (LCR sampling dates,
  violation begin/end, bi-weekly labels) as **midnight Central**. JS's default parses bare
  dates as UTC, which then rendered ~6 hours early once the chart converted to Central.
- Full ISO timestamps (`...Z`) and millisecond instants are timezone-independent and were
  left as-is; the chart axis renders them in Central via the Luxon adapter.

## Verification
- `cargo test` — 21 core + 3 cli tests pass (added: nitrate-zero filtering, Source serde,
  LCR date join, curated-dataset sanity).
- `wq --source all` regenerates `treated.json` (treated, isolated), dated `lcr_samples.json`,
  and raw `records.json` with zeros removed (2,983 → 2,642 nitrate; min now 0.1).
- `clippy` clean except 3 pre-existing `output.rs` warnings (untouched).
- Frontend validated statically (no browser/Node available in this env): syntax balance,
  data wiring, all assets serve 200. **Not yet eyeballed in a real browser.**
