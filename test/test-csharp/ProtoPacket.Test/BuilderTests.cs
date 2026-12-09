using System;
using System.Collections.Generic;
using System.Text;
using ProtoPacket.Codecs;
using ProtoPacket.Test.Boxing;
using ProtoPacket.Test.Enums.Colors;
using ProtoPacket.Test.Enums.Fields;
using ProtoPacket.Test.Messages.Collections_;
using ProtoPacket.Test.Messages.Nested;
using ProtoPacket.Test.Messages.Tags;
using ProtoPacket.Test.Messages.Versions;
using ProtoPacket.Test.Structs.Arrays;
using ProtoPacket.Test.Structs.Empty_;
using ProtoPacket.Test.Structs.Lists;
using ProtoPacket.Test.Structs.Nested;
using ProtoPacket.Test.Structs.Types;
using ProtoPacket.Test.Tests.Support;
using ProtoPacket.Test.Variants.Cases;
using ProtoPacket.Test.Variants.Fields;
using ProtoPacket.Test.Variants.Shapes;
using Xunit;
using BoxPoint = ProtoPacket.Test.Boxing.Point;
using BoxPointBuilder = ProtoPacket.Test.Boxing.PointBuilder;
using Color = ProtoPacket.Test.Enums.Colors.Color;
using ColorCodec = ProtoPacket.Test.Enums.Colors.ColorCodec;
using Empty = ProtoPacket.Test.Structs.Empty_.Empty;
using EmptyBuilder = ProtoPacket.Test.Structs.Empty_.EmptyBuilder;
using ListFields = ProtoPacket.Test.Structs.Lists.ListFields;
using ListFieldsBuilder = ProtoPacket.Test.Structs.Lists.ListFieldsBuilder;
using OptionalGeneral = ProtoPacket.Test.Structs.OptionalFields.GeneralFields;
using OptionalGeneralBuilder = ProtoPacket.Test.Structs.OptionalFields.GeneralFieldsBuilder;
using OptionalLists = ProtoPacket.Test.Messages.OptionalFields.ListFields;
using OptionalListsBuilder = ProtoPacket.Test.Messages.OptionalFields.ListFieldsBuilder;
using Point = ProtoPacket.Test.Structs.Nested.Point;
using PointBuilder = ProtoPacket.Test.Structs.Nested.PointBuilder;
using Tree = ProtoPacket.Test.Structs.Lists.Tree;
using TreeBuilder = ProtoPacket.Test.Structs.Lists.TreeBuilder;

namespace ProtoPacket.Test.Tests;

/// <summary>
/// Tests the builders, which encode the values of the program like their native values.
/// </summary>
public class BuilderTests
{
    private static readonly Guid Id = new Guid("0123456789abcdef0123456789abcdef");

    [Fact]
    public void BuildsMessageTags()
    {
        // the fields are declared in another order than their tag numbers
        Check(
            new UnorderedTagsBuilder { Three = "c", One = "a", Two = "bb" },
            new UnorderedTags { Three = "c", One = "a", Two = "bb" }.Encode());
        Check(
            new UnorderedTagsBuilder { Three = "c", Two = "" },
            new UnorderedTags { Three = "c", Two = "" }.Encode());
        Check(
            new EdgeTagsBuilder { Min = 1, Max = uint.MaxValue },
            new EdgeTags { Min = 1, Max = uint.MaxValue }.Encode());
        Check(new EdgeTagsBuilder { Max = 0 }, new EdgeTags { Max = 0 }.Encode());
    }

    [Fact]
    public void BuildsNestedMessages()
    {
        NamedFieldsBuilder builder = new NamedFieldsBuilder
        {
            One = new PointBuilder { X = 1, Y = 2 },
            Two = new SpecialTypesBuilder { One = Id, Two = "ab" },
            Three = new LabelBuilder { Text = "a" },
            Four = new EmptyBuilder(),
            Five = new Boxed<NamedFieldsBuilder>(new NamedFieldsBuilder { Three = new LabelBuilder() }),
        };
        NamedFields native = new NamedFields
        {
            One = new Point { X = 1, Y = 2 },
            Two = new SpecialTypes { One = Id, Two = "ab" },
            Three = new Label { Text = "a" },
            Four = new Empty(),
            Five = new NamedFields { Three = new Label() },
        };
        Check(builder, native.Encode());
        Check(
            new NamedFieldsBuilder { Five = new Boxed<NamedFieldsBuilder>(builder) },
            new NamedFields { Five = native }.Encode());
        Check(
            new MessageFieldsBuilder { One = new LabelBuilder(), Three = uint.MaxValue },
            new MessageFields { One = new Label(), Three = uint.MaxValue }.Encode());
        Check(
            new MessageFieldsBuilder
            {
                One = new LabelBuilder { Text = "longer text" },
                Two = new LabelBuilder { Text = "" },
                Three = 0,
            },
            new MessageFields
            {
                One = new Label { Text = "longer text" },
                Two = new Label { Text = "" },
                Three = 0,
            }.Encode());
    }

    [Fact]
    public void BuildsMessageCollections()
    {
        Check(new CollectionsBuilder(), new Collections().Encode());

        // an array and a map hold the values of the program, and a map's entries are sorted
        bool[] five = [true, false, true, false, true, false, true, false, true, true];
        SortedSet<Entry> ten = [EntryOf("k", 1), new Entry()];
        CollectionsBuilder builder = new CollectionsBuilder
        {
            One = BuildList<uint, U32Codec>.Of([1, 2]),
            Two = BuildList<string, StringCodec>.Of(["a", ""]),
            Three = BuildList<EntryBuilder, EntryBuilder>.Of(
                [new EntryBuilder { Key = "k", Value = 1 }, new EntryBuilder()]),
            Four = BuildArray<ushort, U16Codec, Digit3>.Of([1, 2, 3]),
            Five = BuildArray<bool, BoolCodec, Digits<Digit1, Digit0>>.Of(five),
            Six = BuildArray<string, StringCodec, Digit2>.Of(["x", "yz"]),
            Seven = BuildMap<string, StringCodec, uint, U32Codec>.Of(
                new Dictionary<string, uint> { ["b"] = 2, ["a"] = 1 }),
            Eight = BuildMap<Entry, EntryCodec, EntryBuilder, EntryBuilder>.Of(
            [
                new(EntryOf("k", 1), new EntryBuilder { Key = "v", Value = 2 }),
                new(new Entry(), new EntryBuilder()),
            ]),
            Nine = BuildArray<EntryBuilder, EntryBuilder, Digit2>.Of(
                [new EntryBuilder { Key = "a", Value = 1 }, new EntryBuilder()]),
            Ten = BuildSet<Entry, EntryCodec>.Of(ten),
        };
        Collections native = new Collections
        {
            One = [1, 2],
            Two = ["a", ""],
            Three = [EntryOf("k", 1), new Entry()],
            Four = [1, 2, 3],
            Five = five,
            Six = ["x", "yz"],
            Seven = new SortedDictionary<string, uint>(StringComparer.Ordinal) { ["a"] = 1, ["b"] = 2 },
            Eight = new SortedDictionary<Entry, Entry>
            {
                [EntryOf("k", 1)] = EntryOf("v", 2),
                [new Entry()] = new Entry(),
            },
            Nine = [EntryOf("a", 1), new Entry()],
            Ten = ten,
        };
        Check(builder, native.Encode());

        // a collection without elements is still present
        Check(
            new CollectionsBuilder
            {
                One = BuildList<uint, U32Codec>.Of([]),
                Two = new BuildList<string, StringCodec>(),
                Three = BuildList<EntryBuilder, EntryBuilder>.Of([]),
                Seven = new BuildMap<string, StringCodec, uint, U32Codec>(),
                Eight = BuildMap<Entry, EntryCodec, EntryBuilder, EntryBuilder>.Of([]),
                Ten = BuildSet<Entry, EntryCodec>.Of([]),
            },
            new Collections
            {
                One = [],
                Two = [],
                Three = [],
                Seven = new SortedDictionary<string, uint>(StringComparer.Ordinal),
                Eight = new SortedDictionary<Entry, Entry>(),
                Ten = [],
            }.Encode());

        Check(
            new EnumMessageBuilder
            {
                One = Color.Blue,
                Two = BuildList<Color, ColorCodec>.Of([Color.Red, Color.Blue]),
                Three = BuildMap<Color, ColorCodec, Level, LevelCodec>.Of(
                    new Dictionary<Color, Level> { [Color.Green] = Level.High }),
            },
            new EnumMessage
            {
                One = Color.Blue,
                Two = [Color.Red, Color.Blue],
                Three = new SortedDictionary<Color, Level> { [Color.Green] = Level.High },
            }.Encode());
    }

    [Fact]
    public void BuildsStructs()
    {
        foreach ((Guid one, string two) in new[] { (Guid.Empty, ""), (Id, "a"), (Id, "long text") })
        {
            Check(
                new SpecialTypesBuilder { One = one, Two = two },
                new SpecialTypes { One = one, Two = two }.Encode());
        }

        Check(new OptionalGeneralBuilder(), new OptionalGeneral().Encode());
        Check(
            new OptionalGeneralBuilder { One = false, Two = Guid.Empty, Three = new Rune(0), Four = "" },
            new OptionalGeneral { One = false, Two = Guid.Empty, Three = new Rune(0), Four = "" }.Encode());
        Check(
            new OptionalGeneralBuilder { One = true, Two = Id, Four = "text" },
            new OptionalGeneral { One = true, Two = Id, Four = "text" }.Encode());

        Check(
            new StructFieldsBuilder
            {
                One = new PointBuilder { X = 1, Y = 2 },
                Three = new SpecialTypesBuilder { One = Id, Two = "a" },
            },
            new StructFields
            {
                One = new Point { X = 1, Y = 2 },
                Three = new SpecialTypes { One = Id, Two = "a" },
            }.Encode());
        Check(
            new StructFieldsBuilder
            {
                One = new PointBuilder { X = 0, Y = 0 },
                Two = new PointBuilder { X = 3, Y = 4 },
                Three = new SpecialTypesBuilder { One = Guid.Empty, Two = "" },
                Four = new SpecialTypesBuilder { One = Id, Two = "bc" },
            },
            new StructFields
            {
                One = new Point { X = 0, Y = 0 },
                Two = new Point { X = 3, Y = 4 },
                Three = new SpecialTypes { One = Guid.Empty, Two = "" },
                Four = new SpecialTypes { One = Id, Two = "bc" },
            }.Encode());
    }

    [Fact]
    public void BuildsStructLists()
    {
        Check(
            new ListFieldsBuilder
            {
                One = new BuildList<uint, U32Codec>(),
                Two = new BuildList<bool, BoolCodec>(),
                Three = new BuildList<string, StringCodec>(),
                Four = new BuildList<PointBuilder, PointBuilder>(),
                Five = new BuildList<SpecialTypesBuilder, SpecialTypesBuilder>(),
                Six = new BuildList<ReadOnlyMemory<byte>, BytesEncoder>(),
                Eight = new BuildList<EmptyBuilder, EmptyBuilder>(),
            },
            new ListFields { One = [], Two = [], Three = [], Four = [], Five = [], Six = [], Eight = [] }.Encode());

        ListFields native = ListFieldsOf();
        Check(
            new ListFieldsBuilder
            {
                One = BuildList<uint, U32Codec>.Of([1, 2, uint.MaxValue]),
                Two = BuildList<bool, BoolCodec>.Of([true, false]),
                Three = BuildList<string, StringCodec>.Of(["a", "", "long text"]),
                Four = BuildList<PointBuilder, PointBuilder>.Of(
                    [new PointBuilder { X = 1, Y = 2 }, new PointBuilder { X = 3, Y = 4 }]),
                Five = BuildList<SpecialTypesBuilder, SpecialTypesBuilder>.Of(
                [
                    new SpecialTypesBuilder { One = Id, Two = "x" },
                    new SpecialTypesBuilder { One = Guid.Empty, Two = "" },
                ]),
                Six = BuildList<ReadOnlyMemory<byte>, BytesEncoder>.Of(
                    [new byte[] { 1, 2 }, Array.Empty<byte>(), new byte[] { 9, 9, 9, 9, 9 }]),
                Seven = BuildList<ushort, U16Codec>.Of([5]),
                Eight = BuildList<EmptyBuilder, EmptyBuilder>.Of([new EmptyBuilder(), new EmptyBuilder()]),
            },
            native.Encode());

        // a builder with a list of itself
        Tree tree = TreeOf();
        TreeBuilder[] leaves =
        [
            new TreeBuilder { Value = 3, Children = new BuildList<TreeBuilder, TreeBuilder>() },
            new TreeBuilder { Value = 4, Children = new BuildList<TreeBuilder, TreeBuilder>() },
        ];
        TreeBuilder[] children =
        [
            new TreeBuilder { Value = 2, Children = BuildList<TreeBuilder, TreeBuilder>.Of(leaves) },
            new TreeBuilder { Value = 5, Children = new BuildList<TreeBuilder, TreeBuilder>() },
        ];
        Check(
            new TreeBuilder { Value = 1, Children = BuildList<TreeBuilder, TreeBuilder>.Of(children) },
            tree.Encode());
    }

    [Fact]
    public void BuildsStructArraysAndMaps()
    {
        float[] one = [1, 2, float.NaN];
        Check(
            new ArrayFieldsBuilder
            {
                One = BuildArray<float, F32Codec, Digit3>.Of(one),
                Two = BuildArray<bool, BoolCodec, Digit2>.Of([true, false]),
                Three = BuildArray<PointBuilder, PointBuilder, Digit2>.Of(
                    [new PointBuilder { X = 1, Y = 2 }, new PointBuilder { X = 3, Y = 4 }]),
                Four = BuildArray<ReadOnlyMemory<byte>, ByteArrayEncoder<Digit3>, Digit2>.Of(
                    [new byte[] { 1, 2, 3 }, new byte[] { 4, 5, 6 }]),
                Five = BuildArray<ushort, U16Codec, Digit4>.Of([7, 8, 9, 10]),
                Six = BuildList<BuildArray<uint, U32Codec, Digit2>, BuildArray<uint, U32Codec, Digit2>>.Of(
                [
                    BuildArray<uint, U32Codec, Digit2>.Of([1, 2]),
                    BuildArray<uint, U32Codec, Digit2>.Of([uint.MaxValue, 0]),
                ]),
                Seven = BuildArray<string, StringCodec, Digit2>.Of(["a", "bc"]),
                Eight = BuildArray<ReadOnlyMemory<byte>, BytesEncoder, Digit2>.Of(
                    [new byte[] { 1 }, Array.Empty<byte>()]),
            },
            new ArrayFields
            {
                One = one,
                Two = [true, false],
                Three = [new Point { X = 1, Y = 2 }, new Point { X = 3, Y = 4 }],
                Four = [[1, 2, 3], [4, 5, 6]],
                Five = [7, 8, 9, 10],
                Six = [[1, 2], [uint.MaxValue, 0]],
                Seven = ["a", "bc"],
                Eight = [[1], []],
            }.Encode());

        // an array of another length can't be encoded
        ArrayFieldsBuilder wrong = new ArrayFieldsBuilder
        {
            One = BuildArray<float, F32Codec, Digit3>.Of(one),
            Two = BuildArray<bool, BoolCodec, Digit2>.Of([true]),
            Three = BuildArray<PointBuilder, PointBuilder, Digit2>.Of(
                [new PointBuilder { X = 1, Y = 2 }, new PointBuilder { X = 3, Y = 4 }]),
            Four = BuildArray<ReadOnlyMemory<byte>, ByteArrayEncoder<Digit3>, Digit2>.Of(
                [new byte[] { 1, 2, 3 }, new byte[] { 4, 5, 6 }]),
            Six = new BuildList<BuildArray<uint, U32Codec, Digit2>, BuildArray<uint, U32Codec, Digit2>>(),
            Seven = BuildArray<string, StringCodec, Digit2>.Of(["a", "bc"]),
        };
        Assert.Throws<PacketException>(() => wrong.Encode());

        Check(
            new EnumCollectionsBuilder
            {
                One = BuildList<Color, ColorCodec>.Of([Color.Red, Color.Green]),
                Two = BuildArray<Color, ColorCodec, Digit3>.Of([Color.Red, Color.Green, Color.Blue]),
                Three = BuildMap<Level, LevelCodec, Color, ColorCodec>.Of(
                    new Dictionary<Level, Color> { [Level.Low] = Color.Red, [Level.High] = Color.Green }),
                Four = BuildArray<Level, LevelCodec, Digit2>.Of([Level.Max, Level.Low]),
            },
            new EnumCollections
            {
                One = [Color.Red, Color.Green],
                Two = [Color.Red, Color.Green, Color.Blue],
                Three = new SortedDictionary<Level, Color> { [Level.High] = Color.Green, [Level.Low] = Color.Red },
                Four = [Level.Max, Level.Low],
            }.Encode());
    }

    [Fact]
    public void BuildsVariantFields()
    {
        Check(
            new VariantFieldsBuilder { One = new ShapeBuilder.Text(""), Three = 0 },
            new VariantFields { One = new Shape.Text(""), Three = 0 }.Encode());
        Check(
            new VariantFieldsBuilder
            {
                One = new ShapeBuilder.Square(new PointBuilder { X = 1, Y = 2 }),
                Two = new ShapeBuilder.Text("a longer text"),
                Three = byte.MaxValue,
            },
            new VariantFields
            {
                One = new Shape.Square(new Point { X = 1, Y = 2 }),
                Two = new Shape.Text("a longer text"),
                Three = byte.MaxValue,
            }.Encode());

        Check(new VariantMessageBuilder(), new VariantMessage().Encode());
        Check(
            new VariantMessageBuilder
            {
                One = new ShapeBuilder.Circle(5),
                Two = BuildList<ShapeBuilder, ShapeBuilder>.Of(
                    [new ShapeBuilder.Flag(false), new ShapeBuilder.Text("a")]),
                Three = BuildMap<Shape, ShapeCodec, ShapeBuilder, ShapeBuilder>.Of(
                [
                    new(new Shape.Text("k"), new ShapeBuilder.Circle(2)),
                    new(new Shape.Circle(1), new ShapeBuilder.Flag(true)),
                ]),
            },
            new VariantMessage
            {
                One = new Shape.Circle(5),
                Two = [new Shape.Flag(false), new Shape.Text("a")],
                Three = new SortedDictionary<Shape, Shape>
                {
                    [new Shape.Circle(1)] = new Shape.Flag(true),
                    [new Shape.Text("k")] = new Shape.Circle(2),
                },
            }.Encode());
    }

    [Fact]
    public void BuildsMessages()
    {
        Check(
            new VersionTwoBuilder
            {
                IsNew = true,
                Id = 7,
                Score = 1.5f,
                Name = "n",
                Notes = BuildList<string, StringCodec>.Of(["x", ""]),
            },
            new VersionTwo { IsNew = true, Id = 7, Score = 1.5f, Name = "n", Notes = ["x", ""] }.Encode());

        // a builder writes the fields that the type doesn't know
        VersionOne one = VersionOne.Decode(new VersionTwo { IsNew = true, Id = 7, Name = "n" }.Encode());
        Check(VersionOneBuilder.From(one), one.Encode());
        Check(
            new VersionOneBuilder { Id = 7, Name = "n", UnknownFields = one.UnknownFields },
            one.Encode());
    }

    [Fact]
    public void BuildsBoxedFields()
    {
        Check(
            new BoxedFieldsBuilder
            {
                One = new Boxed<BoxPointBuilder>(new BoxPointBuilder { X = 1, Y = 2 }),
                Three = BuildArray<ushort, U16Codec, Digit3>.Of([7, 8, 9]),
                Five = Boxing.Color.Red,
            },
            new BoxedFields { One = new BoxPoint { X = 1, Y = 2 }, Three = [7, 8, 9], Five = Boxing.Color.Red }
                .Encode());
        Check(
            new BoxedFieldsBuilder
            {
                One = new Boxed<BoxPointBuilder>(new BoxPointBuilder { X = -1, Y = 2 }),
                Two = new Boxed<BoxPointBuilder>(new BoxPointBuilder { X = 3, Y = 4 }),
                Three = BuildArray<ushort, U16Codec, Digit3>.Of([0, 0, 0]),
                Four = BuildArray<string, StringCodec, Digit2>.Of(["a", "bc"]),
                Five = Boxing.Color.Red,
            },
            new BoxedFields
            {
                One = new BoxPoint { X = -1, Y = 2 },
                Two = new BoxPoint { X = 3, Y = 4 },
                Three = [0, 0, 0],
                Four = ["a", "bc"],
                Five = Boxing.Color.Red,
            }.Encode());

        // a boxed builder holds a builder
        NodeBuilder third = new NodeBuilder { Value = 3 };
        NodeBuilder second = new NodeBuilder { Value = 2, Next = new Boxed<NodeBuilder>(third) };
        NodeBuilder first = new NodeBuilder { Value = 1, Next = new Boxed<NodeBuilder>(second) };
        Check(third, new Node { Value = 3 }.Encode());
        Check(
            first,
            new Node { Value = 1, Next = new Node { Value = 2, Next = new Node { Value = 3 } } }.Encode());

        Check(new ForkBuilder { Value = 1 }, new Fork { Value = 1 }.Encode());
        ForkBuilder[] inner = [new ForkBuilder { Value = 4 }, new ForkBuilder { Value = 5 }];
        Check(
            new ForkBuilder
            {
                Value = 1,
                Branches = BuildArray<ForkBuilder, ForkBuilder, Digit2>.Of(
                [
                    new ForkBuilder { Value = 2 },
                    new ForkBuilder { Value = 3, Branches = BuildArray<ForkBuilder, ForkBuilder, Digit2>.Of(inner) },
                ]),
            },
            new Fork
            {
                Value = 1,
                Branches =
                [
                    new Fork { Value = 2 },
                    new Fork { Value = 3, Branches = [new Fork { Value = 4 }, new Fork { Value = 5 }] },
                ],
            }.Encode());

        // a list of builders of a fixed size, which are written back to back
        Check(
            new BoxedPointsBuilder { Points = new BuildList<BoxedPointBuilder, BoxedPointBuilder>() },
            new BoxedPoints { Points = [] }.Encode());
        Check(
            new BoxedPointsBuilder
            {
                Points = BuildList<BoxedPointBuilder, BoxedPointBuilder>.Of(
                [
                    new BoxedPointBuilder { Point = new Boxed<BoxPointBuilder>(new BoxPointBuilder { X = 1, Y = 2 }) },
                    new BoxedPointBuilder
                    {
                        Point = new Boxed<BoxPointBuilder>(new BoxPointBuilder { X = int.MaxValue, Y = int.MinValue }),
                    },
                ]),
            },
            new BoxedPoints
            {
                Points =
                [
                    new BoxedPoint { Point = new BoxPoint { X = 1, Y = 2 } },
                    new BoxedPoint { Point = new BoxPoint { X = int.MaxValue, Y = int.MinValue } },
                ],
            }.Encode());
    }

    [Fact]
    public void BuildsMappedLists()
    {
        // the elements of the program are mapped to their builders when the list is written
        byte[] numbers = [1, 2, byte.MaxValue];
        List<string> keys = ["a", "", "long text"];
        (string Key, uint Value)[] items = [("k", 1), ("", uint.MaxValue)];
        Check(
            new CollectionsBuilder
            {
                One = BuildList<uint, U32Codec>.Map(numbers, static number => number),
                Two = BuildList<string, StringCodec>.Map(keys, static key => key),
                Three = BuildList<EntryBuilder, EntryBuilder>.Map(
                    items, static item => new EntryBuilder { Key = item.Key, Value = item.Value }),
            },
            new Collections
            {
                One = [1, 2, 255],
                Two = keys,
                Three = [EntryOf("k", 1), EntryOf("", uint.MaxValue)],
            }.Encode());

        // a mapped list without elements is still present
        Check(
            new CollectionsBuilder
            {
                One = BuildList<uint, U32Codec>.Map(Array.Empty<byte>(), static number => number),
                Two = BuildList<string, StringCodec>.Map(Array.Empty<byte>(), static _ => ""),
                Three = BuildList<EntryBuilder, EntryBuilder>.Map(Array.Empty<byte>(), static _ => new EntryBuilder()),
            },
            new Collections { One = [], Two = [], Three = [] }.Encode());

        // each kind of element, and a list of lists that maps each element to a list
        ListFields native = ListFieldsOf();
        Check(
            new ListFieldsBuilder
            {
                One = BuildList<uint, U32Codec>.Map(native.One, static number => number),
                Two = BuildList<bool, BoolCodec>.Map(native.Two, static flag => flag),
                Three = BuildList<string, StringCodec>.Map(native.Three, static text => text),
                Four = BuildList<PointBuilder, PointBuilder>.Map(native.Four, PointBuilder.From),
                Five = BuildList<SpecialTypesBuilder, SpecialTypesBuilder>.Map(
                    native.Five, static special => new SpecialTypesBuilder { One = special.One, Two = special.Two }),
                Six = BuildList<ReadOnlyMemory<byte>, BytesEncoder>.Map(native.Six, static bytes => bytes),
                Seven = native.Seven is { } seven ? BuildList<ushort, U16Codec>.Map(seven, static number => number) : null,
                Eight = BuildList<EmptyBuilder, EmptyBuilder>.Map(native.Eight, EmptyBuilder.From),
            },
            native.Encode());

        // a builder with a list of itself, mapped by a function that calls itself
        Tree tree = TreeOf();
        Check(TreeBuilderOf(tree), tree.Encode());

        // a case of a variant
        Check(
            new ShapeTwoBuilder.Polygon(BuildList<uint, U32Codec>.Map(new byte[] { 3, 4 }, static side => side)),
            new ShapeTwo.Polygon([3, 4]).Encode());
    }

    [Fact]
    public void BuildsVariants()
    {
        Check(new ShapeBuilder.Circle(0), new Shape.Circle(0).Encode());
        Check(new ShapeBuilder.Circle(uint.MaxValue), new Shape.Circle(uint.MaxValue).Encode());
        Check(
            new ShapeBuilder.Square(new PointBuilder { X = 1, Y = 2 }),
            new Shape.Square(new Point { X = 1, Y = 2 }).Encode());
        Check(new ShapeBuilder.Text(""), new Shape.Text("").Encode());
        Check(new ShapeBuilder.Text("hi"), new Shape.Text("hi").Encode());
        Check(new ShapeBuilder.Flag(false), new Shape.Flag(false).Encode());
        Check(new ShapeBuilder.Flag(true), new Shape.Flag(true).Encode());
        Check(new ShapeBuilder.Unrecognized(9, new byte[] { 1, 2, 3 }), new Shape.Unrecognized(9, [1, 2, 3]).Encode());
        Check(
            new ShapeTwoBuilder.Polygon(BuildList<uint, U32Codec>.Of([1, 2, 3])),
            new ShapeTwo.Polygon([1, 2, 3]).Encode());
        Check(
            new ShapeTwoBuilder.Polygon(new BuildList<uint, U32Codec>()),
            new ShapeTwo.Polygon([]).Encode());

        // a case of each kind of type
        Check(new GeneralCasesBuilder.Two(Id), new GeneralCases.Two(Id).Encode());
        Check(new GeneralCasesBuilder.Four(""), new GeneralCases.Four("").Encode());
        Check(new IntegerCasesBuilder.Five(UInt128.MaxValue), new IntegerCases.Five(UInt128.MaxValue).Encode());
        Check(new FloatCasesBuilder.Two(1.5), new FloatCases.Two(1.5).Encode());
        Check(new TimeCasesBuilder.Four(new Date(-1)), new TimeCases.Four(new Date(-1)).Encode());
        Check(new ListCasesBuilder.One(new byte[] { 1, 2, 3 }), new ListCases.One([1, 2, 3]).Encode());
        Check(new ListCasesBuilder.Two(new byte[] { 4, 5 }), new ListCases.Two([4, 5]).Encode());
        Check(
            new ListCasesBuilder.Three(BuildMap<string, StringCodec, byte, U8Codec>.Of(
                new Dictionary<string, byte> { ["a"] = 1, ["b"] = 2 })),
            new ListCases.Three(new SortedDictionary<string, byte>(StringComparer.Ordinal) { ["a"] = 1, ["b"] = 2 })
                .Encode());
        Check(
            new ListCasesBuilder.Four(BuildSet<string, StringCodec>.Of(["b", "a"])),
            new ListCases.Four(new SortedSet<string>(StringComparer.Ordinal) { "a", "b" }).Encode());
        Check(
            new ListCasesBuilder.Four(new BuildSet<string, StringCodec>()),
            new ListCases.Four(new SortedSet<string>(StringComparer.Ordinal)).Encode());
        Check(
            new NamedCasesBuilder.One(new GeneralCasesBuilder.One(true)),
            new NamedCases.One(new GeneralCases.One(true)).Encode());

        // a fixed-size case of another size can't be encoded
        Assert.Throws<PacketException>(() => new ListCasesBuilder.One(new byte[] { 1, 2 }).Encode());

        // a boxed case holds a builder
        ExpressionBuilder number = new ExpressionBuilder.Number(-7);
        ExpressionBuilder negate = new ExpressionBuilder.Negate(number);
        Check(number, new Expression.Number(-7).Encode());
        Check(negate, new Expression.Negate(new Expression.Number(-7)).Encode());
        Check(
            new ExpressionBuilder.Pair(BuildArray<ExpressionBuilder, ExpressionBuilder, Digit2>.Of(
                [new ExpressionBuilder.Number(1), new ExpressionBuilder.Negate(new ExpressionBuilder.Number(2))])),
            new Expression.Pair([new Expression.Number(1), new Expression.Negate(new Expression.Number(2))]).Encode());
        Check(
            new ExpressionBuilder.All(BuildList<ExpressionBuilder, ExpressionBuilder>.Of(
                [number, negate, new ExpressionBuilder.All(new BuildList<ExpressionBuilder, ExpressionBuilder>())])),
            new Expression.All(
            [
                new Expression.Number(-7),
                new Expression.Negate(new Expression.Number(-7)),
                new Expression.All([]),
            ]).Encode());
    }

    [Fact]
    public void BuildsSourcesOfValues()
    {
        // an optional value of an optional field holds its value
        Check(
            new OptionalListsBuilder
            {
                One = new Option<ReadOnlyMemory<byte>?>(new byte[] { 1, 2, 3 }),
                Two = new Option<ReadOnlyMemory<byte>?>(new byte[] { 4, 5 }),
                Three = new Option<BuildMap<string, StringCodec, byte, U8Codec>?>(
                    BuildMap<string, StringCodec, byte, U8Codec>.Of(
                        new Dictionary<string, byte> { ["a"] = 1, ["b"] = 2 })),
            },
            new OptionalLists
            {
                One = new Option<byte[]?>([1, 2, 3]),
                Two = new Option<byte[]?>([4, 5]),
                Three = new Option<SortedDictionary<string, byte>?>(
                    new SortedDictionary<string, byte>(StringComparer.Ordinal) { ["a"] = 1, ["b"] = 2 }),
            }.Encode());
        Check(
            new OptionalListsBuilder
            {
                One = new Option<ReadOnlyMemory<byte>?>(null),
                Two = new Option<ReadOnlyMemory<byte>?>(null),
                Three = new Option<BuildMap<string, StringCodec, byte, U8Codec>?>(null),
            },
            new OptionalLists
            {
                One = new Option<byte[]?>(null),
                Two = new Option<byte[]?>(null),
                Three = new Option<SortedDictionary<string, byte>?>(null),
            }.Encode());

        // the entries of a map are sorted, and two equal keys can't be encoded
        SortedDictionary<string, byte> names = new SortedDictionary<string, byte>(StringComparer.Ordinal)
        {
            ["a"] = 1,
            ["b"] = 2,
        };
        Check(
            new ListCasesBuilder.Three(BuildMap<string, StringCodec, byte, U8Codec>.Of(
                [new("b", 2), new("a", 1)])),
            new ListCases.Three(names).Encode());
        PacketException exception = Assert.Throws<PacketException>(() => new ListCasesBuilder.Three(
            BuildMap<string, StringCodec, byte, U8Codec>.Of([new("a", 1), new("a", 2)])).Encode());
        Assert.Equal(PacketError.InvalidMap, exception.Reason);

        // a map of the program is mapped to the entries of the builder
        Check(
            new ListCasesBuilder.Three(BuildMap<string, StringCodec, byte, U8Codec>.Map(
                names, static entry => entry.Key == "a" ? "z" : "y", static entry => entry.Value)),
            new ListCases.Three(new SortedDictionary<string, byte>(StringComparer.Ordinal) { ["y"] = 2, ["z"] = 1 })
                .Encode());
    }

    /// <summary>
    /// Checks that the <paramref name="builder"/> encodes to the <paramref name="bytes"/> of its native value.
    /// </summary>
    private static void Check(object builder, byte[] bytes)
    {
        Forms.AssertEncodes(builder, bytes);
    }

    /// <summary>
    /// Creates an entry with the <paramref name="key"/> and the <paramref name="value"/>.
    /// </summary>
    private static Entry EntryOf(string key, uint value)
    {
        return new Entry { Key = key, Value = value };
    }

    /// <summary>
    /// Creates the struct of lists of each kind of element.
    /// </summary>
    private static ListFields ListFieldsOf()
    {
        return new ListFields
        {
            One = [1, 2, uint.MaxValue],
            Two = [true, false],
            Three = ["a", "", "long text"],
            Four = [new Point { X = 1, Y = 2 }, new Point { X = 3, Y = 4 }],
            Five = [new SpecialTypes { One = Id, Two = "x" }, new SpecialTypes { One = Guid.Empty, Two = "" }],
            Six = [[1, 2], [], [9, 9, 9, 9, 9]],
            Seven = [5],
            Eight = [new Empty(), new Empty()],
        };
    }

    /// <summary>
    /// Creates a tree of three levels.
    /// </summary>
    private static Tree TreeOf()
    {
        return new Tree
        {
            Value = 1,
            Children =
            [
                new Tree
                {
                    Value = 2,
                    Children = [new Tree { Value = 3, Children = [] }, new Tree { Value = 4, Children = [] }],
                },
                new Tree { Value = 5, Children = [] },
            ],
        };
    }

    /// <summary>
    /// Creates the builder of the <paramref name="tree"/>, which maps each child with itself.
    /// </summary>
    private static TreeBuilder TreeBuilderOf(Tree tree)
    {
        return new TreeBuilder
        {
            Value = tree.Value,
            Children = BuildList<TreeBuilder, TreeBuilder>.Map(tree.Children, TreeBuilderOf),
        };
    }
}
