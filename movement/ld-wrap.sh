#!/bin/sh
# Same linker wrapper as wind_meteors's (one copy, so fixes do not drift).
exec "$(dirname "$0")/../wind_meteors/ld-wrap.sh" "$@"
