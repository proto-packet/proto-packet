#!/usr/bin/env bash
set -euo pipefail

# Folders
FUZZ_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$FUZZ_DIR/.." && pwd)"
VECTORS="$TEST_DIR/vectors/encodings.jsonl"
CODE="$TEST_DIR/test-c/gen/test/test.c"

# Arguments: the folder of the seeds, which gets a folder for each target
SEEDS_DIR="${1:?usage: seeds.sh <folder>}"

# Writes each line of the input to a seed of the target `$1`, which the Perl code `$2` gets from it
write_seeds() {
    mkdir -p "$SEEDS_DIR/$1"
    SEED="$SEEDS_DIR/$1/vector" perl -ne '
        chomp;
        open(my $seed, ">:raw", "$ENV{SEED}-$.") or die "$ENV{SEED}-$.: $!";
        print $seed '"$2"';
        close($seed) or die "$ENV{SEED}-$.: $!";
    '
}

# Decode: the bytes of each vector
jq -r .hex "$VECTORS" | LC_ALL=C sort -u | write_seeds decode 'pack("H*", $_)'

# JSON: the number of the type of each vector, which is its place in `test_packet_types`, then its
# JSON
types="$(perl -0777 -ne '
    my %names = /^const pp_type (\w+) = \{[^"}]+"([^"]+)"/mg;
    my ($list) = /test_packet_types\[\] = \{([^}]+)\}/;
    print map { "$names{$_}\n" } $list =~ /&(\w+)/g;
' "$CODE" | jq -Rn '[inputs]')"
jq -r --argjson types "$types" '
    .type as $type | "\($types | index($type) // error("no type \($type)")) \(.json)"
' "$VECTORS" |
    write_seeds json 'do { my ($number, $json) = split(/ /, $_, 2); pack("n", $number) . $json }'

# Setters: the bytes of each vector after their length, then of the next vector of its type
jq -rs 'group_by(.type)[] | map(.hex) | .[-1:] + . | range(length - 1) as $i | .[$i:$i + 2][]' \
    "$VECTORS" | paste -d ' ' - - |
    write_seeds setters \
        'do { my ($a, $b) = split(/ /, $_, -1); pack("nH*", length($a) / 2, "$a$b") }'

# Seeds: each input that failed a target once, in the folder of its target in `regressions/`
for folder in "$FUZZ_DIR/regressions/"*/; do
    target="$(basename "$folder")"
    for file in "$folder"*; do
        cp "$file" "$SEEDS_DIR/$target/regression-$(basename "$file")"
    done
done
