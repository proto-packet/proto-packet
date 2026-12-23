use crate::io::{decode, encode_to_vec};
use crate::serial::{Bytes, Serial, serialize_bytes};
use crate::types::Bitset;
use serde::{Deserialize, Deserializer, Serializer, de, ser};

/// A bitset is a list of `bool` values in a text format, and its encoding in a binary one.
impl Serial for Bitset {
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if serializer.is_human_readable() {
            serializer.collect_seq(self.iter())
        } else {
            let bytes: Vec<u8> = encode_to_vec(self).map_err(ser::Error::custom)?;
            serialize_bytes(bytes.as_slice(), serializer)
        }
    }

    fn deserialize_serial<'de, D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if deserializer.is_human_readable() {
            Vec::<bool>::deserialize(deserializer).map(Bitset::from_iter)
        } else {
            let bytes: Vec<u8> = Bytes::deserialize(deserializer)?.into_vec();
            decode(bytes.as_slice()).map_err(de::Error::custom)
        }
    }
}
