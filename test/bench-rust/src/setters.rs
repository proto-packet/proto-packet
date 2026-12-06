//! The time to set one field of an encoded value in a buf.

use crate::codec_pp::{message, structure};
use crate::harness::Harness;
use crate::model::{self, Model};
use crate::pp_message::small::SmallBuf as MessageBuf;
use crate::pp_struct::small::SmallBuf as StructBuf;
use std::hint::black_box;

/// A name as long as the name of the small record.
const SAME: [&str; 2] = ["Alice Johnson", "Robin Hoodsen"];

/// A short name & a long one.
const OTHER: [&str; 2] = ["Al", "Alexandria Montgomery-Fitzgerald the Third"];

/// Runs the measurements. Returns the report.
pub fn run(harness: &Harness) -> String {
    let small: model::Small = model::Small::create();
    let mut rows: Vec<(&str, f64)> = Vec::default();

    let mut buf: StructBuf = StructBuf::try_from(&structure::to_small_struct(&small)).unwrap();
    let mut turn: usize = 0;
    rows.push((
        "struct: set a `u64`",
        harness.measure(|| {
            turn += 1;
            buf.set_id(black_box(turn as u64));
        }),
    ));
    rows.push((
        "struct: set a `string` to one of the same length",
        harness.measure(|| {
            turn += 1;
            buf.set_name(black_box(SAME[turn % 2])).unwrap();
        }),
    ));
    rows.push((
        "struct: set a `string` to a shorter or a longer one",
        harness.measure(|| {
            turn += 1;
            buf.set_name(black_box(OTHER[turn % 2])).unwrap();
        }),
    ));
    assert_eq!(
        StructBuf::decode_from_slice(buf.as_bytes()),
        Ok(buf.clone())
    );
    assert_eq!(
        buf.as_ref().name(),
        OTHER[turn % 2],
        "struct: the last name"
    );

    let mut buf: MessageBuf = MessageBuf::try_from(&message::to_small_message(&small)).unwrap();
    rows.push((
        "message: set a `u64`",
        harness.measure(|| {
            turn += 1;
            buf.set_id(black_box(Some(turn as u64))).unwrap();
        }),
    ));
    rows.push((
        "message: set a `string` to one of the same length",
        harness.measure(|| {
            turn += 1;
            buf.set_name(black_box(Some(SAME[turn % 2]))).unwrap();
        }),
    ));
    rows.push((
        "message: set a `string` to a shorter or a longer one",
        harness.measure(|| {
            turn += 1;
            buf.set_name(black_box(Some(OTHER[turn % 2]))).unwrap();
        }),
    ));
    rows.push((
        "message: remove a field or add it back",
        harness.measure(|| {
            turn += 1;
            buf.set_age(black_box(turn.is_multiple_of(2).then_some(34)))
                .unwrap();
        }),
    ));
    assert_eq!(
        MessageBuf::decode_from_slice(buf.as_bytes()),
        Ok(buf.clone())
    );
    let age: Option<u32> = turn.is_multiple_of(2).then_some(34);
    assert_eq!(buf.as_ref().age(), age, "message: the last age");

    let mut report: String = String::from("# Setters of a buf\n\n| setter | time |\n|---|---:|\n");
    for (name, ns) in rows {
        report.push_str(&format!("| {name} | {ns:.1} ns |\n"));
    }
    report
}
