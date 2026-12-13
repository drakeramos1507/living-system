# Security policy

## Supported versions

| Version | Supported |
|---------|-----------|
| 0.1.x   | Yes       |

Living System is an early public preview. Security fixes are applied to the current
release line; older builds may not receive patches.

## Reporting a vulnerability

Please **do not open a public issue** for a vulnerability, a bypass of the read-only
design, or a privacy leak.

Use GitHub's private vulnerability reporting on the repository's **Security** tab,
or open a draft advisory from [the advisory page](../../security/advisories/new).
If private reporting is unavailable, contact the maintainers through the contact
method on the repository profile and say that you need a private channel.

Include:

* affected version and Windows build;
* a description of the issue and its impact;
* reproduction steps or a proof of concept;
* whether the app was running elevated;
* any suggested fix.

**Redact real telemetry.** Do not send your `living.db`, hostname, username, full
process list, command lines, public IP addresses or other host-specific data. Use the
synthetic demo dataset or minimal hand-written examples.

## What to expect

This is a volunteer project. Reports are acknowledged and triaged on a best-effort
basis; there is no bug bounty and no guaranteed response deadline. Please allow time
for a fix before public disclosure. Credit is offered unless you ask otherwise.

## Security posture

Living System is designed to be a small, local, read-only observer.

* **No outbound network access from application code.** No HTTP client, telemetry
  upload, analytics, crash reporting, remote configuration or auto-update. WebView2
  is a Microsoft system component with its own update policy.
* **No command execution.** The application does not spawn shells or run host
  commands.
* **Minimal Tauri capabilities.** The only capability is `core:default`; no shell,
  filesystem, HTTP or process plugins are enabled.
* **Strict CSP.** The production content security policy allows only self-hosted
  assets and Tauri IPC.
* **Parameterized SQL.** Queries use bound parameters. Dynamic table and column names
  come from fixed allow-lists.
* **Escaped output.** Host-derived strings are escaped before insertion into HTML;
  dynamic panel titles use `textContent`.
* **Bounded enrichment.** Hashing is limited to files at or below 64 MB and runs on a
  lowest-priority worker.
* **Local-only persistence.** The application database lives under
  `%LOCALAPPDATA%\LivingSystem`. WebView2 also writes its standard runtime cache
  under `%LOCALAPPDATA%\com.livingsystem.observatory`. No telemetry is uploaded.

### Sensitive local data

The SQLite database contains host-specific telemetry: hostname, interface addresses,
process paths and command lines, usernames, sockets, signatures and file hashes. It
is **not encrypted**. Protect it with file-system permissions and treat backups as
sensitive. Deleting the directory resets the observatory.

### Unsigned builds

Release installers are currently unsigned. Verify the SHA-256 checksum published
with the release. Windows SmartScreen warnings are expected. A matching hash
confirms integrity of the download, not the trustworthiness of the publisher; build
from source if you require a binary you compiled yourself.

## Dependency security

The dependency graph is pinned in `Cargo.lock` and `package-lock.json`.

* `npm audit --omit=dev` reports no known vulnerabilities in production npm
  dependencies.
* The SQLite CVE affecting `libsqlite3-sys` before 0.39.0 is resolved: the project
  uses `rusqlite 0.44` with `libsqlite3-sys 0.41`.
* `cargo tree -i chrono` prints nothing for the Windows build. `chrono` remains in
  `Cargo.lock` only because several crates list it as an optional or dev-only
  dependency (`rusqlite`, `schemars`, `serde_with`, `winreg`); none of those
  features are enabled in this project. The informational advisory
  RUSTSEC-2026-0543 ("chrono is unmaintained") is therefore tracked but does not
  affect shipped binaries.

To reproduce the Rust advisory scan, use `cargo audit` or the
[OSV-Scanner](https://google.github.io/osv-scanner/) against `Cargo.lock`.

## Scope

In scope: the desktop application, installer, Rust core, frontend, IPC surface,
build scripts and release artifacts.

Out of scope: vulnerabilities in Windows itself, WebView2, or third-party
dependencies that are already publicly documented and not reachable through Living
System; social-engineering attacks that require the user to run a modified binary;
and findings that require administrator-level access to the local database.
