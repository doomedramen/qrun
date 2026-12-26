#!/bin/sh
# work.sh NAME SECONDS: a job that writes the time into the file `times` once a second.
i=0
while [ $i -lt $2 ]; do echo "$(date +%T) job $1 works" >>times; sleep 1; i=$((i + 1)); done
