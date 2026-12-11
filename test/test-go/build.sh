#!/usr/bin/env bash
set -euo pipefail

# Folders
GO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_DIR="$(cd "$GO_DIR/.." && pwd)"
ROOT_DIR="$(cd "$TEST_DIR/.." && pwd)"
DEP_DIR="$ROOT_DIR/dep/dep-go"

# Compiler: the one in `PACKET`, or the debug build of the compiler
PACKET="${PACKET:-$ROOT_DIR/compile/target/debug/packet}"
if [[ ! -x "$PACKET" ]]; then
    echo "expected the compiler: $PACKET" >&2
    exit 1
fi

# Compile Schema: a file that didn't change keeps its modified time
"$PACKET" compile --lang go --package github.com/proto-packet/proto-packet/test/test-go/schema \
    "$TEST_DIR/schema" "$GO_DIR/schema"

# Format: the runtime, the generated code & the tests are formatted
unformatted="$(gofmt -l "$DEP_DIR" "$GO_DIR")"
if [[ -n "$unformatted" ]]; then
    echo "expected gofmt to change no file:" >&2
    echo "$unformatted" >&2
    exit 1
fi

# Lint: the runtime, the generated code & the tests
(cd "$DEP_DIR" && go vet ./...)
(cd "$GO_DIR" && go vet ./...)

# Test: the runtime & the test project
(cd "$DEP_DIR" && go test ./...)
(cd "$GO_DIR" && go test ./...)

# Names: the names project is compiled into a module of its own
# - The module's code uses each name the project should make.
# - So it only builds when the generated code has them.
# - Its test checks that a service renamed in Go, & its client, keep the names of the schema.
work="$(mktemp -d)"
"$PACKET" compile --lang go --package example.com/names/gen "$GO_DIR/names" "$work/gen"
cat >"$work/go.mod" <<EOF
module example.com/names

go 1.24

require github.com/proto-packet/proto-packet/dep/dep-go v0.0.0

replace github.com/proto-packet/proto-packet/dep/dep-go => $DEP_DIR
EOF
cat >"$work/names.go" <<'EOF'
package names

import (
	"context"

	ax "example.com/names/gen/a/x"
	bx "example.com/names/gen/b/x"
	request "example.com/names/gen/context"
	"example.com/names/gen/e"
	"example.com/names/gen/internal_"
	"example.com/names/gen/main_"
	"example.com/names/gen/renamed"
	"example.com/names/gen/type_"
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

var _ = main_.Holder{
	One:   ax.X{Value: 1},
	Two:   bx.X{Value: 2},
	Three: e.Event{Value: 3},
	Four:  type_.KindFirst,
	Five:  internal_.Secret{Value: "5"},
	Six:   &renamed.FigureRound{Value: 6},
}

var _ renamed.Figure = &renamed.FigureUnrecognized_{Value: 7}

var _ = renamed.Point{Left: 8, Compare_: 9, EncodeJson: 10}

// finder is an implementation of the renamed service.
type finder struct{}

func (finder) Find(_ context.Context, r request.Request) (uint32, error) {
	return uint32(r.Value), nil
}

func (finder) Name(_ context.Context, v uint32) (uint32, error) {
	return v, nil
}

func (finder) Calls(_ context.Context, v uint32) (uint32, error) {
	return v, nil
}

var _ protopacket.Service = renamed.NewFinderService(finder{})
EOF
cat >"$work/names_test.go" <<'EOF'
package names

import (
	"bytes"
	"context"
	"slices"
	"testing"

	request "example.com/names/gen/context"
	"example.com/names/gen/renamed"
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// TestRenamedService checks that a service renamed in Go, & its client, keep the names of the schema.
func TestRenamedService(t *testing.T) {
	service := renamed.NewFinderService(finder{})
	if name := service.Name(); name != "renamed.Lookup" {
		t.Errorf("name: %s", name)
	}
	if calls := service.Calls(); !slices.Equal(calls, []string{"get", "name", "calls"}) {
		t.Errorf("calls: %v", calls)
	}
	response, err := service.Handle(context.Background(), "get", protopacket.FormatBinary, []byte{7})
	if err != nil || !bytes.Equal(response, []byte{7, 0, 0, 0}) {
		t.Errorf("get: %x, %v", response, err)
	}
	if _, err := service.Handle(context.Background(), "find", protopacket.FormatBinary, nil); err == nil {
		t.Error("find: no error")
	}

	// its client makes the calls with the names of the schema
	client := renamed.NewFinderClient(protopacket.NewLocalTransport(service))
	if found, err := client.Find(context.Background(), request.Request{Value: 7}); err != nil || found != 7 {
		t.Errorf("find: %d, %v", found, err)
	}
}
EOF
unformatted="$(gofmt -l "$work")"
if [[ -n "$unformatted" ]]; then
    echo "expected gofmt to change no file:" >&2
    echo "$unformatted" >&2
    exit 1
fi
(cd "$work" && go vet ./...)
(cd "$work" && go test ./...)
rm -r "$work"

# Errors: each schema file or project fails with the error code on the first line of its first file
# - The first argument is the file with the code.
# - The rest are the arguments of the command.
check_error() {
    local file="$1"
    shift
    local code
    local output
    code="$(head -n 1 "$file" | sed -n 's|^// error: ||p')"
    if output="$("$PACKET" "$@" 2>&1)"; then
        echo "expected $code: $file" >&2
        exit 1
    elif [[ -z "$code" || "$output" != *"error[$code]"* ]]; then
        echo "expected $code: $file" >&2
        echo "$output" >&2
        exit 1
    fi
}
for file in "$GO_DIR/errors/"*.pps; do
    check_error "$file" gen --lang go --package example.com/errors "$file"
done
for folder in "$GO_DIR/errors/"*/; do
    folder="${folder%/}"
    first="$(find "$folder" -name '*.pps' | LC_ALL=C sort | head -n 1)"
    target="$(mktemp -d)"
    check_error "$first" compile --lang go --package example.com/errors "$folder" "$target/gen"
    rm -r "$target"
done
