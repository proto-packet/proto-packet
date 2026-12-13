//! bincode 2, with the `serde` derives of the benchmark's own data.
//!
//! bincode is a frozen format that can't be read in place, so it only shows what a plain copy of
//! the fields costs. Every read decodes first.

use crate::harness::Codec;
use crate::model;
use crate::model::Model;
use std::hint::black_box;

/// The codec of any dataset.
///
/// # Note
/// - There is no `validate`, since the only way to check the bytes is to decode them.
pub struct BincodeCodec<M> {
    model: M,
    bytes: Vec<u8>,
    buffer: Vec<u8>,
}

impl<M> Codec<M> for BincodeCodec<M>
where
    M: Model + serde::Serialize + serde::de::DeserializeOwned,
{
    const FORMAT: &'static str = "bincode";

    fn new(model: &M) -> Self {
        let bytes: Vec<u8> =
            bincode::serde::encode_to_vec(model, bincode::config::standard()).unwrap();
        let buffer: Vec<u8> = vec![0; bytes.len()];
        Self {
            model: model.clone(),
            bytes,
            buffer,
        }
    }

    fn bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }

    fn encode(&mut self) -> usize {
        let len: usize = bincode::serde::encode_into_slice(
            black_box(&self.model),
            self.buffer.as_mut_slice(),
            bincode::config::standard(),
        )
        .unwrap();
        black_box(&self.buffer[..len]);
        len
    }

    fn encoded(&self) -> &[u8] {
        self.buffer.as_slice()
    }

    fn decode_bytes(&self, bytes: &[u8]) -> Option<u64> {
        let (decoded, _): (M, usize) =
            bincode::serde::decode_from_slice(black_box(bytes), bincode::config::standard())
                .unwrap();
        black_box(&decoded);
        Some(1)
    }

    fn check_decode(&self, model: &M) {
        assert_eq!(self.buffer, self.bytes, "bincode: encode");
        let (decoded, len): (M, usize) =
            bincode::serde::decode_from_slice(self.bytes.as_slice(), bincode::config::standard())
                .unwrap();
        assert_eq!(len, self.bytes.len(), "bincode: decoded length");
        assert_eq!(&decoded, model, "bincode: decode");
    }

    fn read_all(&self) -> Option<u64> {
        let (decoded, _): (M, usize) = bincode::serde::decode_from_slice(
            black_box(self.bytes.as_slice()),
            bincode::config::standard(),
        )
        .unwrap();
        Some(decoded.checksum())
    }

    fn read_one(&self) -> Option<u64> {
        let (decoded, _): (M, usize) = bincode::serde::decode_from_slice(
            black_box(self.bytes.as_slice()),
            bincode::config::standard(),
        )
        .unwrap();
        Some(decoded.read_one())
    }
}

/// The codec of each dataset.
pub type SmallCodec = BincodeCodec<model::Small>;
pub type Log1Codec = BincodeCodec<model::Log<1>>;
pub type Log100Codec = BincodeCodec<model::Log<100>>;
pub type Log10kCodec = BincodeCodec<model::Log<10_000>>;
pub type Mesh100Codec = BincodeCodec<model::Mesh<100>>;
pub type Mesh10kCodec = BincodeCodec<model::Mesh<10_000>>;
pub type Mesh100kCodec = BincodeCodec<model::Mesh<100_000>>;
pub type Order1Codec = BincodeCodec<model::Order<1>>;
pub type Order20Codec = BincodeCodec<model::Order<20>>;
pub type Order1kCodec = BincodeCodec<model::Order<1_000>>;
pub type Wide2Codec = BincodeCodec<model::Wide<2>>;
pub type Wide8Codec = BincodeCodec<model::Wide<8>>;
pub type Wide32Codec = BincodeCodec<model::Wide<32>>;
