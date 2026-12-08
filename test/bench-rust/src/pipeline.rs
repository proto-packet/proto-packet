//! The main pipeline: validate an input, read most of its fields, & then build & encode a summary.
//!
//! # Note
//! - A row runs over enough different inputs that a branch predictor can't learn them, with each field present at a rate.
//! - The inputs are one after another in one buffer, as a program reads them from a network buffer.
//! - The fields are read in a scrambled order, as a program reads them, not in the order of their tag numbers.
//! - The summary is written to a buffer that is reused.
//! - Cap'n Proto has no pass that validates a message: a reader checks each pointer as it follows it.

use crate::harness::{Harness, Record};
use crate::model::Rng;
use std::hint::black_box;

/// The number of different inputs of a row.
const COUNT: usize = 32_768;

/// The rates at which the fields of an input are present, in percent.
const RATES: [u64; 3] = [100, 75, 50];

/// The names of the rows of each input, by rate.
const TINY: [&str; 3] = [
    "pipeline, 3 fields, 100% present",
    "pipeline, 3 fields, 75% present",
    "pipeline, 3 fields, 50% present",
];
const EVENT: [&str; 3] = [
    "pipeline, 8 fields, 100% present",
    "pipeline, 8 fields, 75% present",
    "pipeline, 8 fields, 50% present",
];
const PROFILE: [&str; 3] = [
    "pipeline, 16 fields, 100% present",
    "pipeline, 16 fields, 75% present",
    "pipeline, 16 fields, 50% present",
];

// ---------------------------------------------------------------------------------------------
// Model

/// The kind of an event.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum Kind {
    Click,
    Visit,
    Buy,
}

/// An input of 3 fields.
#[derive(Clone, Debug)]
pub struct Tiny {
    pub id: Option<u64>,
    pub name: Option<String>,
    pub count: Option<u32>,
}

/// An input of 8 fields.
#[derive(Clone, Debug)]
pub struct Event {
    pub id: Option<u64>,
    pub user: Option<String>,
    pub kind: Option<Kind>,
    pub count: Option<u32>,
    pub page: Option<String>,
    pub price: Option<i64>,
    pub region: Option<String>,
    pub flags: Option<u32>,
}

/// An input of 16 fields, of which 13 are read.
#[derive(Clone, Debug)]
pub struct Profile {
    pub id: Option<u64>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub age: Option<u32>,
    pub country: Option<String>,
    pub city: Option<String>,
    pub score: Option<i64>,
    pub level: Option<u32>,
    pub created: Option<i64>,
    pub updated: Option<i64>,
    pub plan: Option<Kind>,
    pub visits: Option<u32>,
    pub spent: Option<i64>,
    pub referrer: Option<String>,
    pub lang: Option<String>,
    pub active: Option<bool>,
}

/// The result built from an input.
#[derive(Clone, Eq, PartialEq, Debug, Default)]
pub struct Summary {
    pub id: Option<u64>,
    pub user: Option<String>,
    pub label: Option<String>,
    pub total: Option<i64>,
    pub count: Option<u32>,
    pub kind: Option<Kind>,
    pub region: Option<String>,
}

/// Gets the total of a profile, from its spent amount & its score.
#[inline(always)]
fn profile_total(spent: Option<i64>, score: Option<i64>) -> Option<i64> {
    match (spent, score) {
        (Some(spent), Some(score)) => Some(spent.wrapping_add(score)),
        (spent, score) => spent.or(score),
    }
}

/// Gets the count of a profile, from 5 of its fields.
#[inline(always)]
fn profile_count(
    level: Option<u32>,
    age: Option<u32>,
    visits: Option<u32>,
    active: Option<bool>,
    updated: Option<i64>,
) -> u32 {
    level
        .unwrap_or(0)
        .wrapping_add(age.unwrap_or(0))
        .wrapping_add(visits.unwrap_or(0))
        .wrapping_add(u32::from(active.unwrap_or(false)))
        .wrapping_add(updated.map_or(0, |updated: i64| updated as u32))
}

impl Tiny {
    fn summary(&self) -> Summary {
        Summary {
            id: self.id,
            label: self.name.clone(),
            count: self.count,
            ..Summary::default()
        }
    }
}

impl Event {
    fn summary(&self) -> Summary {
        Summary {
            id: self.id,
            user: self.user.clone(),
            label: self.page.clone(),
            total: self
                .price
                .map(|price: i64| price.wrapping_mul(i64::from(self.count.unwrap_or(1)))),
            count: self.flags.map(u32::count_ones),
            kind: self.kind,
            region: self.region.clone(),
        }
    }
}

impl Profile {
    fn summary(&self) -> Summary {
        Summary {
            id: self.id,
            user: self.name.clone(),
            label: self.email.clone(),
            total: profile_total(self.spent, self.score),
            count: Some(profile_count(
                self.level,
                self.age,
                self.visits,
                self.active,
                self.updated,
            )),
            kind: self.plan,
            region: self.country.clone().or_else(|| self.city.clone()),
        }
    }
}

/// Creates the inputs, with each field present at the `rate`.
struct Inputs {
    rng: Rng,
    rate: u64,
}

impl Inputs {
    fn present(&mut self) -> bool {
        self.rng.below(100) < self.rate
    }

    fn number(&mut self, bound: u64) -> Option<u64> {
        self.present().then(|| self.rng.below(bound))
    }

    fn text(&mut self) -> Option<String> {
        self.present().then(|| {
            let len: u64 = 4 + self.rng.below(20);
            let mut text: String = (0..len)
                .map(|_| char::from(b'a' + self.rng.below(26) as u8))
                .collect();
            if self.rng.below(8) == 0 {
                let at: usize = self.rng.below(len) as usize;
                text.replace_range(at..at + 1, "é");
            }
            text
        })
    }

    fn kind(&mut self) -> Option<Kind> {
        self.present().then(|| match self.rng.below(3) {
            0 => Kind::Click,
            1 => Kind::Visit,
            _ => Kind::Buy,
        })
    }

    fn tiny(&mut self) -> Tiny {
        Tiny {
            id: self.number(u64::MAX),
            name: self.text(),
            count: self.number(1_000).map(|n: u64| n as u32),
        }
    }

    fn event(&mut self) -> Event {
        Event {
            id: self.number(u64::MAX),
            user: self.text(),
            kind: self.kind(),
            count: self.number(1_000).map(|n: u64| n as u32),
            page: self.text(),
            price: self.number(100_000).map(|n: u64| n as i64),
            region: self.text(),
            flags: self.number(1 << 20).map(|n: u64| n as u32),
        }
    }

    fn profile(&mut self) -> Profile {
        Profile {
            id: self.number(u64::MAX),
            name: self.text(),
            email: self.text(),
            age: self.number(100).map(|n: u64| n as u32),
            country: self.text(),
            city: self.text(),
            score: self.number(1 << 30).map(|n: u64| n as i64),
            level: self.number(50).map(|n: u64| n as u32),
            created: self.number(1 << 40).map(|n: u64| n as i64),
            updated: self.number(1 << 40).map(|n: u64| n as i64),
            plan: self.kind(),
            visits: self.number(10_000).map(|n: u64| n as u32),
            spent: self.number(1 << 30).map(|n: u64| n as i64),
            referrer: self.text(),
            lang: self.text(),
            active: self.present().then(|| self.rng.below(2) == 0),
        }
    }
}

/// Encoded inputs one after another in one buffer, each at a multiple of 8 as Cap'n Proto reads them.
pub struct Packed {
    words: Vec<u64>,
    spans: Vec<(usize, usize)>,
}

impl Packed {
    fn new(inputs: impl IntoIterator<Item = Vec<u8>>) -> Self {
        let mut words: Vec<u64> = Vec::new();
        let mut spans: Vec<(usize, usize)> = Vec::new();
        for bytes in inputs {
            spans.push((words.len(), bytes.len()));
            for chunk in bytes.chunks(8) {
                let mut padded: [u8; 8] = [0; 8];
                padded[..chunk.len()].copy_from_slice(chunk);
                words.push(u64::from_ne_bytes(padded));
            }
        }
        Self { words, spans }
    }

    /// Gets the bytes of each input.
    fn iter(&self) -> impl Iterator<Item = &[u8]> {
        self.spans.iter().map(|(start, len)| unsafe {
            std::slice::from_raw_parts(self.words.as_ptr().add(*start).cast::<u8>(), *len)
        })
    }

    /// Gets the average length of an input.
    fn average_len(&self) -> f64 {
        self.spans.iter().map(|(_, len)| len).sum::<usize>() as f64 / self.spans.len() as f64
    }
}

// ---------------------------------------------------------------------------------------------
// Formats

/// A format's code for the pipeline.
trait Format: Default {
    /// The name of the format.
    const FORMAT: &'static str;

    fn encode_tiny(input: &Tiny) -> Vec<u8>;
    fn encode_event(input: &Event) -> Vec<u8>;
    fn encode_profile(input: &Profile) -> Vec<u8>;

    /// Validates the `bytes`, reads the fields, & builds & encodes the summary. Returns its length.
    fn tiny(&mut self, bytes: &[u8]) -> usize;
    fn event(&mut self, bytes: &[u8]) -> usize;
    fn profile(&mut self, bytes: &[u8]) -> usize;

    /// Gets the summary the last call encoded.
    fn summary(&self) -> &[u8];

    /// Reads a summary back. This isn't timed.
    fn read_summary(bytes: &[u8]) -> Summary;
}

mod pp {
    //! ProtoPacket, with a message for each input & the generated builder for the summary.

    use super::{Format, Profile, Summary, Tiny, profile_count, profile_total};
    use crate::pp::Encode;
    use crate::pp_message::pipeline::{
        Event, EventRef, Kind, Profile as PpProfile, ProfileRef, Summary as PpSummary,
        SummaryBuilder, SummaryRef, Tiny as PpTiny, TinyRef,
    };
    use proto_packet::message;
    use proto_packet::types::Millitime;

    fn kind(kind: super::Kind) -> Kind {
        match kind {
            super::Kind::Click => Kind::Click,
            super::Kind::Visit => Kind::Visit,
            super::Kind::Buy => Kind::Buy,
        }
    }

    fn model_kind(kind: Kind) -> super::Kind {
        match kind {
            Kind::Click => super::Kind::Click,
            Kind::Visit => super::Kind::Visit,
            Kind::Buy => super::Kind::Buy,
            _ => unreachable!("an unrecognized kind"),
        }
    }

    /// The fields of a tiny input the summary is built from, read in a scrambled order.
    pub type TinyParts<'a> = (Option<u32>, Option<&'a str>, Option<u64>);

    #[inline(always)]
    pub fn tiny_parts(input: TinyRef<'_>) -> TinyParts<'_> {
        (input.count(), input.name(), input.id())
    }

    /// The fields of an event the summary is built from, read in a scrambled order.
    pub type EventParts<'a> = (
        Option<&'a str>,
        Option<u32>,
        Option<u64>,
        Option<i64>,
        Option<&'a str>,
        Option<Kind>,
        Option<&'a str>,
        Option<u32>,
    );

    #[inline(always)]
    pub fn event_parts(input: EventRef<'_>) -> EventParts<'_> {
        (
            input.region(),
            input.count(),
            input.id(),
            input.price(),
            input.user(),
            input.kind(),
            input.page(),
            input.flags(),
        )
    }

    /// The fields of a profile the summary is built from, read in a scrambled order.
    pub type ProfileParts<'a> = (
        Option<&'a str>,
        Option<u32>,
        Option<&'a str>,
        Option<i64>,
        Option<u64>,
        Option<Kind>,
        Option<&'a str>,
        Option<Millitime>,
        Option<u32>,
        Option<&'a str>,
        Option<bool>,
        Option<i64>,
        Option<u32>,
    );

    #[inline(always)]
    pub fn profile_parts(input: ProfileRef<'_>) -> ProfileParts<'_> {
        (
            input.city(),
            input.level(),
            input.name(),
            input.spent(),
            input.id(),
            input.plan(),
            input.country(),
            input.updated(),
            input.age(),
            input.email(),
            input.active(),
            input.score(),
            input.visits(),
        )
    }

    #[inline(always)]
    pub fn build_tiny(parts: TinyParts<'_>, target: &mut [u8]) -> usize {
        let (count, name, id) = parts;
        message!(SummaryBuilder {
            id?: id,
            label?: name,
            count?: count,
        })
        .encode_to_slice(target)
        .unwrap()
    }

    #[inline(always)]
    pub fn build_event(parts: EventParts<'_>, target: &mut [u8]) -> usize {
        let (region, count, id, price, user, kind, page, flags) = parts;
        message!(SummaryBuilder {
            id?: id,
            user?: user,
            label?: page,
            total?: price.map(|price: i64| price.wrapping_mul(i64::from(count.unwrap_or(1)))),
            count?: flags.map(u32::count_ones),
            kind?: kind,
            region?: region,
        })
        .encode_to_slice(target)
        .unwrap()
    }

    #[inline(always)]
    pub fn build_profile(parts: ProfileParts<'_>, target: &mut [u8]) -> usize {
        let (
            city,
            level,
            name,
            spent,
            id,
            plan,
            country,
            updated,
            age,
            email,
            active,
            score,
            visits,
        ) = parts;
        let updated: Option<i64> = updated.map(|updated: Millitime| updated.value());
        message!(SummaryBuilder {
            id?: id,
            user?: name,
            label?: email,
            total?: profile_total(spent, score),
            count: profile_count(level, age, visits, active, updated),
            kind?: plan,
            region?: country.or(city),
        })
        .encode_to_slice(target)
        .unwrap()
    }

    /// The buffer the summary is encoded to.
    pub struct Pp {
        pub target: Vec<u8>,
        len: usize,
    }

    impl Default for Pp {
        fn default() -> Self {
            Self {
                target: vec![0; 4096],
                len: 0,
            }
        }
    }

    impl Format for Pp {
        const FORMAT: &'static str = "proto-packet (message)";

        fn encode_tiny(input: &Tiny) -> Vec<u8> {
            PpTiny::default()
                .with_id(input.id)
                .with_name(input.name.clone())
                .with_count(input.count)
                .encode_as_vec()
                .unwrap()
        }

        fn encode_event(input: &super::Event) -> Vec<u8> {
            Event::default()
                .with_id(input.id)
                .with_user(input.user.clone())
                .with_kind(input.kind.map(kind))
                .with_count(input.count)
                .with_page(input.page.clone())
                .with_price(input.price)
                .with_region(input.region.clone())
                .with_flags(input.flags)
                .encode_as_vec()
                .unwrap()
        }

        fn encode_profile(input: &Profile) -> Vec<u8> {
            PpProfile::default()
                .with_id(input.id)
                .with_name(input.name.clone())
                .with_email(input.email.clone())
                .with_age(input.age)
                .with_country(input.country.clone())
                .with_city(input.city.clone())
                .with_score(input.score)
                .with_level(input.level)
                .with_created(input.created.map(Millitime::new))
                .with_updated(input.updated.map(Millitime::new))
                .with_plan(input.plan.map(kind))
                .with_visits(input.visits)
                .with_spent(input.spent)
                .with_referrer(input.referrer.clone())
                .with_lang(input.lang.clone())
                .with_active(input.active)
                .encode_as_vec()
                .unwrap()
        }

        fn tiny(&mut self, bytes: &[u8]) -> usize {
            let input: TinyRef<'_> = TinyRef::new(bytes).unwrap();
            self.len = build_tiny(tiny_parts(input), self.target.as_mut_slice());
            self.len
        }

        fn event(&mut self, bytes: &[u8]) -> usize {
            let input: EventRef<'_> = EventRef::new(bytes).unwrap();
            self.len = build_event(event_parts(input), self.target.as_mut_slice());
            self.len
        }

        fn profile(&mut self, bytes: &[u8]) -> usize {
            let input: ProfileRef<'_> = ProfileRef::new(bytes).unwrap();
            self.len = build_profile(profile_parts(input), self.target.as_mut_slice());
            self.len
        }

        fn summary(&self) -> &[u8] {
            &self.target[..self.len]
        }

        fn read_summary(bytes: &[u8]) -> Summary {
            let summary: PpSummary = SummaryRef::new(bytes).unwrap().decode();
            Summary {
                id: summary.id(),
                user: summary.user().map(str::to_string),
                label: summary.label().map(str::to_string),
                total: summary.total(),
                count: summary.count(),
                kind: summary.kind().map(model_kind),
                region: summary.region().map(str::to_string),
            }
        }
    }
}

mod fb {
    //! FlatBuffers, with a table for each input & a builder that is reused for the summary.

    use super::{Format, Profile, Summary, Tiny, profile_count, profile_total};
    use crate::fb_gen::bench as fb;
    use flatbuffers::FlatBufferBuilder;

    fn kind(kind: super::Kind) -> fb::Kind {
        match kind {
            super::Kind::Click => fb::Kind::Click,
            super::Kind::Visit => fb::Kind::Visit,
            super::Kind::Buy => fb::Kind::Buy,
        }
    }

    fn model_kind(kind: fb::Kind) -> super::Kind {
        match kind {
            fb::Kind::Click => super::Kind::Click,
            fb::Kind::Visit => super::Kind::Visit,
            fb::Kind::Buy => super::Kind::Buy,
            _ => unreachable!("an unrecognized kind"),
        }
    }

    /// The builder of the summary, which keeps its buffer between summaries.
    pub struct Fb {
        builder: FlatBufferBuilder<'static>,
    }

    impl Default for Fb {
        fn default() -> Self {
            Self {
                builder: FlatBufferBuilder::with_capacity(4096),
            }
        }
    }

    impl Fb {
        /// Builds the summary of the fields.
        #[allow(clippy::too_many_arguments)]
        #[inline(always)]
        fn build(
            &mut self,
            id: Option<u64>,
            user: Option<&str>,
            label: Option<&str>,
            total: Option<i64>,
            count: Option<u32>,
            kind: Option<fb::Kind>,
            region: Option<&str>,
        ) -> usize {
            let b: &mut FlatBufferBuilder<'static> = &mut self.builder;
            b.reset();
            let user = user.map(|user: &str| b.create_string(user));
            let label = label.map(|label: &str| b.create_string(label));
            let region = region.map(|region: &str| b.create_string(region));
            let root = fb::Summary::create(
                b,
                &fb::SummaryArgs {
                    id,
                    user,
                    label,
                    total,
                    count,
                    kind,
                    region,
                },
            );
            b.finish(root, None);
            b.finished_data().len()
        }
    }

    impl Format for Fb {
        const FORMAT: &'static str = "flatbuffers";

        fn encode_tiny(input: &Tiny) -> Vec<u8> {
            let mut b: FlatBufferBuilder<'_> = FlatBufferBuilder::new();
            let name = input
                .name
                .as_deref()
                .map(|name: &str| b.create_string(name));
            let root = fb::Tiny::create(
                &mut b,
                &fb::TinyArgs {
                    id: input.id,
                    name,
                    count: input.count,
                },
            );
            b.finish(root, None);
            b.finished_data().to_vec()
        }

        fn encode_event(input: &super::Event) -> Vec<u8> {
            let mut b: FlatBufferBuilder<'_> = FlatBufferBuilder::new();
            let user = input
                .user
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let page = input
                .page
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let region = input
                .region
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let root = fb::Event::create(
                &mut b,
                &fb::EventArgs {
                    id: input.id,
                    user,
                    kind: input.kind.map(kind),
                    count: input.count,
                    page,
                    price: input.price,
                    region,
                    flags: input.flags,
                },
            );
            b.finish(root, None);
            b.finished_data().to_vec()
        }

        fn encode_profile(input: &Profile) -> Vec<u8> {
            let mut b: FlatBufferBuilder<'_> = FlatBufferBuilder::new();
            let name = input
                .name
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let email = input
                .email
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let country = input
                .country
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let city = input
                .city
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let referrer = input
                .referrer
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let lang = input
                .lang
                .as_deref()
                .map(|text: &str| b.create_string(text));
            let root = fb::Profile::create(
                &mut b,
                &fb::ProfileArgs {
                    id: input.id,
                    name,
                    email,
                    age: input.age,
                    country,
                    city,
                    score: input.score,
                    level: input.level,
                    created: input.created,
                    updated: input.updated,
                    plan: input.plan.map(kind),
                    visits: input.visits,
                    spent: input.spent,
                    referrer,
                    lang,
                    active: input.active,
                },
            );
            b.finish(root, None);
            b.finished_data().to_vec()
        }

        fn tiny(&mut self, bytes: &[u8]) -> usize {
            let input: fb::Tiny<'_> = flatbuffers::root::<fb::Tiny<'_>>(bytes).unwrap();
            let (count, name, id) = (input.count(), input.name(), input.id());
            self.build(id, None, name, None, count, None, None)
        }

        fn event(&mut self, bytes: &[u8]) -> usize {
            let input: fb::Event<'_> = flatbuffers::root::<fb::Event<'_>>(bytes).unwrap();
            let region: Option<&str> = input.region();
            let count: Option<u32> = input.count();
            let id: Option<u64> = input.id();
            let price: Option<i64> = input.price();
            let user: Option<&str> = input.user();
            let kind: Option<fb::Kind> = input.kind();
            let page: Option<&str> = input.page();
            let flags: Option<u32> = input.flags();
            self.build(
                id,
                user,
                page,
                price.map(|price: i64| price.wrapping_mul(i64::from(count.unwrap_or(1)))),
                flags.map(u32::count_ones),
                kind,
                region,
            )
        }

        fn profile(&mut self, bytes: &[u8]) -> usize {
            let input: fb::Profile<'_> = flatbuffers::root::<fb::Profile<'_>>(bytes).unwrap();
            let city: Option<&str> = input.city();
            let level: Option<u32> = input.level();
            let name: Option<&str> = input.name();
            let spent: Option<i64> = input.spent();
            let id: Option<u64> = input.id();
            let plan: Option<fb::Kind> = input.plan();
            let country: Option<&str> = input.country();
            let updated: Option<i64> = input.updated();
            let age: Option<u32> = input.age();
            let email: Option<&str> = input.email();
            let active: Option<bool> = input.active();
            let score: Option<i64> = input.score();
            let visits: Option<u32> = input.visits();
            self.build(
                id,
                name,
                email,
                profile_total(spent, score),
                Some(profile_count(level, age, visits, active, updated)),
                plan,
                country.or(city),
            )
        }

        fn summary(&self) -> &[u8] {
            self.builder.finished_data()
        }

        fn read_summary(bytes: &[u8]) -> Summary {
            let summary: fb::Summary<'_> = flatbuffers::root::<fb::Summary<'_>>(bytes).unwrap();
            Summary {
                id: summary.id(),
                user: summary.user().map(str::to_string),
                label: summary.label().map(str::to_string),
                total: summary.total(),
                count: summary.count(),
                kind: summary.kind().map(model_kind),
                region: summary.region().map(str::to_string),
            }
        }
    }
}

mod capnp {
    //! Cap'n Proto, with a struct for each input, an optional number as a union with a void case, & a scratch space
    //! that is reused for the summary.

    use super::{Format, Packed, Profile, Summary, Tiny, profile_count, profile_total};
    use crate::bench_capnp as cp;
    use capnp::message::{
        Builder, HeapAllocator, Reader, ReaderOptions, ScratchSpaceHeapAllocator,
    };
    use capnp::serialize::NoAllocSliceSegments;

    /// Opens the message in the `bytes`, which reads its segment table.
    fn open(bytes: &[u8]) -> Reader<NoAllocSliceSegments<'_>> {
        let mut slice: &[u8] = bytes;
        capnp::serialize::read_message_from_flat_slice_no_alloc(&mut slice, ReaderOptions::new())
            .unwrap()
    }

    /// Reads a text that may be absent, & checks that it is UTF-8.
    fn text(has: bool, text: capnp::Result<capnp::text::Reader<'_>>) -> Option<&str> {
        has.then(|| text.unwrap().to_str().unwrap())
    }

    fn kind(kind: super::Kind) -> cp::Kind {
        match kind {
            super::Kind::Click => cp::Kind::Click,
            super::Kind::Visit => cp::Kind::Visit,
            super::Kind::Buy => cp::Kind::Buy,
        }
    }

    fn model_kind(kind: cp::Kind) -> super::Kind {
        match kind {
            cp::Kind::Click => super::Kind::Click,
            cp::Kind::Visit => super::Kind::Visit,
            cp::Kind::Buy => super::Kind::Buy,
        }
    }

    /// Sets an optional number, which is a union with a void case.
    macro_rules! set_option {
        ($builder:expr, $get:ident, $value:expr) => {{
            let mut field = $builder.reborrow().$get();
            match $value {
                Some(value) => field.set_some(value),
                None => field.set_none(()),
            }
        }};
    }

    /// Gets an optional number, which is a union with a void case.
    macro_rules! get_option {
        ($reader:expr, $get:ident, $module:ident :: $field:ident) => {
            match $reader.$get().which().unwrap() {
                cp::$module::$field::None(()) => None,
                cp::$module::$field::Some(value) => Some(value),
            }
        };
    }

    /// Gets an optional kind, which is a union with a void case.
    macro_rules! get_kind {
        ($reader:expr, $get:ident, $module:ident :: $field:ident) => {
            match $reader.$get().which().unwrap() {
                cp::$module::$field::None(()) => None,
                cp::$module::$field::Some(value) => Some(value.unwrap()),
            }
        };
    }

    /// Writes a message to a new vec.
    fn to_vec(message: &Builder<HeapAllocator>) -> Vec<u8> {
        capnp::serialize::write_message_to_words(message)
    }

    /// The scratch space of the summary & the buffer it's written to, which are reused.
    pub struct Capnp {
        allocator: Option<ScratchSpaceHeapAllocator<'static>>,
        buffer: Vec<u8>,
    }

    impl Default for Capnp {
        fn default() -> Self {
            let scratch: &'static mut [capnp::Word] = capnp::Word::allocate_zeroed_vec(512).leak();
            Self {
                allocator: Some(ScratchSpaceHeapAllocator::new(
                    capnp::Word::words_to_bytes_mut(scratch),
                )),
                buffer: Vec::with_capacity(4096),
            }
        }
    }

    impl Capnp {
        /// Builds the summary of the fields.
        #[allow(clippy::too_many_arguments)]
        #[inline(always)]
        fn build(
            &mut self,
            id: Option<u64>,
            user: Option<&str>,
            label: Option<&str>,
            total: Option<i64>,
            count: Option<u32>,
            kind: Option<cp::Kind>,
            region: Option<&str>,
        ) -> usize {
            let allocator: ScratchSpaceHeapAllocator<'static> = self.allocator.take().unwrap();
            let mut message: Builder<ScratchSpaceHeapAllocator<'static>> = Builder::new(allocator);
            {
                let mut summary: cp::summary::Builder<'_> = message.init_root();
                set_option!(summary, get_id, id);
                if let Some(user) = user {
                    summary.set_user(user);
                }
                if let Some(label) = label {
                    summary.set_label(label);
                }
                set_option!(summary, get_total, total);
                set_option!(summary, get_count, count);
                set_option!(summary, get_kind, kind);
                if let Some(region) = region {
                    summary.set_region(region);
                }
            }
            self.buffer.clear();
            capnp::serialize::write_message(&mut self.buffer, &message).unwrap();
            self.allocator = Some(message.into_allocator());
            self.buffer.len()
        }
    }

    impl Format for Capnp {
        const FORMAT: &'static str = "capnp";

        fn encode_tiny(input: &Tiny) -> Vec<u8> {
            let mut message: Builder<HeapAllocator> = Builder::new_default();
            let mut root: cp::tiny::Builder<'_> = message.init_root();
            set_option!(root, get_id, input.id);
            if let Some(name) = &input.name {
                root.set_name(name.as_str());
            }
            set_option!(root, get_count, input.count);
            to_vec(&message)
        }

        fn encode_event(input: &super::Event) -> Vec<u8> {
            let mut message: Builder<HeapAllocator> = Builder::new_default();
            let mut root: cp::event::Builder<'_> = message.init_root();
            set_option!(root, get_id, input.id);
            if let Some(user) = &input.user {
                root.set_user(user.as_str());
            }
            set_option!(root, get_kind, input.kind.map(kind));
            set_option!(root, get_count, input.count);
            if let Some(page) = &input.page {
                root.set_page(page.as_str());
            }
            set_option!(root, get_price, input.price);
            if let Some(region) = &input.region {
                root.set_region(region.as_str());
            }
            set_option!(root, get_flags, input.flags);
            to_vec(&message)
        }

        fn encode_profile(input: &Profile) -> Vec<u8> {
            let mut message: Builder<HeapAllocator> = Builder::new_default();
            let mut root: cp::profile::Builder<'_> = message.init_root();
            set_option!(root, get_id, input.id);
            if let Some(text) = &input.name {
                root.set_name(text.as_str());
            }
            if let Some(text) = &input.email {
                root.set_email(text.as_str());
            }
            set_option!(root, get_age, input.age);
            if let Some(text) = &input.country {
                root.set_country(text.as_str());
            }
            if let Some(text) = &input.city {
                root.set_city(text.as_str());
            }
            set_option!(root, get_score, input.score);
            set_option!(root, get_level, input.level);
            set_option!(root, get_created, input.created);
            set_option!(root, get_updated, input.updated);
            set_option!(root, get_plan, input.plan.map(kind));
            set_option!(root, get_visits, input.visits);
            set_option!(root, get_spent, input.spent);
            if let Some(text) = &input.referrer {
                root.set_referrer(text.as_str());
            }
            if let Some(text) = &input.lang {
                root.set_lang(text.as_str());
            }
            set_option!(root, get_active, input.active);
            to_vec(&message)
        }

        fn tiny(&mut self, bytes: &[u8]) -> usize {
            let message: Reader<NoAllocSliceSegments<'_>> = open(bytes);
            let input: cp::tiny::Reader<'_> = message.get_root().unwrap();
            let count: Option<u32> = get_option!(input, get_count, tiny::count);
            let name: Option<&str> = text(input.has_name(), input.get_name());
            let id: Option<u64> = get_option!(input, get_id, tiny::id);
            self.build(id, None, name, None, count, None, None)
        }

        fn event(&mut self, bytes: &[u8]) -> usize {
            let message: Reader<NoAllocSliceSegments<'_>> = open(bytes);
            let input: cp::event::Reader<'_> = message.get_root().unwrap();
            let region: Option<&str> = text(input.has_region(), input.get_region());
            let count: Option<u32> = get_option!(input, get_count, event::count);
            let id: Option<u64> = get_option!(input, get_id, event::id);
            let price: Option<i64> = get_option!(input, get_price, event::price);
            let user: Option<&str> = text(input.has_user(), input.get_user());
            let kind: Option<cp::Kind> = get_kind!(input, get_kind, event::kind);
            let page: Option<&str> = text(input.has_page(), input.get_page());
            let flags: Option<u32> = get_option!(input, get_flags, event::flags);
            self.build(
                id,
                user,
                page,
                price.map(|price: i64| price.wrapping_mul(i64::from(count.unwrap_or(1)))),
                flags.map(u32::count_ones),
                kind,
                region,
            )
        }

        fn profile(&mut self, bytes: &[u8]) -> usize {
            let message: Reader<NoAllocSliceSegments<'_>> = open(bytes);
            let input: cp::profile::Reader<'_> = message.get_root().unwrap();
            let city: Option<&str> = text(input.has_city(), input.get_city());
            let level: Option<u32> = get_option!(input, get_level, profile::level);
            let name: Option<&str> = text(input.has_name(), input.get_name());
            let spent: Option<i64> = get_option!(input, get_spent, profile::spent);
            let id: Option<u64> = get_option!(input, get_id, profile::id);
            let plan: Option<cp::Kind> = get_kind!(input, get_plan, profile::plan);
            let country: Option<&str> = text(input.has_country(), input.get_country());
            let updated: Option<i64> = get_option!(input, get_updated, profile::updated);
            let age: Option<u32> = get_option!(input, get_age, profile::age);
            let email: Option<&str> = text(input.has_email(), input.get_email());
            let active: Option<bool> = get_option!(input, get_active, profile::active);
            let score: Option<i64> = get_option!(input, get_score, profile::score);
            let visits: Option<u32> = get_option!(input, get_visits, profile::visits);
            self.build(
                id,
                name,
                email,
                profile_total(spent, score),
                Some(profile_count(level, age, visits, active, updated)),
                plan,
                country.or(city),
            )
        }

        fn summary(&self) -> &[u8] {
            self.buffer.as_slice()
        }

        fn read_summary(bytes: &[u8]) -> Summary {
            let aligned: Packed = Packed::new([bytes.to_vec()]);
            let message: Reader<NoAllocSliceSegments<'_>> = open(aligned.iter().next().unwrap());
            let summary: cp::summary::Reader<'_> = message.get_root().unwrap();
            Summary {
                id: get_option!(summary, get_id, summary::id),
                user: text(summary.has_user(), summary.get_user()).map(str::to_string),
                label: text(summary.has_label(), summary.get_label()).map(str::to_string),
                total: get_option!(summary, get_total, summary::total),
                count: get_option!(summary, get_count, summary::count),
                kind: get_kind!(summary, get_kind, summary::kind).map(model_kind),
                region: text(summary.has_region(), summary.get_region()).map(str::to_string),
            }
        }
    }
}

mod prost {
    //! Protocol Buffers, with the `prost` crate. An input is decoded, & its strings are moved into the summary.

    use super::{Format, Summary, profile_count, profile_total};
    use prost::Message;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, prost::Enumeration)]
    #[repr(i32)]
    pub enum Kind {
        Unspecified = 0,
        Click = 1,
        Visit = 2,
        Buy = 3,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub struct Tiny {
        #[prost(uint64, optional, tag = "1")]
        pub id: Option<u64>,
        #[prost(string, optional, tag = "2")]
        pub name: Option<String>,
        #[prost(uint32, optional, tag = "3")]
        pub count: Option<u32>,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub struct Event {
        #[prost(uint64, optional, tag = "1")]
        pub id: Option<u64>,
        #[prost(string, optional, tag = "2")]
        pub user: Option<String>,
        #[prost(enumeration = "Kind", optional, tag = "3")]
        pub kind: Option<i32>,
        #[prost(uint32, optional, tag = "4")]
        pub count: Option<u32>,
        #[prost(string, optional, tag = "5")]
        pub page: Option<String>,
        #[prost(int64, optional, tag = "6")]
        pub price: Option<i64>,
        #[prost(string, optional, tag = "7")]
        pub region: Option<String>,
        #[prost(uint32, optional, tag = "8")]
        pub flags: Option<u32>,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub struct Profile {
        #[prost(uint64, optional, tag = "1")]
        pub id: Option<u64>,
        #[prost(string, optional, tag = "2")]
        pub name: Option<String>,
        #[prost(string, optional, tag = "3")]
        pub email: Option<String>,
        #[prost(uint32, optional, tag = "4")]
        pub age: Option<u32>,
        #[prost(string, optional, tag = "5")]
        pub country: Option<String>,
        #[prost(string, optional, tag = "6")]
        pub city: Option<String>,
        #[prost(int64, optional, tag = "7")]
        pub score: Option<i64>,
        #[prost(uint32, optional, tag = "8")]
        pub level: Option<u32>,
        #[prost(int64, optional, tag = "9")]
        pub created: Option<i64>,
        #[prost(int64, optional, tag = "10")]
        pub updated: Option<i64>,
        #[prost(enumeration = "Kind", optional, tag = "11")]
        pub plan: Option<i32>,
        #[prost(uint32, optional, tag = "12")]
        pub visits: Option<u32>,
        #[prost(int64, optional, tag = "13")]
        pub spent: Option<i64>,
        #[prost(string, optional, tag = "14")]
        pub referrer: Option<String>,
        #[prost(string, optional, tag = "15")]
        pub lang: Option<String>,
        #[prost(bool, optional, tag = "16")]
        pub active: Option<bool>,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub struct PbSummary {
        #[prost(uint64, optional, tag = "1")]
        pub id: Option<u64>,
        #[prost(string, optional, tag = "2")]
        pub user: Option<String>,
        #[prost(string, optional, tag = "3")]
        pub label: Option<String>,
        #[prost(int64, optional, tag = "4")]
        pub total: Option<i64>,
        #[prost(uint32, optional, tag = "5")]
        pub count: Option<u32>,
        #[prost(enumeration = "Kind", optional, tag = "6")]
        pub kind: Option<i32>,
        #[prost(string, optional, tag = "7")]
        pub region: Option<String>,
    }

    fn kind(kind: super::Kind) -> i32 {
        match kind {
            super::Kind::Click => Kind::Click as i32,
            super::Kind::Visit => Kind::Visit as i32,
            super::Kind::Buy => Kind::Buy as i32,
        }
    }

    fn model_kind(kind: i32) -> super::Kind {
        match Kind::try_from(kind) {
            Ok(Kind::Click) => super::Kind::Click,
            Ok(Kind::Visit) => super::Kind::Visit,
            Ok(Kind::Buy) => super::Kind::Buy,
            _ => unreachable!("an unrecognized kind"),
        }
    }

    /// The buffer the summary is encoded to.
    pub struct Prost {
        buffer: Vec<u8>,
    }

    impl Default for Prost {
        fn default() -> Self {
            Self {
                buffer: Vec::with_capacity(4096),
            }
        }
    }

    impl Prost {
        /// Encodes the `summary`.
        #[inline(always)]
        fn encode(&mut self, summary: &PbSummary) -> usize {
            self.buffer.clear();
            summary.encode(&mut self.buffer).unwrap();
            self.buffer.len()
        }
    }

    impl Format for Prost {
        const FORMAT: &'static str = "protobuf (prost)";

        fn encode_tiny(input: &super::Tiny) -> Vec<u8> {
            Tiny {
                id: input.id,
                name: input.name.clone(),
                count: input.count,
            }
            .encode_to_vec()
        }

        fn encode_event(input: &super::Event) -> Vec<u8> {
            Event {
                id: input.id,
                user: input.user.clone(),
                kind: input.kind.map(kind),
                count: input.count,
                page: input.page.clone(),
                price: input.price,
                region: input.region.clone(),
                flags: input.flags,
            }
            .encode_to_vec()
        }

        fn encode_profile(input: &super::Profile) -> Vec<u8> {
            Profile {
                id: input.id,
                name: input.name.clone(),
                email: input.email.clone(),
                age: input.age,
                country: input.country.clone(),
                city: input.city.clone(),
                score: input.score,
                level: input.level,
                created: input.created,
                updated: input.updated,
                plan: input.plan.map(kind),
                visits: input.visits,
                spent: input.spent,
                referrer: input.referrer.clone(),
                lang: input.lang.clone(),
                active: input.active,
            }
            .encode_to_vec()
        }

        fn tiny(&mut self, bytes: &[u8]) -> usize {
            let input: Tiny = Tiny::decode(bytes).unwrap();
            let summary: PbSummary = PbSummary {
                id: input.id,
                label: input.name,
                count: input.count,
                ..PbSummary::default()
            };
            self.encode(&summary)
        }

        fn event(&mut self, bytes: &[u8]) -> usize {
            let input: Event = Event::decode(bytes).unwrap();
            let total: Option<i64> = input
                .price
                .map(|price: i64| price.wrapping_mul(i64::from(input.count.unwrap_or(1))));
            let summary: PbSummary = PbSummary {
                id: input.id,
                user: input.user,
                label: input.page,
                total,
                count: input.flags.map(u32::count_ones),
                kind: input.kind,
                region: input.region,
            };
            self.encode(&summary)
        }

        fn profile(&mut self, bytes: &[u8]) -> usize {
            let input: Profile = Profile::decode(bytes).unwrap();
            let summary: PbSummary = PbSummary {
                id: input.id,
                user: input.name,
                label: input.email,
                total: profile_total(input.spent, input.score),
                count: Some(profile_count(
                    input.level,
                    input.age,
                    input.visits,
                    input.active,
                    input.updated,
                )),
                kind: input.plan,
                region: input.country.or(input.city),
            };
            self.encode(&summary)
        }

        fn summary(&self) -> &[u8] {
            self.buffer.as_slice()
        }

        fn read_summary(bytes: &[u8]) -> Summary {
            let summary: PbSummary = PbSummary::decode(bytes).unwrap();
            Summary {
                id: summary.id,
                user: summary.user,
                label: summary.label,
                total: summary.total,
                count: summary.count,
                kind: summary.kind.map(model_kind),
                region: summary.region,
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Running

/// Measures the pipeline of a format over the `inputs`, after checking each summary against the `expected` one.
fn measure<F: Format>(
    harness: &Harness,
    records: &mut Vec<Record>,
    dataset: &'static str,
    inputs: &Packed,
    expected: &[Summary],
    run: fn(&mut F, &[u8]) -> usize,
) {
    let mut format: F = F::default();
    for (input, expected) in inputs.iter().zip(expected) {
        run(&mut format, input);
        assert_eq!(
            &F::read_summary(format.summary()),
            expected,
            "{}: {dataset}",
            F::FORMAT
        );
    }
    let time: f64 = harness.measure(|| {
        let mut len: usize = 0;
        for input in inputs.iter() {
            len += run(&mut format, black_box(input));
        }
        len
    });
    let push = |records: &mut Vec<Record>, metric: &'static str, value: f64, unit: &'static str| {
        records.push(Record {
            dataset,
            format: F::FORMAT,
            metric,
            value,
            unit,
        });
    };
    push(records, "size", inputs.average_len(), "bytes");
    push(records, "pipeline", time / COUNT as f64, "ns");
}

/// Measures where the time of the ProtoPacket pipeline goes: validating, reading, & building & encoding.
macro_rules! breakdown {
    ($harness:expr, $records:expr, $dataset:expr, $inputs:expr, $reference:ident, $parts:path, $build:path) => {{
        let inputs: &Packed = $inputs;
        let mut target: Vec<u8> = vec![0; 4096];
        let per_input = |time: f64| time / COUNT as f64;
        let validate: f64 = $harness.measure(|| {
            inputs
                .iter()
                .filter(|input: &&[u8]| {
                    crate::pp_message::pipeline::$reference::validate(black_box(input)).is_ok()
                })
                .count()
        });
        let read: f64 = $harness.measure(|| {
            for input in inputs.iter() {
                let input = unsafe {
                    crate::pp_message::pipeline::$reference::new_unchecked(black_box(input))
                };
                black_box($parts(input));
            }
        });
        let build: f64 = $harness.measure(|| {
            let mut len: usize = 0;
            for input in inputs.iter() {
                let input = unsafe {
                    crate::pp_message::pipeline::$reference::new_unchecked(black_box(input))
                };
                len += $build($parts(input), target.as_mut_slice());
            }
            len
        });
        for (metric, value) in [
            ("validate", validate),
            ("read, no check", read),
            ("read & build, no check", build),
        ] {
            $records.push(Record {
                dataset: $dataset,
                format: <pp::Pp as Format>::FORMAT,
                metric,
                value: per_input(value),
                unit: "ns",
            });
        }
    }};
}

/// Runs every format over the inputs of each size & rate.
pub fn run(harness: &Harness, records: &mut Vec<Record>) {
    for (index, rate) in RATES.into_iter().enumerate() {
        let mut make: Inputs = Inputs {
            rng: Rng::new(0x9E37_79B9_7F4A_7C15 ^ rate),
            rate,
        };
        let tiny: Vec<Tiny> = (0..COUNT).map(|_| make.tiny()).collect();
        let event: Vec<Event> = (0..COUNT).map(|_| make.event()).collect();
        let profile: Vec<Profile> = (0..COUNT).map(|_| make.profile()).collect();
        let tiny_expected: Vec<Summary> = tiny.iter().map(Tiny::summary).collect();
        let event_expected: Vec<Summary> = event.iter().map(Event::summary).collect();
        let profile_expected: Vec<Summary> = profile.iter().map(Profile::summary).collect();

        macro_rules! formats {
            ($($format:ty),*) => {$({
                let inputs: Packed = Packed::new(tiny.iter().map(<$format>::encode_tiny));
                measure::<$format>(harness, records, TINY[index], &inputs, &tiny_expected, <$format>::tiny);
                let inputs: Packed = Packed::new(event.iter().map(<$format>::encode_event));
                measure::<$format>(harness, records, EVENT[index], &inputs, &event_expected, <$format>::event);
                let inputs: Packed = Packed::new(profile.iter().map(<$format>::encode_profile));
                measure::<$format>(harness, records, PROFILE[index], &inputs, &profile_expected, <$format>::profile);
            })*};
        }
        formats!(pp::Pp, fb::Fb, capnp::Capnp, prost::Prost);

        let inputs: Packed = Packed::new(tiny.iter().map(pp::Pp::encode_tiny));
        breakdown!(
            harness,
            records,
            TINY[index],
            &inputs,
            TinyRef,
            pp::tiny_parts,
            pp::build_tiny
        );
        let inputs: Packed = Packed::new(event.iter().map(pp::Pp::encode_event));
        breakdown!(
            harness,
            records,
            EVENT[index],
            &inputs,
            EventRef,
            pp::event_parts,
            pp::build_event
        );
        let inputs: Packed = Packed::new(profile.iter().map(pp::Pp::encode_profile));
        breakdown!(
            harness,
            records,
            PROFILE[index],
            &inputs,
            ProfileRef,
            pp::profile_parts,
            pp::build_profile
        );
        eprintln!("  pipeline, {rate}% present done");
    }
}
