//! The encoding of the generated ProtoPacket types, as a trait.
//!
//! # Note
//! - The generated code has its encoding as functions of each type, with no trait in common. A
//!   trait lets the benchmark encode any of them the same way.

use crate::{pp_message, pp_struct};
use proto_packet::Error;

/// A generated type that encodes itself.
pub trait Encode {
    /// Gets the encoded length.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded.
    fn encoded_len(&self) -> Result<usize, Error>;

    /// Encodes the value to the `target`. Returns the encoded length.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded or the `target` is too short.
    fn encode_to_slice(&self, target: &mut [u8]) -> Result<usize, Error>;

    /// Encodes the value to the `target`, without checking it. Returns the encoded length.
    ///
    /// # Safety
    /// The `target` must be at least the encoded length.
    unsafe fn encode_to_slice_unchecked(&self, target: &mut [u8]) -> usize;

    /// Encodes the value to the end of the `target`. Returns the encoded length.
    ///
    /// # Note
    /// - The `target` is filled with zeros first, & then the value is encoded over them.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded.
    fn append_to_vec(&self, target: &mut Vec<u8>) -> Result<usize, Error> {
        let len: usize = self.encoded_len()?;
        let start: usize = target.len();
        target.resize(start + len, 0);
        Ok(unsafe { self.encode_to_slice_unchecked(&mut target[start..]) })
    }

    /// Encodes the value to a new vec.
    ///
    /// # Errors
    /// Returns an error if the value can't be encoded.
    fn encode_as_vec(&self) -> Result<Vec<u8>, Error> {
        let mut bytes: Vec<u8> = vec![0; self.encoded_len()?];
        self.encode_to_slice(bytes.as_mut_slice())?;
        Ok(bytes)
    }
}

/// Implements [Encode] for each type, with the functions of the type.
macro_rules! impl_encode {
    ($($type:ty),* $(,)?) => {
        $(
            impl Encode for $type {
                #[inline(always)]
                fn encoded_len(&self) -> Result<usize, Error> {
                    <$type>::encoded_len(self)
                }

                #[inline(always)]
                fn encode_to_slice(&self, target: &mut [u8]) -> Result<usize, Error> {
                    <$type>::encode_to_slice(self, target)
                }

                #[inline(always)]
                unsafe fn encode_to_slice_unchecked(&self, target: &mut [u8]) -> usize {
                    unsafe { <$type>::encode_to_slice_unchecked(self, target) }
                }
            }
        )*
    };
}

impl_encode!(
    pp_message::small::Small,
    pp_message::small::SmallBuilder<'_>,
    pp_message::log::Log,
    pp_message::log::LogBuilder<'_>,
    pp_message::log::LogEntry,
    pp_message::log::LogEntryBuilder<'_>,
    pp_message::mesh::Mesh,
    pp_message::mesh::MeshBuilder<'_>,
    pp_message::order::Order,
    pp_message::order::OrderBuilder<'_>,
    pp_message::wide::Wide,
    pp_message::wide::WideBuilder,
    pp_struct::small::Small,
    pp_struct::small::SmallBuilder<'_>,
    pp_struct::log::Log,
    pp_struct::log::LogBuilder<'_>,
    pp_struct::log::LogEntry,
    pp_struct::log::LogEntryBuilder<'_>,
    pp_struct::mesh::Mesh,
    pp_struct::mesh::MeshBuilder<'_>,
    pp_struct::order::Order,
    pp_struct::order::OrderBuilder<'_>,
    pp_struct::wide::Wide,
);
