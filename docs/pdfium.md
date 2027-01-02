# PDF engine

Rubric renders PDF pages through a **pluggable PDF engine**:

1. **PDFium** (default on x86_64 + macOS arm64 + Windows) — linked at run time
   (never at build time — see `Cargo.toml` and DECISIONS.md, 2026-10-20 "PDF
   crate choice"). The PDFium shared library is **bundled in all release
   artefacts** (plain zips and package-workflow installers alike) for these
   platforms. The packaging job fails if PDFium is missing.
2. **hayro** (pure Rust, used for Linux aarch64 releases) — build with
   `cargo build --release --features hayro`; no native library needed at all.
   hayro-syntax probes page sizes and hayro renders pages. hayro is the default
   engine for Linux aarch64 because no PDFium pre-built exists for that
   architecture.

Everything else (markups, measurements, review workflow, `.rubric.json`
persistence, export and print) works without either engine's library, and
Rubric reports a clear status message instead of crashing when a PDF cannot
be opened.

## Where Rubric looks for the PDFium library (fallback)

For non-release builds (e.g. `cargo run`), or if the bundled library is
somehow missing, the app falls back to discovery:

1. `RUBRIC_PDFIUM_PATH` — either the shared library itself or the directory
   containing it (`.../lib/libpdfium.so`, `libpdfium.dylib` or `pdfium.dll`).
2. The directory the `rubric` executable lives in, and its `lib/`
   subdirectory.
3. The system library search path.

Release downloads (v0.4.1+) **do not need this fallback** — the library is
already bundled.

## Downloading PDFium (for developers only)

Pre-built binaries are published by the PDFium project (BSD-3-Clause):

- <https://github.com/bblanchon/pdfium-binaries/releases> — pick the archive
  matching your platform (`pdfium-linux-x64.tgz`, `pdfium-mac-*`, `pdfium-win-*`).

Examples:

```bash
# Linux — extract next to the executable (dev builds only)
mkdir -p lib && tar -xzf pdfium-linux-x64.tgz -C lib

# Windows — unzip pdfium-win-x64.tgz and keep pdfium.dll beside rubric.exe

# Any platform — or just point at wherever you unpacked it
export RUBRIC_PDFIUM_PATH=/path/to/lib
```

Linux packages may also provide PDFium as `libpdfium.so` (Arch,
`pdfium-binaries` AUR-style drop-in or a manual install) — it is found by rule 3.

## Verifying the runtime

Open a PDF via **File ▸ Import PDF…**. The status bar shows "Importing…",
"Imported N page(s)" on success, or an explicit error naming what was missing.
No silent fallback: a failed import is always visible.

## Packaging note (v0.4.1+)

**All release artefacts bundle the required PDF runtime:**

- Plain zips (`rubric-<os>-<arch>.zip`): PDFium bundled for x86_64 Linux,
  macOS arm64, Windows x86_64; hayro build (no PDFium needed) for Linux
  aarch64.
- Package-workflow installers (AppImage, DMG, MSI, Windows portable zip):
  PDFium bundled inside the installer.

The packaging job **fails** if the required runtime is missing — a PDF-less
artefact must never ship silently. The BSD-3 licence text travels with the
bundled library.

## Pinned download hashes (supply-chain integrity, issue #493)

The packaging and release workflows fetch the PDFium runtime and the
`linuxdeploy` AppImage builder from third-party GitHub releases. Those URLs are
pinned by tag, but a tag is mutable upstream, so every download is verified
against the SHA-256 recorded below before it is extracted or executed. A
tampered or drifted download fails the job instead of shipping.

PDFium tarballs - upstream tag `chromium/7881` of
`bblanchon/pdfium-binaries` (recorded 2027-01-02, digests cross-checked against
a live download):

| File | SHA-256 |
|---|---|
| `pdfium-linux-x64.tgz` | `1470e21b8b4a3b4ad7f85684e2da11d94f3b69a86d81dee11b9b6709d927ac1d` |
| `pdfium-mac-arm64.tgz` | `52e94ca5aa8847934330daf3f8150c190682c5ca93831468794f8b90d4392e40` |
| `pdfium-mac-univ.tgz` | `df451a413c3609585e84a4a91110a9bc889cff05fe3b2db0ed817c9e90c3f7d3` |
| `pdfium-win-x64.tgz` | `73cc0de638ac2095e7445bf56a38200a5b7c7ca0e9f4ba144598f2457377ac08` |

`linuxdeploy` AppImage builder - `continuous` channel of
`linuxdeploy/linuxdeploy` (recorded 2027-01-02, digest cross-checked against a
live download). The channel is rebuilt upstream at any time, so this pin must be
refreshed deliberately whenever the packaging job is touched:

| File | SHA-256 |
|---|---|
| `linuxdeploy-x86_64.AppImage` | `e22cb6defec1045bf7a3e110cb24175d0d83ae18060f3a05762f8eaf7e8f58c9` |

The optional `zipmerge` step was removed: its upstream repository
(`AppImage/zipmerge`) no longer exists, the download failed silently behind
`|| true` on every run, and the binary was never invoked anywhere in the
workflows.
