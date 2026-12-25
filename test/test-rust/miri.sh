#!/usr/bin/env bash
set -euo pipefail

# Folders
RUST_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Arguments: the target, then the test files, which are all of them without any
target="${1:-x86_64-unknown-linux-gnu}"
shift $(($# < 1 ? $# : 1))
files=("$@")
if [[ $# == 0 ]]; then
    files=("$RUST_DIR/tests/"*.rs)
    files=("${files[@]##*/}")
    files=("${files[@]%.rs}")
fi

# Shard: a part of the test files, so CI runs them on several machines (ex: `SHARD=1/2`)
SHARD="${SHARD:-1/1}"
sharded=()
for ((i = ${SHARD%/*} - 1; i < ${#files[@]}; i += ${SHARD#*/})); do
    sharded+=("${files[i]}")
done
files=("${sharded[@]}")

# Limits: the seconds a test file gets, and the test files that run at once
LIMIT=1800
JOBS="$(getconf _NPROCESSORS_ONLN)"

# Build: every test file first, so the runs don't wait on the build of one another
cd "$RUST_DIR"
export MIRIFLAGS="${MIRIFLAGS:+$MIRIFLAGS }-Zmiri-strict-provenance"
cargo +nightly miri test --target "$target" "${files[@]/#/--test=}" --no-run

# Run each test file in its own process group, stopped at the limit.
# Exhaustive pure-math and large-array tests are skipped because they take far longer under Miri.
run_file() {
    local file="$1"
    local log="$LOGS/$file.log"
    if perl -e '
        my ($limit, @command) = @ARGV;
        my $pid = fork();
        if ($pid == 0) { setpgrp(0, 0); exec @command; }
        $SIG{ALRM} = sub {
            print STDERR "stopped at the limit of $limit seconds\n";
            kill "KILL", -$pid;
        };
        $SIG{$_} = sub { kill "KILL", -$pid; exit 1; } for qw(INT TERM HUP);
        alarm $limit;
        waitpid($pid, 0);
        exit($? == 0 ? 0 : 1);
    ' "$LIMIT" cargo +nightly miri test --target "$target" --test "$file" -- \
        --skip large_array \
        --skip half_conversions \
        --skip half_shortest_is_minimal \
        --skip quad_text_round_trips \
        --skip large_decimal_round_trips >"$log" 2>&1; then
        echo "ok      $file (${SECONDS}s)"
    else
        echo "FAILED  $file (${SECONDS}s)"
        cat "$log"
        return 1
    fi
}
LOGS="$(mktemp -d)"
export LIMIT LOGS target
export -f run_file
status=0
printf '%s\n' "${files[@]}" | xargs -P "$JOBS" -I {} bash -c 'run_file "$1"' _ {} || status=1
rm -r "$LOGS"
exit "$status"
