# Contributing to Living System

Thanks for taking the time to contribute. Living System is a Windows-only,
read-only host observatory. It is an early-stage project, so small, focused changes
with tests are much easier to review than large rewrites.

## Before you start

* Read the [README](README.md), especially **What it deliberately does not do** and
  **Accuracy and limitations**.
* Search existing issues and pull requests before opening a new one.
* For security problems, follow [SECURITY.md](SECURITY.md) instead of opening a
  public issue.
* By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Development setup

Requirements: Windows 10/11 x64, Node.js 20+, Rust stable with the MSVC toolchain,
Visual Studio Build Tools with the C++ workload, and the WebView2 runtime.

```powershell
npm install
npm run tauri dev
```

The frontend alone runs against a synthetic dataset:

```powershell
npm run dev
```

## Before opening a pull request

Run the same checks as CI:

```powershell
npm run build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

If you changed the icon generator, run `npm run icon` and commit the generated
`src-tauri/icons/icon.ico` and `icon.png`.

## Design constraints

These are not style preferences; they are part of the project's security and honesty
model. A change that breaks one of them needs an explicit design discussion first.

1. **Read-only.** The application must not terminate processes, write registry keys,
   change firewall or security settings, execute commands, or bind listening ports.
2. **No outbound network.** No HTTP clients, telemetry upload, cloud calls, remote
   configuration, or auto-update mechanism. The only network access is local IPC
   between the webview and the Rust backend.
3. **Collection is independent of rendering.** The engine thread owns collection and
   SQLite. Canvas work must never block a tick.
4. **Bounded work.** Cap rows, file sizes, query results, notification bursts and
   retention. Do not add unbounded history scans or unbounded memory growth.
5. **Honest labels.** Missing values are `UNAVAILABLE`, never zero. Do not present an
   absence of collection as an absence of activity. Classifications are operator
   observations, not verdicts.
6. **Identity is PID + creation time.** Do not key process state on PID alone.
7. **SQL is parameterized.** Table and column names may be selected from a fixed
   allow-list, never interpolated from user input.
8. **HTML is escaped.** Any host-derived string rendered into the DOM must pass
   through the existing escaping helper. Prefer `textContent` for dynamic labels.
9. **Tauri permissions stay minimal.** The capability set is currently
   `core:default`. Do not add shell, filesystem, HTTP or process plugins without a
   review of the threat model.
10. **No secrets or personal data.** Do not commit databases, logs, screenshots of a
    real host, hostnames, usernames, IP addresses, or credentials.

## Tests

Add unit tests for changes to collection normalization, identity, scope
classification, baseline rules, retention, settings and storage. Tests must not
depend on the live host; use `Store::open_in_memory()` and synthetic samples.

For behavior that needs real Windows APIs, describe the manual verification in the
pull request and, where possible, use `living-probe` output as evidence.

## Dependencies

Prefer the standard library and existing dependencies. New dependencies must be
permissively licensed (MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0 for unmodified
build-time use). Do not add GPL, AGPL, SSPL or source-available-only code.

When changing dependencies:

* commit the updated `Cargo.lock` or `package-lock.json`;
* run `npm audit --omit=dev` and the Rust advisory scan described in
  [SECURITY.md](SECURITY.md);
* update `THIRD_PARTY_NOTICES.md` if a direct dependency or license group changes.

## Commits and pull requests

* Keep commits focused and messages in the imperative mood
  (`Fix PID reuse guard in socket join`).
* Explain **what changed and why** in the pull request. Include the commands you ran
  and their results.
* Link the issue the change addresses, if one exists.
* Do not include generated build output, databases or screenshots of a real host.
* Expect review comments about privacy, bounds and honest UI wording.

Maintainers review pull requests on a best-effort basis. There is no guaranteed
response time, and no contributor license agreement is required.

## Reporting bugs and requesting features

Use the GitHub issue templates. For a bug, include:

* Windows version and app version;
* whether the app ran elevated;
* steps to reproduce;
* expected and actual behavior;
* relevant application logs or probe output **with hostnames, usernames, paths, IP
  addresses and command lines redacted**.

Never attach a real `living.db` file or a full screenshot of your desktop.
