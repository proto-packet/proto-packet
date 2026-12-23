package tests

import (
	"errors"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	levelStructs "github.com/proto-packet/proto-packet/test/test-go/schema/levels/structs"
	levelVariants "github.com/proto-packet/proto-packet/test/test-go/schema/levels/variants"
)

// branches gets a struct that holds itself, with the levels.
func branches(levels int) *levelStructs.Branch {
	branch := &levelStructs.Branch{}
	for range levels - 1 {
		branch = &levelStructs.Branch{Next: branch}
	}
	return branch
}

// fruits gets a variant that holds itself, with the levels.
func fruits(levels int) levelVariants.Fruit {
	var fruit levelVariants.Fruit = &levelVariants.FruitSeed{Value: 1}
	for range levels - 1 {
		fruit = &levelVariants.FruitInner{Value: fruit}
	}
	return fruit
}

// TestLevels checks that a value can have the most levels but no more, in binary and in JSON.
func TestLevels(t *testing.T) {
	for _, v := range []value{branches(protopacket.MaxLevels), fruits(protopacket.MaxLevels)} {
		encode(t, v)
		toJSON(t, v)
	}
	for _, v := range []value{branches(protopacket.MaxLevels + 1), fruits(protopacket.MaxLevels + 1)} {
		if _, err := protopacket.Marshal(v); !errors.Is(err, protopacket.ErrNestedTooDeep) {
			t.Errorf("encoded too many levels: %v", err)
		}
		if _, err := protopacket.MarshalJSON(v); err == nil {
			t.Error("wrote too many levels as JSON")
		}
	}
}

// TestLevelsLeft checks that decoding a value fails when it has more levels than are left.
func TestLevelsLeft(t *testing.T) {
	b := encode(t, branches(3))
	var branch levelStructs.Branch
	if err := branch.DecodePacket(b, 3); err != nil {
		t.Fatal(err)
	}
	if err := branch.DecodePacket(b, 2); !errors.Is(err, protopacket.ErrNestedTooDeep) {
		t.Fatalf("decoded 3 levels with 2 left: %v", err)
	}
	var fruit levelVariants.Fruit
	b = encode(t, fruits(3))
	if err := levelVariants.DecodeFruitPacket(b, 3, &fruit); err != nil {
		t.Fatal(err)
	}
	err := levelVariants.DecodeFruitPacket(b, 2, &fruit)
	if !errors.Is(err, protopacket.ErrNestedTooDeep) {
		t.Fatalf("decoded 3 levels with 2 left: %v", err)
	}
	for _, levels := range []int{protopacket.MaxLevels, protopacket.MaxLevels + 1} {
		ok := levels <= protopacket.MaxLevels
		text := strings.Repeat(`{"Inner":`, levels-1) + `{"Seed":1}` + strings.Repeat("}", levels-1)
		if _, err := levelVariants.UnmarshalFruitJSON([]byte(text)); (err == nil) != ok {
			t.Errorf("read %d levels: %v", levels, err)
		}
	}
}
