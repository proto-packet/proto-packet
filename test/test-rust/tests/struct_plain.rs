#[macro_use]
mod support;

use proto_packet::io::ListRef;
use proto_packet::support::write_value_unchecked;
use proto_packet::types::{Float32, Float64};
use proto_packet_test::structs::nested::Point;
use proto_packet_test::structs::plain::{
    Glyph, GlyphBuf, GlyphRef, GlyphView, Letters, LettersBuf, LettersRef, LettersView, Padded,
    PaddedBuf, PaddedRef, PaddedView, PlainLists, PlainListsBuf, PlainListsRef, PlainListsView,
    Triangle, TriangleBuf, TriangleRef, TriangleView, Vector, VectorBuf, VectorRef, VectorView,
    Weighted, WeightedBuf, WeightedRef, WeightedView, Wide, WideBuf, WideRef, WideView,
};
use support::{UUID_BYTES, join, le32, uuid, vector};

/// Creates a `Triangle` whose coordinates count up from the `start`.
fn triangle(start: f32) -> Triangle {
    Triangle::new(
        [
            vector(start, start + 1.0, start + 2.0),
            vector(start + 3.0, start + 4.0, start + 5.0),
            vector(start + 6.0, start + 7.0, start + 8.0),
        ],
        vector(start + 9.0, start + 10.0, start + 11.0),
    )
}

/// The `PlainLists` with elements in every list.
fn filled() -> PlainLists {
    PlainLists::new(
        vec![Point::new(1, 2), Point::new(u32::MAX, 0)],
        vec![vector(1.0, 2.0, 3.0), vector(0.0, f32::NAN, f32::INFINITY)],
        vec![triangle(0.0), triangle(100.0)],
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
    )
}

#[test]
fn forms() {
    let value: Triangle = triangle(1.0);
    check_forms!(&value, Triangle, TriangleRef, TriangleBuf, TriangleView);
    let value: Glyph = Glyph::new('a', Float64::new(1.5), uuid());
    check_forms!(&value, Glyph, GlyphRef, GlyphBuf, GlyphView);
    let value: Vector = vector(1.0, -2.0, f32::NAN);
    check_forms!(&value, Vector, VectorRef, VectorBuf, VectorView);
    let value: Weighted = Weighted::new(u32::MAX, Float32::new(0.5));
    check_forms!(&value, Weighted, WeightedRef, WeightedBuf, WeightedView);
    let value: Letters = Letters::new('a', '\u{10FFFF}');
    check_forms!(&value, Letters, LettersRef, LettersBuf, LettersView);
    let value: Wide = Wide::new(Float64::new(1.5), Float64::new(-2.5));
    check_forms!(&value, Wide, WideRef, WideBuf, WideView);
    let value: Padded = Padded::new(u8::MAX, u32::MAX);
    check_forms!(&value, Padded, PaddedRef, PaddedBuf, PaddedView);

    let empty: PlainLists = PlainLists::new(
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
        Vec::default(),
    );
    for value in [empty, filled()] {
        check_forms!(
            &value,
            PlainLists,
            PlainListsRef,
            PlainListsBuf,
            PlainListsView
        );
    }
}

#[test]
fn bytes() {
    // a struct of numbers is its numbers back to back, so a list of it is too
    assert_eq!(
        encode!(&vector(1.0, 2.0, 3.0)),
        join(&[
            &1.0f32.to_le_bytes(),
            &2.0f32.to_le_bytes(),
            &3.0f32.to_le_bytes()
        ])
    );
    assert_eq!(
        encode!(&Weighted::new(7, Float32::new(0.5))),
        join(&[&le32(7), &0.5f32.to_le_bytes()])
    );
    assert_eq!(encode!(&triangle(0.0)).len(), 48);
}

#[test]
fn together() {
    // a long list is written & decoded to the same bytes & values as its elements are one at a time
    let triangles: Vec<Triangle> = (0..1000)
        .map(|index: u16| triangle(f32::from(index)))
        .collect();
    let mut bytes: Vec<u8> = Vec::default();
    for triangle in &triangles {
        bytes.extend(encode!(&triangle));
    }
    let mut written: Vec<u8> = vec![0xAA; bytes.len()];
    let end: usize =
        unsafe { write_value_unchecked(triangles.as_slice(), written.as_mut_slice(), 0) };
    assert_eq!(end, bytes.len());
    assert_eq!(written, bytes);
    let encoded: ListRef<'_, Triangle> = ListRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.len(), 1000);
    assert_eq!(encoded.decode(), triangles);
    for (index, expected) in triangles.iter().enumerate() {
        assert_eq!(
            encoded.get(index).unwrap().decode(),
            *expected,
            "index: {index}"
        );
    }

    let numbers: Vec<u64> = (0..1000)
        .map(|index: u64| index * 0x0101_0101_0101)
        .collect();
    let bytes: Vec<u8> = numbers
        .iter()
        .flat_map(|number: &u64| number.to_le_bytes())
        .collect();
    assert_eq!(
        ListRef::<u64>::new(bytes.as_slice()).unwrap().decode(),
        numbers
    );
    let mut written: Vec<u8> = vec![0xAA; bytes.len() + 3];
    let end: usize =
        unsafe { write_value_unchecked(numbers.as_slice(), written.as_mut_slice(), 3) };
    assert_eq!(end, bytes.len() + 3);
    assert_eq!(&written[..3], &[0xAA; 3]);
    assert_eq!(&written[3..], bytes.as_slice());

    let value: PlainLists = filled();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: PlainListsRef<'_> = PlainListsRef::new(bytes.as_slice()).unwrap();
    assert_eq!(encoded.one().decode(), value.one());
    assert_eq!(encoded.two().decode(), value.two());
    assert_eq!(encoded.three().decode(), value.three());
    assert_eq!(encoded.four().decode(), value.four());
    assert_eq!(encoded.five().decode(), value.five());
    assert_eq!(encoded.six().decode(), value.six());
    assert_eq!(encoded.seven().decode(), value.seven());
    assert_eq!(encoded.eight().decode(), value.eight());
    assert_eq!(encoded.nine().decode(), value.nine());
}

#[test]
fn validation() {
    let one: [u8; 4] = 1.0f32.to_le_bytes();
    let negative_zero: [u8; 4] = (-0.0f32).to_le_bytes();
    let nan: [u8; 4] = Float32::NAN_BITS.to_le_bytes();
    let other_nan: [u8; 4] = (Float32::NAN_BITS | 1).to_le_bytes();

    // a float of a list of structs of floats is checked wherever it is in the list
    for position in 0..24 {
        let test_cases: &[([u8; 4], bool)] = &[
            (one, true),
            (nan, true),
            (negative_zero, false),
            (other_nan, false),
        ];
        for (float, is_valid) in test_cases {
            let mut floats: Vec<[u8; 4]> = vec![one; 24];
            floats[position] = *float;
            let bytes: Vec<u8> = floats.concat();
            assert_eq!(
                ListRef::<Vector>::new(bytes.as_slice()).is_ok(),
                *is_valid,
                "position: {position}, float: {float:?}"
            );
            assert_eq!(
                ListRef::<Triangle>::new(bytes.as_slice()).is_ok(),
                *is_valid,
                "position: {position}, float: {float:?}"
            );
            assert_eq!(
                ListRef::<Float32>::new(bytes.as_slice()).is_ok(),
                *is_valid,
                "position: {position}, float: {float:?}"
            );
        }
    }

    // only the float of a struct with an integer is checked
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&le32(7), &one, &le32(8), &one]), true),
        (join(&[&negative_zero, &one, &other_nan, &nan]), true),
        (join(&[&le32(7), &one, &le32(8), &negative_zero]), false),
        (join(&[&le32(7), &other_nan, &le32(8), &one]), false),
        (join(&[&le32(7), &one, &le32(8)]), false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<Weighted>::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    // a char of a list of structs of chars is checked
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&le32('a' as u32), &le32(0x10FFFF)]), true),
        (join(&[&le32('a' as u32), &le32(0xD800)]), false),
        (join(&[&le32(0x110000), &le32('a' as u32)]), false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<Letters>::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    // a float of a list of structs of `f64` fields is checked
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (
            join(&[&1.5f64.to_le_bytes(), &Float64::NAN_BITS.to_le_bytes()]),
            true,
        ),
        (
            join(&[&1.5f64.to_le_bytes(), &(-0.0f64).to_le_bytes()]),
            false,
        ),
        (
            join(&[
                &(Float64::NAN_BITS | 1).to_le_bytes(),
                &1.5f64.to_le_bytes(),
            ]),
            false,
        ),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<Wide>::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    // a struct of numbers that are always valid is only checked for its size
    let test_cases: &[(usize, bool)] = &[(0, true), (8, true), (80, true), (7, false), (81, false)];
    for (len, is_valid) in test_cases {
        let bytes: Vec<u8> = vec![0xFF; *len];
        assert_eq!(
            ListRef::<Point>::new(bytes.as_slice()).is_ok(),
            *is_valid,
            "len: {len}"
        );
    }

    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (
            join(&[&1.5f64.to_le_bytes(), &Float64::NAN_BITS.to_le_bytes()]),
            true,
        ),
        (
            join(&[&1.5f64.to_le_bytes(), &(-0.0f64).to_le_bytes()]),
            false,
        ),
        (
            join(&[
                &(Float64::NAN_BITS | 1).to_le_bytes(),
                &1.5f64.to_le_bytes(),
            ]),
            false,
        ),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<Float64>::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (join(&[&le32(0x61), &le32(0x0010_FFFF)]), true),
        (join(&[&le32(0x61), &le32(0xD800)]), false),
        (join(&[&le32(0x0011_0000), &le32(0x61)]), false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<char>::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    let test_cases: &[(&[u8], bool)] = &[
        (&[0, 1, 1, 0], true),
        (&[0, 1, 2, 0], false),
        (&[0x80, 0, 0, 0], false),
        (&[1, 1, 1, 3], false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<bool>::new(bytes).is_ok(),
            *is_valid,
            "bytes: {bytes:?}"
        );
    }

    // each field of a struct of chars, floats & bytes is checked, in each element
    let width: [u8; 8] = 1.5f64.to_le_bytes();
    let glyph = |character: u32, width: [u8; 8]| -> Vec<u8> {
        join(&[&le32(character), &width, &UUID_BYTES])
    };
    let a: Vec<u8> = glyph('a' as u32, width);
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (
            join(&[&a, &glyph(0x10FFFF, Float64::NAN_BITS.to_le_bytes())]),
            true,
        ),
        (join(&[&a, &glyph(0xD800, width)]), false),
        (
            join(&[&glyph('a' as u32, (-0.0f64).to_le_bytes()), &a]),
            false,
        ),
        (
            join(&[
                &a,
                &glyph('a' as u32, (Float64::NAN_BITS | 1).to_le_bytes()),
            ]),
            false,
        ),
        (a[..27].to_vec(), false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<Glyph>::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }

    // a struct with padding in memory has none in its bytes, so any 5 bytes are one
    let test_cases: Vec<(Vec<u8>, bool)> = vec![
        (vec![1, 2, 0, 0, 0], true),
        (vec![0xFF; 10], true),
        (vec![0; 4], false),
        (vec![0; 6], false),
        (vec![0; 9], false),
    ];
    for (bytes, is_valid) in test_cases {
        assert_eq!(
            ListRef::<Padded>::new(bytes.as_slice()).is_ok(),
            is_valid,
            "bytes: {bytes:?}"
        );
    }
}
