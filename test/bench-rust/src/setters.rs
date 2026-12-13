//! The time to set fields and collection elements of an encoded value in a buf or view.

use crate::codec_pp::{message, structure};
use crate::harness::Harness;
use crate::model::{self, Model};
use crate::pp_message::order::{LineItem as MessageLineItem, OrderBuf as MessageOrderBuf};
use crate::pp_message::small::SmallBuf as MessageBuf;
use crate::pp_struct::order::{LineItem as StructLineItem, OrderBuf as StructOrderBuf};
use crate::pp_struct::small::{
    Small as StructSmall, SmallBuf as StructBuf, SmallViewMut as StructViewMut,
};
use std::hint::black_box;

/// A name as long as the name of the small record.
const SAME: [&str; 2] = ["Alice Johnson", "Robin Hoodsen"];

/// A short name and a long one.
const OTHER: [&str; 2] = ["Al", "Alexandria Montgomery-Fitzgerald the Third"];

/// Runs the measurements. Returns the report.
pub fn run(harness: &Harness) -> String {
    let small: model::Small = model::Small::create();
    let mut rows: Vec<(&str, f64)> = Vec::default();

    let mut native: StructSmall = structure::to_small_struct(&small);
    let mut buf: StructBuf = StructBuf::try_from(&native).unwrap();
    let mut turn: usize = 0;
    rows.push((
        "struct: set a `u64`",
        harness.measure(|| {
            turn += 1;
            buf.set_id(black_box(turn as u64));
        }),
    ));
    rows.push((
        "struct view_mut (buf): set a `u64`",
        harness.measure(|| {
            turn += 1;
            StructViewMut::from(&mut buf).set_id(black_box(turn as u64));
        }),
    ));
    rows.push((
        "struct view_mut (native): set a `u64`",
        harness.measure(|| {
            turn += 1;
            StructViewMut::from(&mut native).set_id(black_box(turn as u64));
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

    let order: model::Order<20> = model::Order::<20>::create();
    let struct_order_native = structure::to_order_struct(&order);
    let mut struct_order: StructOrderBuf = StructOrderBuf::try_from(&struct_order_native).unwrap();
    let struct_items: [StructLineItem; 2] = [
        struct_order_native.items()[0].clone(),
        struct_order_native.items()[1].clone(),
    ];
    rows.push((
        "struct: set a list element (`set_items_at`)",
        harness.measure(|| {
            turn += 1;
            struct_order
                .set_items_at(10, black_box(&struct_items[turn % 2]))
                .unwrap();
        }),
    ));
    rows.push((
        "struct: update a map entry (`set_attributes_entry`)",
        harness.measure(|| {
            turn += 1;
            struct_order
                .set_attributes_entry(black_box("priority"), black_box(SAME[turn % 2]))
                .unwrap();
        }),
    ));
    rows.push((
        "struct: insert and remove a map entry",
        harness.measure(|| {
            struct_order
                .set_attributes_entry(black_box("extra"), black_box("value"))
                .unwrap();
            let removed: bool = struct_order
                .remove_attributes_entry(black_box("extra"))
                .unwrap();
            black_box(removed);
        }),
    ));
    assert_eq!(
        StructOrderBuf::decode_from_slice(struct_order.as_bytes()),
        Ok(struct_order.clone())
    );

    let message_order_native = message::to_order_message(&order);
    let mut message_order: MessageOrderBuf =
        MessageOrderBuf::try_from(&message_order_native).unwrap();
    let message_items: [MessageLineItem; 2] = [
        message_order_native.items().unwrap()[0].clone(),
        message_order_native.items().unwrap()[1].clone(),
    ];
    rows.push((
        "message: set a list element (`set_items_at`)",
        harness.measure(|| {
            turn += 1;
            message_order
                .set_items_at(10, black_box(&message_items[turn % 2]))
                .unwrap();
        }),
    ));
    rows.push((
        "message: update a map entry (`set_attributes_entry`)",
        harness.measure(|| {
            turn += 1;
            message_order
                .set_attributes_entry(black_box("priority"), black_box(SAME[turn % 2]))
                .unwrap();
        }),
    ));
    rows.push((
        "message: insert and remove a map entry",
        harness.measure(|| {
            message_order
                .set_attributes_entry(black_box("extra"), black_box("value"))
                .unwrap();
            let removed: bool = message_order
                .remove_attributes_entry(black_box("extra"))
                .unwrap();
            black_box(removed);
        }),
    ));
    assert_eq!(
        MessageOrderBuf::decode_from_slice(message_order.as_bytes()),
        Ok(message_order.clone())
    );

    let mut report: String = String::from("# Setters of a buf\n\n| setter | time |\n|---|---:|\n");
    for (name, ns) in rows {
        report.push_str(&format!("| {name} | {ns:.1} ns |\n"));
    }
    report
}
