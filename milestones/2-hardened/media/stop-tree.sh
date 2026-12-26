#!/bin/sh
# stop-tree.sh PID: stop a process and all its descendants, as some agent harnesses do when a command takes too long.
all() { for p in $(pgrep -P $1); do all $p; done; echo $1; }
p=$(all $1); kill -TERM $p; sleep 0.2; kill -KILL $p 2>/dev/null; true
