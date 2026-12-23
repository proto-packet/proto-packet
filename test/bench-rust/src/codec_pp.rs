//! ProtoPacket, in both of its flavours.
//!
//! The `message` flavour declares every record as a message, which can change over time. It is
//! the fair comparison to a Protocol Buffers message, a FlatBuffers table and a Cap'n Proto struct.
//!
//! The `struct` flavour declares every record as a struct, which can never change. It is the fair
//! comparison to a FlatBuffers struct, rkyv and bincode.

use crate::harness::Codec;
use crate::model;
use crate::model::{SEED, mix, mix_option, mix_str, mix_vec3};
use crate::pp::Encode;
use proto_packet::types::{Float32, Millitime};
use std::hint::black_box;

/// Makes the `value` look used, and drops it.
fn used<T>(value: T) -> u64 {
    black_box(&value);
    1
}

/// Defines the codec of a dataset in a flavour of ProtoPacket.
///
/// # Note
/// - The output buffer is reused: `encode_to_slice` writes into a buffer of the right length.
///   (`append_to_vec` would fill the buffer with zeros first)
macro_rules! pp_codec {
    ($name:ident, $format:literal, $model:ty, $native:ty, $reference:ident, $to_native:path, $sum:path, $read_one:path) => {
        pub struct $name {
            native: $native,
            bytes: Vec<u8>,
            buffer: Vec<u8>,
            key: String,
        }

        impl Codec<$model> for $name {
            const FORMAT: &'static str = $format;

            fn new(model: &$model) -> Self {
                let native: $native = $to_native(model);
                let bytes: Vec<u8> = native.encode_as_vec().unwrap();
                let buffer: Vec<u8> = vec![0; bytes.len()];
                Self {
                    native,
                    bytes,
                    buffer,
                    key: model::ORDER_READ_KEY.to_string(),
                }
            }

            fn bytes(&self) -> &[u8] {
                self.bytes.as_slice()
            }

            fn encode(&mut self) -> usize {
                let len: usize = black_box(&self.native)
                    .encode_to_slice(self.buffer.as_mut_slice())
                    .unwrap();
                black_box(self.buffer.as_slice());
                len
            }

            fn encoded(&self) -> &[u8] {
                self.buffer.as_slice()
            }

            fn decode_bytes(&self, bytes: &[u8]) -> Option<u64> {
                Some(used(
                    <$native>::decode_from_slice(black_box(bytes)).unwrap(),
                ))
            }

            fn decode_trusted(&self) -> Option<u64> {
                Some(used(unsafe {
                    <$native>::decode_unchecked(black_box(self.bytes.as_slice()))
                }))
            }

            fn check_decode(&self, _model: &$model) {
                assert_eq!(self.buffer, self.bytes, "{}: encode", $format);
                let decoded: $native = <$native>::decode_from_slice(self.bytes.as_slice()).unwrap();
                assert_eq!(decoded, self.native, "{}: decode", $format);
                let trusted: $native =
                    unsafe { <$native>::decode_unchecked(self.bytes.as_slice()) };
                assert_eq!(trusted, self.native, "{}: decode trusted", $format);
            }

            fn validate(&self) -> Option<u64> {
                Some(u64::from(
                    $reference::validate(black_box(self.bytes.as_slice())).is_ok(),
                ))
            }

            fn read_all(&self) -> Option<u64> {
                Some($sum(
                    $reference::new(black_box(self.bytes.as_slice())).unwrap(),
                ))
            }

            fn read_all_trusted(&self) -> Option<u64> {
                Some($sum(unsafe {
                    $reference::new_unchecked(black_box(self.bytes.as_slice()))
                }))
            }

            fn read_one(&self) -> Option<u64> {
                Some($read_one(
                    unsafe { $reference::new_unchecked(black_box(self.bytes.as_slice())) },
                    black_box(&self.key),
                ))
            }
        }
    };
}

/// The `message` flavour.
pub mod message {
    use super::*;
    use crate::pp_message::log::{Log, LogEntry, LogEntryRef, LogRef};
    use crate::pp_message::mesh::{Mesh, MeshRef, Triangle, TriangleRef, Vec3, Vec3Ref};
    use crate::pp_message::order::{
        Address, Card, Customer, LineItem, Order, OrderRef, Payment, Status,
    };
    use crate::pp_message::small::{Role, Small, SmallRef};
    use crate::pp_message::wide::{HighTags, HighTagsRef, Wide, WideRef};

    pub(crate) fn to_small_message(model: &model::Small) -> Small {
        to_small(model)
    }

    pub(super) fn sum_small_message(small: SmallRef<'_>) -> u64 {
        sum_small(small)
    }

    pub(crate) fn to_log_message<const N: usize>(model: &model::Log<N>) -> Log {
        to_log(model)
    }

    pub(crate) fn to_order_message<const N: usize>(model: &model::Order<N>) -> Order {
        to_order(model)
    }

    pub(super) fn sum_log_message(log: LogRef<'_>) -> u64 {
        sum_log(log)
    }

    fn to_small(model: &model::Small) -> Small {
        Small::default()
            .with_id(Some(model.id))
            .with_user_id(Some(model.user_id))
            .with_created(Some(Millitime::new(model.created)))
            .with_name(Some(model.name.clone()))
            .with_email(Some(model.email.clone()))
            .with_role(Some(match model.role {
                model::Role::Guest => Role::Guest,
                model::Role::Member => Role::Member,
                model::Role::Admin => Role::Admin,
            }))
            .with_active(Some(model.active))
            .with_age(model.age)
    }

    fn sum_small(small: SmallRef<'_>) -> u64 {
        let mut h: u64 = SEED;
        h = mix(h, small.id().unwrap_or_default());
        h = mix(h, u64::from(small.user_id().unwrap_or_default()));
        h = mix(h, small.created().map_or(0, Millitime::value) as u64);
        h = mix_str(h, small.name().unwrap_or_default());
        h = mix_str(h, small.email().unwrap_or_default());
        h = mix(
            h,
            small
                .role()
                .map_or(0, |role| u64::from(role.tag_number().get())),
        );
        h = mix(h, u64::from(small.active().unwrap_or_default()));
        mix_option(h, small.age().map(u64::from))
    }

    fn one_small(small: SmallRef<'_>, _key: &String) -> u64 {
        small.email().map_or(0, str::len) as u64
    }

    fn to_log<const N: usize>(model: &model::Log<N>) -> Log {
        Log::default().with_entries(Some(
            model
                .entries
                .iter()
                .map(|entry| {
                    LogEntry::default()
                        .with_timestamp(Some(Millitime::new(entry.timestamp)))
                        .with_address(Some(entry.address.clone()))
                        .with_method(Some(entry.method.clone()))
                        .with_path(Some(entry.path.clone()))
                        .with_status(Some(entry.status))
                        .with_size(Some(entry.size))
                        .with_user_agent(Some(entry.user_agent.clone()))
                })
                .collect(),
        ))
    }

    fn sum_log(log: LogRef<'_>) -> u64 {
        let Some(entries) = log.entries() else {
            return mix(SEED, 0);
        };
        let mut h: u64 = mix(SEED, entries.len() as u64);
        for entry in entries.iter() {
            let entry: LogEntryRef<'_> = entry;
            h = mix(h, entry.timestamp().map_or(0, Millitime::value) as u64);
            h = mix_str(h, entry.address().unwrap_or_default());
            h = mix_str(h, entry.method().unwrap_or_default());
            h = mix_str(h, entry.path().unwrap_or_default());
            h = mix(h, u64::from(entry.status().unwrap_or_default()));
            h = mix(h, u64::from(entry.size().unwrap_or_default()));
            h = mix_str(h, entry.user_agent().unwrap_or_default());
        }
        h
    }

    fn one_log(log: LogRef<'_>, _key: &String) -> u64 {
        let entry: LogEntryRef<'_> = log
            .entries()
            .and_then(|entries| entries.get(model::read_index(entries.len())))
            .unwrap();
        mix(
            u64::from(entry.status().unwrap_or_default()),
            entry.path().map_or(0, str::len) as u64,
        )
    }

    fn to_vec3(model: &model::Vec3) -> Vec3 {
        Vec3::new(
            Float32::new(model.x),
            Float32::new(model.y),
            Float32::new(model.z),
        )
    }

    fn to_mesh<const N: usize>(model: &model::Mesh<N>) -> Mesh {
        Mesh::default().with_triangles(Some(
            model
                .triangles
                .iter()
                .map(|triangle| {
                    Triangle::new(
                        to_vec3(&triangle.v0),
                        to_vec3(&triangle.v1),
                        to_vec3(&triangle.v2),
                        to_vec3(&triangle.normal),
                    )
                })
                .collect(),
        ))
    }

    #[inline(always)]
    fn sum_vec3(h: u64, point: Vec3Ref<'_>) -> u64 {
        mix_vec3(h, point.x().value(), point.y().value(), point.z().value())
    }

    fn sum_mesh(mesh: MeshRef<'_>) -> u64 {
        let Some(triangles) = mesh.triangles() else {
            return mix(SEED, 0);
        };
        let mut h: u64 = mix(SEED, triangles.len() as u64);
        for triangle in triangles.iter() {
            let triangle: TriangleRef<'_> = triangle;
            h = sum_vec3(h, triangle.v0());
            h = sum_vec3(h, triangle.v1());
            h = sum_vec3(h, triangle.v2());
            h = sum_vec3(h, triangle.normal());
        }
        h
    }

    fn one_mesh(mesh: MeshRef<'_>, _key: &String) -> u64 {
        let triangle: TriangleRef<'_> = mesh
            .triangles()
            .and_then(|triangles| triangles.get(model::read_index(triangles.len())))
            .unwrap();
        u64::from(triangle.normal().z().to_bits())
    }

    fn to_order<const N: usize>(model: &model::Order<N>) -> Order {
        let address: Address = Address::default()
            .with_street(Some(model.customer.address.street.clone()))
            .with_city(Some(model.customer.address.city.clone()))
            .with_zip(Some(model.customer.address.zip.clone()))
            .with_country(Some(model.customer.address.country.clone()));
        let customer: Customer = Customer::default()
            .with_id(Some(model.customer.id))
            .with_name(Some(model.customer.name.clone()))
            .with_email(Some(model.customer.email.clone()))
            .with_address(Some(address));
        let items: Vec<LineItem> = model
            .items
            .iter()
            .map(|item| {
                LineItem::default()
                    .with_sku(Some(item.sku.clone()))
                    .with_description(Some(item.description.clone()))
                    .with_quantity(Some(item.quantity))
                    .with_unit_price(Some(item.unit_price))
                    .with_discount(item.discount)
            })
            .collect();
        let payment: Payment = match &model.payment {
            model::Payment::Card { network, last4 } => Payment::Card(
                Card::default()
                    .with_network(Some(network.clone()))
                    .with_last4(Some(*last4)),
            ),
            model::Payment::Bank(iban) => Payment::Bank(iban.clone()),
            model::Payment::Cash(amount) => Payment::Cash(*amount),
        };
        Order::default()
            .with_id(Some(model.id))
            .with_customer(Some(customer))
            .with_items(Some(items))
            .with_attributes(Some(model.attributes.clone()))
            .with_status(Some(match model.status {
                model::Status::Pending => Status::Pending,
                model::Status::Paid => Status::Paid,
                model::Status::Shipped => Status::Shipped,
                model::Status::Cancelled => Status::Cancelled,
            }))
            .with_payment(Some(payment))
            .with_created(Some(Millitime::new(model.created)))
            .with_notes(model.notes.clone())
    }

    fn sum_order(order: OrderRef<'_>) -> u64 {
        let mut h: u64 = mix(SEED, order.id().unwrap_or_default());
        if let Some(customer) = order.customer() {
            h = mix(h, customer.id().unwrap_or_default());
            h = mix_str(h, customer.name().unwrap_or_default());
            h = mix_str(h, customer.email().unwrap_or_default());
            if let Some(address) = customer.address() {
                h = mix_str(h, address.street().unwrap_or_default());
                h = mix_str(h, address.city().unwrap_or_default());
                h = mix_str(h, address.zip().unwrap_or_default());
                h = mix_str(h, address.country().unwrap_or_default());
            }
        }
        if let Some(items) = order.items() {
            h = mix(h, items.len() as u64);
            for item in items.iter() {
                h = mix_str(h, item.sku().unwrap_or_default());
                h = mix_str(h, item.description().unwrap_or_default());
                h = mix(h, u64::from(item.quantity().unwrap_or_default()));
                h = mix(h, item.unit_price().unwrap_or_default() as u64);
                h = mix_option(h, item.discount().map(u64::from));
            }
        }
        if let Some(attributes) = order.attributes() {
            h = mix(h, attributes.len() as u64);
            for (key, value) in attributes.iter() {
                h = mix_str(h, key);
                h = mix_str(h, value);
            }
        }
        h = mix(
            h,
            order
                .status()
                .map_or(0, |status| u64::from(status.tag_number().get())),
        );
        if let Some(payment) = order.payment() {
            if let Some(card) = payment.as_card() {
                h = mix(h, 1);
                h = mix_str(h, card.network().unwrap_or_default());
                h = mix(h, u64::from(card.last4().unwrap_or_default()));
            } else if let Some(iban) = payment.as_bank() {
                h = mix(h, 2);
                h = mix_str(h, iban);
            } else if let Some(amount) = payment.as_cash() {
                h = mix(h, 3);
                h = mix(h, amount as u64);
            }
        }
        h = mix(h, order.created().map_or(0, Millitime::value) as u64);
        match order.notes() {
            Some(notes) => mix_str(mix(h, 1), notes),
            None => mix(h, 0),
        }
    }

    fn one_order(order: OrderRef<'_>, key: &String) -> u64 {
        let quantity: u32 = order
            .items()
            .and_then(|items| items.get(model::read_index(items.len())))
            .and_then(|item| item.quantity())
            .unwrap();
        let priority: &str = order
            .attributes()
            .and_then(|attributes| attributes.get(key))
            .unwrap();
        mix(u64::from(quantity), priority.len() as u64)
    }

    pp_codec!(
        SmallCodec,
        "proto-packet (message)",
        model::Small,
        Small,
        SmallRef,
        to_small,
        sum_small,
        one_small
    );
    pp_codec!(
        Log1Codec,
        "proto-packet (message)",
        model::Log<1>,
        Log,
        LogRef,
        to_log,
        sum_log,
        one_log
    );
    pp_codec!(
        Log100Codec,
        "proto-packet (message)",
        model::Log<100>,
        Log,
        LogRef,
        to_log,
        sum_log,
        one_log
    );
    pp_codec!(
        Log10kCodec,
        "proto-packet (message)",
        model::Log<10_000>,
        Log,
        LogRef,
        to_log,
        sum_log,
        one_log
    );
    pp_codec!(
        Mesh100Codec,
        "proto-packet (message)",
        model::Mesh<100>,
        Mesh,
        MeshRef,
        to_mesh,
        sum_mesh,
        one_mesh
    );
    pp_codec!(
        Mesh10kCodec,
        "proto-packet (message)",
        model::Mesh<10_000>,
        Mesh,
        MeshRef,
        to_mesh,
        sum_mesh,
        one_mesh
    );
    pp_codec!(
        Mesh100kCodec,
        "proto-packet (message)",
        model::Mesh<100_000>,
        Mesh,
        MeshRef,
        to_mesh,
        sum_mesh,
        one_mesh
    );
    pp_codec!(
        Order1Codec,
        "proto-packet (message)",
        model::Order<1>,
        Order,
        OrderRef,
        to_order,
        sum_order,
        one_order
    );
    pp_codec!(
        Order20Codec,
        "proto-packet (message)",
        model::Order<20>,
        Order,
        OrderRef,
        to_order,
        sum_order,
        one_order
    );
    pp_codec!(
        Order1kCodec,
        "proto-packet (message)",
        model::Order<1_000>,
        Order,
        OrderRef,
        to_order,
        sum_order,
        one_order
    );

    fn to_wide<const P: usize>(model: &model::Wide<P>) -> Wide {
        Wide::default()
            .with_f01(model.fields[0])
            .with_f02(model.fields[1])
            .with_f03(model.fields[2])
            .with_f04(model.fields[3])
            .with_f05(model.fields[4])
            .with_f06(model.fields[5])
            .with_f07(model.fields[6])
            .with_f08(model.fields[7])
            .with_f09(model.fields[8])
            .with_f10(model.fields[9])
            .with_f11(model.fields[10])
            .with_f12(model.fields[11])
            .with_f13(model.fields[12])
            .with_f14(model.fields[13])
            .with_f15(model.fields[14])
            .with_f16(model.fields[15])
            .with_f17(model.fields[16])
            .with_f18(model.fields[17])
            .with_f19(model.fields[18])
            .with_f20(model.fields[19])
            .with_f21(model.fields[20])
            .with_f22(model.fields[21])
            .with_f23(model.fields[22])
            .with_f24(model.fields[23])
            .with_f25(model.fields[24])
            .with_f26(model.fields[25])
            .with_f27(model.fields[26])
            .with_f28(model.fields[27])
            .with_f29(model.fields[28])
            .with_f30(model.fields[29])
            .with_f31(model.fields[30])
            .with_f32(model.fields[31])
    }

    fn sum_wide(wide: WideRef<'_>) -> u64 {
        let mut h: u64 = SEED;
        h = mix_option(h, wide.f01().map(u64::from));
        h = mix_option(h, wide.f02().map(u64::from));
        h = mix_option(h, wide.f03().map(u64::from));
        h = mix_option(h, wide.f04().map(u64::from));
        h = mix_option(h, wide.f05().map(u64::from));
        h = mix_option(h, wide.f06().map(u64::from));
        h = mix_option(h, wide.f07().map(u64::from));
        h = mix_option(h, wide.f08().map(u64::from));
        h = mix_option(h, wide.f09().map(u64::from));
        h = mix_option(h, wide.f10().map(u64::from));
        h = mix_option(h, wide.f11().map(u64::from));
        h = mix_option(h, wide.f12().map(u64::from));
        h = mix_option(h, wide.f13().map(u64::from));
        h = mix_option(h, wide.f14().map(u64::from));
        h = mix_option(h, wide.f15().map(u64::from));
        h = mix_option(h, wide.f16().map(u64::from));
        h = mix_option(h, wide.f17().map(u64::from));
        h = mix_option(h, wide.f18().map(u64::from));
        h = mix_option(h, wide.f19().map(u64::from));
        h = mix_option(h, wide.f20().map(u64::from));
        h = mix_option(h, wide.f21().map(u64::from));
        h = mix_option(h, wide.f22().map(u64::from));
        h = mix_option(h, wide.f23().map(u64::from));
        h = mix_option(h, wide.f24().map(u64::from));
        h = mix_option(h, wide.f25().map(u64::from));
        h = mix_option(h, wide.f26().map(u64::from));
        h = mix_option(h, wide.f27().map(u64::from));
        h = mix_option(h, wide.f28().map(u64::from));
        h = mix_option(h, wide.f29().map(u64::from));
        h = mix_option(h, wide.f30().map(u64::from));
        h = mix_option(h, wide.f31().map(u64::from));
        h = mix_option(h, wide.f32().map(u64::from));
        h
    }

    fn one_wide(wide: WideRef<'_>, _key: &String) -> u64 {
        u64::from(wide.f20().unwrap_or_default())
    }

    pp_codec!(
        Wide2Codec,
        "proto-packet (message)",
        model::Wide<2>,
        Wide,
        WideRef,
        to_wide,
        sum_wide,
        one_wide
    );
    pp_codec!(
        Wide8Codec,
        "proto-packet (message)",
        model::Wide<8>,
        Wide,
        WideRef,
        to_wide,
        sum_wide,
        one_wide
    );
    pp_codec!(
        Wide32Codec,
        "proto-packet (message)",
        model::Wide<32>,
        Wide,
        WideRef,
        to_wide,
        sum_wide,
        one_wide
    );

    fn to_high_tags<const P: usize>(model: &model::HighTags<P>) -> HighTags {
        HighTags::default()
            .with_f01(model.fields[0])
            .with_f02(model.fields[1])
            .with_f03(model.fields[2])
            .with_f04(model.fields[3])
            .with_f05(model.fields[4])
            .with_f06(model.fields[5])
            .with_f07(model.fields[6])
            .with_f08(model.fields[7])
            .with_f09(model.fields[8])
            .with_f10(model.fields[9])
            .with_f11(model.fields[10])
            .with_f12(model.fields[11])
            .with_f13(model.fields[12])
            .with_f14(model.fields[13])
            .with_f15(model.fields[14])
            .with_f16(model.fields[15])
            .with_f17(model.fields[16])
            .with_f18(model.fields[17])
            .with_f19(model.fields[18])
            .with_f20(model.fields[19])
            .with_f21(model.fields[20])
            .with_f22(model.fields[21])
            .with_f23(model.fields[22])
            .with_f24(model.fields[23])
            .with_f25(model.fields[24])
            .with_f26(model.fields[25])
            .with_f27(model.fields[26])
            .with_f28(model.fields[27])
            .with_f29(model.fields[28])
            .with_f30(model.fields[29])
            .with_f31(model.fields[30])
            .with_f32(model.fields[31])
    }

    fn sum_high_tags(wide: HighTagsRef<'_>) -> u64 {
        let mut h: u64 = SEED;
        h = mix_option(h, wide.f01().map(u64::from));
        h = mix_option(h, wide.f02().map(u64::from));
        h = mix_option(h, wide.f03().map(u64::from));
        h = mix_option(h, wide.f04().map(u64::from));
        h = mix_option(h, wide.f05().map(u64::from));
        h = mix_option(h, wide.f06().map(u64::from));
        h = mix_option(h, wide.f07().map(u64::from));
        h = mix_option(h, wide.f08().map(u64::from));
        h = mix_option(h, wide.f09().map(u64::from));
        h = mix_option(h, wide.f10().map(u64::from));
        h = mix_option(h, wide.f11().map(u64::from));
        h = mix_option(h, wide.f12().map(u64::from));
        h = mix_option(h, wide.f13().map(u64::from));
        h = mix_option(h, wide.f14().map(u64::from));
        h = mix_option(h, wide.f15().map(u64::from));
        h = mix_option(h, wide.f16().map(u64::from));
        h = mix_option(h, wide.f17().map(u64::from));
        h = mix_option(h, wide.f18().map(u64::from));
        h = mix_option(h, wide.f19().map(u64::from));
        h = mix_option(h, wide.f20().map(u64::from));
        h = mix_option(h, wide.f21().map(u64::from));
        h = mix_option(h, wide.f22().map(u64::from));
        h = mix_option(h, wide.f23().map(u64::from));
        h = mix_option(h, wide.f24().map(u64::from));
        h = mix_option(h, wide.f25().map(u64::from));
        h = mix_option(h, wide.f26().map(u64::from));
        h = mix_option(h, wide.f27().map(u64::from));
        h = mix_option(h, wide.f28().map(u64::from));
        h = mix_option(h, wide.f29().map(u64::from));
        h = mix_option(h, wide.f30().map(u64::from));
        h = mix_option(h, wide.f31().map(u64::from));
        h = mix_option(h, wide.f32().map(u64::from));
        h
    }

    fn one_high_tags(wide: HighTagsRef<'_>, _key: &String) -> u64 {
        u64::from(wide.f20().unwrap_or_default())
    }

    pp_codec!(
        HighTags2Codec,
        "proto-packet (message)",
        model::HighTags<2>,
        HighTags,
        HighTagsRef,
        to_high_tags,
        sum_high_tags,
        one_high_tags
    );
    pp_codec!(
        HighTags8Codec,
        "proto-packet (message)",
        model::HighTags<8>,
        HighTags,
        HighTagsRef,
        to_high_tags,
        sum_high_tags,
        one_high_tags
    );
    pp_codec!(
        HighTags32Codec,
        "proto-packet (message)",
        model::HighTags<32>,
        HighTags,
        HighTagsRef,
        to_high_tags,
        sum_high_tags,
        one_high_tags
    );
}

/// The `struct` flavour.
pub mod structure {
    use super::*;
    use crate::pp_struct::log::{Log, LogEntry, LogEntryRef, LogRef};
    use crate::pp_struct::mesh::{Mesh, MeshRef, Triangle, TriangleRef, Vec3, Vec3Ref};
    use crate::pp_struct::order::{
        Address, Card, Customer, LineItem, Order, OrderRef, Payment, PaymentRef, Status,
    };
    use crate::pp_struct::small::{Role, Small, SmallRef};
    use crate::pp_struct::wide::{Wide, WideRef};

    pub(crate) fn to_small_struct(model: &model::Small) -> Small {
        to_small(model)
    }

    pub(crate) fn to_log_struct<const N: usize>(model: &model::Log<N>) -> Log {
        to_log(model)
    }

    pub(crate) fn to_order_struct<const N: usize>(model: &model::Order<N>) -> Order {
        to_order(model)
    }

    pub(crate) fn to_mesh_struct<const N: usize>(model: &model::Mesh<N>) -> Mesh {
        to_mesh(model)
    }

    fn to_small(model: &model::Small) -> Small {
        Small::new(
            model.id,
            model.user_id,
            Millitime::new(model.created),
            model.name.clone(),
            model.email.clone(),
            match model.role {
                model::Role::Guest => Role::Guest,
                model::Role::Member => Role::Member,
                model::Role::Admin => Role::Admin,
            },
            model.active,
            model.age,
        )
    }

    fn sum_small(small: SmallRef<'_>) -> u64 {
        let mut h: u64 = SEED;
        h = mix(h, small.id());
        h = mix(h, u64::from(small.user_id()));
        h = mix(h, small.created().value() as u64);
        h = mix_str(h, small.name());
        h = mix_str(h, small.email());
        h = mix(h, u64::from(small.role().tag_number().get()));
        h = mix(h, u64::from(small.active()));
        mix_option(h, small.age().map(u64::from))
    }

    fn one_small(small: SmallRef<'_>, _key: &String) -> u64 {
        small.email().len() as u64
    }

    fn to_log<const N: usize>(model: &model::Log<N>) -> Log {
        Log::new(
            model
                .entries
                .iter()
                .map(|entry| {
                    LogEntry::new(
                        Millitime::new(entry.timestamp),
                        entry.address.clone(),
                        entry.method.clone(),
                        entry.path.clone(),
                        entry.status,
                        entry.size,
                        entry.user_agent.clone(),
                    )
                })
                .collect(),
        )
    }

    fn sum_log(log: LogRef<'_>) -> u64 {
        let entries = log.entries();
        let mut h: u64 = mix(SEED, entries.len() as u64);
        for entry in entries.iter() {
            let entry: LogEntryRef<'_> = entry;
            h = mix(h, entry.timestamp().value() as u64);
            h = mix_str(h, entry.address());
            h = mix_str(h, entry.method());
            h = mix_str(h, entry.path());
            h = mix(h, u64::from(entry.status()));
            h = mix(h, u64::from(entry.size()));
            h = mix_str(h, entry.user_agent());
        }
        h
    }

    fn one_log(log: LogRef<'_>, _key: &String) -> u64 {
        let entries = log.entries();
        let entry: LogEntryRef<'_> = entries.get(model::read_index(entries.len())).unwrap();
        mix(u64::from(entry.status()), entry.path().len() as u64)
    }

    fn to_vec3(model: &model::Vec3) -> Vec3 {
        Vec3::new(
            Float32::new(model.x),
            Float32::new(model.y),
            Float32::new(model.z),
        )
    }

    fn to_mesh<const N: usize>(model: &model::Mesh<N>) -> Mesh {
        Mesh::new(
            model
                .triangles
                .iter()
                .map(|triangle| {
                    Triangle::new(
                        to_vec3(&triangle.v0),
                        to_vec3(&triangle.v1),
                        to_vec3(&triangle.v2),
                        to_vec3(&triangle.normal),
                    )
                })
                .collect(),
        )
    }

    #[inline(always)]
    fn sum_vec3(h: u64, point: Vec3Ref<'_>) -> u64 {
        mix_vec3(h, point.x().value(), point.y().value(), point.z().value())
    }

    fn sum_mesh(mesh: MeshRef<'_>) -> u64 {
        let triangles = mesh.triangles();
        let mut h: u64 = mix(SEED, triangles.len() as u64);
        for triangle in triangles.iter() {
            let triangle: TriangleRef<'_> = triangle;
            h = sum_vec3(h, triangle.v0());
            h = sum_vec3(h, triangle.v1());
            h = sum_vec3(h, triangle.v2());
            h = sum_vec3(h, triangle.normal());
        }
        h
    }

    fn one_mesh(mesh: MeshRef<'_>, _key: &String) -> u64 {
        let triangles = mesh.triangles();
        let triangle: TriangleRef<'_> = triangles.get(model::read_index(triangles.len())).unwrap();
        u64::from(triangle.normal().z().to_bits())
    }

    fn to_order<const N: usize>(model: &model::Order<N>) -> Order {
        let customer: Customer = Customer::new(
            model.customer.id,
            model.customer.name.clone(),
            model.customer.email.clone(),
            Address::new(
                model.customer.address.street.clone(),
                model.customer.address.city.clone(),
                model.customer.address.zip.clone(),
                model.customer.address.country.clone(),
            ),
        );
        let items: Vec<LineItem> = model
            .items
            .iter()
            .map(|item| {
                LineItem::new(
                    item.sku.clone(),
                    item.description.clone(),
                    item.quantity,
                    item.unit_price,
                    item.discount,
                )
            })
            .collect();
        let payment: Payment = match &model.payment {
            model::Payment::Card { network, last4 } => {
                Payment::Card(Card::new(network.clone(), *last4))
            }
            model::Payment::Bank(iban) => Payment::Bank(iban.clone()),
            model::Payment::Cash(amount) => Payment::Cash(*amount),
        };
        Order::new(
            model.id,
            customer,
            items,
            model.attributes.clone(),
            match model.status {
                model::Status::Pending => Status::Pending,
                model::Status::Paid => Status::Paid,
                model::Status::Shipped => Status::Shipped,
                model::Status::Cancelled => Status::Cancelled,
            },
            payment,
            Millitime::new(model.created),
            model.notes.clone(),
        )
    }

    fn sum_order(order: OrderRef<'_>) -> u64 {
        let mut h: u64 = mix(SEED, order.id());
        let customer = order.customer();
        h = mix(h, customer.id());
        h = mix_str(h, customer.name());
        h = mix_str(h, customer.email());
        let address = customer.address();
        h = mix_str(h, address.street());
        h = mix_str(h, address.city());
        h = mix_str(h, address.zip());
        h = mix_str(h, address.country());
        let items = order.items();
        h = mix(h, items.len() as u64);
        for item in items.iter() {
            h = mix_str(h, item.sku());
            h = mix_str(h, item.description());
            h = mix(h, u64::from(item.quantity()));
            h = mix(h, item.unit_price() as u64);
            h = mix_option(h, item.discount().map(u64::from));
        }
        let attributes = order.attributes();
        h = mix(h, attributes.len() as u64);
        for (key, value) in attributes.iter() {
            h = mix_str(h, key);
            h = mix_str(h, value);
        }
        h = mix(h, u64::from(order.status().tag_number().get()));
        let payment: PaymentRef<'_> = order.payment();
        if let Some(card) = payment.as_card() {
            h = mix(h, 1);
            h = mix_str(h, card.network());
            h = mix(h, u64::from(card.last4()));
        } else if let Some(iban) = payment.as_bank() {
            h = mix(h, 2);
            h = mix_str(h, iban);
        } else if let Some(amount) = payment.as_cash() {
            h = mix(h, 3);
            h = mix(h, amount as u64);
        }
        h = mix(h, order.created().value() as u64);
        match order.notes() {
            Some(notes) => mix_str(mix(h, 1), notes),
            None => mix(h, 0),
        }
    }

    fn one_order(order: OrderRef<'_>, key: &String) -> u64 {
        let items = order.items();
        let quantity: u32 = items
            .get(model::read_index(items.len()))
            .unwrap()
            .quantity();
        let priority: &str = order.attributes().get(key).unwrap();
        mix(u64::from(quantity), priority.len() as u64)
    }

    pp_codec!(
        SmallCodec,
        "proto-packet (struct)",
        model::Small,
        Small,
        SmallRef,
        to_small,
        sum_small,
        one_small
    );
    pp_codec!(
        Log1Codec,
        "proto-packet (struct)",
        model::Log<1>,
        Log,
        LogRef,
        to_log,
        sum_log,
        one_log
    );
    pp_codec!(
        Log100Codec,
        "proto-packet (struct)",
        model::Log<100>,
        Log,
        LogRef,
        to_log,
        sum_log,
        one_log
    );
    pp_codec!(
        Log10kCodec,
        "proto-packet (struct)",
        model::Log<10_000>,
        Log,
        LogRef,
        to_log,
        sum_log,
        one_log
    );
    pp_codec!(
        Mesh100Codec,
        "proto-packet (struct)",
        model::Mesh<100>,
        Mesh,
        MeshRef,
        to_mesh,
        sum_mesh,
        one_mesh
    );
    pp_codec!(
        Mesh10kCodec,
        "proto-packet (struct)",
        model::Mesh<10_000>,
        Mesh,
        MeshRef,
        to_mesh,
        sum_mesh,
        one_mesh
    );
    pp_codec!(
        Mesh100kCodec,
        "proto-packet (struct)",
        model::Mesh<100_000>,
        Mesh,
        MeshRef,
        to_mesh,
        sum_mesh,
        one_mesh
    );
    pp_codec!(
        Order1Codec,
        "proto-packet (struct)",
        model::Order<1>,
        Order,
        OrderRef,
        to_order,
        sum_order,
        one_order
    );
    pp_codec!(
        Order20Codec,
        "proto-packet (struct)",
        model::Order<20>,
        Order,
        OrderRef,
        to_order,
        sum_order,
        one_order
    );
    pp_codec!(
        Order1kCodec,
        "proto-packet (struct)",
        model::Order<1_000>,
        Order,
        OrderRef,
        to_order,
        sum_order,
        one_order
    );

    fn to_wide<const P: usize>(model: &model::Wide<P>) -> Wide {
        Wide::new(
            model.fields[0],
            model.fields[1],
            model.fields[2],
            model.fields[3],
            model.fields[4],
            model.fields[5],
            model.fields[6],
            model.fields[7],
            model.fields[8],
            model.fields[9],
            model.fields[10],
            model.fields[11],
            model.fields[12],
            model.fields[13],
            model.fields[14],
            model.fields[15],
            model.fields[16],
            model.fields[17],
            model.fields[18],
            model.fields[19],
            model.fields[20],
            model.fields[21],
            model.fields[22],
            model.fields[23],
            model.fields[24],
            model.fields[25],
            model.fields[26],
            model.fields[27],
            model.fields[28],
            model.fields[29],
            model.fields[30],
            model.fields[31],
        )
    }

    fn sum_wide(wide: WideRef<'_>) -> u64 {
        let mut h: u64 = SEED;
        h = mix_option(h, wide.f01().map(u64::from));
        h = mix_option(h, wide.f02().map(u64::from));
        h = mix_option(h, wide.f03().map(u64::from));
        h = mix_option(h, wide.f04().map(u64::from));
        h = mix_option(h, wide.f05().map(u64::from));
        h = mix_option(h, wide.f06().map(u64::from));
        h = mix_option(h, wide.f07().map(u64::from));
        h = mix_option(h, wide.f08().map(u64::from));
        h = mix_option(h, wide.f09().map(u64::from));
        h = mix_option(h, wide.f10().map(u64::from));
        h = mix_option(h, wide.f11().map(u64::from));
        h = mix_option(h, wide.f12().map(u64::from));
        h = mix_option(h, wide.f13().map(u64::from));
        h = mix_option(h, wide.f14().map(u64::from));
        h = mix_option(h, wide.f15().map(u64::from));
        h = mix_option(h, wide.f16().map(u64::from));
        h = mix_option(h, wide.f17().map(u64::from));
        h = mix_option(h, wide.f18().map(u64::from));
        h = mix_option(h, wide.f19().map(u64::from));
        h = mix_option(h, wide.f20().map(u64::from));
        h = mix_option(h, wide.f21().map(u64::from));
        h = mix_option(h, wide.f22().map(u64::from));
        h = mix_option(h, wide.f23().map(u64::from));
        h = mix_option(h, wide.f24().map(u64::from));
        h = mix_option(h, wide.f25().map(u64::from));
        h = mix_option(h, wide.f26().map(u64::from));
        h = mix_option(h, wide.f27().map(u64::from));
        h = mix_option(h, wide.f28().map(u64::from));
        h = mix_option(h, wide.f29().map(u64::from));
        h = mix_option(h, wide.f30().map(u64::from));
        h = mix_option(h, wide.f31().map(u64::from));
        h = mix_option(h, wide.f32().map(u64::from));
        h
    }

    fn one_wide(wide: WideRef<'_>, _key: &String) -> u64 {
        u64::from(wide.f20().unwrap_or_default())
    }

    pp_codec!(
        Wide2Codec,
        "proto-packet (struct)",
        model::Wide<2>,
        Wide,
        WideRef,
        to_wide,
        sum_wide,
        one_wide
    );
    pp_codec!(
        Wide8Codec,
        "proto-packet (struct)",
        model::Wide<8>,
        Wide,
        WideRef,
        to_wide,
        sum_wide,
        one_wide
    );
    pp_codec!(
        Wide32Codec,
        "proto-packet (struct)",
        model::Wide<32>,
        Wide,
        WideRef,
        to_wide,
        sum_wide,
        one_wide
    );
}

/// Measurements that say where the time of ProtoPacket goes, which the report doesn't have.
///
/// # Note
/// - These back up the analysis of the results. They aren't a comparison with another format.
pub mod experiments {
    use super::*;
    use crate::harness::Harness;
    use crate::model::Model;
    use crate::pp::Encode;
    use crate::pp_message::log::{Log as MessageLog, LogRef};
    use crate::pp_message::small::{Role, Small as MessageSmall, SmallRef};
    use crate::pp_struct::log::Log as StructLog;
    use crate::pp_struct::mesh::Mesh as StructMesh;
    use proto_packet::message::MessageRef;

    /// Reads every field of the small message in one pass over its fields, instead of with a
    /// getter for each field.
    fn sum_small_one_pass(bytes: &[u8]) -> u64 {
        let mut id: u64 = 0;
        let mut user_id: u32 = 0;
        let mut created: i64 = 0;
        let mut name: &str = "";
        let mut email: &str = "";
        let mut role: u64 = 0;
        let mut active: bool = false;
        let mut age: Option<u32> = None;
        for field in unsafe { MessageRef::new_unchecked(bytes) } {
            unsafe {
                match field.tag() {
                    1 => id = field.read_unchecked::<u64>(),
                    2 => user_id = field.read_unchecked::<u32>(),
                    3 => created = field.read_unchecked::<Millitime>().value(),
                    4 => name = field.read_unchecked::<String>(),
                    5 => email = field.read_unchecked::<String>(),
                    6 => role = u64::from(field.read_unchecked::<Role>().tag_number().get()),
                    7 => active = field.read_unchecked::<bool>(),
                    8 => age = Some(field.read_unchecked::<u32>()),
                    _ => {}
                }
            }
        }
        let mut h: u64 = SEED;
        h = mix(h, id);
        h = mix(h, u64::from(user_id));
        h = mix(h, created as u64);
        h = mix_str(h, name);
        h = mix_str(h, email);
        h = mix(h, role);
        h = mix(h, u64::from(active));
        mix_option(h, age.map(u64::from))
    }

    /// Reads every field of every entry of the log message in one pass over the fields of each
    /// entry.
    fn sum_log_one_pass(bytes: &[u8]) -> u64 {
        let log: LogRef<'_> = unsafe { LogRef::new_unchecked(bytes) };
        let Some(entries) = log.entries() else {
            return mix(SEED, 0);
        };
        let mut h: u64 = mix(SEED, entries.len() as u64);
        for entry in entries.iter() {
            let mut timestamp: i64 = 0;
            let mut address: &str = "";
            let mut method: &str = "";
            let mut path: &str = "";
            let mut status: u16 = 0;
            let mut size: u32 = 0;
            let mut user_agent: &str = "";
            for field in entry.as_message() {
                unsafe {
                    match field.tag() {
                        1 => timestamp = field.read_unchecked::<Millitime>().value(),
                        2 => address = field.read_unchecked::<String>(),
                        3 => method = field.read_unchecked::<String>(),
                        4 => path = field.read_unchecked::<String>(),
                        5 => status = field.read_unchecked::<u16>(),
                        6 => size = field.read_unchecked::<u32>(),
                        7 => user_agent = field.read_unchecked::<String>(),
                        _ => {}
                    }
                }
            }
            h = mix(h, timestamp as u64);
            h = mix_str(h, address);
            h = mix_str(h, method);
            h = mix_str(h, path);
            h = mix(h, u64::from(status));
            h = mix(h, u64::from(size));
            h = mix_str(h, user_agent);
        }
        h
    }

    /// Measures the parts of an encode of the `native` value: its length, the write into a
    /// buffer of the right length, and the append to a vec.
    fn encode_parts<N>(
        harness: &Harness,
        name: &'static str,
        native: &N,
        rows: &mut Vec<(String, f64)>,
    ) where
        N: Encode,
    {
        let len: usize = native.encoded_len().unwrap();
        let mut buffer: Vec<u8> = vec![0; len];
        let mut vec: Vec<u8> = Vec::with_capacity(len);
        rows.push((
            format!("{name}: `encoded_len` only"),
            harness.measure(|| black_box(native).encoded_len().unwrap()),
        ));
        rows.push((
            format!("{name}: write only, into a buffer of the right length"),
            harness.measure(|| {
                let written: usize =
                    unsafe { black_box(native).encode_to_slice_unchecked(buffer.as_mut_slice()) };
                black_box(buffer.as_slice());
                written
            }),
        ));
        rows.push((
            format!("{name}: `encode_to_slice`, which is the length & then the write"),
            harness.measure(|| {
                let written: usize = black_box(native)
                    .encode_to_slice(buffer.as_mut_slice())
                    .unwrap();
                black_box(buffer.as_slice());
                written
            }),
        ));
        rows.push((
            format!(
                "{name}: `append_to_vec` of the benchmark, which also fills the vec with zeros first"
            ),
            harness.measure(|| {
                vec.clear();
                let written: usize = black_box(native).append_to_vec(&mut vec).unwrap();
                black_box(vec.as_slice());
                written
            }),
        ));
    }

    /// Runs the experiments. Returns the name and the nanoseconds of each one.
    pub fn run(harness: &Harness) -> Vec<(String, f64)> {
        let mut rows: Vec<(String, f64)> = Vec::default();

        let small: model::Small = model::Small::create();
        let native: MessageSmall = message::to_small_message(&small);
        let bytes: Vec<u8> = native.encode_as_vec().unwrap();
        assert_eq!(sum_small_one_pass(bytes.as_slice()), small.checksum());
        rows.push((
            "small (message): read all trusted, with a getter for each field".to_string(),
            harness.measure(|| {
                message::sum_small_message(unsafe {
                    SmallRef::new_unchecked(black_box(bytes.as_slice()))
                })
            }),
        ));
        rows.push((
            "small (message): read all trusted, in one pass over the fields".to_string(),
            harness.measure(|| sum_small_one_pass(black_box(bytes.as_slice()))),
        ));
        encode_parts(harness, "small (message)", &native, &mut rows);
        encode_parts(
            harness,
            "small (struct)",
            &structure::to_small_struct(&small),
            &mut rows,
        );

        let log: model::Log<10_000> = model::Log::create();
        let native: MessageLog = message::to_log_message(&log);
        let bytes: Vec<u8> = native.encode_as_vec().unwrap();
        assert_eq!(sum_log_one_pass(bytes.as_slice()), log.checksum());
        rows.push((
            "log (message): read all trusted, with a getter for each field".to_string(),
            harness.measure(|| {
                message::sum_log_message(unsafe {
                    LogRef::new_unchecked(black_box(bytes.as_slice()))
                })
            }),
        ));
        rows.push((
            "log (message): read all trusted, in one pass over the fields".to_string(),
            harness.measure(|| sum_log_one_pass(black_box(bytes.as_slice()))),
        ));
        encode_parts(harness, "log (message)", &native, &mut rows);
        let native: StructLog = structure::to_log_struct(&log);
        encode_parts(harness, "log (struct)", &native, &mut rows);

        let mesh: model::Mesh<100_000> = model::Mesh::create();
        let native: StructMesh = structure::to_mesh_struct(&mesh);
        encode_parts(harness, "mesh (struct)", &native, &mut rows);

        // the strings of the log, as the slices of its encoded bytes that validation checks
        let bytes: Vec<u8> = structure::to_log_struct(&log).encode_as_vec().unwrap();
        let entries =
            unsafe { crate::pp_struct::log::LogRef::new_unchecked(bytes.as_slice()) }.entries();
        let mut strings: Vec<&[u8]> = Vec::with_capacity(4 * entries.len());
        for entry in entries.iter() {
            strings.push(entry.address().as_bytes());
            strings.push(entry.method().as_bytes());
            strings.push(entry.path().as_bytes());
            strings.push(entry.user_agent().as_bytes());
        }
        rows.push((
            "log (struct): `validate`, for reference".to_string(),
            harness.measure(|| {
                crate::pp_struct::log::LogRef::validate(black_box(bytes.as_slice())).is_ok()
            }),
        ));
        rows.push((
            "log (struct): only the UTF-8 check of its 40,000 strings, as it is now".to_string(),
            harness.measure(|| {
                let mut valid: usize = 0;
                for string in black_box(strings.as_slice()) {
                    valid += usize::from(std::str::from_utf8(string).is_ok());
                }
                valid
            }),
        ));
        rows.push((
            "log (struct): the same check, with a test for ASCII first".to_string(),
            harness.measure(|| {
                let mut valid: usize = 0;
                for string in black_box(strings.as_slice()) {
                    valid += usize::from(string.is_ascii() || std::str::from_utf8(string).is_ok());
                }
                valid
            }),
        ));

        // the floats of the mesh, which validation checks one at a time
        let bytes: Vec<u8> = structure::to_mesh_struct(&mesh).encode_as_vec().unwrap();
        rows.push((
            "mesh (struct): `validate`, for reference".to_string(),
            harness.measure(|| {
                crate::pp_struct::mesh::MeshRef::validate(black_box(bytes.as_slice())).is_ok()
            }),
        ));
        rows.push((
            "mesh (struct): the same float check, as one loop over the bytes of the list"
                .to_string(),
            harness.measure(|| {
                let mut is_valid: bool = true;
                for chunk in black_box(bytes.as_slice()).as_chunks::<4>().0 {
                    let bits: u32 = u32::from_le_bytes(*chunk);
                    is_valid &= Float32::is_valid_bits(bits);
                }
                is_valid
            }),
        ));
        rows.push((
            "mesh (struct): `decode_unchecked`, for reference".to_string(),
            harness.measure(|| {
                used(unsafe { StructMesh::decode_unchecked(black_box(bytes.as_slice())) })
            }),
        ));
        rows.push((
            "mesh (struct): a copy of the bytes into a new vec, which is what a bulk decode costs"
                .to_string(),
            harness.measure(|| used(black_box(bytes.as_slice()).to_vec())),
        ));
        measure_numbers(harness, &mut rows);
        rows
    }

    /// Measures encode, validate, decode, and text parsing for the extended number types.
    fn measure_numbers(harness: &Harness, rows: &mut Vec<(String, f64)>) {
        use proto_packet::io::{ListRef, Source, decode, encode_to_vec};
        use proto_packet::types::{BigInt, Fixed64, Fixed128, Float16, Float128, Probability16};

        let f16s: Vec<Float16> = (0..1_000)
            .map(|i: usize| Float16::from_f32((i as f32) * 0.25 - 125.0))
            .collect();
        let f16_bytes: Vec<u8> = encode_to_vec(&f16s).unwrap();
        let mut f16_buf: Vec<u8> = vec![0; f16_bytes.len()];
        rows.push((
            "numbers: encode 1,000 `Float16` values".to_string(),
            harness.measure(|| {
                let values: &Vec<Float16> = black_box(&f16s);
                let len: usize = values.source_len().unwrap();
                assert!(len <= f16_buf.len());
                let written: usize =
                    unsafe { values.encode_source_unchecked(f16_buf.as_mut_slice()) };
                black_box(f16_buf.as_slice());
                written
            }),
        ));
        rows.push((
            "numbers: validate 1,000 `Float16` values".to_string(),
            harness
                .measure(|| ListRef::<Float16>::validate(black_box(f16_bytes.as_slice())).is_ok()),
        ));

        let f128s: Vec<Float128> = (0..1_000)
            .map(|i: usize| Float128::from_f64((i as f64) * 1.25 - 500.0))
            .collect();
        let f128_bytes: Vec<u8> = encode_to_vec(&f128s).unwrap();
        let mut f128_buf: Vec<u8> = vec![0; f128_bytes.len()];
        rows.push((
            "numbers: encode 1,000 `Float128` values".to_string(),
            harness.measure(|| {
                let values: &Vec<Float128> = black_box(&f128s);
                let len: usize = values.source_len().unwrap();
                assert!(len <= f128_buf.len());
                let written: usize =
                    unsafe { values.encode_source_unchecked(f128_buf.as_mut_slice()) };
                black_box(f128_buf.as_slice());
                written
            }),
        ));
        rows.push((
            "numbers: decode 1,000 `Float128` values".to_string(),
            harness.measure(|| {
                used(decode::<Vec<Float128>>(black_box(f128_bytes.as_slice())).unwrap())
            }),
        ));
        let f128_sample: Float128 =
            Float128::from_text("1234567890.123456789012345678901234").unwrap();
        let f128_text: String = f128_sample.to_text();
        rows.push((
            "numbers: `Float128::from_text`".to_string(),
            harness.measure(|| Float128::from_text(black_box(f128_text.as_str())).unwrap()),
        ));
        rows.push((
            "numbers: `Float128::to_text`".to_string(),
            harness.measure(|| black_box(f128_sample).to_text()),
        ));

        let fixed64s: Vec<Fixed64<18, 2>> = (0..1_000)
            .map(|i: i64| Fixed64::<18, 2>::from_scaled(i * 101 - 50_000).unwrap())
            .collect();
        let fixed64_bytes: Vec<u8> = encode_to_vec(&fixed64s).unwrap();
        rows.push((
            "numbers: validate 1,000 `Fixed64<18, 2>` values".to_string(),
            harness.measure(|| {
                ListRef::<Fixed64<18, 2>>::validate(black_box(fixed64_bytes.as_slice())).is_ok()
            }),
        ));

        let fixed128s: Vec<Fixed128<38, 10>> = (0..1_000)
            .map(|i: i128| {
                Fixed128::<38, 10>::from_scaled(i * 1_000_000_007 - 500_000_000_000).unwrap()
            })
            .collect();
        let fixed128_bytes: Vec<u8> = encode_to_vec(&fixed128s).unwrap();
        rows.push((
            "numbers: validate 1,000 `Fixed128<38, 10>` values".to_string(),
            harness.measure(|| {
                ListRef::<Fixed128<38, 10>>::validate(black_box(fixed128_bytes.as_slice())).is_ok()
            }),
        ));

        let big_ints: Vec<BigInt> = (0..1_000)
            .map(|i: i128| BigInt::from(i.wrapping_mul(1_000_000_000_000_000_003)))
            .collect();
        let big_bytes: Vec<u8> = encode_to_vec(&big_ints).unwrap();
        rows.push((
            "numbers: validate 1,000 `BigInt` values".to_string(),
            harness
                .measure(|| ListRef::<BigInt>::validate(black_box(big_bytes.as_slice())).is_ok()),
        ));
        let big_text: &str = "-1234567890123456789012345678901234567890";
        rows.push((
            "numbers: `BigInt::from_text`".to_string(),
            harness.measure(|| BigInt::from_text(black_box(big_text)).unwrap()),
        ));

        let probs: Vec<Probability16> = (0..1_000)
            .map(|i: u16| Probability16::from_bits(i * 65))
            .collect();
        let prob_bytes: Vec<u8> = encode_to_vec(&probs).unwrap();
        rows.push((
            "numbers: decode 1,000 `Probability16` values".to_string(),
            harness.measure(|| {
                used(decode::<Vec<Probability16>>(black_box(prob_bytes.as_slice())).unwrap())
            }),
        ));
    }
}
