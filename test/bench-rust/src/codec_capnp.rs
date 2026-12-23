//! Cap'n Proto, with the `capnp` crate and the code `capnpc-rust` generates.
//!
//! A message is built straight from the data of the benchmark, in a scratch space that is
//! reused, and then written to a buffer that is reused.
//!
//! Cap'n Proto has no pass that validates a message. A reader checks each pointer as it follows
//! it, so `read all` is as checked as a read gets. A text is only checked to be UTF-8 when it is
//! read as a `str`: `read all` does that, and `read all trusted` reads the bytes of each text.

use crate::bench_capnp as cp;
use crate::harness::Codec;
use crate::model;
use crate::model::{SEED, mix, mix_bytes, mix_option, mix_vec3};
use capnp::message::{Allocator, Builder, HeapAllocator, Reader, ReaderOptions};
use capnp::serialize::NoAllocSliceSegments;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::ptr::NonNull;

/// A reusable scratch allocator that owns its first segment without leaking it.
pub(crate) struct OwnedScratchAllocator {
    scratch: Vec<capnp::Word>,
    scratch_allocated: bool,
    fallback: HeapAllocator,
}

impl OwnedScratchAllocator {
    /// Creates an allocator with a zeroed scratch space of `words` 8-byte words.
    pub(crate) fn new(words: usize) -> Self {
        Self {
            scratch: capnp::Word::allocate_zeroed_vec(words),
            scratch_allocated: false,
            fallback: HeapAllocator::new(),
        }
    }
}

unsafe impl Allocator for OwnedScratchAllocator {
    fn allocate_segment(&mut self, minimum_size: u32) -> (NonNull<u8>, u32) {
        if (minimum_size as usize) <= self.scratch.len() && !self.scratch_allocated {
            self.scratch_allocated = true;
            let bytes: &mut [u8] = capnp::Word::words_to_bytes_mut(self.scratch.as_mut_slice());
            (
                NonNull::new(bytes.as_mut_ptr()).unwrap(),
                u32::try_from(self.scratch.len()).unwrap(),
            )
        } else {
            self.fallback.allocate_segment(minimum_size)
        }
    }

    unsafe fn deallocate_segment(&mut self, ptr: NonNull<u8>, word_size: u32, words_used: u32) {
        let seg_ptr: *mut u8 =
            capnp::Word::words_to_bytes_mut(self.scratch.as_mut_slice()).as_mut_ptr();
        if ptr.as_ptr() == seg_ptr {
            // Rezero only the words that may have been written.
            unsafe {
                std::ptr::write_bytes(seg_ptr, 0u8, (words_used as usize) * 8);
            }
            self.scratch_allocated = false;
        } else {
            unsafe {
                self.fallback.deallocate_segment(ptr, word_size, words_used);
            }
        }
    }
}

/// How a text is read.
trait Text {
    /// Folds the `text` into the checksum `h`.
    fn mix(h: u64, text: capnp::text::Reader<'_>) -> u64;
}

/// Reads a text as a `str`, which checks that it is UTF-8.
struct Checked;

impl Text for Checked {
    #[inline(always)]
    fn mix(h: u64, text: capnp::text::Reader<'_>) -> u64 {
        mix_bytes(h, text.to_str().unwrap().as_bytes())
    }
}

/// Reads a text as its bytes.
struct Trusted;

impl Text for Trusted {
    #[inline(always)]
    fn mix(h: u64, text: capnp::text::Reader<'_>) -> u64 {
        mix_bytes(h, text.as_bytes())
    }
}

/// Opens the message in the `bytes`, which reads its segment table.
fn open(bytes: &[u8]) -> Reader<NoAllocSliceSegments<'_>> {
    let mut slice: &[u8] = bytes;
    capnp::serialize::read_message_from_flat_slice_no_alloc(&mut slice, ReaderOptions::new())
        .unwrap()
}

/// Gets the owned text of the `reader`.
fn owned(reader: capnp::Result<capnp::text::Reader<'_>>) -> String {
    reader.unwrap().to_string().unwrap()
}

fn build_small<A: Allocator>(message: &mut Builder<A>, model: &model::Small) {
    let mut small: cp::small::Builder<'_> = message.init_root();
    small.set_id(model.id);
    small.set_user_id(model.user_id);
    small.set_created(model.created);
    small.set_name(model.name.as_str());
    small.set_email(model.email.as_str());
    small.set_role(match model.role {
        model::Role::Guest => cp::Role::Guest,
        model::Role::Member => cp::Role::Member,
        model::Role::Admin => cp::Role::Admin,
    });
    small.set_active(model.active);
    let mut age = small.get_age();
    match model.age {
        Some(value) => age.set_some(value),
        None => age.set_none(()),
    }
}

fn small_age(small: cp::small::Reader<'_>) -> Option<u32> {
    match small.get_age().which().unwrap() {
        cp::small::age::None(()) => None,
        cp::small::age::Some(value) => Some(value),
    }
}

fn sum_small<T: Text>(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let small: cp::small::Reader<'_> = message.get_root().unwrap();
    let mut h: u64 = SEED;
    h = mix(h, small.get_id());
    h = mix(h, u64::from(small.get_user_id()));
    h = mix(h, small.get_created() as u64);
    h = T::mix(h, small.get_name().unwrap());
    h = T::mix(h, small.get_email().unwrap());
    h = mix(h, small.get_role().unwrap() as u64 + 1);
    h = mix(h, u64::from(small.get_active()));
    mix_option(h, small_age(small).map(u64::from))
}

fn one_small(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let small: cp::small::Reader<'_> = message.get_root().unwrap();
    small.get_email().unwrap().len() as u64
}

fn decode_small(message: &Reader<NoAllocSliceSegments<'_>>) -> model::Small {
    let small: cp::small::Reader<'_> = message.get_root().unwrap();
    model::Small {
        id: small.get_id(),
        user_id: small.get_user_id(),
        created: small.get_created(),
        name: owned(small.get_name()),
        email: owned(small.get_email()),
        role: match small.get_role().unwrap() {
            cp::Role::Guest => model::Role::Guest,
            cp::Role::Member => model::Role::Member,
            cp::Role::Admin => model::Role::Admin,
        },
        active: small.get_active(),
        age: small_age(small),
    }
}

fn build_log<A: Allocator, const N: usize>(message: &mut Builder<A>, model: &model::Log<N>) {
    let log: cp::log::Builder<'_> = message.init_root();
    let mut entries = log.init_entries(model.entries.len() as u32);
    for (index, source) in model.entries.iter().enumerate() {
        let mut entry: cp::log_entry::Builder<'_> = entries.reborrow().get(index as u32);
        entry.set_timestamp(source.timestamp);
        entry.set_address(source.address.as_str());
        entry.set_method(source.method.as_str());
        entry.set_path(source.path.as_str());
        entry.set_status(source.status);
        entry.set_size(source.size);
        entry.set_user_agent(source.user_agent.as_str());
    }
}

fn sum_log<T: Text>(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let log: cp::log::Reader<'_> = message.get_root().unwrap();
    let entries = log.get_entries().unwrap();
    let mut h: u64 = mix(SEED, u64::from(entries.len()));
    for entry in entries.iter() {
        h = mix(h, entry.get_timestamp() as u64);
        h = T::mix(h, entry.get_address().unwrap());
        h = T::mix(h, entry.get_method().unwrap());
        h = T::mix(h, entry.get_path().unwrap());
        h = mix(h, u64::from(entry.get_status()));
        h = mix(h, u64::from(entry.get_size()));
        h = T::mix(h, entry.get_user_agent().unwrap());
    }
    h
}

fn one_log(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let log: cp::log::Reader<'_> = message.get_root().unwrap();
    let entries = log.get_entries().unwrap();
    let entry: cp::log_entry::Reader<'_> =
        entries.get(model::read_index(entries.len() as usize) as u32);
    mix(
        u64::from(entry.get_status()),
        entry.get_path().unwrap().len() as u64,
    )
}

fn decode_log<const N: usize>(message: &Reader<NoAllocSliceSegments<'_>>) -> model::Log<N> {
    let log: cp::log::Reader<'_> = message.get_root().unwrap();
    model::Log {
        entries: log
            .get_entries()
            .unwrap()
            .iter()
            .map(|entry| model::LogEntry {
                timestamp: entry.get_timestamp(),
                address: owned(entry.get_address()),
                method: owned(entry.get_method()),
                path: owned(entry.get_path()),
                status: entry.get_status(),
                size: entry.get_size(),
                user_agent: owned(entry.get_user_agent()),
            })
            .collect(),
    }
}

/// Sets the 3 floats of a point of a triangle, which is a group of the triangle.
macro_rules! set_point {
    ($triangle:expr, $get:ident, $point:expr) => {{
        let mut point = $triangle.reborrow().$get();
        point.set_x($point.x);
        point.set_y($point.y);
        point.set_z($point.z);
    }};
}

/// Gets a point of a triangle as the point of the model.
macro_rules! get_point {
    ($triangle:expr, $get:ident) => {{
        let point = $triangle.$get();
        model::Vec3 {
            x: point.get_x(),
            y: point.get_y(),
            z: point.get_z(),
        }
    }};
}

fn build_mesh<A: Allocator, const N: usize>(message: &mut Builder<A>, model: &model::Mesh<N>) {
    let mesh: cp::mesh::Builder<'_> = message.init_root();
    let mut triangles = mesh.init_triangles(model.triangles.len() as u32);
    for (index, source) in model.triangles.iter().enumerate() {
        let mut triangle: cp::triangle::Builder<'_> = triangles.reborrow().get(index as u32);
        set_point!(triangle, get_v0, source.v0);
        set_point!(triangle, get_v1, source.v1);
        set_point!(triangle, get_v2, source.v2);
        set_point!(triangle, get_normal, source.normal);
    }
}

fn to_triangle(triangle: cp::triangle::Reader<'_>) -> model::Triangle {
    model::Triangle {
        v0: get_point!(triangle, get_v0),
        v1: get_point!(triangle, get_v1),
        v2: get_point!(triangle, get_v2),
        normal: get_point!(triangle, get_normal),
    }
}

fn sum_mesh<T: Text>(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let mesh: cp::mesh::Reader<'_> = message.get_root().unwrap();
    let triangles = mesh.get_triangles().unwrap();
    let mut h: u64 = mix(SEED, u64::from(triangles.len()));
    for triangle in triangles.iter() {
        let triangle: model::Triangle = to_triangle(triangle);
        h = mix_vec3(h, triangle.v0.x, triangle.v0.y, triangle.v0.z);
        h = mix_vec3(h, triangle.v1.x, triangle.v1.y, triangle.v1.z);
        h = mix_vec3(h, triangle.v2.x, triangle.v2.y, triangle.v2.z);
        h = mix_vec3(h, triangle.normal.x, triangle.normal.y, triangle.normal.z);
    }
    h
}

fn one_mesh(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let mesh: cp::mesh::Reader<'_> = message.get_root().unwrap();
    let triangles = mesh.get_triangles().unwrap();
    let triangle: cp::triangle::Reader<'_> =
        triangles.get(model::read_index(triangles.len() as usize) as u32);
    u64::from(triangle.get_normal().get_z().to_bits())
}

fn decode_mesh<const N: usize>(message: &Reader<NoAllocSliceSegments<'_>>) -> model::Mesh<N> {
    let mesh: cp::mesh::Reader<'_> = message.get_root().unwrap();
    model::Mesh {
        triangles: mesh
            .get_triangles()
            .unwrap()
            .iter()
            .map(to_triangle)
            .collect(),
    }
}

fn build_order<A: Allocator, const N: usize>(message: &mut Builder<A>, model: &model::Order<N>) {
    let mut order: cp::order::Builder<'_> = message.init_root();
    order.set_id(model.id);
    {
        let mut customer: cp::customer::Builder<'_> = order.reborrow().init_customer();
        customer.set_id(model.customer.id);
        customer.set_name(model.customer.name.as_str());
        customer.set_email(model.customer.email.as_str());
        let mut address: cp::address::Builder<'_> = customer.init_address();
        address.set_street(model.customer.address.street.as_str());
        address.set_city(model.customer.address.city.as_str());
        address.set_zip(model.customer.address.zip.as_str());
        address.set_country(model.customer.address.country.as_str());
    }
    {
        let mut items = order.reborrow().init_items(model.items.len() as u32);
        for (index, source) in model.items.iter().enumerate() {
            let mut item: cp::line_item::Builder<'_> = items.reborrow().get(index as u32);
            item.set_sku(source.sku.as_str());
            item.set_description(source.description.as_str());
            item.set_quantity(source.quantity);
            item.set_unit_price(source.unit_price);
            let mut discount = item.get_discount();
            match source.discount {
                Some(value) => discount.set_some(value),
                None => discount.set_none(()),
            }
        }
    }
    {
        let mut attributes = order
            .reborrow()
            .init_attributes(model.attributes.len() as u32);
        for (index, (key, value)) in model.attributes.iter().enumerate() {
            let mut attribute: cp::attribute::Builder<'_> = attributes.reborrow().get(index as u32);
            attribute.set_key(key.as_str());
            attribute.set_value(value.as_str());
        }
    }
    order.set_status(match model.status {
        model::Status::Pending => cp::Status::Pending,
        model::Status::Paid => cp::Status::Paid,
        model::Status::Shipped => cp::Status::Shipped,
        model::Status::Cancelled => cp::Status::Cancelled,
    });
    {
        let mut payment = order.reborrow().get_payment();
        match &model.payment {
            model::Payment::Card { network, last4 } => {
                let mut card: cp::card::Builder<'_> = payment.init_card();
                card.set_network(network.as_str());
                card.set_last4(*last4);
            }
            model::Payment::Bank(iban) => payment.set_bank(iban.as_str()),
            model::Payment::Cash(amount) => payment.set_cash(*amount),
        }
    }
    order.set_created(model.created);
    let mut notes = order.get_notes();
    match &model.notes {
        Some(text) => notes.set_some(text.as_str()),
        None => notes.set_none(()),
    }
}

fn item_discount(item: cp::line_item::Reader<'_>) -> Option<u32> {
    match item.get_discount().which().unwrap() {
        cp::line_item::discount::None(()) => None,
        cp::line_item::discount::Some(value) => Some(value),
    }
}

fn sum_order<T: Text>(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let order: cp::order::Reader<'_> = message.get_root().unwrap();
    let mut h: u64 = mix(SEED, order.get_id());
    let customer: cp::customer::Reader<'_> = order.get_customer().unwrap();
    h = mix(h, customer.get_id());
    h = T::mix(h, customer.get_name().unwrap());
    h = T::mix(h, customer.get_email().unwrap());
    let address: cp::address::Reader<'_> = customer.get_address().unwrap();
    h = T::mix(h, address.get_street().unwrap());
    h = T::mix(h, address.get_city().unwrap());
    h = T::mix(h, address.get_zip().unwrap());
    h = T::mix(h, address.get_country().unwrap());
    let items = order.get_items().unwrap();
    h = mix(h, u64::from(items.len()));
    for item in items.iter() {
        h = T::mix(h, item.get_sku().unwrap());
        h = T::mix(h, item.get_description().unwrap());
        h = mix(h, u64::from(item.get_quantity()));
        h = mix(h, item.get_unit_price() as u64);
        h = mix_option(h, item_discount(item).map(u64::from));
    }
    let attributes = order.get_attributes().unwrap();
    h = mix(h, u64::from(attributes.len()));
    for attribute in attributes.iter() {
        h = T::mix(h, attribute.get_key().unwrap());
        h = T::mix(h, attribute.get_value().unwrap());
    }
    h = mix(h, order.get_status().unwrap() as u64 + 1);
    match order.get_payment().which().unwrap() {
        cp::order::payment::Card(card) => {
            let card: cp::card::Reader<'_> = card.unwrap();
            h = mix(h, 1);
            h = T::mix(h, card.get_network().unwrap());
            h = mix(h, u64::from(card.get_last4()));
        }
        cp::order::payment::Bank(iban) => {
            h = mix(h, 2);
            h = T::mix(h, iban.unwrap());
        }
        cp::order::payment::Cash(amount) => {
            h = mix(h, 3);
            h = mix(h, amount as u64);
        }
    }
    h = mix(h, order.get_created() as u64);
    match order.get_notes().which().unwrap() {
        cp::order::notes::Some(notes) => T::mix(mix(h, 1), notes.unwrap()),
        cp::order::notes::None(()) => mix(h, 0),
    }
}

/// Reads one line item and looks up one attribute.
///
/// # Note
/// - Cap'n Proto has no map, so the attribute is found by a scan of the list.
fn one_order(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let order: cp::order::Reader<'_> = message.get_root().unwrap();
    let key: &str = black_box(model::ORDER_READ_KEY);
    let items = order.get_items().unwrap();
    let quantity: u32 = items
        .get(model::read_index(items.len() as usize) as u32)
        .get_quantity();
    let priority: usize = order
        .get_attributes()
        .unwrap()
        .iter()
        .find(|attribute| attribute.get_key().unwrap().as_bytes() == key.as_bytes())
        .map(|attribute| attribute.get_value().unwrap().len())
        .unwrap();
    mix(u64::from(quantity), priority as u64)
}

fn decode_order<const N: usize>(message: &Reader<NoAllocSliceSegments<'_>>) -> model::Order<N> {
    let order: cp::order::Reader<'_> = message.get_root().unwrap();
    let customer: cp::customer::Reader<'_> = order.get_customer().unwrap();
    let address: cp::address::Reader<'_> = customer.get_address().unwrap();
    let attributes: BTreeMap<String, String> = order
        .get_attributes()
        .unwrap()
        .iter()
        .map(|attribute| (owned(attribute.get_key()), owned(attribute.get_value())))
        .collect();
    model::Order {
        id: order.get_id(),
        customer: model::Customer {
            id: customer.get_id(),
            name: owned(customer.get_name()),
            email: owned(customer.get_email()),
            address: model::Address {
                street: owned(address.get_street()),
                city: owned(address.get_city()),
                zip: owned(address.get_zip()),
                country: owned(address.get_country()),
            },
        },
        items: order
            .get_items()
            .unwrap()
            .iter()
            .map(|item| model::LineItem {
                sku: owned(item.get_sku()),
                description: owned(item.get_description()),
                quantity: item.get_quantity(),
                unit_price: item.get_unit_price(),
                discount: item_discount(item),
            })
            .collect(),
        attributes,
        status: match order.get_status().unwrap() {
            cp::Status::Pending => model::Status::Pending,
            cp::Status::Paid => model::Status::Paid,
            cp::Status::Shipped => model::Status::Shipped,
            cp::Status::Cancelled => model::Status::Cancelled,
        },
        payment: match order.get_payment().which().unwrap() {
            cp::order::payment::Card(card) => {
                let card: cp::card::Reader<'_> = card.unwrap();
                model::Payment::Card {
                    network: owned(card.get_network()),
                    last4: card.get_last4(),
                }
            }
            cp::order::payment::Bank(iban) => model::Payment::Bank(owned(iban)),
            cp::order::payment::Cash(amount) => model::Payment::Cash(amount),
        },
        created: order.get_created(),
        notes: match order.get_notes().which().unwrap() {
            cp::order::notes::Some(notes) => Some(owned(notes)),
            cp::order::notes::None(()) => None,
        },
    }
}

/// Defines the codec of a dataset.
///
/// # Note
/// - The encoded bytes are kept in words, since a reader needs them aligned to 8 bytes.
/// - There is no `validate` and no `decode trusted`, since a reader always checks as it reads.
/// - `read all trusted` reads each text as bytes, so only a dataset that `$has_text` has one.
/// - `decode` converts to the owned values of the benchmark's own data, since the crate has no
///   owned types.
macro_rules! capnp_codec {
    ($name:ident, $model:ty, $build:path, $sum:ident, $read_one:path, $decode:path, $has_text:literal) => {
        pub struct $name {
            model: $model,
            allocator: OwnedScratchAllocator,
            words: Vec<capnp::Word>,
            len: usize,
            buffer: Vec<u8>,
            packed: Vec<u8>,
        }

        impl $name {
            /// Gets the encoded bytes, which are aligned to 8 bytes.
            fn aligned(&self) -> &[u8] {
                &capnp::Word::words_to_bytes(self.words.as_slice())[..self.len]
            }
        }

        impl Codec<$model> for $name {
            const FORMAT: &'static str = "capnp";

            fn new(model: &$model) -> Self {
                // the message is built twice: once to learn its size, and then into one segment
                // of that size, which is how a writer that knows its size builds a message
                let mut sizing: Builder<capnp::message::HeapAllocator> = Builder::new_default();
                $build(&mut sizing, model);
                let size: usize = capnp::serialize::compute_serialized_size_in_words(&sizing);
                let mut message: Builder<capnp::message::HeapAllocator> = Builder::new(
                    capnp::message::HeapAllocator::new().first_segment_words(size as u32 + 16),
                );
                $build(&mut message, model);
                let bytes: Vec<u8> = capnp::serialize::write_message_to_words(&message);
                let mut packed: Vec<u8> = Vec::default();
                capnp::serialize_packed::write_message(&mut packed, &message).unwrap();

                let mut words: Vec<capnp::Word> =
                    capnp::Word::allocate_zeroed_vec(bytes.len().div_ceil(8));
                capnp::Word::words_to_bytes_mut(words.as_mut_slice())[..bytes.len()]
                    .copy_from_slice(bytes.as_slice());

                let allocator: OwnedScratchAllocator = OwnedScratchAllocator::new(words.len() + 16);
                Self {
                    model: model.clone(),
                    allocator,
                    words,
                    len: bytes.len(),
                    buffer: Vec::with_capacity(bytes.len()),
                    packed,
                }
            }

            fn bytes(&self) -> &[u8] {
                self.aligned()
            }

            fn extra_sizes(&self) -> Vec<(&'static str, Vec<u8>)> {
                vec![("capnp (packed)", self.packed.clone())]
            }

            fn encode(&mut self) -> usize {
                let mut message: Builder<&mut OwnedScratchAllocator> =
                    Builder::new(&mut self.allocator);
                $build(&mut message, black_box(&self.model));
                self.buffer.clear();
                capnp::serialize::write_message(&mut self.buffer, &message).unwrap();
                black_box(self.buffer.as_slice());
                self.buffer.len()
            }

            fn encoded(&self) -> &[u8] {
                self.buffer.as_slice()
            }

            fn decode_bytes(&self, bytes: &[u8]) -> Option<u64> {
                let decoded: $model = $decode(&open(black_box(bytes)));
                black_box(&decoded);
                Some(1)
            }

            fn check_decode(&self, model: &$model) {
                assert_eq!(self.buffer.as_slice(), self.aligned(), "capnp: encode");
                assert_eq!(&$decode(&open(self.aligned())), model, "capnp: decode");
            }

            fn read_all(&self) -> Option<u64> {
                Some($sum::<Checked>(&open(black_box(self.aligned()))))
            }

            fn read_all_trusted(&self) -> Option<u64> {
                $has_text.then(|| $sum::<Trusted>(&open(black_box(self.aligned()))))
            }

            fn read_one(&self) -> Option<u64> {
                Some($read_one(&open(black_box(self.aligned()))))
            }
        }
    };
}

capnp_codec!(
    SmallCodec,
    model::Small,
    build_small,
    sum_small,
    one_small,
    decode_small,
    true
);
capnp_codec!(
    Log1Codec,
    model::Log<1>,
    build_log,
    sum_log,
    one_log,
    decode_log,
    true
);
capnp_codec!(
    Log100Codec,
    model::Log<100>,
    build_log,
    sum_log,
    one_log,
    decode_log,
    true
);
capnp_codec!(
    Log10kCodec,
    model::Log<10_000>,
    build_log,
    sum_log,
    one_log,
    decode_log,
    true
);
capnp_codec!(
    Mesh100Codec,
    model::Mesh<100>,
    build_mesh,
    sum_mesh,
    one_mesh,
    decode_mesh,
    false
);
capnp_codec!(
    Mesh10kCodec,
    model::Mesh<10_000>,
    build_mesh,
    sum_mesh,
    one_mesh,
    decode_mesh,
    false
);
capnp_codec!(
    Mesh100kCodec,
    model::Mesh<100_000>,
    build_mesh,
    sum_mesh,
    one_mesh,
    decode_mesh,
    false
);
capnp_codec!(
    Order1Codec,
    model::Order<1>,
    build_order,
    sum_order,
    one_order,
    decode_order,
    true
);
capnp_codec!(
    Order20Codec,
    model::Order<20>,
    build_order,
    sum_order,
    one_order,
    decode_order,
    true
);
capnp_codec!(
    Order1kCodec,
    model::Order<1_000>,
    build_order,
    sum_order,
    one_order,
    decode_order,
    true
);

fn build_wide<A: Allocator, const P: usize>(message: &mut Builder<A>, model: &model::Wide<P>) {
    let mut wide: cp::wide::Builder<'_> = message.init_root();
    {
        let mut field = wide.reborrow().get_f01();
        match model.fields[0] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f02();
        match model.fields[1] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f03();
        match model.fields[2] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f04();
        match model.fields[3] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f05();
        match model.fields[4] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f06();
        match model.fields[5] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f07();
        match model.fields[6] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f08();
        match model.fields[7] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f09();
        match model.fields[8] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f10();
        match model.fields[9] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f11();
        match model.fields[10] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f12();
        match model.fields[11] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f13();
        match model.fields[12] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f14();
        match model.fields[13] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f15();
        match model.fields[14] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f16();
        match model.fields[15] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f17();
        match model.fields[16] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f18();
        match model.fields[17] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f19();
        match model.fields[18] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f20();
        match model.fields[19] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f21();
        match model.fields[20] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f22();
        match model.fields[21] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f23();
        match model.fields[22] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f24();
        match model.fields[23] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f25();
        match model.fields[24] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f26();
        match model.fields[25] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f27();
        match model.fields[26] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f28();
        match model.fields[27] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f29();
        match model.fields[28] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f30();
        match model.fields[29] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f31();
        match model.fields[30] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
    {
        let mut field = wide.reborrow().get_f32();
        match model.fields[31] {
            Some(value) => field.set_some(value),
            None => field.set_none(()),
        }
    }
}

/// Gets every field of the `wide` struct.
fn wide_fields(wide: cp::wide::Reader<'_>) -> [Option<u32>; 32] {
    [
        match wide.get_f01().which().unwrap() {
            cp::wide::f01::None(()) => None,
            cp::wide::f01::Some(value) => Some(value),
        },
        match wide.get_f02().which().unwrap() {
            cp::wide::f02::None(()) => None,
            cp::wide::f02::Some(value) => Some(value),
        },
        match wide.get_f03().which().unwrap() {
            cp::wide::f03::None(()) => None,
            cp::wide::f03::Some(value) => Some(value),
        },
        match wide.get_f04().which().unwrap() {
            cp::wide::f04::None(()) => None,
            cp::wide::f04::Some(value) => Some(value),
        },
        match wide.get_f05().which().unwrap() {
            cp::wide::f05::None(()) => None,
            cp::wide::f05::Some(value) => Some(value),
        },
        match wide.get_f06().which().unwrap() {
            cp::wide::f06::None(()) => None,
            cp::wide::f06::Some(value) => Some(value),
        },
        match wide.get_f07().which().unwrap() {
            cp::wide::f07::None(()) => None,
            cp::wide::f07::Some(value) => Some(value),
        },
        match wide.get_f08().which().unwrap() {
            cp::wide::f08::None(()) => None,
            cp::wide::f08::Some(value) => Some(value),
        },
        match wide.get_f09().which().unwrap() {
            cp::wide::f09::None(()) => None,
            cp::wide::f09::Some(value) => Some(value),
        },
        match wide.get_f10().which().unwrap() {
            cp::wide::f10::None(()) => None,
            cp::wide::f10::Some(value) => Some(value),
        },
        match wide.get_f11().which().unwrap() {
            cp::wide::f11::None(()) => None,
            cp::wide::f11::Some(value) => Some(value),
        },
        match wide.get_f12().which().unwrap() {
            cp::wide::f12::None(()) => None,
            cp::wide::f12::Some(value) => Some(value),
        },
        match wide.get_f13().which().unwrap() {
            cp::wide::f13::None(()) => None,
            cp::wide::f13::Some(value) => Some(value),
        },
        match wide.get_f14().which().unwrap() {
            cp::wide::f14::None(()) => None,
            cp::wide::f14::Some(value) => Some(value),
        },
        match wide.get_f15().which().unwrap() {
            cp::wide::f15::None(()) => None,
            cp::wide::f15::Some(value) => Some(value),
        },
        match wide.get_f16().which().unwrap() {
            cp::wide::f16::None(()) => None,
            cp::wide::f16::Some(value) => Some(value),
        },
        match wide.get_f17().which().unwrap() {
            cp::wide::f17::None(()) => None,
            cp::wide::f17::Some(value) => Some(value),
        },
        match wide.get_f18().which().unwrap() {
            cp::wide::f18::None(()) => None,
            cp::wide::f18::Some(value) => Some(value),
        },
        match wide.get_f19().which().unwrap() {
            cp::wide::f19::None(()) => None,
            cp::wide::f19::Some(value) => Some(value),
        },
        match wide.get_f20().which().unwrap() {
            cp::wide::f20::None(()) => None,
            cp::wide::f20::Some(value) => Some(value),
        },
        match wide.get_f21().which().unwrap() {
            cp::wide::f21::None(()) => None,
            cp::wide::f21::Some(value) => Some(value),
        },
        match wide.get_f22().which().unwrap() {
            cp::wide::f22::None(()) => None,
            cp::wide::f22::Some(value) => Some(value),
        },
        match wide.get_f23().which().unwrap() {
            cp::wide::f23::None(()) => None,
            cp::wide::f23::Some(value) => Some(value),
        },
        match wide.get_f24().which().unwrap() {
            cp::wide::f24::None(()) => None,
            cp::wide::f24::Some(value) => Some(value),
        },
        match wide.get_f25().which().unwrap() {
            cp::wide::f25::None(()) => None,
            cp::wide::f25::Some(value) => Some(value),
        },
        match wide.get_f26().which().unwrap() {
            cp::wide::f26::None(()) => None,
            cp::wide::f26::Some(value) => Some(value),
        },
        match wide.get_f27().which().unwrap() {
            cp::wide::f27::None(()) => None,
            cp::wide::f27::Some(value) => Some(value),
        },
        match wide.get_f28().which().unwrap() {
            cp::wide::f28::None(()) => None,
            cp::wide::f28::Some(value) => Some(value),
        },
        match wide.get_f29().which().unwrap() {
            cp::wide::f29::None(()) => None,
            cp::wide::f29::Some(value) => Some(value),
        },
        match wide.get_f30().which().unwrap() {
            cp::wide::f30::None(()) => None,
            cp::wide::f30::Some(value) => Some(value),
        },
        match wide.get_f31().which().unwrap() {
            cp::wide::f31::None(()) => None,
            cp::wide::f31::Some(value) => Some(value),
        },
        match wide.get_f32().which().unwrap() {
            cp::wide::f32::None(()) => None,
            cp::wide::f32::Some(value) => Some(value),
        },
    ]
}

fn sum_wide<T: Text>(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let wide: cp::wide::Reader<'_> = message.get_root().unwrap();
    wide_fields(wide)
        .iter()
        .fold(SEED, |h: u64, field: &Option<u32>| {
            mix_option(h, field.map(u64::from))
        })
}

fn one_wide(message: &Reader<NoAllocSliceSegments<'_>>) -> u64 {
    let wide: cp::wide::Reader<'_> = message.get_root().unwrap();
    match wide.get_f20().which().unwrap() {
        cp::wide::f20::None(()) => 0,
        cp::wide::f20::Some(value) => u64::from(value),
    }
}

fn decode_wide<const P: usize>(message: &Reader<NoAllocSliceSegments<'_>>) -> model::Wide<P> {
    let wide: cp::wide::Reader<'_> = message.get_root().unwrap();
    model::Wide {
        fields: wide_fields(wide),
    }
}

capnp_codec!(
    Wide2Codec,
    model::Wide<2>,
    build_wide,
    sum_wide,
    one_wide,
    decode_wide::<2>,
    false
);
capnp_codec!(
    Wide8Codec,
    model::Wide<8>,
    build_wide,
    sum_wide,
    one_wide,
    decode_wide::<8>,
    false
);
capnp_codec!(
    Wide32Codec,
    model::Wide<32>,
    build_wide,
    sum_wide,
    one_wide,
    decode_wide::<32>,
    false
);
