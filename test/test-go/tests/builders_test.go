package tests

import (
	"errors"
	"math"
	"reflect"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/boxing"
	"github.com/proto-packet/proto-packet/test/test-go/schema/enums/colors"
	enumsFields "github.com/proto-packet/proto-packet/test/test-go/schema/enums/fields"
	"github.com/proto-packet/proto-packet/test/test-go/schema/messages/collections"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/empty"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/lists"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/nested"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/types"
	"github.com/proto-packet/proto-packet/test/test-go/schema/variants/cases"
	"github.com/proto-packet/proto-packet/test/test-go/schema/variants/shapes"
)

// checkBuilder checks that the builder encodes to the bytes of the native value.
func checkBuilder(t *testing.T, builder, native protopacket.Encodable) {
	t.Helper()
	checkEncodes(t, reflect.TypeOf(builder).String(), reflect.ValueOf(builder), encode(t, native))
}

// entry gets an entry of the messages with the key and the value.
func entry(key string, value uint32) collections.Entry {
	return collections.Entry{Key: protopacket.Some(key), Value: protopacket.Some(value)}
}

func TestMessageCollectionsBuilder(t *testing.T) {
	checkBuilder(t, &collections.CollectionsBuilder{}, &collections.Collections{})

	five := [10]bool{true, false, true, false, true, false, true, false, true, true}
	nine := [2]collections.Entry{entry("a", 1), {}}

	// a map is in any order, and is sorted when it is written
	builder := collections.CollectionsBuilder{
		One:   protopacket.Some[protopacket.Elements[uint32]](protopacket.Slice[uint32]{1, 2}),
		Two:   protopacket.Some[protopacket.Elements[string]](protopacket.Slice[string]{"a", ""}),
		Three: protopacket.Some[protopacket.Elements[collections.Entry]](protopacket.Slice[collections.Entry]{entry("k", 1), {}}),
		Four:  protopacket.Some([3]uint16{1, 2, 3}),
		Five:  protopacket.Some(five),
		Six:   protopacket.Some([2]string{"x", "yz"}),
		Seven: protopacket.Some[protopacket.Entries[string, uint32]](protopacket.EntrySlice[string, uint32]{
			{Key: "b", Value: 2},
			{Key: "a", Value: 1},
		}),
		Eight: protopacket.Some[protopacket.Entries[collections.Entry, collections.Entry]](protopacket.EntrySlice[collections.Entry, collections.Entry]{
			{Key: entry("k", 1), Value: entry("v", 2)},
			{Key: collections.Entry{}, Value: collections.Entry{}},
		}),
		Nine: &nine,
		Ten:  protopacket.Some[protopacket.Elements[collections.Entry]](protopacket.Slice[collections.Entry]{entry("k", 1), {}}),
	}
	native := collections.Collections{
		One:   protopacket.Some([]uint32{1, 2}),
		Two:   protopacket.Some([]string{"a", ""}),
		Three: protopacket.Some([]collections.Entry{entry("k", 1), {}}),
		Four:  protopacket.Some([3]uint16{1, 2, 3}),
		Five:  protopacket.Some(five),
		Six:   protopacket.Some([2]string{"x", "yz"}),
		Seven: protopacket.Some(map[string]uint32{"a": 1, "b": 2}),
		Eight: protopacket.Some([]protopacket.Entry[collections.Entry, collections.Entry]{
			{Key: collections.Entry{}, Value: collections.Entry{}},
			{Key: entry("k", 1), Value: entry("v", 2)},
		}),
		Nine: &nine,
		Ten:  protopacket.Some([]collections.Entry{{}, entry("k", 1)}),
	}
	checkBuilder(t, &builder, &native)
	of := collections.CollectionsBuilderOf(&native)
	checkBuilder(t, &of, &native)

	// a collection without elements is still present
	checkBuilder(t, &collections.CollectionsBuilder{
		One:   protopacket.Some[protopacket.Elements[uint32]](protopacket.Slice[uint32](nil)),
		Two:   protopacket.Some[protopacket.Elements[string]](nil),
		Seven: protopacket.Some[protopacket.Entries[string, uint32]](protopacket.EntrySlice[string, uint32]{}),
		Eight: protopacket.Some[protopacket.Entries[collections.Entry, collections.Entry]](nil),
		Ten:   protopacket.Some[protopacket.Elements[collections.Entry]](nil),
	}, &collections.Collections{
		One:   protopacket.Some([]uint32{}),
		Two:   protopacket.Some([]string{}),
		Seven: protopacket.Some(map[string]uint32{}),
		Eight: protopacket.Some([]protopacket.Entry[collections.Entry, collections.Entry]{}),
		Ten:   protopacket.Some([]collections.Entry{}),
	})

	levels := map[colors.Color]colors.Level{colors.ColorGreen: colors.LevelHigh}
	checkBuilder(t, &enumsFields.EnumMessageBuilder{
		One:   protopacket.Some(colors.ColorBlue),
		Two:   protopacket.Some[protopacket.Elements[colors.Color]](protopacket.Slice[colors.Color]{colors.ColorRed, colors.ColorBlue}),
		Three: protopacket.Some[protopacket.Entries[colors.Color, colors.Level]](protopacket.EntriesOf(levels)),
	}, &enumsFields.EnumMessage{
		One:   protopacket.Some(colors.ColorBlue),
		Two:   protopacket.Some([]colors.Color{colors.ColorRed, colors.ColorBlue}),
		Three: protopacket.Some(levels),
	})
}

func TestStructListsBuilder(t *testing.T) {
	checkBuilder(t, &lists.ListFieldsBuilder{}, &lists.ListFields{})

	uuid := protopacket.UUID{1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16}
	native := lists.ListFields{
		One:   []uint32{1, 2, math.MaxUint32},
		Two:   []bool{true, false},
		Three: []string{"a", "", "long text"},
		Four:  []nested.Point{{X: 1, Y: 2}, {X: 3, Y: 4}},
		Five:  []types.SpecialTypes{{One: uuid, Two: "x"}, {}},
		Six:   [][]byte{{1, 2}, {}, {9, 9, 9, 9, 9}},
		Seven: protopacket.Some([]uint16{5}),
		Eight: []empty.Empty{{}, {}},
	}
	checkBuilder(t, &lists.ListFieldsBuilder{
		One:   protopacket.Slice[uint32]{1, 2, math.MaxUint32},
		Two:   protopacket.Slice[bool]{true, false},
		Three: protopacket.Slice[string]{"a", "", "long text"},
		Four:  protopacket.Slice[nested.Point]{{X: 1, Y: 2}, {X: 3, Y: 4}},
		Five:  protopacket.Slice[types.SpecialTypes]{{One: uuid, Two: "x"}, {}},
		Six:   protopacket.Slice[[]byte]{{1, 2}, nil, {9, 9, 9, 9, 9}},
		Seven: protopacket.Some[protopacket.Elements[uint16]](protopacket.Slice[uint16]{5}),
		Eight: protopacket.Slice[empty.Empty]{{}, {}},
	}, &native)

	// each list of the program is mapped to the elements of the builder when the list is written
	checkBuilder(t, &lists.ListFieldsBuilder{
		One:   protopacket.MapList([]uint8{1, 2}, func(n uint8) uint32 { return uint32(n) }),
		Three: protopacket.MapList([]int{0, 1, 2}, func(n int) string { return strings.Repeat("x", n) }),
		Six:   protopacket.MapList([]int{2, 0}, func(n int) []byte { return make([]byte, n) }),
	}, &lists.ListFields{
		One:   []uint32{1, 2},
		Three: []string{"", "x", "xx"},
		Six:   [][]byte{{0, 0}, {}},
	})

	// a builder with a list of itself
	leaves := protopacket.Slice[lists.TreeBuilder]{{Value: 3}, {Value: 4}}
	children := protopacket.Slice[lists.TreeBuilder]{{Value: 2, Children: leaves}, {Value: 5}}
	tree := lists.Tree{Value: 1, Children: []lists.Tree{
		{Value: 2, Children: []lists.Tree{{Value: 3}, {Value: 4}}},
		{Value: 5},
	}}
	checkBuilder(t, &lists.TreeBuilder{Value: 1, Children: children}, &tree)

	// a builder with a list of itself, mapped by a function that calls itself
	builder := lists.TreeBuilderOf(&tree)
	checkBuilder(t, &builder, &tree)
}

func TestMappedListsBuilder(t *testing.T) {
	// the elements of the program are mapped to their sources when the list is written
	items := []protopacket.Entry[string, uint32]{{Key: "k", Value: 1}, {Key: "", Value: math.MaxUint32}}
	checkBuilder(t, &collections.CollectionsBuilder{
		One: protopacket.Some(protopacket.MapList([]uint8{1, 2, math.MaxUint8}, func(n uint8) uint32 { return uint32(n) })),
		Three: protopacket.Some(protopacket.MapList(items, func(e protopacket.Entry[string, uint32]) collections.Entry {
			return entry(e.Key, e.Value)
		})),
		Seven: protopacket.Some(protopacket.MapEntries(items, func(v uint32) uint32 { return v / 2 })),
	}, &collections.Collections{
		One:   protopacket.Some([]uint32{1, 2, 255}),
		Three: protopacket.Some([]collections.Entry{entry("k", 1), entry("", math.MaxUint32)}),
		Seven: protopacket.Some(map[string]uint32{"k": 0, "": math.MaxUint32 / 2}),
	})

	// a mapped list without elements is still present
	checkBuilder(t, &collections.CollectionsBuilder{
		One: protopacket.Some(protopacket.MapList([]uint8(nil), func(n uint8) uint32 { return uint32(n) })),
		Two: protopacket.Some(protopacket.MapList([]uint8{}, func(uint8) string { return "" })),
	}, &collections.Collections{
		One: protopacket.Some([]uint32{}),
		Two: protopacket.Some([]string{}),
	})

	// a list of builders of a fixed size, which are written back to back
	points := []boxing.Point{{X: 1, Y: 2}, {X: math.MaxInt32}}
	checkBuilder(t, &boxing.BoxedPointsBuilder{
		Points: protopacket.MapList(points, func(p boxing.Point) boxing.BoxedPoint {
			return boxing.BoxedPoint{Point: &p}
		}),
	}, &boxing.BoxedPoints{Points: []boxing.BoxedPoint{
		{Point: &boxing.Point{X: 1, Y: 2}},
		{Point: &boxing.Point{X: math.MaxInt32}},
	}})

	// a case of a variant
	checkBuilder(t, &shapes.ShapeTwoPolygonBuilder{
		Value: protopacket.MapList([]uint8{3, 4}, func(n uint8) uint32 { return uint32(n) }),
	}, &shapes.ShapeTwoPolygon{Value: []uint32{3, 4}})
}

func TestVariantBuilders(t *testing.T) {
	checkBuilder(t, &shapes.ShapeTwoPolygonBuilder{Value: protopacket.Slice[uint32]{1, 2, 3}}, &shapes.ShapeTwoPolygon{Value: []uint32{1, 2, 3}})
	checkBuilder(t, &shapes.ShapeTwoPolygonBuilder{}, &shapes.ShapeTwoPolygon{Value: []uint32{}})

	// a case without a builder of its own is its own builder
	var circle shapes.ShapeTwoBuilder = &shapes.ShapeTwoCircle{Value: math.MaxUint32}
	checkBuilder(t, circle, &shapes.ShapeTwoCircle{Value: math.MaxUint32})
	checkBuilder(t, shapes.ShapeTwoBuilderOf(&shapes.ShapeTwoText{Value: "hi"}), &shapes.ShapeTwoText{Value: "hi"})

	checkBuilder(t, &cases.ListCasesThreeBuilder{
		Value: protopacket.EntrySlice[string, uint8]{{Key: "b", Value: 2}, {Key: "a", Value: 1}},
	}, &cases.ListCasesThree{Value: map[string]uint8{"a": 1, "b": 2}})
	checkBuilder(t, &cases.ListCasesFourBuilder{
		Value: protopacket.Slice[string]{"b", "a"},
	}, &cases.ListCasesFour{Value: []string{"a", "b"}})
	checkBuilder(t, &cases.ListCasesFourBuilder{}, &cases.ListCasesFour{Value: []string{}})

	// a boxed case holds a builder
	number := &boxing.ExpressionNumber{Value: -7}
	negate := &boxing.ExpressionNegateBuilder{Value: number}
	all := protopacket.Slice[boxing.ExpressionBuilder]{number, negate, &boxing.ExpressionAllBuilder{}}
	checkBuilder(t, negate, &boxing.ExpressionNegate{Value: &boxing.ExpressionNumber{Value: -7}})
	pair := [2]boxing.ExpressionBuilder{
		&boxing.ExpressionNumber{Value: 1},
		&boxing.ExpressionNegateBuilder{Value: &boxing.ExpressionNumber{Value: 2}},
	}
	checkBuilder(t, &boxing.ExpressionPairBuilder{Value: &pair}, &boxing.ExpressionPair{Value: &[2]boxing.Expression{
		&boxing.ExpressionNumber{Value: 1},
		&boxing.ExpressionNegate{Value: &boxing.ExpressionNumber{Value: 2}},
	}})
	checkBuilder(t, &boxing.ExpressionAllBuilder{Value: all}, &boxing.ExpressionAll{Value: []boxing.Expression{
		&boxing.ExpressionNumber{Value: -7},
		&boxing.ExpressionNegate{Value: &boxing.ExpressionNumber{Value: -7}},
		&boxing.ExpressionAll{},
	}})

	// a case of a variant must be set
	if _, err := protopacket.Marshal(&boxing.ExpressionNegateBuilder{}); !errors.Is(err, protopacket.ErrInvalidVariant) {
		t.Errorf("nil case: %v", err)
	}
}

func TestBuilderKeys(t *testing.T) {
	// the keys of a map must each be different
	for _, entries := range []protopacket.EntrySlice[string, uint8]{
		{{Key: "a", Value: 1}, {Key: "a", Value: 2}},
		{{Key: "b", Value: 1}, {Key: "a", Value: 2}, {Key: "b", Value: 3}},
	} {
		if _, err := protopacket.Marshal(&cases.ListCasesThreeBuilder{Value: entries}); !errors.Is(err, protopacket.ErrInvalidMap) {
			t.Errorf("%v: %v", entries, err)
		}
	}

	// so must the elements of a set
	if _, err := protopacket.Marshal(&cases.ListCasesFourBuilder{Value: protopacket.Slice[string]{"a", "a"}}); !errors.Is(err, protopacket.ErrInvalidSet) {
		t.Errorf("set: %v", err)
	}

	// a map of the program is mapped to the sources of its entries
	names, _ := protopacket.SortedEntries(map[string]uint8{"a": 1, "b": 2}, protopacket.Compare[string])
	checkBuilder(t, &cases.ListCasesThreeBuilder{
		Value: protopacket.MapEntries(names, func(v uint8) uint8 { return v }),
	}, &cases.ListCasesThree{Value: map[string]uint8{"a": 1, "b": 2}})
}
