//! Protocol Buffers, with the `prost` crate.
//!
//! The types are written by hand with the derives of `prost`, so nothing needs `protoc`. They
//! match `schema/bench.proto` field for field.
//!
//! Protocol Buffers has no way to read bytes in place, so every read decodes first.

use crate::harness::Codec;
use crate::model;
use crate::model::{Model, SEED, mix, mix_option, mix_str, mix_vec3};
use prost::Message;
use std::collections::BTreeMap;
use std::hint::black_box;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, prost::Enumeration)]
#[repr(i32)]
pub enum Role {
    Unspecified = 0,
    Guest = 1,
    Member = 2,
    Admin = 3,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Small {
    #[prost(uint64, tag = "1")]
    pub id: u64,
    #[prost(uint32, tag = "2")]
    pub user_id: u32,
    #[prost(int64, tag = "3")]
    pub created: i64,
    #[prost(string, tag = "4")]
    pub name: String,
    #[prost(string, tag = "5")]
    pub email: String,
    #[prost(enumeration = "Role", tag = "6")]
    pub role: i32,
    #[prost(bool, tag = "7")]
    pub active: bool,
    #[prost(uint32, optional, tag = "8")]
    pub age: Option<u32>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct LogEntry {
    #[prost(int64, tag = "1")]
    pub timestamp: i64,
    #[prost(string, tag = "2")]
    pub address: String,
    #[prost(string, tag = "3")]
    pub method: String,
    #[prost(string, tag = "4")]
    pub path: String,
    #[prost(uint32, tag = "5")]
    pub status: u32,
    #[prost(uint32, tag = "6")]
    pub size: u32,
    #[prost(string, tag = "7")]
    pub user_agent: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Log {
    #[prost(message, repeated, tag = "1")]
    pub entries: Vec<LogEntry>,
}

#[derive(Clone, Copy, PartialEq, prost::Message)]
pub struct Vec3 {
    #[prost(float, tag = "1")]
    pub x: f32,
    #[prost(float, tag = "2")]
    pub y: f32,
    #[prost(float, tag = "3")]
    pub z: f32,
}

#[derive(Clone, Copy, PartialEq, prost::Message)]
pub struct Triangle {
    #[prost(message, optional, tag = "1")]
    pub v0: Option<Vec3>,
    #[prost(message, optional, tag = "2")]
    pub v1: Option<Vec3>,
    #[prost(message, optional, tag = "3")]
    pub v2: Option<Vec3>,
    #[prost(message, optional, tag = "4")]
    pub normal: Option<Vec3>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Mesh {
    #[prost(message, repeated, tag = "1")]
    pub triangles: Vec<Triangle>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Address {
    #[prost(string, tag = "1")]
    pub street: String,
    #[prost(string, tag = "2")]
    pub city: String,
    #[prost(string, tag = "3")]
    pub zip: String,
    #[prost(string, tag = "4")]
    pub country: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Customer {
    #[prost(uint64, tag = "1")]
    pub id: u64,
    #[prost(string, tag = "2")]
    pub name: String,
    #[prost(string, tag = "3")]
    pub email: String,
    #[prost(message, optional, tag = "4")]
    pub address: Option<Address>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct LineItem {
    #[prost(string, tag = "1")]
    pub sku: String,
    #[prost(string, tag = "2")]
    pub description: String,
    #[prost(uint32, tag = "3")]
    pub quantity: u32,
    #[prost(int64, tag = "4")]
    pub unit_price: i64,
    #[prost(uint32, optional, tag = "5")]
    pub discount: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, prost::Enumeration)]
#[repr(i32)]
pub enum Status {
    Unspecified = 0,
    Pending = 1,
    Paid = 2,
    Shipped = 3,
    Cancelled = 4,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Card {
    #[prost(string, tag = "1")]
    pub network: String,
    #[prost(uint32, tag = "2")]
    pub last4: u32,
}

#[derive(Clone, PartialEq, prost::Oneof)]
pub enum Payment {
    #[prost(message, tag = "6")]
    Card(Card),
    #[prost(string, tag = "7")]
    Bank(String),
    #[prost(int64, tag = "8")]
    Cash(i64),
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Order {
    #[prost(uint64, tag = "1")]
    pub id: u64,
    #[prost(message, optional, tag = "2")]
    pub customer: Option<Customer>,
    #[prost(message, repeated, tag = "3")]
    pub items: Vec<LineItem>,
    #[prost(btree_map = "string, string", tag = "4")]
    pub attributes: BTreeMap<String, String>,
    #[prost(enumeration = "Status", tag = "5")]
    pub status: i32,
    #[prost(oneof = "Payment", tags = "6, 7, 8")]
    pub payment: Option<Payment>,
    #[prost(int64, tag = "9")]
    pub created: i64,
    #[prost(string, optional, tag = "10")]
    pub notes: Option<String>,
}

fn to_small(model: &model::Small) -> Small {
    Small {
        id: model.id,
        user_id: model.user_id,
        created: model.created,
        name: model.name.clone(),
        email: model.email.clone(),
        role: model.role as i32,
        active: model.active,
        age: model.age,
    }
}

fn sum_small(small: &Small) -> u64 {
    let mut h: u64 = SEED;
    h = mix(h, small.id);
    h = mix(h, u64::from(small.user_id));
    h = mix(h, small.created as u64);
    h = mix_str(h, small.name.as_str());
    h = mix_str(h, small.email.as_str());
    h = mix(h, small.role as u64);
    h = mix(h, u64::from(small.active));
    mix_option(h, small.age.map(u64::from))
}

fn one_small(small: &Small) -> u64 {
    small.email.len() as u64
}

fn to_log<const N: usize>(model: &model::Log<N>) -> Log {
    Log {
        entries: model
            .entries
            .iter()
            .map(|entry| LogEntry {
                timestamp: entry.timestamp,
                address: entry.address.clone(),
                method: entry.method.clone(),
                path: entry.path.clone(),
                status: u32::from(entry.status),
                size: entry.size,
                user_agent: entry.user_agent.clone(),
            })
            .collect(),
    }
}

fn sum_log(log: &Log) -> u64 {
    let mut h: u64 = mix(SEED, log.entries.len() as u64);
    for entry in &log.entries {
        h = mix(h, entry.timestamp as u64);
        h = mix_str(h, entry.address.as_str());
        h = mix_str(h, entry.method.as_str());
        h = mix_str(h, entry.path.as_str());
        h = mix(h, u64::from(entry.status));
        h = mix(h, u64::from(entry.size));
        h = mix_str(h, entry.user_agent.as_str());
    }
    h
}

fn one_log(log: &Log) -> u64 {
    let entry: &LogEntry = &log.entries[model::read_index(log.entries.len())];
    mix(u64::from(entry.status), entry.path.len() as u64)
}

fn to_vec3(model: &model::Vec3) -> Option<Vec3> {
    Some(Vec3 {
        x: model.x,
        y: model.y,
        z: model.z,
    })
}

fn to_mesh<const N: usize>(model: &model::Mesh<N>) -> Mesh {
    Mesh {
        triangles: model
            .triangles
            .iter()
            .map(|triangle| Triangle {
                v0: to_vec3(&triangle.v0),
                v1: to_vec3(&triangle.v1),
                v2: to_vec3(&triangle.v2),
                normal: to_vec3(&triangle.normal),
            })
            .collect(),
    }
}

#[inline(always)]
fn sum_vec3(h: u64, point: &Option<Vec3>) -> u64 {
    match point {
        Some(point) => mix_vec3(h, point.x, point.y, point.z),
        None => mix_vec3(h, 0.0, 0.0, 0.0),
    }
}

fn sum_mesh(mesh: &Mesh) -> u64 {
    let mut h: u64 = mix(SEED, mesh.triangles.len() as u64);
    for triangle in &mesh.triangles {
        h = sum_vec3(h, &triangle.v0);
        h = sum_vec3(h, &triangle.v1);
        h = sum_vec3(h, &triangle.v2);
        h = sum_vec3(h, &triangle.normal);
    }
    h
}

fn one_mesh(mesh: &Mesh) -> u64 {
    let normal: Vec3 = mesh.triangles[model::read_index(mesh.triangles.len())]
        .normal
        .unwrap();
    u64::from(normal.z.to_bits())
}

fn to_order<const N: usize>(model: &model::Order<N>) -> Order {
    Order {
        id: model.id,
        customer: Some(Customer {
            id: model.customer.id,
            name: model.customer.name.clone(),
            email: model.customer.email.clone(),
            address: Some(Address {
                street: model.customer.address.street.clone(),
                city: model.customer.address.city.clone(),
                zip: model.customer.address.zip.clone(),
                country: model.customer.address.country.clone(),
            }),
        }),
        items: model
            .items
            .iter()
            .map(|item| LineItem {
                sku: item.sku.clone(),
                description: item.description.clone(),
                quantity: item.quantity,
                unit_price: item.unit_price,
                discount: item.discount,
            })
            .collect(),
        attributes: model.attributes.clone(),
        status: model.status as i32,
        payment: Some(match &model.payment {
            model::Payment::Card { network, last4 } => Payment::Card(Card {
                network: network.clone(),
                last4: u32::from(*last4),
            }),
            model::Payment::Bank(iban) => Payment::Bank(iban.clone()),
            model::Payment::Cash(amount) => Payment::Cash(*amount),
        }),
        created: model.created,
        notes: model.notes.clone(),
    }
}

fn sum_order(order: &Order) -> u64 {
    let mut h: u64 = mix(SEED, order.id);
    if let Some(customer) = &order.customer {
        h = mix(h, customer.id);
        h = mix_str(h, customer.name.as_str());
        h = mix_str(h, customer.email.as_str());
        if let Some(address) = &customer.address {
            h = mix_str(h, address.street.as_str());
            h = mix_str(h, address.city.as_str());
            h = mix_str(h, address.zip.as_str());
            h = mix_str(h, address.country.as_str());
        }
    }
    h = mix(h, order.items.len() as u64);
    for item in &order.items {
        h = mix_str(h, item.sku.as_str());
        h = mix_str(h, item.description.as_str());
        h = mix(h, u64::from(item.quantity));
        h = mix(h, item.unit_price as u64);
        h = mix_option(h, item.discount.map(u64::from));
    }
    h = mix(h, order.attributes.len() as u64);
    for (key, value) in &order.attributes {
        h = mix_str(h, key.as_str());
        h = mix_str(h, value.as_str());
    }
    h = mix(h, order.status as u64);
    match &order.payment {
        Some(Payment::Card(card)) => {
            h = mix(h, 1);
            h = mix_str(h, card.network.as_str());
            h = mix(h, u64::from(card.last4));
        }
        Some(Payment::Bank(iban)) => {
            h = mix(h, 2);
            h = mix_str(h, iban.as_str());
        }
        Some(Payment::Cash(amount)) => {
            h = mix(h, 3);
            h = mix(h, *amount as u64);
        }
        None => {}
    }
    h = mix(h, order.created as u64);
    match &order.notes {
        Some(notes) => mix_str(mix(h, 1), notes.as_str()),
        None => mix(h, 0),
    }
}

fn one_order(order: &Order) -> u64 {
    let quantity: u32 = order.items[model::read_index(order.items.len())].quantity;
    let priority: &String = &order.attributes[black_box(model::ORDER_READ_KEY)];
    mix(u64::from(quantity), priority.len() as u64)
}

/// Defines the codec of a dataset.
///
/// # Note
/// - `read all` and `read one` decode the whole value first, since nothing is read in place.
/// - There is no `validate`, since the only way to check the bytes is to decode them.
macro_rules! prost_codec {
    ($name:ident, $model:ty, $native:ty, $to_native:path, $sum:path, $read_one:path) => {
        pub struct $name {
            native: $native,
            bytes: Vec<u8>,
            buffer: Vec<u8>,
        }

        impl Codec<$model> for $name {
            const FORMAT: &'static str = "protobuf (prost)";

            fn new(model: &$model) -> Self {
                let native: $native = $to_native(model);
                let bytes: Vec<u8> = native.encode_to_vec();
                let buffer: Vec<u8> = Vec::with_capacity(bytes.len());
                Self {
                    native,
                    bytes,
                    buffer,
                }
            }

            fn bytes(&self) -> &[u8] {
                self.bytes.as_slice()
            }

            fn encode(&mut self) -> usize {
                self.buffer.clear();
                black_box(&self.native).encode(&mut self.buffer).unwrap();
                black_box(self.buffer.as_slice());
                self.buffer.len()
            }

            fn encoded(&self) -> &[u8] {
                self.buffer.as_slice()
            }

            fn decode_bytes(&self, bytes: &[u8]) -> Option<u64> {
                let decoded: $native = <$native>::decode(black_box(bytes)).unwrap();
                black_box(&decoded);
                Some(1)
            }

            fn check_decode(&self, model: &$model) {
                assert_eq!(self.buffer, self.bytes, "prost: encode");
                let decoded: $native = <$native>::decode(black_box(self.bytes.as_slice())).unwrap();
                assert!(decoded == self.native, "prost: decode");
                assert_eq!($sum(&decoded), model.checksum(), "prost: checksum");
            }

            fn read_all(&self) -> Option<u64> {
                let decoded: $native = <$native>::decode(black_box(self.bytes.as_slice())).unwrap();
                Some($sum(&decoded))
            }

            fn read_one(&self) -> Option<u64> {
                let decoded: $native = <$native>::decode(black_box(self.bytes.as_slice())).unwrap();
                Some($read_one(&decoded))
            }
        }
    };
}

prost_codec!(
    SmallCodec,
    model::Small,
    Small,
    to_small,
    sum_small,
    one_small
);
prost_codec!(Log1Codec, model::Log<1>, Log, to_log, sum_log, one_log);
prost_codec!(Log100Codec, model::Log<100>, Log, to_log, sum_log, one_log);
prost_codec!(
    Log10kCodec,
    model::Log<10_000>,
    Log,
    to_log,
    sum_log,
    one_log
);
prost_codec!(
    Mesh100Codec,
    model::Mesh<100>,
    Mesh,
    to_mesh,
    sum_mesh,
    one_mesh
);
prost_codec!(
    Mesh10kCodec,
    model::Mesh<10_000>,
    Mesh,
    to_mesh,
    sum_mesh,
    one_mesh
);
prost_codec!(
    Mesh100kCodec,
    model::Mesh<100_000>,
    Mesh,
    to_mesh,
    sum_mesh,
    one_mesh
);
prost_codec!(
    Order1Codec,
    model::Order<1>,
    Order,
    to_order,
    sum_order,
    one_order
);
prost_codec!(
    Order20Codec,
    model::Order<20>,
    Order,
    to_order,
    sum_order,
    one_order
);
prost_codec!(
    Order1kCodec,
    model::Order<1_000>,
    Order,
    to_order,
    sum_order,
    one_order
);

#[derive(Clone, PartialEq, prost::Message)]
pub struct Wide {
    #[prost(uint32, optional, tag = "1")]
    pub f01: Option<u32>,
    #[prost(uint32, optional, tag = "2")]
    pub f02: Option<u32>,
    #[prost(uint32, optional, tag = "3")]
    pub f03: Option<u32>,
    #[prost(uint32, optional, tag = "4")]
    pub f04: Option<u32>,
    #[prost(uint32, optional, tag = "5")]
    pub f05: Option<u32>,
    #[prost(uint32, optional, tag = "6")]
    pub f06: Option<u32>,
    #[prost(uint32, optional, tag = "7")]
    pub f07: Option<u32>,
    #[prost(uint32, optional, tag = "8")]
    pub f08: Option<u32>,
    #[prost(uint32, optional, tag = "9")]
    pub f09: Option<u32>,
    #[prost(uint32, optional, tag = "10")]
    pub f10: Option<u32>,
    #[prost(uint32, optional, tag = "11")]
    pub f11: Option<u32>,
    #[prost(uint32, optional, tag = "12")]
    pub f12: Option<u32>,
    #[prost(uint32, optional, tag = "13")]
    pub f13: Option<u32>,
    #[prost(uint32, optional, tag = "14")]
    pub f14: Option<u32>,
    #[prost(uint32, optional, tag = "15")]
    pub f15: Option<u32>,
    #[prost(uint32, optional, tag = "16")]
    pub f16: Option<u32>,
    #[prost(uint32, optional, tag = "17")]
    pub f17: Option<u32>,
    #[prost(uint32, optional, tag = "18")]
    pub f18: Option<u32>,
    #[prost(uint32, optional, tag = "19")]
    pub f19: Option<u32>,
    #[prost(uint32, optional, tag = "20")]
    pub f20: Option<u32>,
    #[prost(uint32, optional, tag = "21")]
    pub f21: Option<u32>,
    #[prost(uint32, optional, tag = "22")]
    pub f22: Option<u32>,
    #[prost(uint32, optional, tag = "23")]
    pub f23: Option<u32>,
    #[prost(uint32, optional, tag = "24")]
    pub f24: Option<u32>,
    #[prost(uint32, optional, tag = "25")]
    pub f25: Option<u32>,
    #[prost(uint32, optional, tag = "26")]
    pub f26: Option<u32>,
    #[prost(uint32, optional, tag = "27")]
    pub f27: Option<u32>,
    #[prost(uint32, optional, tag = "28")]
    pub f28: Option<u32>,
    #[prost(uint32, optional, tag = "29")]
    pub f29: Option<u32>,
    #[prost(uint32, optional, tag = "30")]
    pub f30: Option<u32>,
    #[prost(uint32, optional, tag = "31")]
    pub f31: Option<u32>,
    #[prost(uint32, optional, tag = "32")]
    pub f32: Option<u32>,
}

fn to_wide<const P: usize>(model: &model::Wide<P>) -> Wide {
    Wide {
        f01: model.fields[0],
        f02: model.fields[1],
        f03: model.fields[2],
        f04: model.fields[3],
        f05: model.fields[4],
        f06: model.fields[5],
        f07: model.fields[6],
        f08: model.fields[7],
        f09: model.fields[8],
        f10: model.fields[9],
        f11: model.fields[10],
        f12: model.fields[11],
        f13: model.fields[12],
        f14: model.fields[13],
        f15: model.fields[14],
        f16: model.fields[15],
        f17: model.fields[16],
        f18: model.fields[17],
        f19: model.fields[18],
        f20: model.fields[19],
        f21: model.fields[20],
        f22: model.fields[21],
        f23: model.fields[22],
        f24: model.fields[23],
        f25: model.fields[24],
        f26: model.fields[25],
        f27: model.fields[26],
        f28: model.fields[27],
        f29: model.fields[28],
        f30: model.fields[29],
        f31: model.fields[30],
        f32: model.fields[31],
    }
}

fn sum_wide(wide: &Wide) -> u64 {
    let mut h: u64 = SEED;
    h = mix_option(h, wide.f01.map(u64::from));
    h = mix_option(h, wide.f02.map(u64::from));
    h = mix_option(h, wide.f03.map(u64::from));
    h = mix_option(h, wide.f04.map(u64::from));
    h = mix_option(h, wide.f05.map(u64::from));
    h = mix_option(h, wide.f06.map(u64::from));
    h = mix_option(h, wide.f07.map(u64::from));
    h = mix_option(h, wide.f08.map(u64::from));
    h = mix_option(h, wide.f09.map(u64::from));
    h = mix_option(h, wide.f10.map(u64::from));
    h = mix_option(h, wide.f11.map(u64::from));
    h = mix_option(h, wide.f12.map(u64::from));
    h = mix_option(h, wide.f13.map(u64::from));
    h = mix_option(h, wide.f14.map(u64::from));
    h = mix_option(h, wide.f15.map(u64::from));
    h = mix_option(h, wide.f16.map(u64::from));
    h = mix_option(h, wide.f17.map(u64::from));
    h = mix_option(h, wide.f18.map(u64::from));
    h = mix_option(h, wide.f19.map(u64::from));
    h = mix_option(h, wide.f20.map(u64::from));
    h = mix_option(h, wide.f21.map(u64::from));
    h = mix_option(h, wide.f22.map(u64::from));
    h = mix_option(h, wide.f23.map(u64::from));
    h = mix_option(h, wide.f24.map(u64::from));
    h = mix_option(h, wide.f25.map(u64::from));
    h = mix_option(h, wide.f26.map(u64::from));
    h = mix_option(h, wide.f27.map(u64::from));
    h = mix_option(h, wide.f28.map(u64::from));
    h = mix_option(h, wide.f29.map(u64::from));
    h = mix_option(h, wide.f30.map(u64::from));
    h = mix_option(h, wide.f31.map(u64::from));
    h = mix_option(h, wide.f32.map(u64::from));
    h
}

fn one_wide(wide: &Wide) -> u64 {
    u64::from(wide.f20.unwrap_or_default())
}

prost_codec!(
    Wide2Codec,
    model::Wide<2>,
    Wide,
    to_wide,
    sum_wide,
    one_wide
);
prost_codec!(
    Wide8Codec,
    model::Wide<8>,
    Wide,
    to_wide,
    sum_wide,
    one_wide
);
prost_codec!(
    Wide32Codec,
    model::Wide<32>,
    Wide,
    to_wide,
    sum_wide,
    one_wide
);

#[derive(Clone, PartialEq, prost::Message)]
pub struct HighTags {
    #[prost(uint32, optional, tag = "101")]
    pub f01: Option<u32>,
    #[prost(uint32, optional, tag = "102")]
    pub f02: Option<u32>,
    #[prost(uint32, optional, tag = "103")]
    pub f03: Option<u32>,
    #[prost(uint32, optional, tag = "104")]
    pub f04: Option<u32>,
    #[prost(uint32, optional, tag = "105")]
    pub f05: Option<u32>,
    #[prost(uint32, optional, tag = "106")]
    pub f06: Option<u32>,
    #[prost(uint32, optional, tag = "107")]
    pub f07: Option<u32>,
    #[prost(uint32, optional, tag = "108")]
    pub f08: Option<u32>,
    #[prost(uint32, optional, tag = "109")]
    pub f09: Option<u32>,
    #[prost(uint32, optional, tag = "110")]
    pub f10: Option<u32>,
    #[prost(uint32, optional, tag = "111")]
    pub f11: Option<u32>,
    #[prost(uint32, optional, tag = "112")]
    pub f12: Option<u32>,
    #[prost(uint32, optional, tag = "113")]
    pub f13: Option<u32>,
    #[prost(uint32, optional, tag = "114")]
    pub f14: Option<u32>,
    #[prost(uint32, optional, tag = "115")]
    pub f15: Option<u32>,
    #[prost(uint32, optional, tag = "116")]
    pub f16: Option<u32>,
    #[prost(uint32, optional, tag = "117")]
    pub f17: Option<u32>,
    #[prost(uint32, optional, tag = "118")]
    pub f18: Option<u32>,
    #[prost(uint32, optional, tag = "119")]
    pub f19: Option<u32>,
    #[prost(uint32, optional, tag = "120")]
    pub f20: Option<u32>,
    #[prost(uint32, optional, tag = "121")]
    pub f21: Option<u32>,
    #[prost(uint32, optional, tag = "122")]
    pub f22: Option<u32>,
    #[prost(uint32, optional, tag = "123")]
    pub f23: Option<u32>,
    #[prost(uint32, optional, tag = "124")]
    pub f24: Option<u32>,
    #[prost(uint32, optional, tag = "125")]
    pub f25: Option<u32>,
    #[prost(uint32, optional, tag = "126")]
    pub f26: Option<u32>,
    #[prost(uint32, optional, tag = "127")]
    pub f27: Option<u32>,
    #[prost(uint32, optional, tag = "128")]
    pub f28: Option<u32>,
    #[prost(uint32, optional, tag = "129")]
    pub f29: Option<u32>,
    #[prost(uint32, optional, tag = "130")]
    pub f30: Option<u32>,
    #[prost(uint32, optional, tag = "131")]
    pub f31: Option<u32>,
    #[prost(uint32, optional, tag = "132")]
    pub f32: Option<u32>,
}

fn to_high_tags<const P: usize>(model: &model::HighTags<P>) -> HighTags {
    HighTags {
        f01: model.fields[0],
        f02: model.fields[1],
        f03: model.fields[2],
        f04: model.fields[3],
        f05: model.fields[4],
        f06: model.fields[5],
        f07: model.fields[6],
        f08: model.fields[7],
        f09: model.fields[8],
        f10: model.fields[9],
        f11: model.fields[10],
        f12: model.fields[11],
        f13: model.fields[12],
        f14: model.fields[13],
        f15: model.fields[14],
        f16: model.fields[15],
        f17: model.fields[16],
        f18: model.fields[17],
        f19: model.fields[18],
        f20: model.fields[19],
        f21: model.fields[20],
        f22: model.fields[21],
        f23: model.fields[22],
        f24: model.fields[23],
        f25: model.fields[24],
        f26: model.fields[25],
        f27: model.fields[26],
        f28: model.fields[27],
        f29: model.fields[28],
        f30: model.fields[29],
        f31: model.fields[30],
        f32: model.fields[31],
    }
}

fn sum_high_tags(wide: &HighTags) -> u64 {
    let mut h: u64 = SEED;
    h = mix_option(h, wide.f01.map(u64::from));
    h = mix_option(h, wide.f02.map(u64::from));
    h = mix_option(h, wide.f03.map(u64::from));
    h = mix_option(h, wide.f04.map(u64::from));
    h = mix_option(h, wide.f05.map(u64::from));
    h = mix_option(h, wide.f06.map(u64::from));
    h = mix_option(h, wide.f07.map(u64::from));
    h = mix_option(h, wide.f08.map(u64::from));
    h = mix_option(h, wide.f09.map(u64::from));
    h = mix_option(h, wide.f10.map(u64::from));
    h = mix_option(h, wide.f11.map(u64::from));
    h = mix_option(h, wide.f12.map(u64::from));
    h = mix_option(h, wide.f13.map(u64::from));
    h = mix_option(h, wide.f14.map(u64::from));
    h = mix_option(h, wide.f15.map(u64::from));
    h = mix_option(h, wide.f16.map(u64::from));
    h = mix_option(h, wide.f17.map(u64::from));
    h = mix_option(h, wide.f18.map(u64::from));
    h = mix_option(h, wide.f19.map(u64::from));
    h = mix_option(h, wide.f20.map(u64::from));
    h = mix_option(h, wide.f21.map(u64::from));
    h = mix_option(h, wide.f22.map(u64::from));
    h = mix_option(h, wide.f23.map(u64::from));
    h = mix_option(h, wide.f24.map(u64::from));
    h = mix_option(h, wide.f25.map(u64::from));
    h = mix_option(h, wide.f26.map(u64::from));
    h = mix_option(h, wide.f27.map(u64::from));
    h = mix_option(h, wide.f28.map(u64::from));
    h = mix_option(h, wide.f29.map(u64::from));
    h = mix_option(h, wide.f30.map(u64::from));
    h = mix_option(h, wide.f31.map(u64::from));
    h = mix_option(h, wide.f32.map(u64::from));
    h
}

fn one_high_tags(wide: &HighTags) -> u64 {
    u64::from(wide.f20.unwrap_or_default())
}

prost_codec!(
    HighTags2Codec,
    model::HighTags<2>,
    HighTags,
    to_high_tags,
    sum_high_tags,
    one_high_tags
);
prost_codec!(
    HighTags8Codec,
    model::HighTags<8>,
    HighTags,
    to_high_tags,
    sum_high_tags,
    one_high_tags
);
prost_codec!(
    HighTags32Codec,
    model::HighTags<32>,
    HighTags,
    to_high_tags,
    sum_high_tags,
    one_high_tags
);
