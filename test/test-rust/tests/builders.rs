#[macro_use]
mod support;

use proto_packet::build::{List, Map, Set};
use proto_packet::message;
use proto_packet::types::{Date, Duration, Float32, Float64, Microtime, Millitime, Nanotime, Uuid};
use proto_packet_test::boxing::{
    BoxedFields, BoxedFieldsBuilder, BoxedPoint, BoxedPointBuilder, BoxedPoints,
    BoxedPointsBuilder, Color as BoxColor, Expression, ExpressionBuilder, Fork, ForkBuilder, Node,
    NodeBuilder, Point as BoxPoint,
};
use proto_packet_test::enums::colors::{Color, Level};
use proto_packet_test::enums::fields::{
    EnumCollections, EnumCollectionsBuilder, EnumMessage, EnumMessageBuilder,
};
use proto_packet_test::messages::collections::{
    Collections, CollectionsBuilder, Entry, EntryBuilder,
};
use proto_packet_test::messages::empty::{Empty as EmptyMessage, EmptyBuilder};
use proto_packet_test::messages::fields::{
    GeneralFields as GeneralMessage, GeneralFieldsBuilder as GeneralMessageBuilder,
    IntegerFields as IntegerMessage, IntegerFieldsBuilder as IntegerMessageBuilder,
    TimeFields as TimeMessage, TimeFieldsBuilder as TimeMessageBuilder,
};
use proto_packet_test::messages::nested::{
    Label, LabelBuilder, MessageFields, MessageFieldsBuilder, NamedFields, NamedFieldsBuilder,
};
use proto_packet_test::messages::tags::{
    EdgeTags, EdgeTagsBuilder, UnorderedTags, UnorderedTagsBuilder,
};
use proto_packet_test::messages::versions::{VersionTwo, VersionTwoBuilder};
use proto_packet_test::structs::arrays::{ArrayFields, ArrayFieldsBuilder};
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::lists::{ListFields, ListFieldsBuilder, Tree, TreeBuilder};
use proto_packet_test::structs::maps::{MapFields, MapFieldsBuilder};
use proto_packet_test::structs::nested::{Point, StructFields, StructFieldsBuilder};
use proto_packet_test::structs::optional_fields::{
    GeneralFields as OptionalGeneral, GeneralFieldsBuilder as OptionalGeneralBuilder,
};
use proto_packet_test::structs::plain::{
    Glyph, Padded, PlainLists, PlainListsBuilder, Triangle, Vector, Weighted,
};
use proto_packet_test::structs::types::{SpecialTypes, SpecialTypesBuilder};
use proto_packet_test::variants::cases::{
    FloatCases, FloatCasesBuilder, GeneralCases, GeneralCasesBuilder, IntegerCases,
    IntegerCasesBuilder, ListCases, ListCasesBuilder, NamedCases, NamedCasesBuilder, TimeCases,
    TimeCasesBuilder,
};
use proto_packet_test::variants::fields::{
    VariantFields, VariantFieldsBuilder, VariantMessage, VariantMessageBuilder,
};
use proto_packet_test::variants::shapes::{Shape, ShapeBuilder, ShapeTwo, ShapeTwoBuilder};
use std::collections::{BTreeMap, BTreeSet};
use support::uuid;

/// Checks that the `builder` is encoded to the bytes of the native `value`.
macro_rules! check_builder {
    ($builder:expr, $value:expr $(,)?) => {
        // a match keeps the temporaries of the builder for the whole check
        match ($builder, $value) {
            (builder, value) => {
                let bytes: Vec<u8> = encode!(value);
                assert_eq!(encode!(builder), bytes, "{value:?}");
                assert_eq!(builder.encoded_len().unwrap(), bytes.len(), "{value:?}");
                check_every_byte_written!(builder, &bytes);
            }
        }
    };
}

/// Creates a `String` from the `text`.
fn s(text: &str) -> String {
    text.to_string()
}

/// Creates a `Label` with the `text`.
fn label(text: &str) -> Label {
    Label::default().with_text(Some(s(text)))
}

/// Creates an `Entry` with the `key` & the `value`.
fn entry(key: &str, value: u32) -> Entry {
    Entry::default()
        .with_key(Some(s(key)))
        .with_value(Some(value))
}

/// Creates a `Vector` with the coordinates.
fn vector(x: f32, y: f32, z: f32) -> Vector {
    Vector::new(Float32::new(x), Float32::new(y), Float32::new(z))
}

#[test]
fn message_tags() {
    // the fields are declared in another order than their tag numbers
    check_builder!(
        &UnorderedTagsBuilder {
            three: Some("c"),
            one: Some("a"),
            two: Some("bb"),
        },
        &UnorderedTags::default()
            .with_three(Some(s("c")))
            .with_one(Some(s("a")))
            .with_two(Some(s("bb"))),
    );
    check_builder!(
        &UnorderedTagsBuilder {
            three: Some("c"),
            two: Some(""),
            ..Default::default()
        },
        &UnorderedTags::default()
            .with_three(Some(s("c")))
            .with_two(Some(String::default())),
    );
    check_builder!(
        &EdgeTagsBuilder {
            min: Some(1),
            max: Some(u32::MAX),
        },
        &EdgeTags::default()
            .with_min(Some(1))
            .with_max(Some(u32::MAX)),
    );
    check_builder!(
        &EdgeTagsBuilder {
            max: Some(0),
            ..Default::default()
        },
        &EdgeTags::default().with_max(Some(0)),
    );
}

#[test]
fn message_macro() {
    check_builder!(&message!(EmptyBuilder {}), &EmptyMessage::default());
    check_builder!(&message!(EntryBuilder {}), &Entry::default());
    check_builder!(
        &message!(EntryBuilder { key: "k" }),
        &Entry::default().with_key(Some(s("k"))),
    );
    check_builder!(
        &message!(EntryBuilder { key: "k", value: 1 }),
        &entry("k", 1),
    );
    check_builder!(
        &message!(EntryBuilder { value: 1, key: "k" }),
        &entry("k", 1),
    );

    // a field with a `?` is given as an option
    let test_cases: &[(Option<&str>, Option<u32>)] = &[
        (None, None),
        (Some("k"), None),
        (None, Some(2)),
        (Some("key"), Some(u32::MAX)),
    ];
    for (key, value) in test_cases {
        let native: Entry = Entry::default().with_key(key.map(s)).with_value(*value);
        check_builder!(
            &message!(EntryBuilder { key?: *key, value?: *value }),
            &native,
        );
        check_builder!(
            &message!(EntryBuilder { value?: *value, key?: *key, }),
            &native,
        );
    }
    check_builder!(
        &message!(EntryBuilder { key?: Some("k"), value: 3 }),
        &entry("k", 3),
    );

    // a field of a builder
    let fields: MessageFieldsBuilder<'_> = MessageFieldsBuilder {
        one: message!(LabelBuilder { text: "a" }),
        two: Some(message!(LabelBuilder {})),
        three: 3,
    };
    check_builder!(
        &fields,
        &MessageFields::new(label("a"), Some(Label::default()), 3),
    );
}

#[test]
fn message_nested() {
    let inner: NamedFieldsBuilder<'_> = NamedFieldsBuilder {
        three: Some(LabelBuilder::default()),
        ..Default::default()
    };
    let builder: NamedFieldsBuilder<'_> = NamedFieldsBuilder {
        one: Some(Point::new(1, 2)),
        two: Some(SpecialTypesBuilder {
            one: uuid(),
            two: "ab",
        }),
        three: Some(LabelBuilder { text: Some("a") }),
        four: Some(Empty::new()),
        five: Some(&inner),
    };
    let native: NamedFields = NamedFields::default()
        .with_one(Some(Point::new(1, 2)))
        .with_two(Some(SpecialTypes::new(uuid(), s("ab"))))
        .with_three(Some(label("a")))
        .with_four(Some(Empty::new()))
        .with_five(Some(Box::new(
            NamedFields::default().with_three(Some(Label::default())),
        )));
    check_builder!(&builder, &native);

    let outer: NamedFieldsBuilder<'_> = NamedFieldsBuilder {
        five: Some(&builder),
        ..Default::default()
    };
    check_builder!(
        &outer,
        &NamedFields::default().with_five(Some(Box::new(native.clone()))),
    );
    check_builder!(
        &NamedFieldsBuilder {
            four: Some(Empty::new()),
            ..Default::default()
        },
        &NamedFields::default().with_four(Some(Empty::new())),
    );

    check_builder!(
        &MessageFieldsBuilder {
            one: LabelBuilder::default(),
            two: None,
            three: u32::MAX,
        },
        &MessageFields::new(Label::default(), None, u32::MAX),
    );
    check_builder!(
        &MessageFieldsBuilder {
            one: LabelBuilder {
                text: Some("longer text"),
            },
            two: Some(LabelBuilder { text: Some("") }),
            three: 0,
        },
        &MessageFields::new(label("longer text"), Some(label("")), 0),
    );
}

#[test]
fn message_collections() {
    check_builder!(&CollectionsBuilder::default(), &Collections::default());

    let two: [&str; 2] = ["a", ""];
    let three: [EntryBuilder<'_>; 2] = [
        message!(EntryBuilder { key: "k", value: 1 }),
        EntryBuilder::default(),
    ];
    let five: [bool; 10] = [
        true, false, true, false, true, false, true, false, true, true,
    ];
    let six: [String; 2] = [s("x"), s("yz")];
    let seven: BTreeMap<String, u32> = BTreeMap::from([(s("a"), 1), (s("b"), 2)]);
    let eight: BTreeMap<Entry, Entry> = BTreeMap::from([
        (entry("k", 1), entry("v", 2)),
        (Entry::default(), Entry::default()),
    ]);
    let nine: [Entry; 2] = [entry("a", 1), Entry::default()];
    let ten: BTreeSet<Entry> = BTreeSet::from([entry("k", 1), Entry::default()]);

    // an array & a map hold the sources of their values, & a map's slice is in key order
    let six_text: [&str; 2] = ["x", "yz"];
    let seven_entries: [(&str, u32); 2] = [("a", 1), ("b", 2)];
    let eight_entries: [(Entry, EntryBuilder<'_>); 2] = [
        (Entry::default(), EntryBuilder::default()),
        (entry("k", 1), message!(EntryBuilder { key: "v", value: 2 })),
    ];
    let nine_builders: [EntryBuilder<'_>; 2] = [
        message!(EntryBuilder { key: "a", value: 1 }),
        EntryBuilder::default(),
    ];
    let builder: CollectionsBuilder<'_> = CollectionsBuilder {
        one: Some(List::from(&[1, 2])),
        two: Some(List::from(&two)),
        three: Some(List::from(&three)),
        four: Some(&[1, 2, 3]),
        five: Some(&five),
        six: Some(&six_text),
        seven: Some(Map::from(&seven_entries)),
        eight: Some(Map::from(&eight_entries)),
        nine: Some(&nine_builders),
        ten: Some(Set::from(&ten)),
    };
    let native: Collections = Collections::default()
        .with_one(Some(vec![1, 2]))
        .with_two(Some(vec![s("a"), s("")]))
        .with_three(Some(vec![entry("k", 1), Entry::default()]))
        .with_four(Some([1, 2, 3]))
        .with_five(Some(five))
        .with_six(Some(six.clone()))
        .with_seven(Some(seven.clone()))
        .with_eight(Some(eight.clone()))
        .with_nine(Some(Box::new(nine.clone())))
        .with_ten(Some(ten.clone()));
    check_builder!(&builder, &native);

    // a collection without elements is still present
    check_builder!(
        &CollectionsBuilder {
            one: Some(List::default()),
            two: Some(List::default()),
            three: Some(List::default()),
            ..Default::default()
        },
        &Collections::default()
            .with_one(Some(Vec::default()))
            .with_two(Some(Vec::default()))
            .with_three(Some(Vec::default())),
    );

    let colors: [Color; 2] = [Color::Red, Color::Blue];
    let levels: BTreeMap<Color, Level> = BTreeMap::from([(Color::Green, Level::High)]);
    check_builder!(
        &EnumMessageBuilder {
            one: Some(Color::Blue),
            two: Some(List::from(&colors)),
            three: Some(Map::from(&levels)),
        },
        &EnumMessage::default()
            .with_one(Some(Color::Blue))
            .with_two(Some(colors.to_vec()))
            .with_three(Some(levels.clone())),
    );
}

#[test]
fn structs() {
    let test_cases: &[(Uuid, &str)] = &[(Uuid::nil(), ""), (uuid(), "a"), (uuid(), "long text")];
    for (one, two) in test_cases {
        check_builder!(
            &SpecialTypesBuilder { one: *one, two },
            &SpecialTypes::new(*one, s(two)),
        );
    }

    check_builder!(
        &OptionalGeneralBuilder {
            one: None,
            two: None,
            three: None,
            four: None,
        },
        &OptionalGeneral::new(None, None, None, None),
    );
    check_builder!(
        &OptionalGeneralBuilder {
            one: Some(false),
            two: Some(Uuid::nil()),
            three: Some('\0'),
            four: Some(""),
        },
        &OptionalGeneral::new(
            Some(false),
            Some(Uuid::nil()),
            Some('\0'),
            Some(String::default()),
        ),
    );
    check_builder!(
        &OptionalGeneralBuilder {
            one: Some(true),
            two: Some(uuid()),
            three: None,
            four: Some("text"),
        },
        &OptionalGeneral::new(Some(true), Some(uuid()), None, Some(s("text"))),
    );

    check_builder!(
        &StructFieldsBuilder {
            one: Point::new(1, 2),
            two: None,
            three: SpecialTypesBuilder {
                one: uuid(),
                two: "a",
            },
            four: None,
        },
        &StructFields::new(
            Point::new(1, 2),
            None,
            SpecialTypes::new(uuid(), s("a")),
            None,
        ),
    );
    check_builder!(
        &StructFieldsBuilder {
            one: Point::new(0, 0),
            two: Some(Point::new(3, 4)),
            three: SpecialTypesBuilder {
                one: Uuid::nil(),
                two: "",
            },
            four: Some(SpecialTypesBuilder {
                one: uuid(),
                two: "bc",
            }),
        },
        &StructFields::new(
            Point::new(0, 0),
            Some(Point::new(3, 4)),
            SpecialTypes::new(Uuid::nil(), String::default()),
            Some(SpecialTypes::new(uuid(), s("bc"))),
        ),
    );
}

#[test]
fn struct_lists() {
    check_builder!(
        &ListFieldsBuilder {
            one: List::default(),
            two: List::default(),
            three: List::default(),
            four: List::default(),
            five: List::default(),
            six: List::default(),
            seven: None,
            eight: List::default(),
        },
        &ListFields::new(
            Vec::default(),
            Vec::default(),
            Vec::default(),
            Vec::default(),
            Vec::default(),
            Vec::default(),
            None,
            Vec::default(),
        ),
    );

    let five: [SpecialTypesBuilder<'_>; 2] = [
        SpecialTypesBuilder {
            one: uuid(),
            two: "x",
        },
        SpecialTypesBuilder {
            one: Uuid::nil(),
            two: "",
        },
    ];
    let six: [List<'_, u8>; 3] = [List::from(&[1, 2]), List::default(), List::from(&[9; 5])];
    check_builder!(
        &ListFieldsBuilder {
            one: List::from(&[1, 2, u32::MAX]),
            two: List::from(&[true, false]),
            three: List::from(&["a", "", "long text"]),
            four: List::from(&[Point::new(1, 2), Point::new(3, 4)]),
            five: List::from(&five),
            six: List::from(&six),
            seven: Some(List::from(&[5])),
            eight: List::from(&[Empty::new(), Empty::new()]),
        },
        &ListFields::new(
            vec![1, 2, u32::MAX],
            vec![true, false],
            vec![s("a"), s(""), s("long text")],
            vec![Point::new(1, 2), Point::new(3, 4)],
            vec![
                SpecialTypes::new(uuid(), s("x")),
                SpecialTypes::new(Uuid::nil(), String::default()),
            ],
            vec![vec![1, 2], vec![], vec![9; 5]],
            Some(vec![5]),
            vec![Empty::new(), Empty::new()],
        ),
    );

    // a builder with a list of itself
    let leaves: [TreeBuilder<'_>; 2] = [
        TreeBuilder {
            value: 3,
            children: List::default(),
        },
        TreeBuilder {
            value: 4,
            children: List::default(),
        },
    ];
    let children: [TreeBuilder<'_>; 2] = [
        TreeBuilder {
            value: 2,
            children: List::from(&leaves),
        },
        TreeBuilder {
            value: 5,
            children: List::default(),
        },
    ];
    check_builder!(
        &TreeBuilder {
            value: 1,
            children: List::from(&children),
        },
        &Tree::new(
            1,
            vec![
                Tree::new(
                    2,
                    vec![Tree::new(3, Vec::default()), Tree::new(4, Vec::default())],
                ),
                Tree::new(5, Vec::default()),
            ],
        ),
    );
}

#[test]
fn struct_arrays_and_maps() {
    let one: [Float32; 3] = [1.0, 2.0, f32::NAN].map(Float32::new);
    let three: [Point; 2] = [Point::new(1, 2), Point::new(3, 4)];
    let seven: [String; 2] = [s("a"), s("bc")];
    let eight: [Vec<u8>; 2] = [vec![1], vec![]];
    check_builder!(
        &ArrayFieldsBuilder {
            one: &one,
            two: &[true, false],
            three: &three,
            four: &[[1, 2, 3], [4, 5, 6]],
            five: Some(&[7, 8, 9, 10]),
            six: List::from(&[[1, 2], [u32::MAX, 0]]),
            seven: &["a", "bc"],
            eight: Some(&[List::from(&[1]), List::default()]),
        },
        &ArrayFields::new(
            one,
            [true, false],
            three,
            [[1, 2, 3], [4, 5, 6]],
            Some([7, 8, 9, 10]),
            vec![[1, 2], [u32::MAX, 0]],
            seven.clone(),
            Some(eight.clone()),
        ),
    );
    check_builder!(
        &ArrayFieldsBuilder {
            one: &one,
            two: &[true, true],
            three: &three,
            four: &[[0; 3]; 2],
            five: None,
            six: List::default(),
            seven: &["a", "bc"],
            eight: None,
        },
        &ArrayFields::new(
            one,
            [true, true],
            three,
            [[0; 3]; 2],
            None,
            Vec::default(),
            seven.clone(),
            None,
        ),
    );

    let map_one: BTreeMap<u32, u64> = BTreeMap::from([(3, 0), (1, u64::MAX)]);
    let map_two: BTreeMap<String, String> = BTreeMap::from([(s("a"), s("x")), (s("bc"), s(""))]);
    let map_three: BTreeMap<Point, SpecialTypes> =
        BTreeMap::from([(Point::new(1, 2), SpecialTypes::new(uuid(), s("y")))]);
    let map_four: BTreeMap<Vec<u8>, Vec<String>> = BTreeMap::from([(vec![1], vec![s("q")])]);
    let map_five: BTreeMap<u8, BTreeMap<u8, bool>> =
        BTreeMap::from([(7, BTreeMap::from([(1, true), (2, false)]))]);
    let map_six: BTreeMap<Uuid, [Float32; 2]> =
        BTreeMap::from([(uuid(), [Float32::new(1.0), Float32::new(2.0)])]);
    let map_seven: BTreeMap<u32, Empty> = BTreeMap::from([(5, Empty::new()), (9, Empty::new())]);
    let id: Uuid = uuid();
    for six in [None, Some(&map_six)] {
        check_builder!(
            &MapFieldsBuilder {
                one: Map::from(&map_one),
                two: Map::from(&[("a", "x"), ("bc", "")]),
                three: Map::from(&[(Point::new(1, 2), SpecialTypesBuilder { one: id, two: "y" })]),
                four: Map::from(&[(vec![1], List::from(&["q"]))]),
                five: Map::from(&map_five),
                six: six.map(Map::from),
                seven: Map::from(&map_seven),
            },
            &MapFields::new(
                map_one.clone(),
                map_two.clone(),
                map_three.clone(),
                map_four.clone(),
                map_five.clone(),
                six.cloned(),
                map_seven.clone(),
            ),
        );
    }

    let colors: [Color; 3] = [Color::Red, Color::Green, Color::Blue];
    let levels: BTreeMap<Level, Color> =
        BTreeMap::from([(Level::High, Color::Green), (Level::Low, Color::Red)]);
    check_builder!(
        &EnumCollectionsBuilder {
            one: List::from(&colors[..2]),
            two: &colors,
            three: Map::from(&levels),
            four: Some(&[Level::Max, Level::Low]),
        },
        &EnumCollections::new(
            colors[..2].to_vec(),
            colors,
            levels.clone(),
            Some([Level::Max, Level::Low]),
        ),
    );
}

#[test]
fn struct_plain_lists() {
    // a list of a struct that is `Copy` is borrowed from the native structs
    let native: PlainLists = PlainLists::new(
        vec![Point::new(1, 2), Point::new(u32::MAX, 0)],
        vec![vector(1.0, 2.0, 3.0), vector(0.0, f32::NAN, f32::INFINITY)],
        vec![Triangle::new(
            [
                vector(0.0, 1.0, 2.0),
                vector(3.0, 4.0, 5.0),
                vector(6.0, 7.0, 8.0),
            ],
            vector(9.0, 10.0, 11.0),
        )],
        vec![
            Weighted::new(1, Float32::new(0.5)),
            Weighted::new(u32::MAX, Float32::NAN),
        ],
        vec![
            Glyph::new('a', Float64::new(1.5), uuid()),
            Glyph::new('\u{10FFFF}', Float64::NAN, uuid()),
        ],
        vec![Padded::new(1, 2), Padded::new(u8::MAX, u32::MAX)],
        vec![Float64::new(1.5), Float64::new(-2.5)],
        vec!['a', '\u{10FFFF}'],
        vec![true, false, true],
    );
    check_builder!(
        &PlainListsBuilder {
            one: List::from(native.one()),
            two: List::from(native.two()),
            three: List::from(native.three()),
            four: List::from(native.four()),
            five: List::from(native.five()),
            six: List::from(native.six()),
            seven: List::from(native.seven()),
            eight: List::from(native.eight()),
            nine: List::from(native.nine()),
        },
        &native,
    );
}

#[test]
fn variant_fields() {
    check_builder!(
        &VariantFieldsBuilder {
            one: ShapeBuilder::Text(""),
            two: None,
            three: 0,
        },
        &VariantFields::new(Shape::Text(String::default()), None, 0),
    );
    check_builder!(
        &VariantFieldsBuilder {
            one: ShapeBuilder::Square(Point::new(1, 2)),
            two: Some(ShapeBuilder::Text("a longer text")),
            three: u8::MAX,
        },
        &VariantFields::new(
            Shape::Square(Point::new(1, 2)),
            Some(Shape::Text(s("a longer text"))),
            u8::MAX,
        ),
    );

    let shapes: [ShapeBuilder<'_>; 2] = [ShapeBuilder::Flag(false), ShapeBuilder::Text("a")];
    let map: BTreeMap<Shape, Shape> = BTreeMap::from([
        (Shape::Circle(1), Shape::Flag(true)),
        (Shape::Text(s("k")), Shape::Circle(2)),
    ]);
    check_builder!(
        &VariantMessageBuilder::default(),
        &VariantMessage::default(),
    );
    check_builder!(
        &VariantMessageBuilder {
            one: Some(ShapeBuilder::Circle(5)),
            two: Some(List::from(&shapes)),
            three: Some(Map::from(&[
                (Shape::Circle(1), ShapeBuilder::Flag(true)),
                (Shape::Text(s("k")), ShapeBuilder::Circle(2)),
            ])),
        },
        &VariantMessage::default()
            .with_one(Some(Shape::Circle(5)))
            .with_two(Some(vec![Shape::Flag(false), Shape::Text(s("a"))]))
            .with_three(Some(map.clone())),
    );
}

#[test]
fn messages() {
    check_builder!(&EmptyBuilder::default(), &EmptyMessage::default());
    check_builder!(
        &GeneralMessageBuilder::default(),
        &GeneralMessage::default()
    );
    check_builder!(
        &GeneralMessageBuilder {
            one: Some(true),
            two: Some(uuid()),
            three: Some('\u{10FFFF}'),
            four: Some(""),
        },
        &GeneralMessage::default()
            .with_one(Some(true))
            .with_two(Some(uuid()))
            .with_three(Some('\u{10FFFF}'))
            .with_four(Some(String::default())),
    );
    check_builder!(
        &IntegerMessageBuilder {
            two: Some(u16::MAX),
            five: Some(u128::MAX),
            ten: Some(i128::MIN),
            ..Default::default()
        },
        &IntegerMessage::default()
            .with_two(Some(u16::MAX))
            .with_five(Some(u128::MAX))
            .with_ten(Some(i128::MIN)),
    );
    check_builder!(
        &TimeMessageBuilder {
            one: Some(Nanotime::new(-1)),
            two: Some(Microtime::new(2)),
            three: Some(Millitime::new(3)),
            four: Some(Date::new(-4)),
            five: Some(Duration::new(i64::MIN)),
        },
        &TimeMessage::default()
            .with_one(Some(Nanotime::new(-1)))
            .with_two(Some(Microtime::new(2)))
            .with_three(Some(Millitime::new(3)))
            .with_four(Some(Date::new(-4)))
            .with_five(Some(Duration::new(i64::MIN))),
    );

    let notes: [&str; 2] = ["x", ""];
    check_builder!(
        &VersionTwoBuilder {
            is_new: Some(true),
            id: Some(7),
            score: Some(Float32::new(1.5)),
            name: Some("n"),
            notes: Some(List::from(&notes)),
        },
        &VersionTwo::default()
            .with_is_new(Some(true))
            .with_id(Some(7))
            .with_score(Some(Float32::new(1.5)))
            .with_name(Some(s("n")))
            .with_notes(Some(vec![s("x"), s("")])),
    );
}

#[test]
fn struct_boxed() {
    let four: [String; 2] = [s("a"), s("bc")];
    check_builder!(
        &BoxedFieldsBuilder {
            one: BoxPoint::new(1, 2),
            two: None,
            three: &[7, 8, 9],
            four: None,
            five: BoxColor::Red,
        },
        &BoxedFields::new(
            Box::new(BoxPoint::new(1, 2)),
            None,
            Box::new([7, 8, 9]),
            None,
            BoxColor::Red
        ),
    );
    check_builder!(
        &BoxedFieldsBuilder {
            one: BoxPoint::new(-1, 2),
            two: Some(BoxPoint::new(3, 4)),
            three: &[0, 0, 0],
            four: Some(&["a", "bc"]),
            five: BoxColor::Red,
        },
        &BoxedFields::new(
            Box::new(BoxPoint::new(-1, 2)),
            Some(Box::new(BoxPoint::new(3, 4))),
            Box::new([0, 0, 0]),
            Some(Box::new(four.clone())),
            BoxColor::Red,
        ),
    );

    // a boxed builder is a borrow of a builder
    let third: NodeBuilder<'_> = NodeBuilder {
        value: 3,
        next: None,
    };
    let second: NodeBuilder<'_> = NodeBuilder {
        value: 2,
        next: Some(&third),
    };
    let first: NodeBuilder<'_> = NodeBuilder {
        value: 1,
        next: Some(&second),
    };
    check_builder!(&third, &Node::new(3, None));
    check_builder!(
        &first,
        &Node::new(
            1,
            Some(Box::new(Node::new(2, Some(Box::new(Node::new(3, None))))))
        ),
    );

    let branches: [Fork; 2] = [
        Fork::new(2, None),
        Fork::new(3, Some(Box::new([Fork::new(4, None), Fork::new(5, None)]))),
    ];
    check_builder!(
        &ForkBuilder {
            value: 1,
            branches: None,
        },
        &Fork::new(1, None),
    );
    let inner: [ForkBuilder<'_>; 2] = [
        ForkBuilder {
            value: 4,
            branches: None,
        },
        ForkBuilder {
            value: 5,
            branches: None,
        },
    ];
    let branch_builders: [ForkBuilder<'_>; 2] = [
        ForkBuilder {
            value: 2,
            branches: None,
        },
        ForkBuilder {
            value: 3,
            branches: Some(&inner),
        },
    ];
    check_builder!(
        &ForkBuilder {
            value: 1,
            branches: Some(&branch_builders),
        },
        &Fork::new(1, Some(Box::new(branches.clone()))),
    );

    // a list of builders of a fixed size, which are written back to back
    let points: [BoxedPointBuilder; 3] = [
        BoxedPointBuilder {
            point: BoxPoint::new(1, 2),
        },
        BoxedPointBuilder {
            point: BoxPoint::new(i32::MAX, i32::MIN),
        },
        BoxedPointBuilder {
            point: BoxPoint::new(3, 4),
        },
    ];
    check_builder!(
        &BoxedPointsBuilder {
            points: List::default(),
        },
        &BoxedPoints::new(Vec::default()),
    );
    check_builder!(
        &BoxedPointsBuilder {
            points: List::from(&points),
        },
        &BoxedPoints::new(vec![
            BoxedPoint::new(Box::new(BoxPoint::new(1, 2))),
            BoxedPoint::new(Box::new(BoxPoint::new(i32::MAX, i32::MIN))),
            BoxedPoint::new(Box::new(BoxPoint::new(3, 4))),
        ]),
    );
}

/// Creates the builder of the `tree`, with a list of the builders of its children.
fn tree_builder(tree: &Tree) -> TreeBuilder<'_> {
    TreeBuilder {
        value: tree.value(),
        children: unsafe { List::mapped(tree.children(), tree_builder) },
    }
}

#[test]
fn mapped_lists() {
    // the elements of the program are mapped to their sources when the list is written
    let numbers: [u8; 3] = [1, 2, u8::MAX];
    let keys: Vec<String> = vec![s("a"), s(""), s("long text")];
    let items: Vec<(String, u32)> = vec![(s("k"), 1), (s(""), u32::MAX)];
    check_builder!(
        &message!(CollectionsBuilder {
            one: unsafe { List::mapped(&numbers, |number: &u8| u32::from(*number)) },
            two: unsafe { List::mapped(&keys, String::as_str) },
            three: unsafe {
                List::mapped(&items, |(key, value): &(String, u32)| {
                    message!(EntryBuilder {
                        key: key.as_str(),
                        value: *value,
                    })
                })
            },
        }),
        &Collections::default()
            .with_one(Some(vec![1, 2, 255]))
            .with_two(Some(keys.clone()))
            .with_three(Some(vec![entry("k", 1), entry("", u32::MAX)])),
    );

    // a mapped list without elements is still present
    let none: [u8; 0] = [];
    check_builder!(
        &message!(CollectionsBuilder {
            one: unsafe { List::mapped(&none, |number: &u8| u32::from(*number)) },
            two: unsafe { List::mapped(&none, |_: &u8| "") },
            three: unsafe { List::mapped(&none, |_: &u8| EntryBuilder::default()) },
        }),
        &Collections::default()
            .with_one(Some(Vec::default()))
            .with_two(Some(Vec::default()))
            .with_three(Some(Vec::default())),
    );

    // each kind of element, & a list of lists that maps each element to a list
    let native: ListFields = ListFields::new(
        vec![1, 2, u32::MAX],
        vec![true, false],
        vec![s("a"), s(""), s("long text")],
        vec![Point::new(1, 2), Point::new(3, 4)],
        vec![
            SpecialTypes::new(uuid(), s("x")),
            SpecialTypes::new(Uuid::nil(), String::default()),
        ],
        vec![vec![1, 2], vec![], vec![9; 5]],
        Some(vec![5]),
        vec![Empty::new(), Empty::new()],
    );
    check_builder!(
        &ListFieldsBuilder {
            one: unsafe { List::mapped(native.one(), |number: &u32| *number) },
            two: unsafe { List::mapped(native.two(), |flag: &bool| *flag) },
            three: unsafe { List::mapped(native.three(), String::as_str) },
            four: unsafe { List::mapped(native.four(), |point: &Point| *point) },
            five: unsafe {
                List::mapped(native.five(), |special: &SpecialTypes| {
                    SpecialTypesBuilder {
                        one: special.one(),
                        two: special.two(),
                    }
                })
            },
            six: unsafe {
                List::mapped(native.six(), |bytes: &Vec<u8>| {
                    List::mapped(bytes, |byte: &u8| *byte)
                })
            },
            seven: native
                .seven()
                .map(|seven: &[u16]| unsafe { List::mapped(seven, |number: &u16| *number) }),
            eight: unsafe { List::mapped(native.eight(), |empty: &Empty| *empty) },
        },
        &native,
    );

    // a builder with a list of itself, mapped by a function that calls itself
    let tree: Tree = Tree::new(
        1,
        vec![
            Tree::new(
                2,
                vec![Tree::new(3, Vec::default()), Tree::new(4, Vec::default())],
            ),
            Tree::new(5, Vec::default()),
        ],
    );
    check_builder!(&tree_builder(&tree), &tree);

    // a list of builders of a fixed size, which are written back to back
    let points: [BoxPoint; 2] = [BoxPoint::new(1, 2), BoxPoint::new(i32::MAX, 0)];
    check_builder!(
        &BoxedPointsBuilder {
            points: unsafe {
                List::mapped(&points, |point: &BoxPoint| BoxedPointBuilder {
                    point: *point,
                })
            },
        },
        &BoxedPoints::new(vec![
            BoxedPoint::new(Box::new(BoxPoint::new(1, 2))),
            BoxedPoint::new(Box::new(BoxPoint::new(i32::MAX, 0))),
        ]),
    );

    // a case of a variant
    let sides: [u8; 2] = [3, 4];
    check_builder!(
        &ShapeTwoBuilder::Polygon(unsafe { List::mapped(&sides, |side: &u8| u32::from(*side)) }),
        &ShapeTwo::Polygon(vec![3, 4]),
    );
}

#[test]
fn variants() {
    check_builder!(&ShapeBuilder::Circle(0), &Shape::Circle(0));
    check_builder!(&ShapeBuilder::Circle(u32::MAX), &Shape::Circle(u32::MAX));
    check_builder!(
        &ShapeBuilder::Square(Point::new(1, 2)),
        &Shape::Square(Point::new(1, 2)),
    );
    check_builder!(&ShapeBuilder::Text(""), &Shape::Text(String::default()));
    check_builder!(&ShapeBuilder::Text("hi"), &Shape::Text(s("hi")));
    check_builder!(&ShapeBuilder::Flag(false), &Shape::Flag(false));
    check_builder!(&ShapeBuilder::Flag(true), &Shape::Flag(true));
    check_builder!(
        &ShapeTwoBuilder::Polygon(List::from(&[1, 2, 3])),
        &ShapeTwo::Polygon(vec![1, 2, 3]),
    );
    check_builder!(
        &ShapeTwoBuilder::Polygon(List::default()),
        &ShapeTwo::Polygon(Vec::default()),
    );

    // a case of each kind of type
    check_builder!(
        &GeneralCasesBuilder::Two(uuid()),
        &GeneralCases::Two(uuid()),
    );
    check_builder!(&GeneralCasesBuilder::Four(""), &GeneralCases::Four(s("")));
    check_builder!(
        &IntegerCasesBuilder::Five(u128::MAX),
        &IntegerCases::Five(u128::MAX),
    );
    check_builder!(
        &FloatCasesBuilder::Two(Float64::new(1.5)),
        &FloatCases::Two(Float64::new(1.5)),
    );
    check_builder!(
        &TimeCasesBuilder::Four(Date::new(-1)),
        &TimeCases::Four(Date::new(-1)),
    );
    let map: BTreeMap<String, u8> = BTreeMap::from([(s("a"), 1), (s("b"), 2)]);
    check_builder!(
        &ListCasesBuilder::One(&[1, 2, 3]),
        &ListCases::One([1, 2, 3])
    );
    check_builder!(
        &ListCasesBuilder::Two(List::from(&[4, 5])),
        &ListCases::Two(vec![4, 5]),
    );
    check_builder!(
        &ListCasesBuilder::Three(Map::from(&[("a", 1), ("b", 2)])),
        &ListCases::Three(map.clone())
    );
    check_builder!(
        &NamedCasesBuilder::One(GeneralCasesBuilder::One(true)),
        &NamedCases::One(GeneralCases::One(true)),
    );

    // a boxed case is a borrow of a builder
    let number: ExpressionBuilder<'_> = ExpressionBuilder::Number(-7);
    let negate: ExpressionBuilder<'_> = ExpressionBuilder::Negate(&number);
    let all: [ExpressionBuilder<'_>; 3] = [number, negate, ExpressionBuilder::All(List::default())];
    let pair: [Expression; 2] = [
        Expression::Number(1),
        Expression::Negate(Box::new(Expression::Number(2))),
    ];
    check_builder!(&number, &Expression::Number(-7));
    check_builder!(
        &negate,
        &Expression::Negate(Box::new(Expression::Number(-7)))
    );
    let two: ExpressionBuilder<'_> = ExpressionBuilder::Number(2);
    let pair_builders: [ExpressionBuilder<'_>; 2] = [
        ExpressionBuilder::Number(1),
        ExpressionBuilder::Negate(&two),
    ];
    check_builder!(
        &ExpressionBuilder::Pair(&pair_builders),
        &Expression::Pair(Box::new(pair.clone()))
    );
    check_builder!(
        &ExpressionBuilder::All(List::from(&all)),
        &Expression::All(vec![
            Expression::Number(-7),
            Expression::Negate(Box::new(Expression::Number(-7))),
            Expression::All(Vec::default()),
        ]),
    );
}

#[test]
fn sources_of_values() {
    use proto_packet_test::messages::optional_fields::{
        ListFields as OptionalLists, ListFieldsBuilder as OptionalListsBuilder,
    };

    // an optional value holds the source of its value
    check_builder!(
        &OptionalListsBuilder {
            one: Some(&Some([1, 2, 3])),
            two: Some(&Some(List::from(&[4, 5]))),
            three: Some(&Some(Map::from(&[("a", 1), ("b", 2)]))),
        },
        &OptionalLists::default()
            .with_one(Some(Some([1, 2, 3])))
            .with_two(Some(Some(vec![4, 5])))
            .with_three(Some(Some(BTreeMap::from([(s("a"), 1), (s("b"), 2)])))),
    );
    check_builder!(
        &OptionalListsBuilder {
            one: Some(&None),
            two: Some(&None),
            three: Some(&None),
        },
        &OptionalLists::default()
            .with_one(Some(None))
            .with_two(Some(None))
            .with_three(Some(None)),
    );

    // the keys of a map's slice must each be before the next
    for entries in [[("b", 1), ("a", 2)], [("a", 1), ("a", 2)]] {
        let builder: ListCasesBuilder<'_> = ListCasesBuilder::Three(Map::from(&entries));
        assert_eq!(
            builder.encoded_len(),
            Err(proto_packet::Error::InvalidMap),
            "{entries:?}"
        );
    }

    // a map of the program is mapped to the sources of its entries, which must stay in order
    let names: BTreeMap<String, u8> = BTreeMap::from([(s("a"), 1), (s("b"), 2)]);
    check_builder!(
        &ListCasesBuilder::Three(unsafe {
            Map::mapped(&names, |key, value| (key.as_str(), *value))
        }),
        &ListCases::Three(names.clone()),
    );
    let reversed: ListCasesBuilder<'_> = ListCasesBuilder::Three(unsafe {
        Map::mapped(&names, |key, value| {
            (if key == "a" { "z" } else { "y" }, *value)
        })
    });
    assert_eq!(reversed.encoded_len(), Err(proto_packet::Error::InvalidMap));

    // a struct that is `Copy` is its own builder
    let point: proto_packet_test::structs::nested::PointBuilder = Point::new(1, 2);
    check_builder!(&point, &Point::new(1, 2));
}
