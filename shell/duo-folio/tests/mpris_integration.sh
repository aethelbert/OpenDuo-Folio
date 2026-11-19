#!/bin/bash
# The media player reader against a fake MPRIS player, on a private session bus.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
exec dbus-run-session -- python3 -I "$here/mpris_integration.py"
