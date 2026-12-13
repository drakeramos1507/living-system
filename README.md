# Living System

**A local, read-only observatory for Windows network and process activity.**

Living System samples the real TCP/UDP socket tables and process table, correlates
every socket to its owning process, keeps individual process instances
investigateable, stores observations in local SQLite, and renders the result through
a 1980s-arcade Canvas interface.

![Living System overview](docs/screenshots/overview.png)

> **Status: v0.1.0 — early public preview.** Windows 10/11 x64 only. The build is
> currently unsigned. It is an observability tool, not an antivirus, EDR, firewall,
> or forensic suite, and it makes no automated verdicts.

---

## What it does

* **Real socket collection.** Reads IPv4 and IPv6 TCP and UDP tables through the
  Windows IP Helper API, names TCP states, and reports UDP endpoints as bound.
* **Process correlation.** Joins sockets to processes by PID and guards that join
  with process creation time, so PID reuse cannot silently merge two processes.
* **Process-instance investigation.** Every current process gets a card, including
  processes with zero sockets. Recently exited instances remain inspectable for 24
  hours and are marked `NOT CURRENT`.
* **Executable grouping.** Processes that share a normalized image path are grouped
  into one application view without erasing per-instance identity.
* **Baseline and novelty.** The first stable snapshot becomes a baseline of
  executables, listeners, destinations and ancestry pairs. Later samples produce
  observations such as "new destination" or "new listener".
* **Local enrichment.** Computes SHA-256 and verifies Authenticode signatures
  offline for executables that own sockets, bounded by file size and run on a
  lowest-priority worker.
* **Local history.** Persists connections, processes, events, notifications,
  snapshots, settings and file facts in a single SQLite database using WAL mode.
* **Operator labels.** Classify an executable group or a single process instance.
  Labels are stored separately and are never presented as automatic verdicts.
* **Search, filters, sorting, snapshots and notifications** over a bounded view
  model, with the backend remaining authoritative.
* **Honest measurement.** The HUD reports collector timing, database size, self CPU
  and memory, Canvas draw rate and IPC latency.

## What it deliberately does not do

* No packet capture, flow byte counts, protocol decoding, DNS/GeoIP/ASN lookup, or
  reconstructed traffic.
* No registry, file-system, identity, service or firewall collectors. Those regions
  are visible in the interface but explicitly marked as not collected.
* No process termination, registry/file/firewall changes, command execution,
  remediation, or privilege escalation.
* No outbound network calls from application code. The application never uploads
  telemetry.
* No cloud account, external AI service, auto-update, or background service.
* No claims that a signature, hash, or classification proves safety.

---

## Screenshots

The screenshots use the built-in synthetic demo dataset, which is clearly labelled
`DEMO DATA — NOT REAL SYSTEM TELEMETRY`. The desktop application never uses demo
data.

| Processes | Process investigation |
|-----------|-----------------------|
| ![Process region](docs/screenshots/processes.png) | ![Instance inspector](docs/screenshots/inspector.png) |

---

## Requirements

**To run the installer**

* Windows 10 (1809 or later) or Windows 11, x64.
* Microsoft Edge WebView2 Evergreen runtime. It is present on current Windows 11
  and most updated Windows 10 systems; the installer can bootstrap it if missing.

**To build from source**

* Node.js 20 or later.
* Rust stable with the MSVC toolchain (`rustup default stable-msvc`).
* Visual Studio Build Tools with the "Desktop development with C++" workload.
* WebView2 runtime.

The application is developed and tested on Windows only. There is no Linux or macOS
build.

---

## Install a release

1. Open the repository's **Releases** page and download
   `Living System_0.1.0_x64-setup.exe` and `SHA256SUMS.txt`.
2. Verify the download in PowerShell:

   ```powershell
   Get-FileHash '.\Living System_0.1.0_x64-setup.exe' -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

   The hashes must match.
3. Run the installer. It installs per user under `%LOCALAPPDATA%\Living System` and
   does not require administrator rights.
4. The build is **not code-signed**, so Windows SmartScreen may show
   "Windows protected your PC". Choose **More info → Run anyway** only after the
   hash matches. Signing requires a paid code-signing certificate; it is not
   currently available to the project. If that is unacceptable, build from source
   and use your own signed binary.
5. Launch **Living System** from the Start menu.

Running the application elevated improves coverage of protected process metadata.
The app never requests elevation by itself.

### Portable executable

The release also contains `living-system.exe`. It is the same desktop binary and can
be run directly. It still uses `%LOCALAPPDATA%\LivingSystem` for its database and
requires the WebView2 runtime.

---

## Build from source

From a clone or a source archive of this repository:

```powershell
cd living-system
npm install
npm run tauri dev          # development window
```

Build the release executable and NSIS installer:

```powershell
npm run tauri build
```

Artifacts:

```
target/release/living-system.exe
target/release/bundle/nsis/Living System_0.1.0_x64-setup.exe
```

The frontend can also run in a browser without the Tauri backend:

```powershell
npm run dev
```

In that mode it uses the synthetic demo dataset and shows the red demo banner. It
does not read the host.

---

## Using the interface

1. **Overview.** Eight regions share one data model. Select a region to open it.
2. **Network region.** Cards represent executable groups with sockets, including
   scope split, CPU/RAM for current members, and an operator classification.
3. **Processes region.** Cards represent individual PID + creation-time instances.
   Scroll with the wheel, `Ctrl`+wheel to zoom, `Ctrl`+0 to reset.
4. **Investigate.** Open a group or use `INVESTIGATE INSTANCE` on a process card to
   see identity quality, ancestry, user, executable, command line, signature,
   SHA-256, CPU, memory and that instance's sockets. `Esc` walks back.
5. **Classify.** Classifications on a process instance do not change its executable
   group or sibling instances. `CLEAR` restores the automatic class.
6. **Search and filter.** Text search covers names, paths, users, keys and PIDs.
   `SCOPE`, `PROTO` and `STATE` apply to socket evidence and image groups.
7. **History.** Snapshots and events are read from SQLite. Past sockets are never
   replayed as present state.

---

## Local data and privacy

The application's own persistence is limited to one database directory:

```
%LOCALAPPDATA%\LivingSystem\living.db
%LOCALAPPDATA%\LivingSystem\living.db-wal
%LOCALAPPDATA%\LivingSystem\living.db-shm
```

WebView2 additionally maintains its standard runtime cache under
`%LOCALAPPDATA%\com.livingsystem.observatory` (cache, GPU cache and related
browser-runtime files). Living System does not add telemetry to that folder.

The database is created on first launch. **Treat it as sensitive.** It contains host
names, interface addresses, process paths, command lines, usernames, socket tuples,
signatures and file hashes observed on the machine. It is not encrypted. Protect it
with file-system permissions and do not attach it to public bug reports.

To reset the observatory, close the app and delete that directory. To back up or move
it:

1. Close Living System completely.
2. Copy the whole directory, including `living.db-wal` and `living.db-shm` if
   present. Copying only the main database while the WAL holds recent writes can
   lose observations.
3. On the destination, install the same or newer version, close it once, and replace
   its database directory with the copy.

There is no telemetry upload, analytics, crash reporting, or remote configuration in
the application. WebView2 is a Microsoft system component; its own update and
diagnostic behaviour is governed by Windows and Edge policy, not by Living System.

---

## Architecture

```
 Toolhelp32 / GetExtendedTcpTable / GetExtendedUdpTable / GetAdaptersInfo
        │
        ▼
 core::collect     one coherent snapshot per tick; PID + creation identity
        │          dedupe of identical OS rows; scope classification
        ▼
 core::engine      correlation, grouping, baseline assessment, view model
        ├────────► core::store      SQLite WAL: current state, history, baseline,
        │                           notifications, snapshots, settings, file facts
        ├────────► core::enrich     one low-priority worker: SHA-256 + Authenticode
        └────────► ViewState  ──IPC──►  TypeScript renderer (Canvas + inspector)
```

| Component | Responsibility |
|-----------|----------------|
| `core/src/win.rs` | Hand-written Win32 FFI; no external Windows wrapper crate |
| `core/src/collect.rs` | One coherent snapshot per tick: sockets, processes, interfaces |
| `core/src/net.rs` | Loopback / LAN / internet scope classification |
| `core/src/model.rs` | Domain types, stable keys, UTC millisecond timestamps |
| `core/src/enrich.rs` | Bounded SHA-256 and offline Authenticode worker |
| `core/src/store.rs` | SQLite schema, retention, snapshots, notifications |
| `core/src/baseline.rs` | Seeding, novelty rules, dedupe, burst limiting |
| `core/src/engine.rs` | Orchestration, grouping, view model, self metrics |
| `src-tauri/` | Tauri commands, collector thread, window, bundling |
| `src/` | TypeScript Canvas world, inspector, IPC, demo fallback |
| `probe/` | Headless validation and benchmarking harness |

**Stable identity.** A process key is `"<pid>:<hex creation FILETIME>"`. If the
kernel does not report creation time the key is `"<pid>:pid-only"` and the UI reports
the weaker identity quality rather than hiding it.

**Persistence.** One SQLite connection is owned by the engine; the UI reaches it only
through engine methods behind a mutex. WAL mode, `synchronous=NORMAL`, transactions
per batch, and retention pruning every 60 ticks.

**Threading.**

| Thread | Responsibility |
|--------|----------------|
| `living-collector` | Sleeps `refreshMs`, runs one engine tick, persists, rebuilds the view |
| `file-enrichment` | Lowest-priority worker; one file at a time; spacing between jobs |
| WebView / UI | Polls a bounded `ViewState`; renders 5 FPS idle, 20 FPS in a region |

Collection runs independently of rendering. Canvas work can never block collection.

---

## Accuracy and limitations

These limits are also shown in the application's telemetry-honesty panel.

1. **Sampling, not capture.** Connections that open and close between samples are
   never observed. Flow lines are aggregated socket indicators, not packet traffic.
2. **UDP has no peer information.** Windows exposes bound local endpoints only, so
   every UDP row is `BOUND`; peers are not invented.
3. **Duplicate OS rows are collapsed.** Identical tuples are deduplicated and counted
   in `duplicates`, so raw table counts can exceed the app's count.
4. **Scope labels are range-based.** Loopback is `127.0.0.0/8` and `::1`; LAN covers
   RFC1918, link-local, CGNAT and IPv6 ULA; everything else global is "internet".
   There is no GeoIP, ASN or reverse DNS.
5. **Attribution is point-in-time.** A socket belongs to the PID the OS reports at
   sample time. Kernel-held or orphaned sockets appear as unattributed.
6. **Instance labels are not image verdicts.** Two instances of the same executable
   may carry different operator labels; that is intentional.
7. **The process table is not pruned.** Exited instances remain in SQLite so their
   keys stay resolvable. Only connection rows, events and notifications are pruned.
8. **The exited-instance list is bounded.** The Processes region shows at most 60
   instances from the last 24 hours; older rows remain queryable by exact key.
9. **Permissions matter.** A standard user cannot read every protected process's
   image path, command line or metadata. Missing values render as `UNAVAILABLE`.
10. **Enrichment is bounded.** SHA-256 and Authenticode are requested only for
    executables that own sockets and only for files up to 64 MB. Revocation is not
    checked online. `Valid` means the local trust chain accepted the signature, not
    that the software is safe.
11. **No traffic, registry, file, service or firewall telemetry.** Those regions are
    present but explicitly marked not collected.
12. **IPv4 and IPv6 are both sampled.** `netstat -ano -p TCP` lists IPv4 only; use
    `Get-NetTCPConnection` or the `TCPv6` table when comparing totals.

---

## Reference measurements

Measured on one development host (Windows 11, 16 logical cores, release build).
These are observations, not guarantees; re-measure on your hardware.

| Metric | Result |
|--------|--------|
| Collector tick duration | 44–45 ms |
| Backend CPU, overview idle | 5.6% of one core; 0.35–0.47% of total CPU |
| Backend CPU, process region open | 4.4% of one core; 0.28–0.36% of total CPU |
| Backend working set / private bytes | 43 MB / 14 MB |
| Whole app tree CPU, overview | 20.7% of one core; ≈1.3% system-wide |
| Canvas draw rate | 5 draws/s overview, 20 draws/s active region |
| `get_view` IPC round trip (405 instances) | 13–305 ms, ≈59 ms typical |
| Release desktop executable | 7.7 MiB |
| Installer (NSIS, x64) | ≈2.2 MiB |
| 10,000 synthetic connection rows | 0.37 s insert, 2.2 MB SQLite |

The full desktop tree includes WebView2 and Canvas rendering. Summing the WebView2
process tree counts shared pages per process, so the app's SELF indicator reports
that larger figure rather than hiding it.

---

## Development

```powershell
npm install

npm run build                              # TypeScript check + Vite build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The core library has 34 unit tests covering collection normalization, identity,
scope classification, baseline rules, retention, settings and storage.

### Headless probe

`living-probe` runs the same production engine without the webview:

```powershell
cargo run -p living-probe --release -- --summary
cargo run -p living-probe --release -- --json
cargo run -p living-probe --release -- --tsv
cargo run -p living-probe --release -- --tables
cargo run -p living-probe --release -- --watch 15
cargo run -p living-probe --release -- --cpu
cargo run -p living-probe --release -- --engine 20 --db "$env:TEMP\living-probe.db"
cargo run -p living-probe --release -- --load 10000 --db "$env:TEMP\living-load.db"
```

`--engine` exercises collector, SQLite and baseline end to end. `--tables` prints raw
row counts and TCP states for comparison with the operating system's own tools.

### Cross-check against Windows

```powershell
cargo run -p living-probe --release -- --json > "$env:TEMP\probe.json"

Get-NetTCPConnection | Group-Object State | ForEach-Object { "$($_.Name)=$($_.Count)" }
(Get-NetTCPConnection).Count
(Get-NetUDPEndpoint).Count
netstat -ano -p TCP      # IPv4 only
netstat -ano -p UDP      # IPv4 only
netstat -ano -p TCPv6
netstat -ano -p UDPv6
```

Counts taken seconds apart differ because sockets churn. The app collapses identical
duplicate tuples and reports how many were collapsed.

### Icons

```powershell
npm run icon
```

Regenerates `src-tauri/icons/icon.png` and a multi-resolution ICO
(16, 24, 32, 48, 64, 128, 256 px) from the source drawing in
`scripts/make-icon.mjs`.

Validation evidence from the v0.1.0 cycle is recorded in
[docs/VERIFICATION.md](docs/VERIFICATION.md). Maintainers should follow
[docs/RELEASING.md](docs/RELEASING.md) when cutting a release.

---

## Repository layout

```
living-system/
├─ core/                  Rust library: telemetry, correlation, storage, baseline
├─ src-tauri/             Tauri 2 shell: commands, engine thread, window, bundle
├─ src/                   TypeScript: Canvas world, inspector, IPC, demo fallback
├─ probe/                 Headless validation and benchmarking harness
├─ scripts/make-icon.mjs  Multi-resolution icon generator
├─ docs/screenshots/      Demo-only screenshots used by this README
├─ .github/workflows/     Windows CI and tag-based release automation
├─ index.html             HUD shell
├─ LICENSE                Apache License 2.0
└─ THIRD_PARTY_NOTICES.md Dependency attribution
```

---

## Project status and scope

v0.1.0 is a working foundation, not a finished security product. The network and
process collectors are real and validated against Windows APIs. The remaining six
regions are placeholders and are labelled as such in the interface. See
[CHANGELOG.md](CHANGELOG.md) for the release contents.

Possible future work, if the project continues: dedicated file-system, registry,
service and identity collectors; ETW-based process events; richer history charts;
signed Windows builds; and accessibility work. None of these are committed or
scheduled, and nothing in this README should be read as a roadmap promise.

---

## Contributing, security and license

* [Contributing guidelines](CONTRIBUTING.md)
* [Security policy](SECURITY.md)
* [Code of conduct](CODE_OF_CONDUCT.md)
* [Third-party notices](THIRD_PARTY_NOTICES.md)

Living System is licensed under the **Apache License 2.0**. You may use, modify and
distribute it, including commercially, provided you retain the license and notice
files and comply with the patent and trademark terms. See [LICENSE](LICENSE) and
[NOTICE](NOTICE).

The project name and monitor mark identify this project. The license does not grant
permission to imply endorsement or to use the marks for a modified product in a
confusing way.
