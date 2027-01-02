#!/bin/sh
# Reuse the simulator, its journal and the wallet port.
set -eu
cd "$(dirname "$0")"
export ORVION_OPEN_WEB=1
exec ./Start.command
