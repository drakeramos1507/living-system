# Verification notes

This document records the functional verification performed for the v0.1.0 preview.
It is evidence of what was tested on one machine, not a guarantee for every host.
Re-run the checks on your own system; the commands are in the README.

## Environment

* Windows 11, 16 logical cores, 125% display scaling, WebView2 runtime.
* Release build (`opt-level = "s"`, LTO, stripped).
* The desktop application was run against the real host. The browser demo was
  exercised separately and is always labelled as synthetic data.

## Method

1. Read every backend module (`win`, `collect`, `net`, `model`, `enrich`, `store`,
   `baseline`, `settings`, `engine`), the Tauri shell and every renderer module.
2. Ran the unit suite, then re-ran it after each change (34 tests in the final build).
3. Drove the labelled browser demo through navigation, search, classification,
   snapshots, acknowledgement, pause, `Esc` and responsive layouts.
4. Ran the release desktop binary against the live host and inspected real snapshots,
   process cards, resource use and the local database.
5. Measured tick duration, UI draw rate, IPC latency, process-tree memory, CPU and
   database growth. All figures are observations on the host above.

## Defects found and corrected during verification

| Defect | Evidence | Correction |
|--------|----------|------------|
| Plain mouse wheel zoomed the world and blocked scrolling | Wheel handler multiplied scale on every event | Plain wheel scrolls cards; only `Ctrl`+wheel zooms; `Ctrl`+0 resets |
| Only 30 group cards could be reached | Renderer sliced to 30 fixed slots | Virtualized grid renders every filtered group, with scrollbar and dynamic columns |
| The group list silently stopped at 120 entries | `groupList` sliced at 120 | Full list; search remains available |
| No individual process interface | Only executable groups existed | Process cards, `ProcessDetail`, `get_process`, focused inspector |
| Process instances could not carry an operator label | Classifications lacked a process kind | `process` kind keyed by `pid:creation`, stored separately from groups |
| Camera reset on every drill-down | `focusRegion` reset zoom and scroll | Selection is preserved and scrolled into view |
| Missing memory rendered as `0 B` | `formatBytes(0)` on unreadable rows | `UNAVAILABLE` for zero or unreadable memory; historical sockets show `—` |
| PID-only groups were treated as familiar | Unreadable image paths defaulted to familiar | PID-only groups are `New`, except kernel pseudo-processes 0 and 4 |
| Terminology implied groups owned sockets | Overview said "socket owners" | "executable groups with sockets" |
| No draw-rate or IPC evidence | FPS was not instrumented | HUD reports completed draws and the last `get_view` round trip |
| Narrow windows pushed the inspector off-screen | Grid min-content expanded the page | `minmax(0, 1fr)` body column, scrollable strip, responsive chips |
| Window exceeded a 125% laptop work area | 1440×900 logical window on a 1228×691 desktop | Starts maximized, minimum 1000×640 |
| Classification swatches were blank | Only CSS `color` was set | Explicit swatch background colours |
| Window title contained replacement characters | Non-ASCII title string | ASCII-safe title |
| Terminated-process history was untested | Only live process tests existed | Added retention and history detail tests |
| Right-panel list text was black on dark | WebView2 default button colour | Global button colour with intended overrides |
| HUD `LOOP` counted animation frames, not draws | Idle showed 60 FPS while drawing 5 times/s | Count completed draws and report 5/20 FPS |
| `SELF` and `DB` were ambiguous | Values could be read as backend-only | Tooltips state tree CPU/working set and database + WAL |

## Capability results

| Capability | Result | Notes |
|------------|--------|-------|
| Process enumeration | Working | Toolhelp32; observed 339–348 processes, 222–227 image groups |
| IPv4 and IPv6 sockets | Working | TCP and UDP tables, both address families |
| Socket ownership | Working | PID join with point-in-time semantics |
| Identity / PID reuse | Working | PID + creation FILETIME; `pid-only` quality exposed |
| Grouping | Working | Normalized image path; unattributed kernel sockets separated |
| Ancestry | Working | Parent PID, name, image and alive flag |
| User and elevation | Working | Token query; unavailable when access is denied |
| CPU and memory | Working | Per-process deltas and working set |
| Image path and command line | Permission-bounded | Unreadable values show unavailable |
| Authenticode signature | Bounded | Offline trust-chain check; no revocation lookup |
| SHA-256 | Bounded | ≤ 64 MB, socket owners only, cached |
| Network interfaces | Working | Local adapter inventory |
| Scope classification | Working | Range-based loopback / LAN / internet |
| Baseline | Working | Seeded from the first snapshot and persisted |
| Novelty | Working | Executables, destinations, listeners and ancestry |
| Notification dedupe | Working | Dedupe keys plus burst limiter; tested |
| Manual classification | Working | Group and process instance, persisted |
| History | Partial | Events, notifications, connections, processes, snapshots |
| Snapshot compare | Working | Stored items diffed against the current view |
| Search and filter | Working | Text over names, paths, users and PIDs; socket filters |
| Permission failures | Visible | Error list and unavailable values; never fabricated |
| Retention | Working | Connections/events/notifications pruned; process rows retained |
| Resource telemetry | Working | Self CPU/RAM/process count, tick timings, DB size, draw rate, IPC latency |

## Live verification

* Overview at different times: 381–385 sockets, 339–348 processes, 222–227 image
  groups, with 59–65 internet, 14 LAN, 259–271 loopback and 80–84 listening/bound
  sockets. Counts move because sockets churn.
* Processes region: 405 instances (345 current + 60 recently exited), four columns,
  virtualized `SHOWING 1–16`; scrolling to the end reported `SHOWING 393–408`.
  Exited cards carried `NOT CURRENT`, `SOCKETS —` and
  `LIVE CPU / MEMORY / SOCKETS: UNAVAILABLE`.
* Zero-socket current processes are present and open normally. A direct `get_view`
  call at 405 cards reported 296 of 345 live processes with zero sockets, 70 sockets
  on the busiest instance, 1,783 retained process rows, 3,958 connection rows and no
  collector errors.
* A high-socket process, a terminated process, a path-unavailable service process and
  an unsigned executable were opened and inspected.
* Group → instance → back navigation and `Ctrl`+wheel / `Ctrl`+0 were exercised in the
  desktop webview. A manual instance label did not change the executable group's
  label, and `CLEAR` restored the automatic class.
* Snapshot, compare, acknowledge, pause and settings flows worked.
* The NSIS installer ran silently (`/S`, exit 0). The installed per-user copy reported
  `LIVE`, rendered the overview at 5 draws/s and the process region at 20 draws/s, and
  showed readable rows. The installed binary differed from the build artifact in
  three bytes of bundle metadata.

## Measurements

Sampling: process-tree walk every 10 seconds for 10 minutes (overview, focused,
59 samples) and 3 minutes (process region, 18 samples), plus `get_view` round trips
measured inside the webview.

| Metric | Overview idle (10 min) | Process region open (3 min) |
|--------|------------------------|-----------------------------|
| Backend CPU (one core) | 5.61% avg, 7.50% max | 4.40% avg, 5.78% max |
| Whole-tree CPU (one core) | 20.71% avg, 25.94% max | 29.32% avg, 35.47% max |
| Backend working set | 42.0–45.1 MB | 34.9–36.0 MB |
| Backend private bytes | 13.4–16.1 MB | 13.0–14.0 MB |
| Tree working set (7 processes) | 526.3–538.2 MB | 495.7–541.5 MB |
| Canvas draw rate (HUD) | 5 FPS | 20 FPS |
| Database + WAL growth | +16 KB/min | +5.5 KB/min |

* A 3-minute overview sample taken while the window was not reliably foreground
  measured 16.15% tree CPU and 454 MB. The focused 10-minute figures above are the
  representative ones.
* `get_view` at ~400 cards took 50.8–304.8 ms in a 10-call sample, median 67.1 ms.
  HUD readings during normal use were 13–59 ms, with a 91.5 ms reading at the end of
  the long run. The tail is the renderer waiting while the collector holds the engine
  lock for a tick.
* Whole-tree CPU is ~1.3% of the 16-core machine in the focused overview and ~1.8%
  with the dense process grid open; the Rust backend alone is ~0.3–0.4%.
* The database grew by 164 KB in 10 minutes (7.32 MB to 7.49 MB) during the overview
  run and by 5.5 KB/min during the quieter process-region sample. Growth tracks
  socket and event churn; process rows are retained by design.
* The renderer caps work at 5 Hz (overview) and 20 Hz (region). A 6-second V8 profile
  was ~84% idle; `measureText` accounted for ~2% of samples. Remaining cost is mostly
  WebView2 rasterisation.

## Remaining limitations

* Sampling is not capture; short-lived sockets can be missed.
* UDP rows have no remote peer in the Windows API and are shown as `BOUND`.
* Attribution is point-in-time; kernel-held or orphaned sockets are unattributed.
* Process metadata and signatures are permission- and size-bounded.
* The process table is never pruned, so the database grows slowly with each new
  process identity; the UI lists terminated cards for 24 hours / 60 rows.
* Historical process sockets are not replayed as present state.
* WebView2 dominates summed memory; the Rust backend stays at roughly 35–45 MB.
* `get_view` can wait up to ~300 ms behind a collector tick. The UI polls
  asynchronously and the HUD reports the delay.
