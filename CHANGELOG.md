# Changelog

All notable changes to Living System are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/).

## [0.1.0] - 2026-12-12

First public preview. Windows 10/11 x64 only; unsigned build.

### Added

- IPv4 and IPv6 TCP/UDP socket collection through the Windows IP Helper API.
- Process enumeration with parent ancestry, image path, command line, user and
  elevation where permissions allow.
- Socket-to-process correlation guarded by PID plus process creation time.
- Process-instance cards for every live process, including processes with zero
  sockets, and a bounded window of recently exited instances.
- Executable grouping by normalized image path, with unattributed kernel-held
  sockets kept separate.
- Focused investigation view with identity quality, ancestry, signature, SHA-256,
  CPU, memory and per-instance sockets.
- Baseline seeding and novelty observations for executables, destinations,
  listeners and ancestry pairs.
- Separate operator classifications for executable groups and process instances.
- Local SQLite persistence in WAL mode for connections, processes, events,
  notifications, snapshots, settings and file facts.
- Search, scope/protocol/state filters, sorting, snapshots and notification
  acknowledgement.
- Offline Authenticode verification and bounded SHA-256 enrichment on a
  lowest-priority worker.
- Canvas overview and region views with measured draw rate and IPC latency.
- Headless `living-probe` validation and benchmarking harness.
- Synthetic browser demo with an explicit non-telemetry banner.

### Security

- Read-only application with no outbound network access, shell execution or
  remediation actions.
- Tauri capability set limited to `core:default`; production CSP restricted to
  self-hosted assets and IPC.
- Parameterized SQL and escaped HTML output.
- Upgraded `rusqlite` to 0.44 / `libsqlite3-sys` 0.41 to resolve the SQLite
  advisory affecting earlier bundled versions.
- Replaced `chrono` with `time` for timestamp formatting; the remaining
  informational `chrono` entry in `Cargo.lock` comes from optional or dev-only
  features that are not enabled in the Windows build.

### Known limitations

- Sampling cannot observe sockets that open and close between ticks.
- UDP peers are unavailable from the Windows API; UDP endpoints show `BOUND`.
- Registry, file-system, identity, service and firewall collectors are not
  implemented.
- Signatures are verified offline and revocation is not checked.
- The installer is unsigned and may trigger SmartScreen.
