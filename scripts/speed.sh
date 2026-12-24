#!/bin/sh
# Measures the frame rate of the game. The computer should have nothing else to do.
#   scripts/speed.sh compare               fails when frames take more than 10% longer than
#                                          where this branch left origin/main
#   scripts/speed.sh limit desktop|laptop  fails when the game is slower than its limits for a
#                                          fast graphics card or an Apple M6
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"
work=$CARGO_TARGET_DIR/speed
mkdir -p "$work"
failed=0

# Builds the game in the current folder: build NAME
build() {
    cargo build --quiet --release --locked --package island-resort
    cp "$CARGO_TARGET_DIR/release/island-resort" "$work/$1"
}

# Prints the frames per second: fps NAME QUALITY SIZE
fps() {
    line=$(RUST_LOG=error "$work/$1" --benchmark --graphics "$2" --size "$3")
    echo "$1: $line" >&2
    rate=$(echo "$line" | sed -n "s/.*window of $3 pixels: \([0-9]*\) fps on average.*/\1/p")
    if [ -z "$rate" ]; then
        echo "Expected a frame rate for a window of $3 pixels" >&2
        return 1
    fi
    echo "$rate"
}

faster() { if [ "$1" -gt "$2" ]; then echo "$1"; else echo "$2"; fi; }

# Fails below this many frames per second: limit QUALITY SIZE LIMIT
limit() {
    best=0
    for _ in 1 2 3 4 5; do
        rate=$(fps now "$1" "$2")
        best=$(faster "$best" "$rate")
    done
    echo "$1 at $2: $best fps, at least $3 needed"
    if [ "$best" -lt "$3" ]; then failed=1; fi
}

# Fails when frames take more than 10% longer: compare QUALITY
compare() {
    before=0 after=0
    # In turns, so that other work on this computer slows down both
    for _ in 1 2 3; do
        rate=$(fps before "$1" 2560x1440)
        before=$(faster "$before" "$rate")
        rate=$(fps after "$1" 2560x1440)
        after=$(faster "$after" "$rate")
    done
    echo "$1: $before fps before, $after fps after"
    if [ $((before * 100)) -gt $((after * 110)) ]; then failed=1; fi
}

case "$*" in
compare)
    base=$(git merge-base origin/main HEAD)
    rm -rf "$work/source"
    mkdir "$work/source"
    # -m sets the time of the files to now. Otherwise Cargo may miss that they changed.
    git archive --output "$work/source.tar" "$base"
    tar -xmf "$work/source.tar" -C "$work/source"
    # In its own target folder, because Cargo would take the two versions for the same one.
    (cd "$work/source" && export CARGO_TARGET_DIR="$work/target" && build before)
    build after
    compare high
    compare low
    ;;
"limit desktop")
    build now
    limit high 2560x1440 360
    ;;
"limit laptop")
    build now
    # Low varies by a third when the computer has other work, High hardly at all.
    limit low 2560x1664 125
    limit high 2560x1440 85
    ;;
*)
    sed -n '2,6s/^# *//p' "$0" >&2
    exit 2
    ;;
esac
if [ $failed = 1 ]; then echo "Too slow" >&2; fi
exit $failed
