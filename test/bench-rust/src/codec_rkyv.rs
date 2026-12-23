//! rkyv, with its derives on the benchmark's own data.
//!
//! rkyv is a frozen format that is read in place, so it is the closest thing to the `struct`
//! flavour of ProtoPacket. Its bytes are the layout of the Rust types, so a schema can't change.

use crate::harness::Codec;
use crate::model;
use crate::model::{
    ArchivedLog, ArchivedMesh, ArchivedOrder, ArchivedPayment, ArchivedRole, ArchivedSmall,
    ArchivedStatus, ArchivedVec3, Model, SEED, mix, mix_option, mix_str, mix_vec3,
};
use rkyv::rancor::Error;
use rkyv::ser::allocator::Arena;
use rkyv::util::AlignedVec;
use std::hint::black_box;

fn sum_small(small: &ArchivedSmall) -> u64 {
    let mut h: u64 = SEED;
    h = mix(h, small.id.to_native());
    h = mix(h, u64::from(small.user_id.to_native()));
    h = mix(h, small.created.to_native() as u64);
    h = mix_str(h, small.name.as_str());
    h = mix_str(h, small.email.as_str());
    h = mix(
        h,
        match small.role {
            ArchivedRole::Guest => 1,
            ArchivedRole::Member => 2,
            ArchivedRole::Admin => 3,
        },
    );
    h = mix(h, u64::from(small.active));
    mix_option(h, small.age.as_ref().map(|age| u64::from(age.to_native())))
}

fn one_small(small: &ArchivedSmall) -> u64 {
    small.email.len() as u64
}

fn sum_log<const N: usize>(log: &ArchivedLog<N>) -> u64 {
    let mut h: u64 = mix(SEED, log.entries.len() as u64);
    for entry in log.entries.iter() {
        h = mix(h, entry.timestamp.to_native() as u64);
        h = mix_str(h, entry.address.as_str());
        h = mix_str(h, entry.method.as_str());
        h = mix_str(h, entry.path.as_str());
        h = mix(h, u64::from(entry.status.to_native()));
        h = mix(h, u64::from(entry.size.to_native()));
        h = mix_str(h, entry.user_agent.as_str());
    }
    h
}

fn one_log<const N: usize>(log: &ArchivedLog<N>) -> u64 {
    let entry = &log.entries[model::read_index(log.entries.len())];
    mix(u64::from(entry.status.to_native()), entry.path.len() as u64)
}

#[inline(always)]
fn sum_vec3(h: u64, point: &ArchivedVec3) -> u64 {
    mix_vec3(
        h,
        point.x.to_native(),
        point.y.to_native(),
        point.z.to_native(),
    )
}

fn sum_mesh<const N: usize>(mesh: &ArchivedMesh<N>) -> u64 {
    let mut h: u64 = mix(SEED, mesh.triangles.len() as u64);
    for triangle in mesh.triangles.iter() {
        h = sum_vec3(h, &triangle.v0);
        h = sum_vec3(h, &triangle.v1);
        h = sum_vec3(h, &triangle.v2);
        h = sum_vec3(h, &triangle.normal);
    }
    h
}

fn one_mesh<const N: usize>(mesh: &ArchivedMesh<N>) -> u64 {
    u64::from(
        mesh.triangles[model::read_index(mesh.triangles.len())]
            .normal
            .z
            .to_native()
            .to_bits(),
    )
}

fn sum_order<const N: usize>(order: &ArchivedOrder<N>) -> u64 {
    let mut h: u64 = mix(SEED, order.id.to_native());
    h = mix(h, order.customer.id.to_native());
    h = mix_str(h, order.customer.name.as_str());
    h = mix_str(h, order.customer.email.as_str());
    h = mix_str(h, order.customer.address.street.as_str());
    h = mix_str(h, order.customer.address.city.as_str());
    h = mix_str(h, order.customer.address.zip.as_str());
    h = mix_str(h, order.customer.address.country.as_str());
    h = mix(h, order.items.len() as u64);
    for item in order.items.iter() {
        h = mix_str(h, item.sku.as_str());
        h = mix_str(h, item.description.as_str());
        h = mix(h, u64::from(item.quantity.to_native()));
        h = mix(h, item.unit_price.to_native() as u64);
        h = mix_option(
            h,
            item.discount
                .as_ref()
                .map(|discount| u64::from(discount.to_native())),
        );
    }
    h = mix(h, order.attributes.len() as u64);
    for (key, value) in order.attributes.iter() {
        h = mix_str(h, key.as_str());
        h = mix_str(h, value.as_str());
    }
    h = mix(
        h,
        match order.status {
            ArchivedStatus::Pending => 1,
            ArchivedStatus::Paid => 2,
            ArchivedStatus::Shipped => 3,
            ArchivedStatus::Cancelled => 4,
        },
    );
    match &order.payment {
        ArchivedPayment::Card { network, last4 } => {
            h = mix(h, 1);
            h = mix_str(h, network.as_str());
            h = mix(h, u64::from(last4.to_native()));
        }
        ArchivedPayment::Bank(iban) => {
            h = mix(h, 2);
            h = mix_str(h, iban.as_str());
        }
        ArchivedPayment::Cash(amount) => {
            h = mix(h, 3);
            h = mix(h, amount.to_native() as u64);
        }
    }
    h = mix(h, order.created.to_native() as u64);
    match order.notes.as_ref() {
        Some(notes) => mix_str(mix(h, 1), notes.as_str()),
        None => mix(h, 0),
    }
}

fn one_order<const N: usize>(order: &ArchivedOrder<N>) -> u64 {
    let quantity: u32 = order.items[model::read_index(order.items.len())]
        .quantity
        .to_native();
    let priority = order
        .attributes
        .get(black_box(model::ORDER_READ_KEY))
        .unwrap();
    mix(u64::from(quantity), priority.len() as u64)
}

/// Defines the codec of a dataset.
///
/// # Note
/// - `validate` and `read all` check the bytes with `bytecheck`. `read all trusted` and `read one`
///   skip that.
/// - `decode` deserializes to the owned values, after the check. `decode trusted` skips it.
macro_rules! rkyv_codec {
    ($name:ident, $model:ty, $archived:ty, $sum:path, $read_one:path) => {
        pub struct $name {
            model: $model,
            bytes: AlignedVec,
            buffer: AlignedVec,
            arena: Arena,
        }

        impl Codec<$model> for $name {
            const FORMAT: &'static str = "rkyv";

            fn new(model: &$model) -> Self {
                let bytes: AlignedVec = rkyv::to_bytes::<Error>(model).unwrap();
                let buffer: AlignedVec = AlignedVec::with_capacity(bytes.len());
                Self {
                    model: model.clone(),
                    bytes,
                    buffer,
                    arena: Arena::new(),
                }
            }

            fn bytes(&self) -> &[u8] {
                self.bytes.as_slice()
            }

            fn encode(&mut self) -> usize {
                let mut buffer: AlignedVec = std::mem::take(&mut self.buffer);
                buffer.clear();
                self.buffer = rkyv::api::high::to_bytes_in_with_alloc::<_, _, Error>(
                    black_box(&self.model),
                    buffer,
                    self.arena.acquire(),
                )
                .unwrap();
                black_box(self.buffer.as_slice());
                self.buffer.len()
            }

            fn encoded(&self) -> &[u8] {
                self.buffer.as_slice()
            }

            fn decode_bytes(&self, bytes: &[u8]) -> Option<u64> {
                let archived: &$archived =
                    rkyv::access::<$archived, Error>(black_box(bytes)).unwrap();
                black_box(&rkyv::deserialize::<$model, Error>(archived).unwrap());
                Some(1)
            }

            fn decode_trusted(&self) -> Option<u64> {
                let archived: &$archived = unsafe {
                    rkyv::access_unchecked::<$archived>(black_box(self.bytes.as_slice()))
                };
                black_box(&rkyv::deserialize::<$model, Error>(archived).unwrap());
                Some(1)
            }

            fn check_decode(&self, model: &$model) {
                assert_eq!(
                    self.buffer.as_slice(),
                    self.bytes.as_slice(),
                    "rkyv: encode"
                );
                let archived: &$archived =
                    rkyv::access::<$archived, Error>(self.bytes.as_slice()).unwrap();
                let decoded: $model = rkyv::deserialize::<$model, Error>(archived).unwrap();
                assert_eq!(&decoded, model, "rkyv: decode");
                assert_eq!(decoded.checksum(), model.checksum(), "rkyv: checksum");
            }

            fn validate(&self) -> Option<u64> {
                Some(u64::from(
                    rkyv::access::<$archived, Error>(black_box(self.bytes.as_slice())).is_ok(),
                ))
            }

            fn read_all(&self) -> Option<u64> {
                Some($sum(
                    rkyv::access::<$archived, Error>(black_box(self.bytes.as_slice())).unwrap(),
                ))
            }

            fn read_all_trusted(&self) -> Option<u64> {
                Some($sum(unsafe {
                    rkyv::access_unchecked::<$archived>(black_box(self.bytes.as_slice()))
                }))
            }

            fn read_one(&self) -> Option<u64> {
                Some($read_one(unsafe {
                    rkyv::access_unchecked::<$archived>(black_box(self.bytes.as_slice()))
                }))
            }
        }
    };
}

rkyv_codec!(
    SmallCodec,
    model::Small,
    ArchivedSmall,
    sum_small,
    one_small
);
rkyv_codec!(Log1Codec, model::Log<1>, ArchivedLog<1>, sum_log, one_log);
rkyv_codec!(
    Log100Codec,
    model::Log<100>,
    ArchivedLog<100>,
    sum_log,
    one_log
);
rkyv_codec!(
    Log10kCodec,
    model::Log<10_000>,
    ArchivedLog<10_000>,
    sum_log,
    one_log
);
rkyv_codec!(
    Mesh100Codec,
    model::Mesh<100>,
    ArchivedMesh<100>,
    sum_mesh,
    one_mesh
);
rkyv_codec!(
    Mesh10kCodec,
    model::Mesh<10_000>,
    ArchivedMesh<10_000>,
    sum_mesh,
    one_mesh
);
rkyv_codec!(
    Mesh100kCodec,
    model::Mesh<100_000>,
    ArchivedMesh<100_000>,
    sum_mesh,
    one_mesh
);
rkyv_codec!(
    Order1Codec,
    model::Order<1>,
    ArchivedOrder<1>,
    sum_order,
    one_order
);
rkyv_codec!(
    Order20Codec,
    model::Order<20>,
    ArchivedOrder<20>,
    sum_order,
    one_order
);
rkyv_codec!(
    Order1kCodec,
    model::Order<1_000>,
    ArchivedOrder<1_000>,
    sum_order,
    one_order
);

fn sum_wide<const P: usize>(wide: &model::ArchivedWide<P>) -> u64 {
    wide.fields.iter().fold(SEED, |h: u64, field| {
        mix_option(h, field.as_ref().map(|value| u64::from(value.to_native())))
    })
}

fn one_wide<const P: usize>(wide: &model::ArchivedWide<P>) -> u64 {
    wide.fields[model::Wide::<P>::READ_INDEX]
        .as_ref()
        .map_or(0, |value| u64::from(value.to_native()))
}

rkyv_codec!(
    Wide2Codec,
    model::Wide<2>,
    model::ArchivedWide<2>,
    sum_wide,
    one_wide
);
rkyv_codec!(
    Wide8Codec,
    model::Wide<8>,
    model::ArchivedWide<8>,
    sum_wide,
    one_wide
);
rkyv_codec!(
    Wide32Codec,
    model::Wide<32>,
    model::ArchivedWide<32>,
    sum_wide,
    one_wide
);
