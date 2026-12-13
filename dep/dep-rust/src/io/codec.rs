use crate::Error;
use crate::io::{Element, Source};
use alloc::vec;
use alloc::vec::Vec;

/// Encodes the `value` to a new vec.
///
/// # Errors
/// Returns an error if the `value` can't be encoded.
pub fn encode_to_vec<S>(value: &S) -> Result<Vec<u8>, Error>
where
    S: Source + ?Sized,
{
    let mut bytes: Vec<u8> = vec![0; value.source_len()?];
    unsafe { value.encode_source_unchecked(bytes.as_mut_slice()) };
    Ok(bytes)
}

/// Decodes a value of the type `T` from its encoded `bytes`.
///
/// # Errors
/// Returns an error if the `bytes` are not a valid `T`.
pub fn decode<T>(bytes: &[u8]) -> Result<T, Error>
where
    T: Element,
{
    T::validate_element(bytes)?;
    Ok(T::decode_element(unsafe {
        T::read_element_unchecked(bytes)
    }))
}
