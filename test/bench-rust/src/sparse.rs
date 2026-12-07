//! The time of a message with many fields when it has few of them.

use crate::harness::Harness;
use crate::model::{SEED, mix};
use crate::pp::Encode;
use crate::pp_message::wide::{Wide, WideRef};
use crate::pp_struct::wide::{Wide as StructWide, WideRef as StructWideRef};
use std::hint::black_box;

/// The value of a field that is present is its number times this.
const FACTOR: u32 = 1_000_003;

/// Creates the message with the `present` fields.
fn message(present: &[u32]) -> Wide {
    Wide::default()
        .with_f01(present.contains(&1).then_some(FACTOR))
        .with_f02(present.contains(&2).then_some(2 * FACTOR))
        .with_f03(present.contains(&3).then_some(3 * FACTOR))
        .with_f04(present.contains(&4).then_some(4 * FACTOR))
        .with_f05(present.contains(&5).then_some(5 * FACTOR))
        .with_f06(present.contains(&6).then_some(6 * FACTOR))
        .with_f07(present.contains(&7).then_some(7 * FACTOR))
        .with_f08(present.contains(&8).then_some(8 * FACTOR))
        .with_f09(present.contains(&9).then_some(9 * FACTOR))
        .with_f10(present.contains(&10).then_some(10 * FACTOR))
        .with_f11(present.contains(&11).then_some(11 * FACTOR))
        .with_f12(present.contains(&12).then_some(12 * FACTOR))
        .with_f13(present.contains(&13).then_some(13 * FACTOR))
        .with_f14(present.contains(&14).then_some(14 * FACTOR))
        .with_f15(present.contains(&15).then_some(15 * FACTOR))
        .with_f16(present.contains(&16).then_some(16 * FACTOR))
        .with_f17(present.contains(&17).then_some(17 * FACTOR))
        .with_f18(present.contains(&18).then_some(18 * FACTOR))
        .with_f19(present.contains(&19).then_some(19 * FACTOR))
        .with_f20(present.contains(&20).then_some(20 * FACTOR))
        .with_f21(present.contains(&21).then_some(21 * FACTOR))
        .with_f22(present.contains(&22).then_some(22 * FACTOR))
        .with_f23(present.contains(&23).then_some(23 * FACTOR))
        .with_f24(present.contains(&24).then_some(24 * FACTOR))
        .with_f25(present.contains(&25).then_some(25 * FACTOR))
        .with_f26(present.contains(&26).then_some(26 * FACTOR))
        .with_f27(present.contains(&27).then_some(27 * FACTOR))
        .with_f28(present.contains(&28).then_some(28 * FACTOR))
        .with_f29(present.contains(&29).then_some(29 * FACTOR))
        .with_f30(present.contains(&30).then_some(30 * FACTOR))
        .with_f31(present.contains(&31).then_some(31 * FACTOR))
        .with_f32(present.contains(&32).then_some(32 * FACTOR))
}

/// Creates the struct with the `present` fields.
fn structure(present: &[u32]) -> StructWide {
    StructWide::new(
        present.contains(&1).then_some(FACTOR),
        present.contains(&2).then_some(2 * FACTOR),
        present.contains(&3).then_some(3 * FACTOR),
        present.contains(&4).then_some(4 * FACTOR),
        present.contains(&5).then_some(5 * FACTOR),
        present.contains(&6).then_some(6 * FACTOR),
        present.contains(&7).then_some(7 * FACTOR),
        present.contains(&8).then_some(8 * FACTOR),
        present.contains(&9).then_some(9 * FACTOR),
        present.contains(&10).then_some(10 * FACTOR),
        present.contains(&11).then_some(11 * FACTOR),
        present.contains(&12).then_some(12 * FACTOR),
        present.contains(&13).then_some(13 * FACTOR),
        present.contains(&14).then_some(14 * FACTOR),
        present.contains(&15).then_some(15 * FACTOR),
        present.contains(&16).then_some(16 * FACTOR),
        present.contains(&17).then_some(17 * FACTOR),
        present.contains(&18).then_some(18 * FACTOR),
        present.contains(&19).then_some(19 * FACTOR),
        present.contains(&20).then_some(20 * FACTOR),
        present.contains(&21).then_some(21 * FACTOR),
        present.contains(&22).then_some(22 * FACTOR),
        present.contains(&23).then_some(23 * FACTOR),
        present.contains(&24).then_some(24 * FACTOR),
        present.contains(&25).then_some(25 * FACTOR),
        present.contains(&26).then_some(26 * FACTOR),
        present.contains(&27).then_some(27 * FACTOR),
        present.contains(&28).then_some(28 * FACTOR),
        present.contains(&29).then_some(29 * FACTOR),
        present.contains(&30).then_some(30 * FACTOR),
        present.contains(&31).then_some(31 * FACTOR),
        present.contains(&32).then_some(32 * FACTOR),
    )
}

/// Reads every field of the message, with a getter for each one.
fn sum_message(wide: WideRef<'_>) -> u64 {
    let mut h: u64 = SEED;
    h = mix(h, u64::from(wide.f01().unwrap_or_default()));
    h = mix(h, u64::from(wide.f02().unwrap_or_default()));
    h = mix(h, u64::from(wide.f03().unwrap_or_default()));
    h = mix(h, u64::from(wide.f04().unwrap_or_default()));
    h = mix(h, u64::from(wide.f05().unwrap_or_default()));
    h = mix(h, u64::from(wide.f06().unwrap_or_default()));
    h = mix(h, u64::from(wide.f07().unwrap_or_default()));
    h = mix(h, u64::from(wide.f08().unwrap_or_default()));
    h = mix(h, u64::from(wide.f09().unwrap_or_default()));
    h = mix(h, u64::from(wide.f10().unwrap_or_default()));
    h = mix(h, u64::from(wide.f11().unwrap_or_default()));
    h = mix(h, u64::from(wide.f12().unwrap_or_default()));
    h = mix(h, u64::from(wide.f13().unwrap_or_default()));
    h = mix(h, u64::from(wide.f14().unwrap_or_default()));
    h = mix(h, u64::from(wide.f15().unwrap_or_default()));
    h = mix(h, u64::from(wide.f16().unwrap_or_default()));
    h = mix(h, u64::from(wide.f17().unwrap_or_default()));
    h = mix(h, u64::from(wide.f18().unwrap_or_default()));
    h = mix(h, u64::from(wide.f19().unwrap_or_default()));
    h = mix(h, u64::from(wide.f20().unwrap_or_default()));
    h = mix(h, u64::from(wide.f21().unwrap_or_default()));
    h = mix(h, u64::from(wide.f22().unwrap_or_default()));
    h = mix(h, u64::from(wide.f23().unwrap_or_default()));
    h = mix(h, u64::from(wide.f24().unwrap_or_default()));
    h = mix(h, u64::from(wide.f25().unwrap_or_default()));
    h = mix(h, u64::from(wide.f26().unwrap_or_default()));
    h = mix(h, u64::from(wide.f27().unwrap_or_default()));
    h = mix(h, u64::from(wide.f28().unwrap_or_default()));
    h = mix(h, u64::from(wide.f29().unwrap_or_default()));
    h = mix(h, u64::from(wide.f30().unwrap_or_default()));
    h = mix(h, u64::from(wide.f31().unwrap_or_default()));
    h = mix(h, u64::from(wide.f32().unwrap_or_default()));
    h
}

/// Reads every field of the struct, with a getter for each one.
fn sum_struct(wide: StructWideRef<'_>) -> u64 {
    let mut h: u64 = SEED;
    h = mix(h, u64::from(wide.f01().unwrap_or_default()));
    h = mix(h, u64::from(wide.f02().unwrap_or_default()));
    h = mix(h, u64::from(wide.f03().unwrap_or_default()));
    h = mix(h, u64::from(wide.f04().unwrap_or_default()));
    h = mix(h, u64::from(wide.f05().unwrap_or_default()));
    h = mix(h, u64::from(wide.f06().unwrap_or_default()));
    h = mix(h, u64::from(wide.f07().unwrap_or_default()));
    h = mix(h, u64::from(wide.f08().unwrap_or_default()));
    h = mix(h, u64::from(wide.f09().unwrap_or_default()));
    h = mix(h, u64::from(wide.f10().unwrap_or_default()));
    h = mix(h, u64::from(wide.f11().unwrap_or_default()));
    h = mix(h, u64::from(wide.f12().unwrap_or_default()));
    h = mix(h, u64::from(wide.f13().unwrap_or_default()));
    h = mix(h, u64::from(wide.f14().unwrap_or_default()));
    h = mix(h, u64::from(wide.f15().unwrap_or_default()));
    h = mix(h, u64::from(wide.f16().unwrap_or_default()));
    h = mix(h, u64::from(wide.f17().unwrap_or_default()));
    h = mix(h, u64::from(wide.f18().unwrap_or_default()));
    h = mix(h, u64::from(wide.f19().unwrap_or_default()));
    h = mix(h, u64::from(wide.f20().unwrap_or_default()));
    h = mix(h, u64::from(wide.f21().unwrap_or_default()));
    h = mix(h, u64::from(wide.f22().unwrap_or_default()));
    h = mix(h, u64::from(wide.f23().unwrap_or_default()));
    h = mix(h, u64::from(wide.f24().unwrap_or_default()));
    h = mix(h, u64::from(wide.f25().unwrap_or_default()));
    h = mix(h, u64::from(wide.f26().unwrap_or_default()));
    h = mix(h, u64::from(wide.f27().unwrap_or_default()));
    h = mix(h, u64::from(wide.f28().unwrap_or_default()));
    h = mix(h, u64::from(wide.f29().unwrap_or_default()));
    h = mix(h, u64::from(wide.f30().unwrap_or_default()));
    h = mix(h, u64::from(wide.f31().unwrap_or_default()));
    h = mix(h, u64::from(wide.f32().unwrap_or_default()));
    h
}

/// Reads the field of the message with the `tag`, which is one that a case reads.
fn message_field(wide: WideRef<'_>, tag: u32) -> Option<u32> {
    match tag {
        12 => wide.f12(),
        17 => wide.f17(),
        29 => wide.f29(),
        _ => unreachable!("no case reads the field {tag}"),
    }
}

/// Reads the field of the struct with the `tag`, which is one that a case reads.
fn struct_field(wide: StructWideRef<'_>, tag: u32) -> Option<u32> {
    match tag {
        12 => wide.f12(),
        17 => wide.f17(),
        29 => wide.f29(),
        _ => unreachable!("no case reads the field {tag}"),
    }
}

/// Decodes the message in one pass over the fields it has.
///
/// The generated code decoded a message this way before it read each field by its tag number.
fn decode_one_pass(bytes: &[u8]) -> Wide {
    let mut wide: Wide = Wide::default();
    for field in unsafe { proto_packet::message::MessageRef::new_unchecked(bytes) } {
        match field.tag() {
            1 => wide = wide.with_f01(Some(unsafe { field.decode_unchecked::<u32>() })),
            2 => wide = wide.with_f02(Some(unsafe { field.decode_unchecked::<u32>() })),
            3 => wide = wide.with_f03(Some(unsafe { field.decode_unchecked::<u32>() })),
            4 => wide = wide.with_f04(Some(unsafe { field.decode_unchecked::<u32>() })),
            5 => wide = wide.with_f05(Some(unsafe { field.decode_unchecked::<u32>() })),
            6 => wide = wide.with_f06(Some(unsafe { field.decode_unchecked::<u32>() })),
            7 => wide = wide.with_f07(Some(unsafe { field.decode_unchecked::<u32>() })),
            8 => wide = wide.with_f08(Some(unsafe { field.decode_unchecked::<u32>() })),
            9 => wide = wide.with_f09(Some(unsafe { field.decode_unchecked::<u32>() })),
            10 => wide = wide.with_f10(Some(unsafe { field.decode_unchecked::<u32>() })),
            11 => wide = wide.with_f11(Some(unsafe { field.decode_unchecked::<u32>() })),
            12 => wide = wide.with_f12(Some(unsafe { field.decode_unchecked::<u32>() })),
            13 => wide = wide.with_f13(Some(unsafe { field.decode_unchecked::<u32>() })),
            14 => wide = wide.with_f14(Some(unsafe { field.decode_unchecked::<u32>() })),
            15 => wide = wide.with_f15(Some(unsafe { field.decode_unchecked::<u32>() })),
            16 => wide = wide.with_f16(Some(unsafe { field.decode_unchecked::<u32>() })),
            17 => wide = wide.with_f17(Some(unsafe { field.decode_unchecked::<u32>() })),
            18 => wide = wide.with_f18(Some(unsafe { field.decode_unchecked::<u32>() })),
            19 => wide = wide.with_f19(Some(unsafe { field.decode_unchecked::<u32>() })),
            20 => wide = wide.with_f20(Some(unsafe { field.decode_unchecked::<u32>() })),
            21 => wide = wide.with_f21(Some(unsafe { field.decode_unchecked::<u32>() })),
            22 => wide = wide.with_f22(Some(unsafe { field.decode_unchecked::<u32>() })),
            23 => wide = wide.with_f23(Some(unsafe { field.decode_unchecked::<u32>() })),
            24 => wide = wide.with_f24(Some(unsafe { field.decode_unchecked::<u32>() })),
            25 => wide = wide.with_f25(Some(unsafe { field.decode_unchecked::<u32>() })),
            26 => wide = wide.with_f26(Some(unsafe { field.decode_unchecked::<u32>() })),
            27 => wide = wide.with_f27(Some(unsafe { field.decode_unchecked::<u32>() })),
            28 => wide = wide.with_f28(Some(unsafe { field.decode_unchecked::<u32>() })),
            29 => wide = wide.with_f29(Some(unsafe { field.decode_unchecked::<u32>() })),
            30 => wide = wide.with_f30(Some(unsafe { field.decode_unchecked::<u32>() })),
            31 => wide = wide.with_f31(Some(unsafe { field.decode_unchecked::<u32>() })),
            32 => wide = wide.with_f32(Some(unsafe { field.decode_unchecked::<u32>() })),
            _ => {}
        }
    }
    wide
}

/// Runs the measurements. Returns the report.
pub fn run(harness: &Harness) -> String {
    let cases: Vec<(&str, Vec<u32>)> = vec![
        ("32 of 32", (1..=32).collect()),
        ("16 of 32, every other one", (1..=32).step_by(2).collect()),
        ("8 of 32, every fourth one", (1..=32).step_by(4).collect()),
        ("8 of 32, scattered", vec![2, 3, 7, 11, 12, 20, 27, 31]),
        ("2 of 32", vec![5, 29]),
    ];
    let mut report: String = String::from(
        "# A message with 32 fields\n\n| fields present | form | bytes | encode | validate | read all 32, no check | for each field | read one | decode | decode in one pass |\n|---|---|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    for (name, present) in &cases {
        // a field in the middle of the ones that are present
        let one: u32 = present[present.len() / 2];

        let native: Wide = message(present.as_slice());
        let bytes: Vec<u8> = native.encode_as_vec().unwrap();
        let mut buffer: Vec<u8> = vec![0; bytes.len()];
        let expected: u64 = sum_message(WideRef::new(bytes.as_slice()).unwrap());
        let encode: f64 = harness.measure(|| {
            let len: usize = black_box(&native)
                .encode_to_slice(buffer.as_mut_slice())
                .unwrap();
            black_box(buffer.as_slice());
            len
        });
        let validate: f64 =
            harness.measure(|| WideRef::validate(black_box(bytes.as_slice())).is_ok());
        let read_all: f64 = harness.measure(|| {
            sum_message(unsafe { WideRef::new_unchecked(black_box(bytes.as_slice())) })
        });
        let read_one = |bytes: &[u8]| -> Option<u32> {
            let wide: WideRef<'_> = unsafe { WideRef::new_unchecked(black_box(bytes)) };
            message_field(wide, black_box(one))
        };
        assert_eq!(read_one(bytes.as_slice()), Some(one * FACTOR), "{name}");
        let read_one: f64 = harness.measure(|| read_one(bytes.as_slice()));
        assert_eq!(decode_one_pass(bytes.as_slice()), native, "{name}");
        assert_eq!(
            unsafe { Wide::decode_unchecked(bytes.as_slice()) },
            native,
            "{name}"
        );
        assert_eq!(WideRef::validate(bytes.as_slice()), Ok(()), "{name}");
        let len_only: f64 =
            harness.measure(|| crate::pp::Encode::encoded_len(black_box(&native)).unwrap());
        let write_only: f64 = harness.measure(|| {
            let len: usize =
                unsafe { black_box(&native).encode_to_slice_unchecked(buffer.as_mut_slice()) };
            black_box(buffer.as_slice());
            len
        });
        eprintln!(
            "{name}: encode {encode:.1} ns = length {len_only:.1} ns + write {write_only:.1} ns"
        );
        let decode: f64 =
            harness.measure(|| unsafe { Wide::decode_unchecked(black_box(bytes.as_slice())) });
        let decode_pass: f64 = harness.measure(|| decode_one_pass(black_box(bytes.as_slice())));
        report.push_str(&format!(
            "| {name} | message | {} | {encode:.1} ns | {validate:.1} ns | {read_all:.1} ns | {:.2} ns | {read_one:.1} ns | {decode:.1} ns | {decode_pass:.1} ns |\n",
            bytes.len(),
            read_all / 32.0
        ));

        let native: StructWide = structure(present.as_slice());
        let bytes: Vec<u8> = native.encode_as_vec().unwrap();
        let mut buffer: Vec<u8> = vec![0; bytes.len()];
        assert_eq!(
            sum_struct(StructWideRef::new(bytes.as_slice()).unwrap()),
            expected
        );
        let encode: f64 = harness.measure(|| {
            let len: usize = black_box(&native)
                .encode_to_slice(buffer.as_mut_slice())
                .unwrap();
            black_box(buffer.as_slice());
            len
        });
        let validate: f64 =
            harness.measure(|| StructWideRef::validate(black_box(bytes.as_slice())).is_ok());
        let read_all: f64 = harness.measure(|| {
            sum_struct(unsafe { StructWideRef::new_unchecked(black_box(bytes.as_slice())) })
        });
        let read_one = |bytes: &[u8]| -> Option<u32> {
            let wide: StructWideRef<'_> = unsafe { StructWideRef::new_unchecked(black_box(bytes)) };
            struct_field(wide, black_box(one))
        };
        assert_eq!(read_one(bytes.as_slice()), Some(one * FACTOR), "{name}");
        let read_one: f64 = harness.measure(|| read_one(bytes.as_slice()));
        assert_eq!(StructWideRef::validate(bytes.as_slice()), Ok(()), "{name}");
        report.push_str(&format!(
            "| | struct of optionals | {} | {encode:.1} ns | {validate:.1} ns | {read_all:.1} ns | {:.2} ns | {read_one:.1} ns | | |\n",
            bytes.len(),
            read_all / 32.0
        ));
    }
    report
}
