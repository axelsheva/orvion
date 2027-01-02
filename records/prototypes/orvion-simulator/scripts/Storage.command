#!/bin/sh
# Start the file recovery scenario on the shared local service.
set -eu
cd "$(dirname "$0")"
export ORVION_OPEN_WEB=storage
exec ./Start.command
