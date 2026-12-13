# Living System — Host Observatory

**Project 001 / Milestone 1.** A local, read-only Windows instrument that samples the
real TCP/UDP socket tables and process table, correlates every socket to an owning
process, groups processes by executable image, stores observations in SQLite, and
presents them through a 1980s-arcade Canvas interface.

The application observes, correlates and notifies. It does not remediate, terminate
processes, change configuration, execute commands, capture packets, upload data, or
classify activity with AI. Every displayed value comes from a local Windows API or a
local SQLite row. Regions that are not implemented are labelled **NO TELEMETRY**.
The only synthetic data path is the explicitly banner-labelled browser demo used when
the frontend runs without the Tauri backend; the desktop application never uses it.

---

## Quick start

Requirements: Windows 10/11, WebView2 (present on current Windows 11), Node.js 20+,
Rust stable with the MSVC toolchain.

```powershell
cd living-system
npm install
npm run tauri dev
```

Build a release installer:

```powershell
npm run tauri build
```

The NSIS installer is written to `target/release/bundle/nsis/` in this workspace
(for example `Living System_0.1.0_x64-setup.exe`).

Local data (database, baseline, settings, snapshots, event history):

```
%LOCALAPPDATA%\LivingSystem\living.db
```

The database is created on first launch. Deleting it resets the baseline and all
history. Nothing is written outside that directory.

### Tests and headless probes

```powershell
cargo test -p living-core
cargo run -p living-probe --release -- --summary
cargo run -p living-probe --release -- --json
cargo run -p living-probe --release -- --tsv
cargo run -p living-probe --release -- --tables
cargo run -p living-probe --release -- --watch 15
cargo run -p living-probe --release -- --cpu
cargo run -p living-probe --release -- --engine 20 --db "$env:TEMP\living-probe.db"
cargo run -p living-probe --release -- --load 10000 --db "$env:TEMP\living-load.db"
```

`--engine` runs the exact production engine (collector + SQLite + baseline) headlessly
and prints the view model, so storage growth, CPU and latency can be measured without
the webview. `--tables` prints raw row counts and TCP states straight from the native
tables for comparison with `netstat` / `Get-NetTCPConnection`.

---

## Milestone 1 checklist

| # | Requirement | Status | Implementation |
|---|-------------|--------|----------------|
| 1 | Real TCP collection | Done | `GetExtendedTcpTable` (IPv4 + IPv6) |
| 2 | Real UDP collection | Done | `GetExtendedUdpTable` (IPv4 + IPv6) |
| 3 | Process enumeration | Done | Toolhelp32 + `OpenProcess` |
| 4 | Socket ↔ process association | Done | PID join, guarded by PID + creation time |
| 5 | Endpoints, ports, protocols, states | Done | Raw table fields; TCP states named; UDP shown as BOUND |
| 6 | Internet / LAN / loopback / listening distinction | Done | Address-range classifier + activity |
| 7 | Process grouping | Done | Normalized executable path; kernel-only rows grouped as unattributed |
| 8 | Interactive retro overview | Done | Canvas 2D eight-region overview, pan/zoom, semantic levels |
| 9 | Application inspection | Done | Group inspector: processes, sockets, users, CPU/RAM, signature |
| 10 | Process ancestry and executable detail | Done | Parent PID/name/exe/alive, image path, command line, identity quality |
| 11 | Auto-refresh | Done | Engine thread + adaptive IPC polling (`refreshMs`, default 1500 ms) |
| 12 | Record new processes and destinations | Done | Baseline inventory + per-tick novelty assessment; events persisted |
| 13 | Basic notifications | Done | Six transparent rules, dedupe keys, burst limiter, acknowledge |
| 14 | Search / filter / sort | Done | Client-side over the bounded view model; server stays authoritative |
| 15 | Local history | Done | SQLite connections, processes, events, notifications, snapshots |
| 16 | Self resource display | Done | Own process tree CPU/RAM/process count, tick timings, DB size |
| 17 | Collection status and limitations | Done | Collector status, errors, duplicate count, PID-only count, limitations list |
| 18 | Six non-network/process regions present but marked unimplemented | Done | Registry, files, identity, services, perimeter, history; history is real but partial |

---

## Architecture

```
 Toolhelp32 / GetExtendedTcpTable / GetExtendedUdpTable / GetAdaptersInfo
        │
        ▼
 core::collect     one coherent snapshot per tick; PID+creation identity
        │          dedupe of identical OS rows; scope classification
        ▼
 core::engine      correlation, grouping, baseline assessment, view model
        ├────────► core::store      SQLite WAL: current state, history, baseline,
        │                           notifications, snapshots, settings, file facts
        ├────────► core::enrich     one low-priority worker: SHA-256 + Authenticode
        └────────► ViewState  ──IPC──►  TypeScript renderer (Canvas + inspector)
```

* **Collection never depends on rendering.** The Tauri backend owns an engine thread;
  the webview only polls a bounded `ViewState`.
* **Stable identity.** A process key is `"<pid>:<hex creation FILETIME>"`. If the kernel
  does not report creation time, the key is `"<pid>:pid-only"` and the UI reports the
  weaker identity quality instead of hiding it. PID reuse therefore cannot merge two
  processes silently.
* **Grouping.** Processes sharing a normalized executable path become one application
  group (for example all browser renderer processes). Sockets without a live owning
  process (PID 0, kernel-held TIME_WAIT) are grouped as *Unattributed endpoints*.
* **Baseline.** The first successful snapshot seeds known executables, non-loopback
  destinations, listeners and ancestry pairs with `origin=seed`. Later ticks compare
  against that inventory. Notifications are observations ("this destination is new"),
  never verdicts. Operator classification and approval are stored separately.
* **Persistence.** One SQLite connection is owned by the engine; the UI reaches it only
  through engine methods under a mutex. WAL mode, `synchronous=NORMAL`, transactions
  per batch, retention pruning every 60 ticks.

### Threading

| Thread | Responsibility |
|--------|----------------|
| `living-collector` | Sleeps `refreshMs`, runs one engine tick, persists, rebuilds the view |
| `file-enrichment` | Lowest-priority worker; one file at a time; 250 ms spacing between jobs |
| WebView / UI | Polls `get_view`, renders at 60 FPS in region view, 5 FPS in the idle overview |

Rendering is Canvas 2D. The overview is deliberately drawn at a low frame rate; only
animations inside an active region run at display rate. Collection is never blocked by
Canvas work.

---

## Accuracy and honest limitations

These are also shown in the application's "TELEMETRY HONESTY" panel.

1. **Sampling, not capture.** Socket tables are sampled at the refresh interval.
   Connections that open and close between samples are never observed. Flow lines are
   aggregated socket indicators, not packet traffic.
2. **UDP has no peer information.** `GetExtendedUdpTable` exposes bound local endpoints
   only, so every UDP row is shown as `BOUND`; connected UDP peers are not invented.
3. **Duplicate OS rows are collapsed.** Some Windows tables return identical tuples
   more than once (for example several identical mDNS rows). The app deduplicates by
   protocol/state/local/remote/PID and reports the number collapsed as `duplicates`.
   This is why raw row counts can exceed the app's socket count.
4. **Scope labels are range-based.** Loopback = `127.0.0.0/8` / `::1`; LAN = RFC1918,
   link-local, CGNAT, IPv6 ULA; everything else global is *internet*. A public range
   routed on the local subnet will still be labelled internet. No GeoIP, ASN or DNS
   reverse lookup is performed.
5. **Attribution is point-in-time.** A socket is attributed to the PID the OS reports
   at sample time. Identity uses PID + creation time, but a socket that outlives its
   owner (or is kernel-held) appears as unattributed rather than being guessed.
6. **Permissions matter.** A standard user cannot read the image path, command line or
   metadata of every protected process. Unavailable values are displayed as
   unavailable. Running elevated improves coverage; the app does not request elevation
   itself.
7. **Signatures and hashes are bounded.** SHA-256 and offline Authenticode verification
   are requested only for executables that currently own sockets and only for files at
   or below 64 MB. Larger or inactive files show `UNAVAILABLE`; they are not silently
   treated as signed or unsigned. Revocation is not checked online. `Valid` means the
   local trust chain accepted the signature, not that the software is safe.
8. **First-run enrichment is intentionally slow.** The worker runs at lowest thread
   priority with spacing so hashing cannot starve collection. Facts are cached by path,
   size and modification time in SQLite.
9. **No traffic, registry, file, service or firewall telemetry.** Those six regions are
   present in the overview but explicitly marked not collected. Their counts are zero
   or describe adapter inventory only; absence of data is never presented as absence
   of activity.
10. **IPv4 and IPv6 are both sampled.** `netstat -ano -p TCP` only lists IPv4; use
    `TCPv6` / `Get-NetTCPConnection` when comparing totals, otherwise the app will
    legitimately show more rows.
11. **Timestamps** are stored as UTC epoch milliseconds and rendered with the local
    timezone by the webview. Raw evidence panels always show the stored ISO text.

The application is read-only: it never terminates processes, writes registry/files/
firewall/security settings, executes commands, binds a listening port, or uploads
telemetry. The only files written are the SQLite database (and its WAL/SHM files) in
`%LOCALAPPDATA%\LivingSystem`.

---

## Validation snapshot

Measured on the development host (Windows 11, 16 logical cores, Rust release build).
Re-measure on your own machine; these are observations, not guarantees.

| Metric | Result |
|--------|--------|
| TCP/UDP agreement with `netstat` / `Get-NetTCPConnection` | See below |
| Collector tick duration (release) | 45 ms (20 ms collection + persistence/orchestration) |
| Backend CPU, 1500 ms refresh (release probe) | 2.0–2.9 % of one logical core ≈ 0.2 % of total CPU on 16 cores |
| Backend working set (release probe) | 24 MB |
| Release probe binary | 1.86 MB |
| Release desktop executable | 7.6 MiB |
| 10 000 synthetic connection rows | 0.37 s insert, 2.2 MB SQLite file |
| Database after 20 ticks / ~150 sockets | 4.5 MB (WAL, includes process rows and facts) |
| Desktop app idle (release) | backend 36 MB; whole tree incl. 7–12 WebView2 processes 419–534 MB |
| Desktop app idle CPU (release, overview) | 12.5 % of one core ≈ 0.78 % of total CPU on 16 cores |
| Installer (NSIS, x64) | 2.16 MiB |

The "CPU ≤ 1 %" target is normally read from Task Manager, which reports utilisation
across all logical cores. The headless backend stays around 2–3 % of **one** core,
i.e. roughly 0.2 % system-wide on a 16-core host. The full desktop app, including the
webview and Canvas rendering, measured 12.5 % of one core ≈ 0.78 % system-wide here.
That meets the target on this host, but a machine with fewer logical cores will show a
higher system-wide percentage. The app never claims a lower figure than measured.

The 100 MB memory target applies to the Rust backend, which uses 24–36 MB. The shell is
Tauri rather than Electron, but Windows still runs WebView2, and summing the webview's
process tree gives hundreds of megabytes because shared pages are counted per process.
The app reports the same summed working set in its SELF indicator rather than hiding it.

### Cross-check procedure

```powershell
# App's real snapshot as JSON (IPv4 + IPv6, TCP + UDP)
cargo run -p living-probe --release -- --json > "$env:TEMP\probe.json"

# Operating-system views
Get-NetTCPConnection | Group-Object State | ForEach-Object { "$($_.Name)=$($_.Count)" }
(Get-NetTCPConnection).Count
(Get-NetUDPEndpoint).Count
netstat -ano -p TCP   # IPv4 only
netstat -ano -p UDP   # IPv4 only
netstat -ano -p TCPv6
netstat -ano -p UDPv6
```

Counts taken seconds apart differ because sockets churn between samples. Identical
duplicate tuples returned by the API are collapsed by the app and counted in
`duplicates`. `Get-NetTCPConnection` reports dual-stack sockets under `::` as
`Bound`; this app reports them as `LISTEN` when the TCP state is `LISTEN`, which is the
same socket in a different naming convention.

---

## Repository layout

```
living-system/
├─ core/                 Rust library: all telemetry, correlation, storage, baseline
│  └─ src/
│     ├─ win.rs          hand-written Win32 FFI (no external Windows crate)
│     ├─ collect.rs      one coherent snapshot per tick
│     ├─ net.rs          address-scope classification
│     ├─ model.rs        domain types + stable keys
│     ├─ enrich.rs       bounded SHA-256 / Authenticode worker
│     ├─ store.rs        SQLite schema, retention, snapshots, notifications
│     ├─ baseline.rs     seeding, novelty rules, dedupe, burst limiter
│     ├─ engine.rs       orchestration, grouping, view model, self metrics
│     └─ settings.rs     persisted, bounded operator settings
├─ src-tauri/            Tauri 2 shell: commands, engine thread, window, bundle
├─ src/                  TypeScript: Canvas world, inspector, IPC, demo fallback
├─ probe/                headless validation and benchmarking harness
├─ scripts/make-icon.mjs generates the pixel-art PNG/ICO icon
└─ index.html            HUD shell
```

---

## Not implemented in Milestone 1

* Registry, file-system, identity, services and firewall/perimeter collectors.
* Packet capture, flow byte counts or protocol decoding.
* ETW subscriptions (evaluated, deliberately deferred until the socket/process base is
  validated).
* Automatic remediation, process termination, command execution or remote upload.
* Cloud accounts, external AI, or any network service.

The History region is real but partial: it stores events, notifications, snapshots and
current/historical connection rows. It does not yet chart long-term trends.
