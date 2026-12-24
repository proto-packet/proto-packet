#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CORPUS_DIR="$FUZZ_DIR/corpus"
ARTIFACTS_DIR="$FUZZ_DIR/artifacts"

# Arguments: the target, the seconds to fuzz for, then any more options of libFuzzer
target="${1:?usage: fuzz.sh <target> [seconds] [options]}"
seconds="${2:-300}"
shift $(($# < 2 ? $# : 2))

# Fuzzer: Jazzer.js, installed when it is missing
cd "$FUZZ_DIR"
if [[ ! -x node_modules/.bin/jazzer ]]; then
    npm ci --no-audit --no-fund --loglevel=error
fi

# Seeds: written to the corpus of each target
node seeds.ts "$CORPUS_DIR"
mkdir -p "$ARTIFACTS_DIR"

# Options: a target that isn't async runs faster without waiting for a promise of each input
options=(--disable_bug_detectors=command-injection --disable_bug_detectors=path-traversal
    --disable_bug_detectors=remote-code-execution --disable_bug_detectors=ssrf)
if [[ "$target" != router && "$target" != services ]]; then
    options+=(--sync)
fi

# Fuzz: the runtime is instrumented, and the generated code isn't, since it is TypeScript
# - Jazzer.js adds `.js` to a module that doesn't end with it, so the target ends with a query of `.js`.
# - An error keeps only the frame it is thrown from, since most inputs throw a `PacketError` for each type.
# - The bug detectors of commands, paths and requests are off, since the targets have none, and they halve the speed.
NODE_OPTIONS="--stack-trace-limit=1" npx jazzer "targets/$target.ts?.js" "$CORPUS_DIR/$target" "${options[@]}" -- \
    -max_total_time="$seconds" -timeout=10 -artifact_prefix="$ARTIFACTS_DIR/" "$@"
