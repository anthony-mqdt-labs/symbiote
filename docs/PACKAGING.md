# Packaging (macOS arm64)

## Build locally

Requires macOS 13+ on Apple Silicon and the Metal toolchain (`xcodebuild -downloadComponent MetalToolchain`;
GPUI compiles Metal shaders). Build the binaries first, then bundle them:

```sh
cargo build --workspace --release
scripts/bundle-macos.sh release
```

Use `cargo build --workspace` plus `scripts/bundle-macos.sh debug` for a debug bundle. The script
does **not** run cargo or download anything; it fails clearly if `target/<profile>/symbiote-app` or
`target/<profile>/symbiote` is missing. It writes `dist/Symbiote.app`, then
`dist/Symbiote-<version>-macos-arm64.zip`, and prints the zip path and its SHA-256.

## CI

`.github/workflows/release.yml` runs **only** on `workflow_dispatch` and on pushed tags matching
`v*` — never on ordinary pushes or PRs. On `macos-15` it installs the Metal toolchain and a minimal
stable Rust toolchain, runs `cargo build --workspace --release --locked` and
`cargo test --workspace --locked`, then calls the same bundle script. Tag runs upload the zip to the
existing GitHub Release for that tag (`gh release upload ... --clobber`); manual runs upload it as a
workflow artifact. Actions are pinned to full commit SHAs, no caching actions are used, and
`github.token` is the only secret (release upload has `contents: write` scoped to its own job).

## Signing and Gatekeeper

The bundle is **ad-hoc signed only** (`codesign --force --deep --sign -`): there is no Developer ID
identity and no notarization. On a downloaded zip, Gatekeeper blocks first launch. Since macOS 15
Sequoia, Control-click → **Open** no longer overrides this; use System Settings → Privacy &
Security → **Open Anyway** after the first blocked attempt, or remove the quarantine attribute:

```sh
xattr -dr com.apple.quarantine Symbiote.app
```

Choosing a signing identity and notarizing, and the Tier 1 provider story, are open operator
decisions: see [STATUS.md](../STATUS.md#open-decisions).

## Runtime paths inside the bundle

A binary inside `X.app/Contents/MacOS/` reads tracks from `Contents/Resources/tracks` (and challenges beside it) and logs to
`~/Library/Logs/Symbiote` (`crates/core/src/util.rs` → `bundle_resources`). `SYMBIOTE_TRACKS` and
`SYMBIOTE_LOG_DIR` still override; dev builds keep the repo paths.

## CI test coverage note

The release runner has no Go/Bun, so the nine e2e tests that materialize a track skip there
(`toolchain()` in `crates/core/tests/daemon_e2e.rs`; cargo hides the SKIPPED line for passing
tests). Run `cargo test --workspace` and `symbiote verify-track all --git` locally before tagging a
release — those cover the learner toolchains.
