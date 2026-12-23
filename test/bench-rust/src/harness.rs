//! The timing harness and the interface every format implements for a dataset.

use crate::model::Model;
use std::hint::black_box;
use std::time::{Duration, Instant};

/// A format's code for one dataset.
///
/// # Note
/// - A measurement a format can't do returns `None`, and its cell of the report is empty.
/// - Every measurement returns a number that depends on its work, so the work can't be removed.
pub trait Codec<M>: Sized
where
    M: Model,
{
    /// The name of the format.
    const FORMAT: &'static str;

    /// Creates the codec of the `model`. This builds the format's own values and encodes them once.
    fn new(model: &M) -> Self;

    /// Gets the encoded bytes.
    fn bytes(&self) -> &[u8];

    /// Gets other encodings of the format that are only reported by their size, each with the
    /// name of its row. (ex: the packed encoding of Cap'n Proto)
    fn extra_sizes(&self) -> Vec<(&'static str, Vec<u8>)> {
        Vec::default()
    }

    /// Encodes the format's own in-memory values, into a buffer that is reused. Returns the
    /// encoded length.
    fn encode(&mut self) -> usize;

    /// Gets the bytes that the last `encode` wrote.
    fn encoded(&self) -> &[u8];

    /// Decodes the bytes to owned values, with validation. Returns a number from the values.
    fn decode(&self) -> Option<u64> {
        self.decode_bytes(self.bytes())
    }

    /// Decodes `bytes` to owned values, with validation. Returns a number from the values.
    fn decode_bytes(&self, _bytes: &[u8]) -> Option<u64> {
        None
    }

    /// Decodes the bytes to owned values, trusting them. Returns a number from the values.
    fn decode_trusted(&self) -> Option<u64> {
        None
    }

    /// Checks that the decoded values are the values of the `model`. This isn't timed.
    fn check_decode(&self, _model: &M) {}

    /// Validates the bytes without reading the values. Returns a number from the result.
    fn validate(&self) -> Option<u64> {
        None
    }

    /// Validates the bytes, and then reads every field in place into the checksum.
    fn read_all(&self) -> Option<u64> {
        None
    }

    /// Reads every field in place into the checksum, trusting the bytes.
    fn read_all_trusted(&self) -> Option<u64> {
        None
    }

    /// Reads one field of a late element, trusting the bytes. See [Model::read_one].
    fn read_one(&self) -> Option<u64> {
        None
    }
}

/// A measured value of the report.
#[derive(Clone, Debug)]
pub struct Record {
    pub dataset: &'static str,
    pub format: &'static str,
    pub metric: &'static str,
    pub value: f64,
    pub unit: &'static str,
}

/// The timing harness.
///
/// # Note
/// - The number of calls of a sample is set so a sample takes about the sample time.
/// - A measurement is the median of its samples, after a warmup.
#[derive(Copy, Clone, Debug)]
pub struct Harness {
    pub warmup: Duration,
    pub sample: Duration,
    pub samples: usize,
}

impl Harness {
    /// Creates the harness. A quick harness is only good for checking that everything runs.
    pub fn new(is_quick: bool) -> Self {
        if is_quick {
            Self {
                warmup: Duration::from_millis(5),
                sample: Duration::from_millis(5),
                samples: 3,
            }
        } else {
            Self {
                warmup: Duration::from_millis(150),
                sample: Duration::from_millis(40),
                samples: 11,
            }
        }
    }

    /// Measures the nanoseconds one call of `f` takes.
    pub fn measure<R>(&self, mut f: impl FnMut() -> R) -> f64 {
        let mut calls: u64 = 1;
        let per_call: f64 = loop {
            let elapsed: Duration = Self::time(calls, &mut f);
            if elapsed >= self.sample / 8 || calls >= 1 << 34 {
                break elapsed.as_nanos() as f64 / calls as f64;
            }
            calls *= 2;
        };
        let calls: u64 = ((self.sample.as_nanos() as f64 / per_call.max(0.01)) as u64).max(1);
        let warmup_start: Instant = Instant::now();
        while warmup_start.elapsed() < self.warmup {
            black_box(Self::time(calls, &mut f));
        }
        let mut samples: Vec<f64> = (0..self.samples)
            .map(|_| Self::time(calls, &mut f).as_nanos() as f64 / calls as f64)
            .collect();
        samples.sort_by(f64::total_cmp);
        samples[samples.len() / 2]
    }

    /// Times the `calls` of `f`.
    fn time<R>(calls: u64, f: &mut impl FnMut() -> R) -> Duration {
        let start: Instant = Instant::now();
        for _ in 0..calls {
            black_box(f());
        }
        start.elapsed()
    }

    /// Runs every measurement of the codec `C` on the `model`, into the `records`.
    ///
    /// # Panics
    /// Panics if a path of the codec doesn't read the values of the `model`.
    pub fn run<M, C>(&self, model: &M, records: &mut Vec<Record>)
    where
        M: Model,
        C: Codec<M>,
    {
        let mut codec: C = C::new(model);
        Self::check(&mut codec, model);

        let mut sizes: Vec<(&'static str, Vec<u8>)> = vec![(C::FORMAT, codec.bytes().to_vec())];
        sizes.extend(codec.extra_sizes());
        for (format, bytes) in sizes {
            let mut push_size = |metric: &'static str, value: usize| {
                records.push(Record {
                    dataset: M::NAME,
                    format,
                    metric,
                    value: value as f64,
                    unit: "bytes",
                });
            };
            push_size("size", bytes.len());
            push_size("size lz4", lz4_flex::compress(bytes.as_slice()).len());
            if let Ok(compressed) = zstd::bulk::compress(bytes.as_slice(), 3) {
                push_size("size zstd", compressed.len());
            }
        }

        let mut push = |metric: &'static str, value: f64, unit: &'static str| {
            records.push(Record {
                dataset: M::NAME,
                format: C::FORMAT,
                metric,
                value,
                unit,
            });
        };
        push("encode", self.measure(|| codec.encode()), "ns");
        if codec.decode().is_some() {
            push("decode", self.measure(|| codec.decode()), "ns");
        }
        if codec.decode_trusted().is_some() {
            push(
                "decode trusted",
                self.measure(|| codec.decode_trusted()),
                "ns",
            );
        }
        if codec.validate().is_some() {
            push("validate", self.measure(|| codec.validate()), "ns");
        }
        if codec.read_all().is_some() {
            push("read all", self.measure(|| codec.read_all()), "ns");
        }
        if codec.read_all_trusted().is_some() {
            push(
                "read all trusted",
                self.measure(|| codec.read_all_trusted()),
                "ns",
            );
        }
        if codec.read_one().is_some() {
            push("read one", self.measure(|| codec.read_one()), "ns");
        }

        // The same work with LZ4 around it.
        // - The bytes that an encode wrote are compressed.
        // - The bytes are decompressed into an aligned buffer before decoding them.
        // - The buffers are reused, and the length of the bytes is known.
        let bytes: Vec<u8> = codec.bytes().to_vec();
        let mut packed: Vec<u8> = vec![0; lz4_flex::block::get_maximum_output_size(bytes.len())];
        let packed_len: usize =
            lz4_flex::block::compress_into(bytes.as_slice(), packed.as_mut_slice()).unwrap();
        packed.truncate(packed_len);
        let mut scratch: Vec<u8> = vec![0; lz4_flex::block::get_maximum_output_size(bytes.len())];
        push(
            "encode + lz4",
            self.measure(|| {
                let len: usize = codec.encode();
                let packed_len: usize =
                    lz4_flex::block::compress_into(codec.encoded(), scratch.as_mut_slice())
                        .unwrap();
                black_box(scratch.as_slice());
                len + packed_len
            }),
            "ns",
        );
        assert_eq!(&scratch[..packed_len], packed, "{}: lz4", C::FORMAT);
        if codec.decode().is_some() {
            let mut restored: rkyv::util::AlignedVec<16> =
                rkyv::util::AlignedVec::with_capacity(bytes.len());
            restored.resize(bytes.len(), 0);
            let len: usize =
                lz4_flex::block::decompress_into(packed.as_slice(), restored.as_mut_slice())
                    .unwrap();
            assert_eq!(len, bytes.len(), "{}: lz4", C::FORMAT);
            assert_eq!(restored.as_slice(), bytes.as_slice(), "{}: lz4", C::FORMAT);
            assert!(codec.decode_bytes(restored.as_slice()).is_some());
            push(
                "lz4 + decode",
                self.measure(|| {
                    let packed: &[u8] = black_box(packed.as_slice());
                    let len: usize =
                        lz4_flex::block::decompress_into(packed, restored.as_mut_slice()).unwrap();
                    let decoded: u64 = codec.decode_bytes(&restored.as_slice()[..len]).unwrap();
                    decoded + len as u64
                }),
                "ns",
            );
            assert_eq!(restored.as_slice(), bytes.as_slice(), "{}: lz4", C::FORMAT);
        }
    }

    /// Checks that every path of the `codec` reads the values of the `model`.
    fn check<M, C>(codec: &mut C, model: &M)
    where
        M: Model,
        C: Codec<M>,
    {
        let name: String = format!("{} / {}", M::NAME, C::FORMAT);
        let expected: u64 = model.checksum();
        assert_eq!(
            codec.encode(),
            codec.bytes().len(),
            "{name}: encoded length"
        );
        assert_eq!(codec.encoded(), codec.bytes(), "{name}: encode");
        codec.check_decode(model);
        if let Some(is_valid) = codec.validate() {
            assert_eq!(is_valid, 1, "{name}: validate");
        }
        if let Some(sum) = codec.read_all() {
            assert_eq!(sum, expected, "{name}: read all");
        }
        if let Some(sum) = codec.read_all_trusted() {
            assert_eq!(sum, expected, "{name}: read all trusted");
        }
        if let Some(value) = codec.read_one() {
            assert_eq!(value, model.read_one(), "{name}: read one");
        }
    }
}
