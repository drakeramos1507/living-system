## Summary

<!-- What changes, and why? Link the issue if one exists. -->

## Scope

- [ ] Collection / correlation
- [ ] Storage / history
- [ ] User interface
- [ ] Build, packaging or documentation
- [ ] Dependency update

## Verification

<!-- Commands run and results. Remove host-specific output. -->

```text
npm run build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Checklist

- [ ] The change keeps the application read-only and local-only.
- [ ] No outbound network access, command execution or new Tauri permissions were added.
- [ ] New collection or storage work is bounded (rows, file size, memory, retention).
- [ ] Host-derived strings are escaped before HTML insertion, or use `textContent`.
- [ ] SQL remains parameterized; dynamic identifiers use a fixed allow-list.
- [ ] Tests cover the changed core behavior, or the PR explains why they cannot.
- [ ] `THIRD_PARTY_NOTICES.md` was updated if dependencies or licenses changed.
- [ ] No database, log, secret, personal path, hostname or real-host screenshot is included.
