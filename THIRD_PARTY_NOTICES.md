# Third-party notices

Living System is distributed under the Apache License, Version 2.0. It depends
on the open-source components below. This file is an attribution summary, not a
replacement for the license texts shipped with each package.

The resolved dependency graph is pinned in [`Cargo.lock`](Cargo.lock) and
[`package-lock.json`](package-lock.json). At the time of the v0.1.0 release
`cargo metadata` reported 426 Rust packages (including the three workspace
crates) and the npm lockfile contained 78 packages. No GPL or AGPL dependency
is part of the build.

## Direct runtime dependencies

| Component | Version | License | Project |
|-----------|---------|---------|---------|
| Tauri | 2.13 | MIT OR Apache-2.0 | https://tauri.app |
| serde / serde_json | 1.x | MIT OR Apache-2.0 | https://serde.rs |
| rusqlite | 0.44 | MIT | https://github.com/rusqlite/rusqlite |
| libsqlite3-sys / SQLite | 0.41 / bundled | MIT / Public Domain | https://sqlite.org |
| sha2 | 0.10 | MIT OR Apache-2.0 | https://github.com/RustCrypto/hashes |
| time | 0.3 | MIT OR Apache-2.0 | https://github.com/time-rs/time |
| @tauri-apps/api | 2.13 | MIT OR Apache-2.0 | https://tauri.app |

## Build and development dependencies

| Component | Version | License |
|-----------|---------|---------|
| tauri-build | 2.x | MIT OR Apache-2.0 |
| @tauri-apps/cli | 2.13 | MIT OR Apache-2.0 |
| Vite | 6.x | MIT |
| TypeScript | 5.x | Apache-2.0 |
| tempfile | 3.x | MIT OR Apache-2.0 |

## Transitive dependency licenses

The build was audited with the license metadata in `Cargo.lock` and
`package-lock.json`. The Rust graph is predominantly permissively licensed:

| License expression | Packages |
|--------------------|----------|
| MIT OR Apache-2.0 | 184 |
| MIT | 101 |
| Apache-2.0 OR MIT | 37 |
| Unicode-3.0 | 18 |
| Zlib OR Apache-2.0 OR MIT | 17 |
| Unlicense OR MIT | 14 |
| MIT/Apache-2.0 | 14 |
| MPL-2.0 | 5 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 5 |
| Apache-2.0 (including the three workspace crates) | 5 |
| Apache-2.0/MIT | 3 |
| BSD-3-Clause, Zlib, and other dual permissive grants (7 expressions, 2 packages each) | 14 |
| Other permissive single-package expressions (0BSD, ISC, CC0, LLVM exception) | 9 |

The five MPL-2.0 crates are `cssparser`, `cssparser-macros`, `dtoa-short`,
`option-ext` and `selectors`. They are used unmodified as transitive build
dependencies of Tauri's HTML/CSS processing and are compatible with an
Apache-2.0 application. Their source is available from crates.io.

`r-efi` is offered under `MIT OR Apache-2.0 OR LGPL-2.1-or-later`; this project
relies on the MIT grant and does not distribute LGPL-covered code.

## Platform components

* **Microsoft Edge WebView2** is required at runtime and is provided by
  Microsoft under its own terms. The NSIS installer can bootstrap the Evergreen
  WebView2 runtime; the project does not redistribute its binaries.
* **NSIS** is used to produce the Windows installer. The installer is built
  locally or in GitHub Actions and is not a runtime dependency of the app.

## Reproducing the inventory

```powershell
cargo metadata --format-version 1
npm ls --all
```

Full license texts are included in the downloaded crate and npm package
contents. If you redistribute a modified build, retain this file together with
the `NOTICE` and `LICENSE` files.
