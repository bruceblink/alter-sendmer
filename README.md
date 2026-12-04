<div align="center">

<img src="assets/alter-sendme-mark.svg" width="96" alt="AlterSendmer logo">

# AlterSendmer

Native peer-to-peer file transfer built with Rust, NSH, GPUI, and sendmer.

[![CI](https://github.com/bruceblink/alter-sendmer/actions/workflows/ci.yml/badge.svg)](https://github.com/bruceblink/alter-sendmer/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/bruceblink/alter-sendmer)](https://github.com/bruceblink/alter-sendmer/releases/latest)
[![License](https://img.shields.io/github/license/bruceblink/alter-sendmer)](LICENSE)

</div>

AlterSendmer transfers files and folders directly between peers without uploading them to third-party
cloud storage. The GPUI application replaces the retired Tauri/WebView client previously maintained
at [`bruceblink/alter-sendme`](https://github.com/bruceblink/alter-sendme).

The current NSH workspace brings sending, receiving, live tasks, history, and preferences into one
native window. Historical `artifacts/acceptance-*-current.png` files show the earlier GPUI interface;
they are not evidence of the current NSH layout.

## Features

- Direct encrypted transfer over the sendmer iroh/QUIC stack, with NAT traversal and relay fallback.
- File and folder sending through the native picker or drag-and-drop.
- Ticket copy, paste, UTF-8 file import, and save actions with explicit sender and receiver cancellation.
- Optional automatic ticket copying when sharing becomes ready, with persisted preferences.
- Live progress, folder file counts, completion summaries, failure recovery, and transfer history.
- Persistent receive caching is enabled by default: while the sender and ticket remain available,
  verified data survives a failed or cancelled receive for reuse by a later process and is removed
  after a successful export.
- Versioned transfer events with session IDs, ordered phases, structured error summaries, and
  retry-aware history diagnostics.
- Sender controls for receiver-count limits, session lifetime presets, and explicit TM1 transfer
  manifests; legacy Collection V0 remains the default.
- System, dark, and light themes plus a dropdown containing all 21 bundled languages.
- Relay, retry, download-chunk, sender upload-limit, and receive-cache retention preferences.
- Diagnostics, signed update checks, and donation links.
- One native Rust process with no Node.js, Tauri, React, or WebView runtime.

## Install

Download installers from the Release for Windows x64 and ARM64, Linux amd64 and ARM64, or macOS
Apple Silicon. Windows offers NSIS and portable ZIP, Linux offers AppImage and DEB,
and macOS offers a DMG. See
[GitHub Releases](https://github.com/bruceblink/alter-sendmer/releases/latest). `SHA256SUMS` covers
the published packages and supply-chain evidence. Releases also contain an SPDX SBOM, Sigstore
signature bundles, and a GitHub provenance attestation; the application verifies the minisign
signature embedded in `latest.json` before installing an update.

## Development

Requirements:

- Rust `1.100` or newer
- Native GPUI build prerequisites for the target platform
- `cargo-packager` 0.11.8 when producing native packages

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo run
```

The application uses the published `gpui-kit` 0.11.0 crate with the `gpui-fast` backend and embeds the
NSH 0.7.2 native workspace surface. It consumes the
published [`sendmer`](https://crates.io/crates/sendmer) `0.13.0` crate through its opaque
`SendHandle` lifecycle API and versioned event envelope, so a clean checkout does not depend on a
sibling directory or Git revision.
The `manifest` and `persistent-recovery` features are enabled explicitly because the desktop client
uses TM1 manifests and persistent receive-cache recovery.
The optional upload limit is entered in MiB/s and converted to sendmer's shared payload bytes/s limit;
`Unlimited` remains the default and the desktop client does not implement a separate limiter.
The receive cache is also implemented by sendmer rather than the desktop client. It is enabled by
default with a seven-day TTL; preferences can disable it or select a 1-, 7-, or 30-day TTL for new
entries. Cleanup removes only expired, inactive entries with a recognized cache schema, preserving
active, unknown, and unexpired data. This recovery path does not promise permanent cross-device
resume and is not evidence of kernel-level packet-loss or latency fault injection.

The weak-network acceptance runbook is [docs/weak-network-acceptance.md](docs/weak-network-acceptance.md).
It uses sendmer's cache and retry behavior, records recovery state and final SHA-256, and applies
Linux `tc netem` profiles on a dedicated test interface.

## Packaging

```powershell
cargo install cargo-packager --version 0.11.8 --locked
cargo packager --release --formats nsis --out-dir dist/windows-x86_64
.\scripts\package-portable.ps1 -SkipBuild
```

Use `--formats appimage,deb` on Linux and `--formats app,dmg` on macOS. macOS builds apply and verify
an ad hoc signature on the full application bundle. Gatekeeper may still block an internet download
until the build is signed with Developer ID and notarized.

Release package filenames use `AlterSendmer-<version>-<platform>-<arch>`, for example
`AlterSendmer-0.8.0-macos-arm64.dmg`. Release tags build and sign all three operating-system packages,
generate `latest.json`, `SHA256SUMS`, an SPDX SBOM, Sigstore bundles, and a GitHub provenance
attestation, then publish the complete asset groups. The release workflow builds target packages
only for a pushed `v*` release tag. The minisign private key is stored only in
GitHub Actions secrets.

## Documentation

- [Mainline Design and Development Plan](docs/MAINLINE.md)
- [Migration from the Tauri client](docs/MIGRATION.md)

The repeatable Windows visual check is `scripts/capture-ui-acceptance.ps1`. It finds NSH controls by
semantic names, captures the workspace, receive input, history and settings at 1024x720 and 760x560,
and captures the language menu. Run it against a test instance with the matching UI locale:

```powershell
.\scripts\capture-ui-acceptance.ps1 -ProcessId <process-id> -LocaleCode en
# Clipboard, keyboard focus and ticket-boundary checks; use an empty test instance:
.\scripts\capture-ui-acceptance.ps1 -ProcessId <process-id> -LocaleCode en -ExerciseInput
```

CI starts the Windows test instance with `scripts/test-windows-native-ui.ps1` in an STA PowerShell
process. The Linux rendering check uses a temporary profile, Xvfb and Vulkan llvmpipe:

```sh
cargo build --locked --bin alter-sendmer
bash scripts/capture-ui-acceptance-linux.sh /tmp/alter-sendmer-native
```

The Linux check captures the real workspace at both supported sizes in Simplified Chinese and the
dark theme. It verifies window dimensions and stable, nonblank pixels; it does not exercise input or
transfers. Both CI checks upload screenshots, logs and source/environment metadata as
`native-ui-Windows` and `native-ui-Linux` artifacts. A failed capture is not an acceptance pass.

Workspace tests also mount the real NSH Rust component tree and dispatch host/input events. These
component tests cover UI behavior and approximate layout; they do not certify native rendering,
file pickers, operating-system clipboard integration, input methods, or high DPI. Native acceptance
results are recorded separately in [the mainline plan](docs/MAINLINE.md).

### Native desktop workflows

The functional runner starts two real application processes with independent profiles. It operates
Windows UI Automation or Linux AT-SPI, uses the native file dialogs and clipboard, and verifies
received files against the fixture's frozen SHA-256 inventory. Its report records each case,
process exit, cleanup result, and the workflows that were not exercised.
The extended cases protect an existing conflicting destination, check a real new connection at
zero progress, verify New Transfer, and exercise 16,384/16,385-byte UTF-8 input with a non-BMP
character. Linux's explicitly recorded empty-input probe temporarily edits and undoes the input;
it is separate from ordinary value reads and runs only after checking the reset's other effects.

```powershell
cargo build --locked --bin alter-sendmer
python scripts/test-desktop-native.py <fresh-evidence-directory>
```

```sh
bash scripts/test-desktop-native-linux.sh /tmp/alter-sendmer-functional
```

The Linux wrapper requires Xvfb, an X11 window manager, the AT-SPI Python bindings, xclip,
ImageMagick, a D-Bus session, the GTK desktop portal, and Mesa's software Vulkan driver. The CI
workflow installs these dependencies. macOS has a separate real-window capture command:

```sh
python3 scripts/capture-ui-acceptance-macos.py /tmp/alter-sendmer-macos
```

The macOS capture records window-frame pixels and the available accessibility capabilities.
It does not certify native transfer workflows or unmeasured client-area geometry.

`ALTER_SENDMER_PROFILE_DIR` selects an absolute, isolated profile directory. Theme, locale,
preferences, history, recovery metadata, cache, and the default download directory are all rooted
there. Without this variable, the application uses its normal operating-system directories.
`ALTER_SENDMER_WINDOW_SIZE=WIDTHxHEIGHT` is accepted only with an isolated profile, with width
760–3840 and height 560–2160. These options do not replace the native UI or the transfer adapter.

### Prototype screenshot comparison

The authoritative visual reference is the unchanged
[`prototypes/native-transfer-workspace/`](prototypes/native-transfer-workspace/) directory.
[`design-qa.md`](design-qa.md) records the comparison scope, evidence, and unresolved differences.
Capture the reference with Playwright/Chromium, and capture native pages through the real desktop:

```sh
python3 scripts/capture-prototype-reference.py --output /tmp/alter-sendmer-reference
bash scripts/test-desktop-native-linux.sh /tmp/alter-sendmer-pages target/debug/alter-sendmer --capture-pages
python3 scripts/compare-ui-screenshots.py <reference.png> <native.png> \
  --output <comparison-directory> --state-note '<page, locale, theme and content state>'
```

On Windows, use `python scripts/capture-native-pages.py <fresh-evidence-directory>` for native
page captures. The comparison refuses unequal pixel dimensions and never resizes or masks images.
It produces a side-by-side image, a 50% overlay, an amplified difference image, and raw pixel
metrics. Pixel metrics describe differences; they do not automatically establish acceptance.
The prototype's demonstration transfers remain design data. Real desktop captures use actual
application state, and production behavior differences are recorded explicitly.

CI also runs `scripts/capture-visual-evidence.py <native-evidence-directory>` on Windows and Linux.
It captures the unchanged prototype on the same runner, verifies the reference source hashes and
18 static page/theme/size combinations and four functional comparisons (760 × 560 saved settings footer and 1024 × 720 short-ticket rejection, each in both themes), and pairs them with the clean checkout's native images. Browser
dependencies use an isolated temporary runtime outside the uploaded evidence. A
`captured_and_compared` result means all image pairs exist; visual acceptance still requires review.

## Privacy and License

Transfer history contains metadata only and never file contents. AlterSendmer is licensed under
[AGPL-3.0](LICENSE). See the [privacy policy](PRIVACY.md) for the local data and network services used
by the native application.

Support development through [GitHub Sponsors](https://github.com/sponsors/bruceblink) or
[Buy Me a Coffee](https://buymeacoffee.com/bruceblink).
