## Release checklist

1. Confirm the working tree is clean and CI passes on the commit to release.
2. Bump the version in all of these places so they stay identical:
   - `package.json`
   - `src-tauri/tauri.conf.json`
   - `core/Cargo.toml`
   - `probe/Cargo.toml`
   - `src-tauri/Cargo.toml`
   - the README release filename and checksum instructions if they include a version
3. Run `cargo update` only if the release intentionally refreshes dependencies, then
   re-run the advisory scan and license review.
4. Build locally and verify the installer:

   ```powershell
   npm ci
   npm run build
   cargo test --workspace
   npm run tauri build

   $installer = Get-ChildItem 'target/release/bundle/nsis/*.exe' | Select-Object -First 1
   Get-FileHash $installer.FullName -Algorithm SHA256
   ```

5. Install the built installer, launch it, confirm the HUD reports `LIVE`, and check
   that no network activity originates from the app.
6. Commit the version bump and push it to the default branch.
7. Create and push an annotated tag:

   ```powershell
   git tag -a v0.1.0 -m "Living System v0.1.0"
   git push origin v0.1.0
   ```

   The `Release` workflow builds the NSIS installer and portable executable, writes
   `SHA256SUMS.txt`, and opens a **draft** GitHub release.
8. Review the draft: release notes, asset names, checksums and screenshots. Publish
   it manually.
9. Verify the published assets by downloading them into an empty directory and
   comparing the SHA-256 values.
10. Update the README if the download filename or install guidance changed.

## Versioning

The project uses semantic versioning. While the major version is `0`, minor bumps
may include behavior changes and patch releases should remain compatible.

## Signing

The release workflow does not sign binaries. If a code-signing certificate becomes
available, add it as encrypted repository secrets and sign the installer and
executable after the build, before checksums are written. Never commit a
certificate or its password.
