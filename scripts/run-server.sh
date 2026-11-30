#!/usr/bin/env bash
# Start the local diary server with config/global_config.yaml (separate from the GUI by design).
set -euo pipefail

SCRIPT_PATH=$(realpath -- "${BASH_SOURCE[0]}")
cd -- "$(dirname -- "${SCRIPT_PATH}")/.."
export DIARY_LOG=debug
exec make server
