#!/usr/bin/env bash
# Release-note screenshot capture (v0.8.9 tooling lane).
#
# Usage (from the repo root, or from anywhere via the script's own dir):
#   ./scripts/release-screenshots.sh
#   RUBRIC_SCREENSHOT_DIR=/tmp/shots ./scripts/release-screenshots.sh
#
# What it does:
#   1. Runs the #[ignore]d kittest capture test:
#        cargo test -p rubric --test release_screenshot_capture -- --ignored
#   2. Lists the PNGs it produced so the coordinator can embed them in the
#      GitHub release notes.
#
# Notes:
#   - Output defaults to scripts/release-screenshots/ (override with
#     RUBRIC_SCREENSHOT_DIR). PNGs are release artifacts, never committed.
#   - The capture test uses kittest's wgpu renderer; on CI use the same
#     software-Vulkan setup as the kittest job (lavapipe).
#   - Not wired into release.yml yet (coordinator decision after review).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

export RUBRIC_SCREENSHOT_DIR="${RUBRIC_SCREENSHOT_DIR:-$REPO_ROOT/scripts/release-screenshots}"

echo "[release-screenshots] output dir: $RUBRIC_SCREENSHOT_DIR"
mkdir -p "$RUBRIC_SCREENSHOT_DIR"

cargo test -p rubric --test release_screenshot_capture -- --ignored --nocapture

echo
echo "[release-screenshots] captured PNGs:"
if compgen -G "$RUBRIC_SCREENSHOT_DIR/*.png" > /dev/null; then
    ls -la "$RUBRIC_SCREENSHOT_DIR"/*.png
else
    echo "[release-screenshots] WARNING: no PNGs were produced" >&2
    exit 1
fi
