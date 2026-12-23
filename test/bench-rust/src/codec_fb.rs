//! FlatBuffers, with the `flatbuffers` crate and the code `flatc` generates.
//!
//! The records are tables, and the points of the mesh are structs. A value is built straight from
//! the data of the benchmark with a builder that is reused. `decode` is the object API.

use crate::fb_gen::bench as fb;
use crate::harness::Codec;
use crate::model;
use crate::model::{Model, SEED, mix, mix_option, mix_str, mix_vec3};
use flatbuffers::{FlatBufferBuilder, WIPOffset};
use std::hint::black_box;

/// The builder of a codec, which keeps its buffer between values.
type Builder = FlatBufferBuilder<'static>;

/// The lists of offsets a value is built with, which are kept between values.
#[derive(Default)]
pub struct Scratch {
    entries: Vec<WIPOffset<fb::LogEntry<'static>>>,
    items: Vec<WIPOffset<fb::LineItem<'static>>>,
    attributes: Vec<WIPOffset<fb::Attribute<'static>>>,
}

fn build_small(b: &mut Builder, _scratch: &mut Scratch, model: &model::Small) {
    let name = b.create_string(model.name.as_str());
    let email = b.create_string(model.email.as_str());
    let root = fb::Small::create(
        b,
        &fb::SmallArgs {
            id: model.id,
            user_id: model.user_id,
            created: model.created,
            name: Some(name),
            email: Some(email),
            role: fb::Role(model.role as u8),
            active: model.active,
            age: model.age,
        },
    );
    b.finish(root, None);
}

fn sum_small(small: fb::Small<'_>) -> u64 {
    let mut h: u64 = SEED;
    h = mix(h, small.id());
    h = mix(h, u64::from(small.user_id()));
    h = mix(h, small.created() as u64);
    h = mix_str(h, small.name().unwrap_or_default());
    h = mix_str(h, small.email().unwrap_or_default());
    h = mix(h, u64::from(small.role().0));
    h = mix(h, u64::from(small.active()));
    mix_option(h, small.age().map(u64::from))
}

fn one_small(small: fb::Small<'_>) -> u64 {
    small.email().map_or(0, str::len) as u64
}

fn build_log<const N: usize>(b: &mut Builder, scratch: &mut Scratch, model: &model::Log<N>) {
    scratch.entries.clear();
    for entry in &model.entries {
        let address = b.create_string(entry.address.as_str());
        let method = b.create_string(entry.method.as_str());
        let path = b.create_string(entry.path.as_str());
        let user_agent = b.create_string(entry.user_agent.as_str());
        scratch.entries.push(fb::LogEntry::create(
            b,
            &fb::LogEntryArgs {
                timestamp: entry.timestamp,
                address: Some(address),
                method: Some(method),
                path: Some(path),
                status: entry.status,
                size: entry.size,
                user_agent: Some(user_agent),
            },
        ));
    }
    let entries = b.create_vector(scratch.entries.as_slice());
    let root = fb::Log::create(
        b,
        &fb::LogArgs {
            entries: Some(entries),
        },
    );
    b.finish(root, None);
}

fn sum_log(log: fb::Log<'_>) -> u64 {
    let Some(entries) = log.entries() else {
        return mix(SEED, 0);
    };
    let mut h: u64 = mix(SEED, entries.len() as u64);
    for entry in entries.iter() {
        h = mix(h, entry.timestamp() as u64);
        h = mix_str(h, entry.address().unwrap_or_default());
        h = mix_str(h, entry.method().unwrap_or_default());
        h = mix_str(h, entry.path().unwrap_or_default());
        h = mix(h, u64::from(entry.status()));
        h = mix(h, u64::from(entry.size()));
        h = mix_str(h, entry.user_agent().unwrap_or_default());
    }
    h
}

fn one_log(log: fb::Log<'_>) -> u64 {
    let entries = log.entries().unwrap();
    let entry: fb::LogEntry<'_> = entries.get(model::read_index(entries.len()));
    mix(
        u64::from(entry.status()),
        entry.path().map_or(0, str::len) as u64,
    )
}

fn to_vec3(model: &model::Vec3) -> fb::Vec3 {
    fb::Vec3::new(model.x, model.y, model.z)
}

fn build_mesh<const N: usize>(b: &mut Builder, _scratch: &mut Scratch, model: &model::Mesh<N>) {
    b.start_vector::<fb::Triangle>(model.triangles.len());
    for triangle in model.triangles.iter().rev() {
        b.push(fb::Triangle::new(
            &to_vec3(&triangle.v0),
            &to_vec3(&triangle.v1),
            &to_vec3(&triangle.v2),
            &to_vec3(&triangle.normal),
        ));
    }
    let triangles = b.end_vector::<fb::Triangle>(model.triangles.len());
    let root = fb::Mesh::create(
        b,
        &fb::MeshArgs {
            triangles: Some(triangles),
        },
    );
    b.finish(root, None);
}

#[inline(always)]
fn sum_vec3(h: u64, point: &fb::Vec3) -> u64 {
    mix_vec3(h, point.x(), point.y(), point.z())
}

fn sum_mesh(mesh: fb::Mesh<'_>) -> u64 {
    let Some(triangles) = mesh.triangles() else {
        return mix(SEED, 0);
    };
    let mut h: u64 = mix(SEED, triangles.len() as u64);
    for triangle in triangles.iter() {
        h = sum_vec3(h, triangle.v0());
        h = sum_vec3(h, triangle.v1());
        h = sum_vec3(h, triangle.v2());
        h = sum_vec3(h, triangle.normal());
    }
    h
}

fn one_mesh(mesh: fb::Mesh<'_>) -> u64 {
    let triangles = mesh.triangles().unwrap();
    let triangle: &fb::Triangle = triangles.get(model::read_index(triangles.len()));
    u64::from(triangle.normal().z().to_bits())
}

fn build_order<const N: usize>(b: &mut Builder, scratch: &mut Scratch, model: &model::Order<N>) {
    let street = b.create_string(model.customer.address.street.as_str());
    let city = b.create_string(model.customer.address.city.as_str());
    let zip = b.create_string(model.customer.address.zip.as_str());
    let country = b.create_string(model.customer.address.country.as_str());
    let address = fb::Address::create(
        b,
        &fb::AddressArgs {
            street: Some(street),
            city: Some(city),
            zip: Some(zip),
            country: Some(country),
        },
    );
    let name = b.create_string(model.customer.name.as_str());
    let email = b.create_string(model.customer.email.as_str());
    let customer = fb::Customer::create(
        b,
        &fb::CustomerArgs {
            id: model.customer.id,
            name: Some(name),
            email: Some(email),
            address: Some(address),
        },
    );

    scratch.items.clear();
    for item in &model.items {
        let sku = b.create_string(item.sku.as_str());
        let description = b.create_string(item.description.as_str());
        scratch.items.push(fb::LineItem::create(
            b,
            &fb::LineItemArgs {
                sku: Some(sku),
                description: Some(description),
                quantity: item.quantity,
                unit_price: item.unit_price,
                discount: item.discount,
            },
        ));
    }
    let items = b.create_vector(scratch.items.as_slice());

    // the map is in the order of its keys, which is what a lookup by key needs
    scratch.attributes.clear();
    for (key, value) in &model.attributes {
        let key = b.create_string(key.as_str());
        let value = b.create_string(value.as_str());
        scratch.attributes.push(fb::Attribute::create(
            b,
            &fb::AttributeArgs {
                key: Some(key),
                value: Some(value),
            },
        ));
    }
    let attributes = b.create_vector(scratch.attributes.as_slice());

    let (payment_type, payment) = match &model.payment {
        model::Payment::Card { network, last4 } => {
            let network = b.create_string(network.as_str());
            let card = fb::Card::create(
                b,
                &fb::CardArgs {
                    network: Some(network),
                    last4: *last4,
                },
            );
            (fb::Payment::Card, card.as_union_value())
        }
        model::Payment::Bank(iban) => {
            let iban = b.create_string(iban.as_str());
            let bank = fb::Bank::create(b, &fb::BankArgs { iban: Some(iban) });
            (fb::Payment::Bank, bank.as_union_value())
        }
        model::Payment::Cash(amount) => {
            let cash = fb::Cash::create(b, &fb::CashArgs { amount: *amount });
            (fb::Payment::Cash, cash.as_union_value())
        }
    };
    let notes = model
        .notes
        .as_ref()
        .map(|notes| b.create_string(notes.as_str()));
    let root = fb::Order::create(
        b,
        &fb::OrderArgs {
            id: model.id,
            customer: Some(customer),
            items: Some(items),
            attributes: Some(attributes),
            status: fb::Status(model.status as u8),
            payment_type,
            payment: Some(payment),
            created: model.created,
            notes,
        },
    );
    b.finish(root, None);
}

fn sum_order(order: fb::Order<'_>) -> u64 {
    let mut h: u64 = mix(SEED, order.id());
    if let Some(customer) = order.customer() {
        h = mix(h, customer.id());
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
            h = mix(h, u64::from(item.quantity()));
            h = mix(h, item.unit_price() as u64);
            h = mix_option(h, item.discount().map(u64::from));
        }
    }
    if let Some(attributes) = order.attributes() {
        h = mix(h, attributes.len() as u64);
        for attribute in attributes.iter() {
            h = mix_str(h, attribute.key());
            h = mix_str(h, attribute.value().unwrap_or_default());
        }
    }
    h = mix(h, u64::from(order.status().0));
    if let Some(card) = order.payment_as_card() {
        h = mix(h, 1);
        h = mix_str(h, card.network().unwrap_or_default());
        h = mix(h, u64::from(card.last4()));
    } else if let Some(bank) = order.payment_as_bank() {
        h = mix(h, 2);
        h = mix_str(h, bank.iban().unwrap_or_default());
    } else if let Some(cash) = order.payment_as_cash() {
        h = mix(h, 3);
        h = mix(h, cash.amount() as u64);
    }
    h = mix(h, order.created() as u64);
    match order.notes() {
        Some(notes) => mix_str(mix(h, 1), notes),
        None => mix(h, 0),
    }
}

fn one_order(order: fb::Order<'_>) -> u64 {
    let items = order.items().unwrap();
    let quantity: u32 = items.get(model::read_index(items.len())).quantity();
    let priority: fb::Attribute<'_> = order
        .attributes()
        .unwrap()
        .lookup_by_key(black_box(model::ORDER_READ_KEY), |attribute, key| {
            attribute.key_compare_with_value(key)
        })
        .unwrap();
    mix(
        u64::from(quantity),
        priority.value().map_or(0, str::len) as u64,
    )
}

/// Defines the codec of a dataset.
///
/// # Note
/// - `validate` and `read all` run the verifier. `read all trusted` and `read one` skip it.
/// - `decode` unpacks to the owned types of the object API, after the verifier. `decode
///   trusted` skips the verifier.
macro_rules! fb_codec {
    ($name:ident, $model:ty, $table:ident, $build:path, $sum:path, $read_one:path) => {
        pub struct $name {
            model: $model,
            builder: Builder,
            scratch: Scratch,
            bytes: Vec<u8>,
        }

        impl Codec<$model> for $name {
            const FORMAT: &'static str = "flatbuffers";

            fn new(model: &$model) -> Self {
                let mut builder: Builder = FlatBufferBuilder::with_capacity(1024);
                let mut scratch: Scratch = Scratch::default();
                $build(&mut builder, &mut scratch, model);
                let bytes: Vec<u8> = builder.finished_data().to_vec();
                Self {
                    model: model.clone(),
                    builder,
                    scratch,
                    bytes,
                }
            }

            fn bytes(&self) -> &[u8] {
                self.bytes.as_slice()
            }

            fn encode(&mut self) -> usize {
                self.builder.reset();
                $build(&mut self.builder, &mut self.scratch, black_box(&self.model));
                let data: &[u8] = self.builder.finished_data();
                black_box(data);
                data.len()
            }

            fn encoded(&self) -> &[u8] {
                self.builder.finished_data()
            }

            fn decode_bytes(&self, bytes: &[u8]) -> Option<u64> {
                let table: fb::$table<'_> =
                    flatbuffers::root::<fb::$table<'_>>(black_box(bytes)).unwrap();
                black_box(&table.unpack());
                Some(1)
            }

            fn decode_trusted(&self) -> Option<u64> {
                let table: fb::$table<'_> = unsafe {
                    flatbuffers::root_unchecked::<fb::$table<'_>>(black_box(self.bytes.as_slice()))
                };
                black_box(&table.unpack());
                Some(1)
            }

            fn check_decode(&self, model: &$model) {
                assert_eq!(
                    self.builder.finished_data(),
                    self.bytes.as_slice(),
                    "flatbuffers: encode"
                );
                let table: fb::$table<'_> =
                    flatbuffers::root::<fb::$table<'_>>(black_box(self.bytes.as_slice())).unwrap();
                let mut builder: FlatBufferBuilder<'_> = FlatBufferBuilder::new();
                let root = table.unpack().pack(&mut builder);
                builder.finish(root, None);
                let packed: fb::$table<'_> =
                    flatbuffers::root::<fb::$table<'_>>(builder.finished_data()).unwrap();
                assert_eq!($sum(packed), model.checksum(), "flatbuffers: decode");
            }

            fn validate(&self) -> Option<u64> {
                Some(u64::from(
                    flatbuffers::root::<fb::$table<'_>>(black_box(self.bytes.as_slice())).is_ok(),
                ))
            }

            fn read_all(&self) -> Option<u64> {
                Some($sum(
                    flatbuffers::root::<fb::$table<'_>>(black_box(self.bytes.as_slice())).unwrap(),
                ))
            }

            fn read_all_trusted(&self) -> Option<u64> {
                Some($sum(unsafe {
                    flatbuffers::root_unchecked::<fb::$table<'_>>(black_box(self.bytes.as_slice()))
                }))
            }

            fn read_one(&self) -> Option<u64> {
                Some($read_one(unsafe {
                    flatbuffers::root_unchecked::<fb::$table<'_>>(black_box(self.bytes.as_slice()))
                }))
            }
        }
    };
}

fb_codec!(
    SmallCodec,
    model::Small,
    Small,
    build_small,
    sum_small,
    one_small
);
fb_codec!(Log1Codec, model::Log<1>, Log, build_log, sum_log, one_log);
fb_codec!(
    Log100Codec,
    model::Log<100>,
    Log,
    build_log,
    sum_log,
    one_log
);
fb_codec!(
    Log10kCodec,
    model::Log<10_000>,
    Log,
    build_log,
    sum_log,
    one_log
);
fb_codec!(
    Mesh100Codec,
    model::Mesh<100>,
    Mesh,
    build_mesh,
    sum_mesh,
    one_mesh
);
fb_codec!(
    Mesh10kCodec,
    model::Mesh<10_000>,
    Mesh,
    build_mesh,
    sum_mesh,
    one_mesh
);
fb_codec!(
    Mesh100kCodec,
    model::Mesh<100_000>,
    Mesh,
    build_mesh,
    sum_mesh,
    one_mesh
);
fb_codec!(
    Order1Codec,
    model::Order<1>,
    Order,
    build_order,
    sum_order,
    one_order
);
fb_codec!(
    Order20Codec,
    model::Order<20>,
    Order,
    build_order,
    sum_order,
    one_order
);
fb_codec!(
    Order1kCodec,
    model::Order<1_000>,
    Order,
    build_order,
    sum_order,
    one_order
);

fn build_wide<const P: usize>(b: &mut Builder, _scratch: &mut Scratch, model: &model::Wide<P>) {
    let root = fb::Wide::create(
        b,
        &fb::WideArgs {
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
            f32_: model.fields[31],
        },
    );
    b.finish(root, None);
}

fn sum_wide(wide: fb::Wide<'_>) -> u64 {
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
    h = mix_option(h, wide.f32_().map(u64::from));
    h
}

fn one_wide(wide: fb::Wide<'_>) -> u64 {
    u64::from(wide.f20().unwrap_or_default())
}

fb_codec!(
    Wide2Codec,
    model::Wide<2>,
    Wide,
    build_wide,
    sum_wide,
    one_wide
);
fb_codec!(
    Wide8Codec,
    model::Wide<8>,
    Wide,
    build_wide,
    sum_wide,
    one_wide
);
fb_codec!(
    Wide32Codec,
    model::Wide<32>,
    Wide,
    build_wide,
    sum_wide,
    one_wide
);
