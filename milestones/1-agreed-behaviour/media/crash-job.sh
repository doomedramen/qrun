#!/bin/sh
# job.sh NAME SECONDS: notes the time every 0.1 s while it runs
f=../ticks.$1
end=$(($(date +%s%N) + $2 * 1000000000))
while t=$(date +%s%N); [ $t -lt $end ]; do echo $t >>$f; sleep 0.1; done
echo "$1 finished"
