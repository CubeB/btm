#!/bin/sh
# chk.sh SCENARIO [N]: build nothing; run the host with the module and print the first N frames whose counts differ (battle, interface, frontend, sound)
HERE=$(cd "$(dirname "$0")" && pwd)
sh $HERE/run_scenario.sh $1 >/tmp/work/out/$1.log 2>&1
python3 -I $HERE/fcdiff.py $1 ${2:-30}
