#!/bin/sh
# Shows what qrun is for: two benchmark runs started at the same moment, first directly, then
# through qrun. Directly they overlap and each takes about twice its true time.
#
#   scripts/overlap-demo.sh [QRUN]      (default: target/release/qrun of this checkout)
#
# Exits 0 only if the direct runs overlapped and the qrun runs did not. It keeps every core busy
# for about 20 seconds. The daemon it uses is its own, and is gone at the end.
#
# To stop it early, send SIGTERM to the script, also when it runs as a queued job. Its process is
# the one of `pgrep -fl overlap-demo.sh` that is `/bin/sh` and has no --job.
# After a hard end (SIGKILL, `qrun cancel`) it cannot clean up. For the DIR that is left, one of
# ls -d "${TMPDIR:-/tmp}"/qrun-demo.*, first wait until `pgrep -f DIR` finds none of its runs (a few
# seconds; one that waits would start the daemon again). Then:
#   kill "$(cat DIR/daemon/pueue.pid)"
#   launchctl bootout "gui/$(id -u)/dev.qrun.daemon.HEX"     (only macOS; the HEX is in DIR/daemon/launchd.plist)
#     Type the whole label. With an empty one this command logs you out.
#   rm -r DIR

# The time in milliseconds, and as a clock shows it.
now() {
    set -- $(date '+%s%N %H:%M:%S')
    # An older macOS has no %N: whole seconds then.
    [ ${#1} -eq 19 ] || set -- "${1%%[!0-9]*}000000000" "$2"
    ms=${1%??????}
    echo "$ms $2.${ms#??????????}"
}

# The benchmark: count to $1 on every core at once, then write to the file $2: start, end, and
# whether another run was under way. That is seen from the file each run keeps while it runs, not
# from the times, which can be whole seconds.
job() {
    met=no
    : >"$2.on"
    for run in "${2%/*}"/*.on; do
        [ "$run" = "$2.on" ] || met=yes
    done
    start=$(now)
    core=$(getconf _NPROCESSORS_ONLN)
    while [ "$core" -gt 0 ]; do
        (i=0; while [ $i -lt "$1" ]; do i=$((i + 1)); done) &
        pids="$pids $!"
        core=$((core - 1))
    done
    wait
    echo "$start $(now) $met" >"$2"
    rm "$2.on"
}

pids=
if [ "$1" = --job ]; then
    trap 'kill $pids 2>/dev/null; exit 1' HUP INT TERM
    job "$2" "$3"
    exit
fi

# Stops what still runs, and the daemon: launchd keeps its definition until it is told not to.
clean() {
    trap '' HUP INT TERM PIPE
    # If nobody reads the output any more, the shell of macOS keeps the line it could not write and
    # puts it into the next $(...). This gets rid of it.
    exec >/dev/null
    echo
    [ -z "$pids" ] || kill $pids 2>/dev/null
    wait
    daemon=
    read -r daemon 2>/dev/null <"$dir/daemon/pueue.pid"
    case $daemon in
    '' | 0* | *[!0-9]*) ;; # not a process id
    *)
        kill "$daemon" 2>/dev/null
        tries=10
        while kill -0 "$daemon" 2>/dev/null && [ $tries -gt 0 ]; do
            sleep 1
            tries=$((tries - 1))
        done
        ;;
    esac
    plist=$dir/daemon/launchd.plist
    if [ -f "$plist" ]; then
        label=$(sed -n 's:.*<key>Label</key><string>\(.*\)</string>.*:\1:p' "$plist")
        uid=$(id -u)
        # Without a label or a user, bootout could end the whole login session.
        case $label in dev.qrun.daemon.*) hex=${label#dev.qrun.daemon.} ;; *) hex= ;; esac
        case $uid:$hex in
        :* | *: | *[!0-9a-f:]*) echo "no label of a qrun daemon in $plist: nothing unloaded" >&2 ;;
        *) for domain in gui user; do launchctl bootout "$domain/$uid/$label" 2>/dev/null; done ;;
        esac
    fi
    rm -rf "$dir"
}

# Runs the benchmark twice at once, with the command $2... in front, and prints both. Sets
# `overlap` to yes or no. Of two runs that overlap, the one that starts last meets the other.
pair() {
    way=$1
    shift
    for n in 1 2; do
        "$@" "$self" --job "$count" "$dir/$way$n" >"$dir/$way$n.out" 2>&1 &
        pids="$pids $!"
    done
    wait
    pids=
    overlap=no
    for n in 1 2; do
        if [ ! -s "$dir/$way$n" ]; then
            echo "overlap-demo: run $way $n failed:" >&2
            tail -n 5 "$dir/$way$n.out" >&2
            exit 1
        fi
        read -r start from end to met <"$dir/$way$n"
        printf '%-8s  %s  %s  %s\n' "$way $n" "$from" "$to" "$(seconds $((end - start)))"
        [ "$met" = no ] || overlap=yes
    done
}

verdict() {
    if [ "$2" = yes ]; then
        echo "$1: the two runs overlapped"
    else
        echo "$1: the two runs did not overlap"
    fi
}

seconds() {
    echo "$(($1 / 1000)).$(($1 % 1000 / 100))s"
}

unset CDPATH
here=$(cd -- "$(dirname -- "$0")" && pwd) || exit 1
self=$here/$(basename -- "$0")
qrun=${1:-$here/../target/release/qrun}
if ! "$qrun" --version >/dev/null 2>&1; then
    echo "overlap-demo: no usable qrun at $qrun (cargo build --release makes it)" >&2
    exit 1
fi

# Short, because the daemon's socket lies in it. No config file: every group has limit 1.
tmp=${TMPDIR:-/tmp}
dir=$(mktemp -d "${tmp%/}/qrun-demo.XXXXXX") || exit 1
trap clean EXIT
trap 'exit 1' HUP INT TERM PIPE
export QRUN_HOME="$dir" QRUN_CONFIG="$dir/config.toml"

# Find a count that takes this machine 2 to 4 seconds. The last try is the true time of one run.
count=20000
while
    job "$count" "$dir/alone"
    pids=
    read -r start from end to met <"$dir/alone"
    [ $((end - start)) -lt 2000 ]
do
    count=$((count * 2))
done

echo "One run keeps all $(getconf _NPROCESSORS_ONLN) cores busy. Alone it takes $(seconds $((end - start)))."
case $(date +%N) in
'' | *[!0-9]*) echo "The clock of this machine gives whole seconds: a time can be off by one." ;;
esac
echo "run       start         end           duration"
pair direct
direct=$overlap
pair qrun "$qrun" run -g demo --
verdict direct "$direct"
verdict qrun "$overlap"
[ "$direct" = yes ] && [ "$overlap" = no ]
