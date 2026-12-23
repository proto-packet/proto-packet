//! The time to get from the data of a program to encoded bytes, which is more than the time to
//! encode a native value that is already built.

use crate::codec_pp::{message, structure};
use crate::harness::Harness;
use crate::model::{self, Model};
use crate::pp::Encode;
use proto_packet::build::{List, Map};
use std::hint::black_box;

/// Measures building the native value of the `model` with the `build` function, and building it
/// and encoding it.
fn measure<M, N>(
    harness: &Harness,
    name: &'static str,
    model: &M,
    build: fn(&M) -> N,
    rows: &mut Vec<(String, f64)>,
) where
    N: Encode,
{
    let native: N = build(model);
    let len: usize = native.encoded_len().unwrap();
    let mut buffer: Vec<u8> = vec![0; len];
    rows.push((
        format!("{name}: encode a native value that is already built"),
        harness.measure(|| {
            let len: usize = black_box(&native)
                .encode_to_slice(buffer.as_mut_slice())
                .unwrap();
            black_box(buffer.as_slice());
            len
        }),
    ));
    rows.push((
        format!("{name}: build the native value from the data of the program"),
        harness.measure(|| build(black_box(model))),
    ));
    rows.push((
        format!("{name}: build the native value & encode it"),
        harness.measure(|| {
            let native: N = build(black_box(model));
            let len: usize = native.encode_to_slice(buffer.as_mut_slice()).unwrap();
            black_box(buffer.as_slice());
            len
        }),
    ));
}

/// A hand-written builder of the small message: its fields as borrowed data, which is written
/// with no native value.
struct SmallNew<'a> {
    id: Option<u64>,
    user_id: Option<u32>,
    created: Option<proto_packet::types::Millitime>,
    name: Option<&'a str>,
    email: Option<&'a str>,
    role: Option<crate::pp_message::small::Role>,
    active: Option<bool>,
    age: Option<u32>,
}

impl SmallNew<'_> {
    /// Encodes the fields to the `target`. Returns the length.
    #[inline(always)]
    fn encode(&self, target: &mut [u8]) -> usize {
        use proto_packet::support::{MessageEncoder, MessageLen};
        use std::num::NonZeroU16;

        let mut len: MessageLen = MessageLen::default();
        len.add_field(const { NonZeroU16::new(1).unwrap() }, self.id.as_ref())
            .unwrap();
        len.add_field(const { NonZeroU16::new(2).unwrap() }, self.user_id.as_ref())
            .unwrap();
        len.add_field(const { NonZeroU16::new(3).unwrap() }, self.created.as_ref())
            .unwrap();
        len.add_field(const { NonZeroU16::new(4).unwrap() }, self.name)
            .unwrap();
        len.add_field(const { NonZeroU16::new(5).unwrap() }, self.email)
            .unwrap();
        len.add_field(const { NonZeroU16::new(6).unwrap() }, self.role.as_ref())
            .unwrap();
        len.add_field(const { NonZeroU16::new(7).unwrap() }, self.active.as_ref())
            .unwrap();
        len.add_field(const { NonZeroU16::new(8).unwrap() }, self.age.as_ref())
            .unwrap();
        assert!(len.encoded_len().unwrap() <= target.len());

        let count: usize = usize::from(self.id.is_some())
            + usize::from(self.user_id.is_some())
            + usize::from(self.created.is_some())
            + usize::from(self.name.is_some())
            + usize::from(self.email.is_some())
            + usize::from(self.role.is_some())
            + usize::from(self.active.is_some())
            + usize::from(self.age.is_some());
        unsafe {
            let mut encoder: MessageEncoder<'_> = MessageEncoder::new(target, count, 0);
            encoder.encode_field(const { NonZeroU16::new(1).unwrap() }, self.id.as_ref());
            encoder.encode_field(const { NonZeroU16::new(2).unwrap() }, self.user_id.as_ref());
            encoder.encode_field(const { NonZeroU16::new(3).unwrap() }, self.created.as_ref());
            encoder.encode_field(const { NonZeroU16::new(4).unwrap() }, self.name);
            encoder.encode_field(const { NonZeroU16::new(5).unwrap() }, self.email);
            encoder.encode_field(const { NonZeroU16::new(6).unwrap() }, self.role.as_ref());
            encoder.encode_field(const { NonZeroU16::new(7).unwrap() }, self.active.as_ref());
            encoder.encode_field(const { NonZeroU16::new(8).unwrap() }, self.age.as_ref());
            encoder.finish()
        }
    }
}

/// Measures the hand-written builder of the small message.
fn measure_small_new(harness: &Harness, model: &model::Small, rows: &mut Vec<(String, f64)>) {
    use crate::pp_message::small::Role;

    let expected: Vec<u8> = message::to_small_message(model).encode_as_vec().unwrap();
    let mut buffer: Vec<u8> = vec![0; expected.len()];
    let build = |model: &model::Small, target: &mut [u8]| -> usize {
        SmallNew {
            id: Some(model.id),
            user_id: Some(model.user_id),
            created: Some(proto_packet::types::Millitime::new(model.created)),
            name: Some(model.name.as_str()),
            email: Some(model.email.as_str()),
            role: Some(match model.role {
                model::Role::Guest => Role::Guest,
                model::Role::Member => Role::Member,
                model::Role::Admin => Role::Admin,
            }),
            active: Some(model.active),
            age: model.age,
        }
        .encode(target)
    };
    assert_eq!(build(model, buffer.as_mut_slice()), expected.len());
    assert_eq!(buffer, expected);
    rows.push((
        "small (message): a builder of borrowed data, by hand".to_string(),
        harness.measure(|| {
            let len: usize = build(black_box(model), buffer.as_mut_slice());
            black_box(buffer.as_slice());
            len
        }),
    ));
}

/// Measures a generated builder: the `encode` function builds it from the data of the `model`
/// and encodes it to the target, with no native value. The `expected` bytes are those of the
/// native value.
fn measure_builder<M>(
    harness: &Harness,
    name: &'static str,
    model: &M,
    expected: &[u8],
    encode: fn(&M, &mut [u8]) -> usize,
    rows: &mut Vec<(String, f64)>,
) {
    let mut buffer: Vec<u8> = vec![0; expected.len()];
    assert_eq!(
        encode(model, buffer.as_mut_slice()),
        expected.len(),
        "{name}"
    );
    assert_eq!(buffer, expected, "{name}");
    rows.push((
        format!("{name}: a generated builder of borrowed data"),
        harness.measure(|| {
            let len: usize = encode(black_box(model), buffer.as_mut_slice());
            black_box(buffer.as_slice());
            len
        }),
    ));
}

/// The generated builders of the message flavour.
mod message_builders {
    use crate::model;
    use crate::pp_message::log::{LogBuilder, LogEntryBuilder};
    use crate::pp_message::order::{
        AddressBuilder, CardBuilder, CustomerBuilder, LineItemBuilder, OrderBuilder,
        PaymentBuilder, Status,
    };
    use crate::pp_message::small::{Role, SmallBuilder};
    use proto_packet::build::{List, Map};
    use proto_packet::message;
    use proto_packet::types::Millitime;

    pub fn small(model: &model::Small, target: &mut [u8]) -> usize {
        message!(SmallBuilder {
            id: model.id,
            user_id: model.user_id,
            created: Millitime::new(model.created),
            name: model.name.as_str(),
            email: model.email.as_str(),
            role: match model.role {
                model::Role::Guest => Role::Guest,
                model::Role::Member => Role::Member,
                model::Role::Admin => Role::Admin,
            },
            active: model.active,
            age?: model.age,
        })
        .encode_to_slice(target)
        .unwrap()
    }

    pub fn order(model: &model::Order<20>, target: &mut [u8]) -> usize {
        message!(OrderBuilder {
            id: model.id,
            customer: message!(CustomerBuilder {
                id: model.customer.id,
                name: model.customer.name.as_str(),
                email: model.customer.email.as_str(),
                address: message!(AddressBuilder {
                    street: model.customer.address.street.as_str(),
                    city: model.customer.address.city.as_str(),
                    zip: model.customer.address.zip.as_str(),
                    country: model.customer.address.country.as_str(),
                }),
            }),
            // SAFETY: the closure maps an element to the same sources each time.
            items: unsafe { List::mapped(&model.items, |item| message!(LineItemBuilder {
                sku: item.sku.as_str(),
                description: item.description.as_str(),
                quantity: item.quantity,
                unit_price: item.unit_price,
                discount?: item.discount,
            })) },
            // SAFETY: the closure maps an entry to the same sources each time.
            attributes: unsafe { Map::mapped(&model.attributes, |key, value| (key.as_str(), value.as_str())) },
            status: match model.status {
                model::Status::Pending => Status::Pending,
                model::Status::Paid => Status::Paid,
                model::Status::Shipped => Status::Shipped,
                model::Status::Cancelled => Status::Cancelled,
            },
            payment: match &model.payment {
                model::Payment::Card { network, last4 } => {
                    PaymentBuilder::Card(message!(CardBuilder {
                        network: network.as_str(),
                        last4: *last4,
                    }))
                }
                model::Payment::Bank(iban) => PaymentBuilder::Bank(iban.as_str()),
                model::Payment::Cash(amount) => PaymentBuilder::Cash(*amount),
            },
            created: Millitime::new(model.created),
            notes?: model.notes.as_deref(),
        })
        .encode_to_slice(target)
        .unwrap()
    }

    pub fn log(model: &model::Log<10_000>, target: &mut [u8]) -> usize {
        message!(LogBuilder {
            // SAFETY: the closure maps an element to the same sources each time.
            entries: unsafe {
                List::mapped(&model.entries, |entry| {
                    message!(LogEntryBuilder {
                        timestamp: Millitime::new(entry.timestamp),
                        address: entry.address.as_str(),
                        method: entry.method.as_str(),
                        path: entry.path.as_str(),
                        status: entry.status,
                        size: entry.size,
                        user_agent: entry.user_agent.as_str(),
                    })
                })
            },
        })
        .encode_to_slice(target)
        .unwrap()
    }
}

/// The generated builders of the struct flavour.
mod struct_builders {
    use crate::model;
    use crate::pp_struct::log::{LogBuilder, LogEntryBuilder};
    use crate::pp_struct::order::{
        AddressBuilder, CardBuilder, CustomerBuilder, LineItemBuilder, OrderBuilder,
        PaymentBuilder, Status,
    };
    use crate::pp_struct::small::{Role, SmallBuilder};
    use proto_packet::build::{List, Map};
    use proto_packet::types::Millitime;

    pub fn small(model: &model::Small, target: &mut [u8]) -> usize {
        SmallBuilder {
            id: model.id,
            user_id: model.user_id,
            created: Millitime::new(model.created),
            name: model.name.as_str(),
            email: model.email.as_str(),
            role: match model.role {
                model::Role::Guest => Role::Guest,
                model::Role::Member => Role::Member,
                model::Role::Admin => Role::Admin,
            },
            active: model.active,
            age: model.age,
        }
        .encode_to_slice(target)
        .unwrap()
    }

    pub fn order(model: &model::Order<20>, target: &mut [u8]) -> usize {
        OrderBuilder {
            id: model.id,
            customer: CustomerBuilder {
                id: model.customer.id,
                name: model.customer.name.as_str(),
                email: model.customer.email.as_str(),
                address: AddressBuilder {
                    street: model.customer.address.street.as_str(),
                    city: model.customer.address.city.as_str(),
                    zip: model.customer.address.zip.as_str(),
                    country: model.customer.address.country.as_str(),
                },
            },
            // SAFETY: the closure maps an element to the same sources each time.
            items: unsafe {
                List::mapped(&model.items, |item| LineItemBuilder {
                    sku: item.sku.as_str(),
                    description: item.description.as_str(),
                    quantity: item.quantity,
                    unit_price: item.unit_price,
                    discount: item.discount,
                })
            },
            // SAFETY: the closure maps an entry to the same sources each time.
            attributes: unsafe {
                Map::mapped(&model.attributes, |key, value| {
                    (key.as_str(), value.as_str())
                })
            },
            status: match model.status {
                model::Status::Pending => Status::Pending,
                model::Status::Paid => Status::Paid,
                model::Status::Shipped => Status::Shipped,
                model::Status::Cancelled => Status::Cancelled,
            },
            payment: match &model.payment {
                model::Payment::Card { network, last4 } => PaymentBuilder::Card(CardBuilder {
                    network: network.as_str(),
                    last4: *last4,
                }),
                model::Payment::Bank(iban) => PaymentBuilder::Bank(iban.as_str()),
                model::Payment::Cash(amount) => PaymentBuilder::Cash(*amount),
            },
            created: Millitime::new(model.created),
            notes: model.notes.as_deref(),
        }
        .encode_to_slice(target)
        .unwrap()
    }

    pub fn log(model: &model::Log<10_000>, target: &mut [u8]) -> usize {
        LogBuilder {
            // SAFETY: the closure maps an element to the same sources each time.
            entries: unsafe {
                List::mapped(&model.entries, |entry| LogEntryBuilder {
                    timestamp: Millitime::new(entry.timestamp),
                    address: entry.address.as_str(),
                    method: entry.method.as_str(),
                    path: entry.path.as_str(),
                    status: entry.status,
                    size: entry.size,
                    user_agent: entry.user_agent.as_str(),
                })
            },
        }
        .encode_to_slice(target)
        .unwrap()
    }
}

/// Measures the parts of the builder of the log: collecting the builders of the entries, and
/// encoding the builders that are already collected.
fn measure_log_parts(harness: &Harness, model: &model::Log<10_000>, rows: &mut Vec<(String, f64)>) {
    use crate::pp_message::log::{LogBuilder, LogEntryBuilder};
    use proto_packet::types::Millitime;

    fn collect(model: &model::Log<10_000>) -> Vec<LogEntryBuilder<'_>> {
        model
            .entries
            .iter()
            .map(|entry| LogEntryBuilder {
                timestamp: Some(Millitime::new(entry.timestamp)),
                address: Some(entry.address.as_str()),
                method: Some(entry.method.as_str()),
                path: Some(entry.path.as_str()),
                status: Some(entry.status),
                size: Some(entry.size),
                user_agent: Some(entry.user_agent.as_str()),
            })
            .collect()
    }
    let entries: Vec<LogEntryBuilder<'_>> = collect(model);
    let builder: LogBuilder<'_> = LogBuilder {
        entries: Some(List::from(entries.as_slice())),
    };
    let mut buffer: Vec<u8> = vec![0; builder.encoded_len().unwrap()];
    rows.push((
        format!(
            "log (message): collect the builders of the entries ({} bytes each)",
            size_of::<LogEntryBuilder<'_>>()
        ),
        harness.measure(|| collect(black_box(model))),
    ));
    rows.push((
        "log (message): encode the builders that are already collected".to_string(),
        harness.measure(|| {
            let len: usize = black_box(&builder)
                .encode_to_slice(buffer.as_mut_slice())
                .unwrap();
            black_box(buffer.as_slice());
            len
        }),
    ));
    rows.push((
        "log (message): the length of the builders that are already collected".to_string(),
        harness.measure(|| black_box(&builder).encoded_len().unwrap()),
    ));
    let native: crate::pp_message::log::Log = message::to_log_message(model);
    rows.push((
        "log (message): the length of the native value".to_string(),
        harness.measure(|| black_box(&native).encoded_len().unwrap()),
    ));
}

/// Measures the builder of a message with 32 fields that has 2 of them: when the code gives
/// the 2 fields, and when all 32 are options that are known at run time.
fn measure_sparse(harness: &Harness, rows: &mut Vec<(String, f64)>) {
    use crate::pp_message::wide::{Wide, WideBuilder};

    fn given(values: &[u32; 2], target: &mut [u8]) -> usize {
        proto_packet::message!(WideBuilder {
            f05: values[0],
            f20: values[1],
        })
        .encode_to_slice(target)
        .unwrap()
    }

    fn options(fields: &[Option<u32>; 32], target: &mut [u8]) -> usize {
        WideBuilder {
            f01: fields[0],
            f02: fields[1],
            f03: fields[2],
            f04: fields[3],
            f05: fields[4],
            f06: fields[5],
            f07: fields[6],
            f08: fields[7],
            f09: fields[8],
            f10: fields[9],
            f11: fields[10],
            f12: fields[11],
            f13: fields[12],
            f14: fields[13],
            f15: fields[14],
            f16: fields[15],
            f17: fields[16],
            f18: fields[17],
            f19: fields[18],
            f20: fields[19],
            f21: fields[20],
            f22: fields[21],
            f23: fields[22],
            f24: fields[23],
            f25: fields[24],
            f26: fields[25],
            f27: fields[26],
            f28: fields[27],
            f29: fields[28],
            f30: fields[29],
            f31: fields[30],
            f32: fields[31],
        }
        .encode_to_slice(target)
        .unwrap()
    }

    fn build_native(fields: &[Option<u32>; 32]) -> Wide {
        Wide::default()
            .with_f01(fields[0])
            .with_f02(fields[1])
            .with_f03(fields[2])
            .with_f04(fields[3])
            .with_f05(fields[4])
            .with_f06(fields[5])
            .with_f07(fields[6])
            .with_f08(fields[7])
            .with_f09(fields[8])
            .with_f10(fields[9])
            .with_f11(fields[10])
            .with_f12(fields[11])
            .with_f13(fields[12])
            .with_f14(fields[13])
            .with_f15(fields[14])
            .with_f16(fields[15])
            .with_f17(fields[16])
            .with_f18(fields[17])
            .with_f19(fields[18])
            .with_f20(fields[19])
            .with_f21(fields[20])
            .with_f22(fields[21])
            .with_f23(fields[22])
            .with_f24(fields[23])
            .with_f25(fields[24])
            .with_f26(fields[25])
            .with_f27(fields[26])
            .with_f28(fields[27])
            .with_f29(fields[28])
            .with_f30(fields[29])
            .with_f31(fields[30])
            .with_f32(fields[31])
    }

    let values: [u32; 2] = [5 * 1_000_003, 20 * 1_000_003];
    let mut fields: [Option<u32>; 32] = [None; 32];
    fields[4] = Some(values[0]);
    fields[19] = Some(values[1]);
    let native: Wide = Wide::default()
        .with_f05(Some(values[0]))
        .with_f20(Some(values[1]));
    let expected: Vec<u8> = native.encode_as_vec().unwrap();
    let mut buffer: Vec<u8> = vec![0; expected.len()];
    assert_eq!(given(&values, buffer.as_mut_slice()), expected.len());
    assert_eq!(buffer, expected);
    assert_eq!(options(&fields, buffer.as_mut_slice()), expected.len());
    assert_eq!(buffer, expected);

    rows.push((
        "wide, 2 of 32 (message): encode a native value that is already built".to_string(),
        harness.measure(|| {
            let len: usize = black_box(&native)
                .encode_to_slice(buffer.as_mut_slice())
                .unwrap();
            black_box(buffer.as_slice());
            len
        }),
    ));
    rows.push((
        "wide, 2 of 32 (message): build the native value from 32 options & encode it".to_string(),
        harness.measure(|| {
            let len: usize = build_native(black_box(&fields))
                .encode_to_slice(buffer.as_mut_slice())
                .unwrap();
            black_box(buffer.as_slice());
            len
        }),
    ));
    rows.push((
        "wide, 2 of 32 (message): a generated builder, the 2 fields given in the code".to_string(),
        harness.measure(|| {
            let len: usize = given(black_box(&values), buffer.as_mut_slice());
            black_box(buffer.as_slice());
            len
        }),
    ));
    let mut vec: Vec<u8> = Vec::with_capacity(expected.len());
    rows.push((
        "wide, 2 of 32 (message): a generated builder, the 2 fields given, appended to a vec by a helper of the benchmark"
            .to_string(),
        harness.measure(|| {
            vec.clear();
            let values: &[u32; 2] = black_box(&values);
            let len: usize = proto_packet::message!(WideBuilder {
                f05: values[0],
                f20: values[1],
            })
            .append_to_vec(&mut vec)
            .unwrap();
            black_box(vec.as_slice());
            len
        }),
    ));
    let small: model::Small = model::Small::create();
    rows.push((
        "small (message): a generated builder, appended to a vec by a helper of the benchmark"
            .to_string(),
        harness.measure(|| {
            use crate::pp_message::small::{Role, SmallBuilder};
            use proto_packet::types::Millitime;

            vec.clear();
            let model: &model::Small = black_box(&small);
            let len: usize = proto_packet::message!(SmallBuilder {
                id: model.id,
                user_id: model.user_id,
                created: Millitime::new(model.created),
                name: model.name.as_str(),
                email: model.email.as_str(),
                role: match model.role {
                    model::Role::Guest => Role::Guest,
                    model::Role::Member => Role::Member,
                    model::Role::Admin => Role::Admin,
                },
                active: model.active,
                age?: model.age,
            })
            .append_to_vec(&mut vec)
            .unwrap();
            black_box(vec.as_slice());
            len
        }),
    ));
    rows.push((
        "wide, 2 of 32 (message): a generated builder, 32 options at run time".to_string(),
        harness.measure(|| {
            let len: usize = options(black_box(&fields), buffer.as_mut_slice());
            black_box(buffer.as_slice());
            len
        }),
    ));
}

/// Measures the two passes of a `builder` that is already made: its length, and its length with
/// its write.
fn measure_passes<B>(
    harness: &Harness,
    name: &'static str,
    builder: &B,
    rows: &mut Vec<(String, f64)>,
) where
    B: Encode,
{
    let mut buffer: Vec<u8> = vec![0; builder.encoded_len().unwrap()];
    rows.push((
        format!("{name}: the length pass of a builder that is already made"),
        harness.measure(|| black_box(builder).encoded_len().unwrap()),
    ));
    rows.push((
        format!("{name}: both passes of a builder that is already made"),
        harness.measure(|| {
            let len: usize = black_box(builder)
                .encode_to_slice(buffer.as_mut_slice())
                .unwrap();
            black_box(buffer.as_slice());
            len
        }),
    ));
}

/// Measures the parts of the struct builders of the order and the log.
fn measure_struct_parts(
    harness: &Harness,
    order: &model::Order<20>,
    log: &model::Log<10_000>,
    rows: &mut Vec<(String, f64)>,
) {
    use crate::pp_struct::log::{LogBuilder, LogEntryBuilder};
    use crate::pp_struct::order::{
        AddressBuilder, CardBuilder, CustomerBuilder, LineItemBuilder, OrderBuilder,
        PaymentBuilder, Status,
    };
    use proto_packet::types::Millitime;

    fn items(model: &model::Order<20>) -> Vec<LineItemBuilder<'_>> {
        model
            .items
            .iter()
            .map(|item| LineItemBuilder {
                sku: item.sku.as_str(),
                description: item.description.as_str(),
                quantity: item.quantity,
                unit_price: item.unit_price,
                discount: item.discount,
            })
            .collect()
    }

    fn entries(model: &model::Log<10_000>) -> Vec<LogEntryBuilder<'_>> {
        model
            .entries
            .iter()
            .map(|entry| LogEntryBuilder {
                timestamp: Millitime::new(entry.timestamp),
                address: entry.address.as_str(),
                method: entry.method.as_str(),
                path: entry.path.as_str(),
                status: entry.status,
                size: entry.size,
                user_agent: entry.user_agent.as_str(),
            })
            .collect()
    }

    rows.push((
        format!(
            "order (struct): collect the builders of the items ({} bytes each)",
            size_of::<LineItemBuilder<'_>>()
        ),
        harness.measure(|| items(black_box(order))),
    ));
    let collected: Vec<LineItemBuilder<'_>> = items(order);
    let builder: OrderBuilder<'_> = OrderBuilder {
        id: order.id,
        customer: CustomerBuilder {
            id: order.customer.id,
            name: order.customer.name.as_str(),
            email: order.customer.email.as_str(),
            address: AddressBuilder {
                street: order.customer.address.street.as_str(),
                city: order.customer.address.city.as_str(),
                zip: order.customer.address.zip.as_str(),
                country: order.customer.address.country.as_str(),
            },
        },
        items: List::from(collected.as_slice()),
        // SAFETY: the closure maps an entry to the same sources each time.
        attributes: unsafe {
            Map::mapped(&order.attributes, |key, value| {
                (key.as_str(), value.as_str())
            })
        },
        status: match order.status {
            model::Status::Pending => Status::Pending,
            model::Status::Paid => Status::Paid,
            model::Status::Shipped => Status::Shipped,
            model::Status::Cancelled => Status::Cancelled,
        },
        payment: match &order.payment {
            model::Payment::Card { network, last4 } => PaymentBuilder::Card(CardBuilder {
                network: network.as_str(),
                last4: *last4,
            }),
            model::Payment::Bank(iban) => PaymentBuilder::Bank(iban.as_str()),
            model::Payment::Cash(amount) => PaymentBuilder::Cash(*amount),
        },
        created: Millitime::new(order.created),
        notes: order.notes.as_deref(),
    };
    measure_passes(harness, "order (struct)", &builder, rows);

    rows.push((
        format!(
            "log (struct): collect the builders of the entries ({} bytes each)",
            size_of::<LogEntryBuilder<'_>>()
        ),
        harness.measure(|| entries(black_box(log))),
    ));
    let collected: Vec<LogEntryBuilder<'_>> = entries(log);
    measure_passes(
        harness,
        "log (struct)",
        &LogBuilder {
            entries: List::from(collected.as_slice()),
        },
        rows,
    );
}

/// Runs the measurements. Returns the report.
pub fn run(harness: &Harness) -> String {
    let mut rows: Vec<(String, f64)> = Vec::default();
    let small: model::Small = model::Small::create();
    measure(
        harness,
        "small (struct)",
        &small,
        structure::to_small_struct,
        &mut rows,
    );
    measure_builder(
        harness,
        "small (struct)",
        &small,
        structure::to_small_struct(&small)
            .encode_as_vec()
            .unwrap()
            .as_slice(),
        struct_builders::small,
        &mut rows,
    );
    measure(
        harness,
        "small (message)",
        &small,
        message::to_small_message,
        &mut rows,
    );
    measure_small_new(harness, &small, &mut rows);
    measure_builder(
        harness,
        "small (message)",
        &small,
        message::to_small_message(&small)
            .encode_as_vec()
            .unwrap()
            .as_slice(),
        message_builders::small,
        &mut rows,
    );
    let order: model::Order<20> = model::Order::<20>::create();
    measure(
        harness,
        "order (struct)",
        &order,
        structure::to_order_struct,
        &mut rows,
    );
    measure_builder(
        harness,
        "order (struct)",
        &order,
        structure::to_order_struct(&order)
            .encode_as_vec()
            .unwrap()
            .as_slice(),
        struct_builders::order,
        &mut rows,
    );
    measure(
        harness,
        "order (message)",
        &order,
        message::to_order_message,
        &mut rows,
    );
    measure_builder(
        harness,
        "order (message)",
        &order,
        message::to_order_message(&order)
            .encode_as_vec()
            .unwrap()
            .as_slice(),
        message_builders::order,
        &mut rows,
    );
    let log: model::Log<10_000> = model::Log::<10_000>::create();
    measure(
        harness,
        "log (struct)",
        &log,
        structure::to_log_struct,
        &mut rows,
    );
    measure_builder(
        harness,
        "log (struct)",
        &log,
        structure::to_log_struct(&log)
            .encode_as_vec()
            .unwrap()
            .as_slice(),
        struct_builders::log,
        &mut rows,
    );
    measure(
        harness,
        "log (message)",
        &log,
        message::to_log_message,
        &mut rows,
    );
    measure_builder(
        harness,
        "log (message)",
        &log,
        message::to_log_message(&log)
            .encode_as_vec()
            .unwrap()
            .as_slice(),
        message_builders::log,
        &mut rows,
    );

    measure_log_parts(harness, &log, &mut rows);
    measure_struct_parts(harness, &order, &log, &mut rows);
    measure_sparse(harness, &mut rows);

    let mut report: String =
        String::from("# From data to bytes\n\n| measurement | time |\n|---|---:|\n");
    for (name, ns) in rows {
        report.push_str(&format!("| {name} | {} |\n", crate::report::time(ns)));
    }
    report
}
