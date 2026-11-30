use crate::io::Element;
use crate::serial::{Bytes, Serial, serialize_bytes};
use crate::types::Bitset;
use serde::{Deserialize, Deserializer, Serializer, de, ser};

/// A bitset is a list of `bool` values in a text format, & its encoding in a binary one.
impl Serial for Bitset {
    fn serialize_serial<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if serializer.is_human_readable() {
            serializer.collect_seq(self.iter())
        } else {
            let mut bytes: Vec<u8> = vec![0; self.element_len().map_err(ser::Error::custom)?];
            unsafe { self.encode_element_unchecked(bytes.as_mut_slice()) };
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
            Self::validate_element(bytes.as_slice()).map_err(de::Error::custom)?;
            Ok(Self::decode_element(unsafe {
                Self::read_element_unchecked(bytes.as_slice())
            }))
        }
    }
}
