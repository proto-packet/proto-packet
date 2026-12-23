//! The data of the benchmark, as plain Rust values that every format is built from.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::hint::black_box;

/// A dataset of the benchmark.
pub trait Model: Clone + PartialEq + std::fmt::Debug {
    /// The name of the dataset.
    const NAME: &'static str;

    /// Creates the dataset. Every call creates the same values.
    fn create() -> Self;

    /// Folds every field of the dataset into a checksum.
    ///
    /// # Note
    /// - Every format folds the same values in the same order, so a codec that reads a wrong
    ///   value fails the check that runs before the timing.
    fn checksum(&self) -> u64;

    /// Gets the value the `read one` measurement reads.
    fn read_one(&self) -> u64;
}

/// Folds the `value` into the checksum `h`.
#[inline(always)]
#[must_use]
pub fn mix(h: u64, value: u64) -> u64 {
    (h ^ value)
        .wrapping_mul(0x0000_0100_0000_01B3)
        .rotate_left(23)
}

/// Folds the `text` into the checksum `h`: its length, its first byte and its last byte.
///
/// # Note
/// - The bytes in between aren't read. Reading them costs the same in every format, so it would
///   only hide the cost of getting to the string.
#[inline(always)]
#[must_use]
pub fn mix_str(h: u64, text: &str) -> u64 {
    mix_bytes(h, text.as_bytes())
}

/// Folds the `bytes` of a text into the checksum `h`, like [mix_str].
#[inline(always)]
#[must_use]
pub fn mix_bytes(h: u64, bytes: &[u8]) -> u64 {
    let h: u64 = mix(h, bytes.len() as u64);
    match (bytes.first(), bytes.last()) {
        (Some(first), Some(last)) => mix(h, (u64::from(*first) << 8) | u64::from(*last)),
        _ => h,
    }
}

/// Folds the optional `value` into the checksum `h`.
#[inline(always)]
#[must_use]
pub fn mix_option(h: u64, value: Option<u64>) -> u64 {
    match value {
        Some(value) => mix(mix(h, 1), value),
        None => mix(h, 0),
    }
}

/// The start of every checksum.
pub const SEED: u64 = 0xCBF2_9CE4_8422_2325;

/// Gets the index of the element the `read one` measurement reads, of a list of `len` elements.
///
/// # Note
/// - It's 9/10 of the way in, so a format that reads its elements in order goes past most of them.
#[must_use]
pub const fn read_index(len: usize) -> usize {
    len * 9 / 10
}

/// A small generator of numbers, so the data is the same on every run.
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len() as u64) as usize]
    }

    /// Gets a float from -100 to 100 with 3 decimals. It is never `-0.0` or a NaN.
    fn float(&mut self) -> f32 {
        (self.below(200_000) as f32) / 1000.0 - 100.0
    }
}

// ---------------------------------------------------------------------------------------------
// Small

/// The role of a user.
#[derive(
    Copy,
    Clone,
    Eq,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum Role {
    Guest = 1,
    Member = 2,
    Admin = 3,
}

/// A small record of mixed fields, which shows the cost of one value.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Small {
    pub id: u64,
    pub user_id: u32,
    pub created: i64,
    pub name: String,
    pub email: String,
    pub role: Role,
    pub active: bool,
    pub age: Option<u32>,
}

impl Model for Small {
    const NAME: &'static str = "small";

    fn create() -> Self {
        Self {
            id: 0x0123_4567_89AB_CDEF,
            user_id: 48_151_623,
            created: 1_763_424_000_123,
            name: "Alice Johnson".to_string(),
            email: "alice.johnson@example.com".to_string(),
            role: Role::Member,
            active: true,
            age: Some(34),
        }
    }

    fn checksum(&self) -> u64 {
        let mut h: u64 = SEED;
        h = mix(h, self.id);
        h = mix(h, u64::from(self.user_id));
        h = mix(h, self.created as u64);
        h = mix_str(h, self.name.as_str());
        h = mix_str(h, self.email.as_str());
        h = mix(h, self.role as u64);
        h = mix(h, u64::from(self.active));
        mix_option(h, self.age.map(u64::from))
    }

    fn read_one(&self) -> u64 {
        self.email.len() as u64
    }
}

// ---------------------------------------------------------------------------------------------
// Log

/// An entry of an HTTP log.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct LogEntry {
    pub timestamp: i64,
    pub address: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub size: u32,
    pub user_agent: String,
}

/// An HTTP log of `N` entries, which is a list of records with short strings.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Log<const N: usize> {
    pub entries: Vec<LogEntry>,
}

impl<const N: usize> Model for Log<N> {
    const NAME: &'static str = match N {
        1 => "log, 1 entry",
        100 => "log, 100 entries",
        _ => "log, 10,000 entries",
    };

    fn create() -> Self {
        const METHODS: [&str; 5] = ["GET", "GET", "GET", "POST", "DELETE"];
        const AREAS: [&str; 6] = ["users", "orders", "items", "sessions", "search", "reports"];
        const AGENTS: [&str; 5] = [
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Safari/605.1.15",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0",
            "curl/8.7.1",
            "okhttp/4.12.0",
        ];
        const STATUSES: [u16; 8] = [200, 200, 200, 200, 201, 304, 404, 500];
        let mut rng: Rng = Rng::new(0x9E37_79B9_7F4A_7C15);
        let mut timestamp: i64 = 1_763_424_000_000;
        let mut entries: Vec<LogEntry> = Vec::with_capacity(N);
        for _ in 0..N {
            timestamp += rng.below(250) as i64;
            entries.push(LogEntry {
                timestamp,
                address: format!(
                    "{}.{}.{}.{}",
                    10 + rng.below(200),
                    rng.below(256),
                    rng.below(256),
                    1 + rng.below(254)
                ),
                method: rng.pick(&METHODS).to_string(),
                path: format!(
                    "/api/v{}/{}/{}",
                    1 + rng.below(3),
                    rng.pick(&AREAS),
                    rng.below(1_000_000)
                ),
                status: STATUSES[rng.below(STATUSES.len() as u64) as usize],
                size: rng.below(250_000) as u32,
                user_agent: rng.pick(&AGENTS).to_string(),
            });
        }
        Self { entries }
    }

    fn checksum(&self) -> u64 {
        let mut h: u64 = mix(SEED, self.entries.len() as u64);
        for entry in &self.entries {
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

    fn read_one(&self) -> u64 {
        let entry: &LogEntry = &self.entries[read_index(N)];
        mix(u64::from(entry.status), entry.path.len() as u64)
    }
}

// ---------------------------------------------------------------------------------------------
// Mesh

/// A point.
#[derive(
    Copy,
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// A triangle of 3 points and its normal.
#[derive(
    Copy,
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Triangle {
    pub v0: Vec3,
    pub v1: Vec3,
    pub v2: Vec3,
    pub normal: Vec3,
}

/// A mesh of `N` triangles, which is a list of fixed-size records of floats.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Mesh<const N: usize> {
    pub triangles: Vec<Triangle>,
}

/// Folds the `point` into the checksum `h`.
#[inline(always)]
#[must_use]
pub fn mix_vec3(h: u64, x: f32, y: f32, z: f32) -> u64 {
    let h: u64 = mix(h, u64::from(x.to_bits()));
    let h: u64 = mix(h, u64::from(y.to_bits()));
    mix(h, u64::from(z.to_bits()))
}

impl<const N: usize> Model for Mesh<N> {
    const NAME: &'static str = match N {
        100 => "mesh, 100 triangles",
        10_000 => "mesh, 10,000 triangles",
        _ => "mesh, 100,000 triangles",
    };

    fn create() -> Self {
        let mut rng: Rng = Rng::new(0xD1B5_4A32_D192_ED03);
        let point = |rng: &mut Rng| Vec3 {
            x: rng.float(),
            y: rng.float(),
            z: rng.float(),
        };
        let mut triangles: Vec<Triangle> = Vec::with_capacity(N);
        for _ in 0..N {
            triangles.push(Triangle {
                v0: point(&mut rng),
                v1: point(&mut rng),
                v2: point(&mut rng),
                normal: point(&mut rng),
            });
        }
        Self { triangles }
    }

    fn checksum(&self) -> u64 {
        let mut h: u64 = mix(SEED, self.triangles.len() as u64);
        for triangle in &self.triangles {
            h = mix_vec3(h, triangle.v0.x, triangle.v0.y, triangle.v0.z);
            h = mix_vec3(h, triangle.v1.x, triangle.v1.y, triangle.v1.z);
            h = mix_vec3(h, triangle.v2.x, triangle.v2.y, triangle.v2.z);
            h = mix_vec3(h, triangle.normal.x, triangle.normal.y, triangle.normal.z);
        }
        h
    }

    fn read_one(&self) -> u64 {
        u64::from(self.triangles[read_index(N)].normal.z.to_bits())
    }
}

// ---------------------------------------------------------------------------------------------
// Order

/// An address.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Address {
    pub street: String,
    pub city: String,
    pub zip: String,
    pub country: String,
}

/// A customer.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Customer {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub address: Address,
}

/// A line item of an order.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct LineItem {
    pub sku: String,
    pub description: String,
    pub quantity: u32,
    pub unit_price: i64,
    pub discount: Option<u32>,
}

/// The status of an order.
#[derive(
    Copy,
    Clone,
    Eq,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum Status {
    Pending = 1,
    Paid = 2,
    Shipped = 3,
    Cancelled = 4,
}

/// How an order is paid.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub enum Payment {
    Card { network: String, last4: u16 },
    Bank(String),
    Cash(i64),
}

/// An order, which is a document with nested records, a list, a map, an enum and a variant.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Order<const N: usize> {
    pub id: u64,
    pub customer: Customer,
    pub items: Vec<LineItem>,
    pub attributes: BTreeMap<String, String>,
    pub status: Status,
    pub payment: Payment,
    pub created: i64,
    pub notes: Option<String>,
}

/// The key of the attribute of an order that the `read one` measurement reads.
pub const ORDER_READ_KEY: &str = "priority";

impl<const N: usize> Model for Order<N> {
    const NAME: &'static str = match N {
        1 => "order, 1 item",
        20 => "order, 20 items",
        _ => "order, 1,000 items",
    };

    fn create() -> Self {
        const WORDS: [&str; 12] = [
            "organic",
            "cotton",
            "shirt",
            "large",
            "blue",
            "stainless",
            "steel",
            "bottle",
            "wireless",
            "charger",
            "notebook",
            "ruled",
        ];
        let mut rng: Rng = Rng::new(0x2545_F491_4F6C_DD1D);
        let mut items: Vec<LineItem> = Vec::with_capacity(N);
        for index in 0..N {
            let mut description: String = String::default();
            for word in 0..(3 + rng.below(4)) {
                if word > 0 {
                    description.push(' ');
                }
                description.push_str(rng.pick(&WORDS));
            }
            items.push(LineItem {
                sku: format!("SKU-{:06}", rng.below(1_000_000)),
                description,
                quantity: 1 + rng.below(9) as u32,
                unit_price: 199 + rng.below(50_000) as i64,
                discount: (index % 3 == 0).then(|| 5 + rng.below(20) as u32),
            });
        }
        let attributes: BTreeMap<String, String> = [
            ("campaign", "autumn-sale-2026"),
            ("channel", "web"),
            ("currency", "USD"),
            ("gift", "false"),
            ("locale", "en-US"),
            ("priority", "standard"),
            ("source", "newsletter"),
            ("warehouse", "east-3"),
        ]
        .into_iter()
        .map(|(key, value): (&str, &str)| (key.to_string(), value.to_string()))
        .collect();
        Self {
            id: 9_000_000_123_456,
            customer: Customer {
                id: 77_123_456,
                name: "Alice Johnson".to_string(),
                email: "alice.johnson@example.com".to_string(),
                address: Address {
                    street: "1234 Elm Street, Apt 56".to_string(),
                    city: "Springfield".to_string(),
                    zip: "62704".to_string(),
                    country: "US".to_string(),
                },
            },
            items,
            attributes,
            status: Status::Paid,
            payment: Payment::Card {
                network: "visa".to_string(),
                last4: 4242,
            },
            created: 1_763_424_000_123,
            notes: Some("Leave at the front desk if nobody answers.".to_string()),
        }
    }

    fn checksum(&self) -> u64 {
        let mut h: u64 = mix(SEED, self.id);
        h = mix(h, self.customer.id);
        h = mix_str(h, self.customer.name.as_str());
        h = mix_str(h, self.customer.email.as_str());
        h = mix_str(h, self.customer.address.street.as_str());
        h = mix_str(h, self.customer.address.city.as_str());
        h = mix_str(h, self.customer.address.zip.as_str());
        h = mix_str(h, self.customer.address.country.as_str());
        h = mix(h, self.items.len() as u64);
        for item in &self.items {
            h = mix_str(h, item.sku.as_str());
            h = mix_str(h, item.description.as_str());
            h = mix(h, u64::from(item.quantity));
            h = mix(h, item.unit_price as u64);
            h = mix_option(h, item.discount.map(u64::from));
        }
        h = mix(h, self.attributes.len() as u64);
        for (key, value) in &self.attributes {
            h = mix_str(h, key.as_str());
            h = mix_str(h, value.as_str());
        }
        h = mix(h, self.status as u64);
        match &self.payment {
            Payment::Card { network, last4 } => {
                h = mix(h, 1);
                h = mix_str(h, network.as_str());
                h = mix(h, u64::from(*last4));
            }
            Payment::Bank(iban) => {
                h = mix(h, 2);
                h = mix_str(h, iban.as_str());
            }
            Payment::Cash(amount) => {
                h = mix(h, 3);
                h = mix(h, *amount as u64);
            }
        }
        h = mix(h, self.created as u64);
        match &self.notes {
            Some(notes) => mix_str(mix(h, 1), notes.as_str()),
            None => mix(h, 0),
        }
    }

    fn read_one(&self) -> u64 {
        let quantity: u64 = u64::from(self.items[read_index(N)].quantity);
        let priority: u64 = self.attributes[black_box(ORDER_READ_KEY)].len() as u64;
        mix(quantity, priority)
    }
}

// ---------------------------------------------------------------------------------------------
// Wide

/// A record with many optional fields, of which `P` are present. It shows the cost of a value
/// that has few of its fields, which is the usual shape of a value that can get new fields.
///
/// # Note
/// - The fields are a list here, and each format has a field of its own for each of them.
#[derive(
    Clone,
    PartialEq,
    Debug,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct Wide<const P: usize> {
    pub fields: [Option<u32>; 32],
}

impl<const P: usize> Wide<P> {
    /// The index of the field the `read one` measurement reads, which every dataset has.
    pub const READ_INDEX: usize = 19;

    /// Gets the index of each field that is present.
    fn present() -> Vec<usize> {
        match P {
            2 => vec![4, 19],
            8 => vec![1, 2, 6, 10, 11, 19, 26, 30],
            _ => (0..32).collect(),
        }
    }
}

impl<const P: usize> Model for Wide<P> {
    const NAME: &'static str = match P {
        2 => "wide, 2 of 32",
        8 => "wide, 8 of 32",
        _ => "wide, 32 of 32",
    };

    fn create() -> Self {
        let mut fields: [Option<u32>; 32] = [None; 32];
        for index in Self::present() {
            fields[index] = Some((index as u32 + 1) * 1_000_003);
        }
        Self { fields }
    }

    fn checksum(&self) -> u64 {
        self.fields
            .iter()
            .fold(SEED, |h: u64, field: &Option<u32>| {
                mix_option(h, field.map(u64::from))
            })
    }

    fn read_one(&self) -> u64 {
        u64::from(self.fields[Self::READ_INDEX].unwrap_or_default())
    }
}

// ---------------------------------------------------------------------------------------------
// High Tags

/// The fields of [Wide] with tags above 64, which only a format of tag numbers is measured on.
#[derive(Clone, PartialEq, Debug)]
pub struct HighTags<const P: usize> {
    pub fields: [Option<u32>; 32],
}

impl<const P: usize> Model for HighTags<P> {
    const NAME: &'static str = match P {
        2 => "high tags, 2 of 32",
        8 => "high tags, 8 of 32",
        _ => "high tags, 32 of 32",
    };

    fn create() -> Self {
        Self {
            fields: Wide::<P>::create().fields,
        }
    }

    fn checksum(&self) -> u64 {
        Wide::<P> {
            fields: self.fields,
        }
        .checksum()
    }

    fn read_one(&self) -> u64 {
        u64::from(self.fields[Wide::<P>::READ_INDEX].unwrap_or_default())
    }
}
