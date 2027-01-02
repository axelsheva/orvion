#!/bin/sh
# Open the shared shop workspace on the same local server as Render.
set -eu
cd "$(dirname "$0")"
export ORVION_OPEN_WEB=cloud
exec ./Start.command
