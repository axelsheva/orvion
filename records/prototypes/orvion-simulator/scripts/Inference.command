#!/bin/sh
# Use the same local server as the other three workspaces.
set -eu
cd "$(dirname "$0")"
export ORVION_OPEN_WEB=inference
exec ./Start.command
