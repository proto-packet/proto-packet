use crate::serial::{De, Serial};
use serde::de::{Error, Expected, IgnoredAny, SeqAccess};

/// Gets the next element of the `seq`, which is the field at the `index` of a struct.
///
/// # Errors
/// Returns an error if there is no element, or it isn't of the type.
pub fn next_element<'de, T, A>(
    seq: &mut A,
    index: usize,
    expected: &dyn Expected,
) -> Result<T, A::Error>
where
    T: Serial,
    A: SeqAccess<'de>,
{
    match seq.next_element::<De<T>>()? {
        Some(value) => Ok(value.into_value()),
        None => Err(A::Error::invalid_length(index, expected)),
    }
}

/// Checks that the `seq` of a struct with `len` fields has no trailing elements.
///
/// # Errors
/// Returns an error if the `seq` has another element.
pub fn end_seq<'de, A>(seq: &mut A, len: usize, expected: &dyn Expected) -> Result<(), A::Error>
where
    A: SeqAccess<'de>,
{
    if seq.next_element::<IgnoredAny>()?.is_some() {
        return Err(A::Error::invalid_length(len + 1, expected));
    }
    Ok(())
}

/// Sets the `slot` of the field with the `name` to the `value`.
///
/// # Note
/// - An absent `value` leaves the `slot` as it is.
/// - Repeating a field is an error even when one or both values are absent.
///
/// # Errors
/// Returns an error if the field was already seen.
pub fn set_field<T, E>(
    slot: &mut Option<T>,
    seen: &mut bool,
    value: Option<T>,
    name: &'static str,
) -> Result<(), E>
where
    E: Error,
{
    if *seen {
        return Err(E::duplicate_field(name));
    }
    *seen = true;
    if let Some(value) = value {
        *slot = Some(value);
    }
    Ok(())
}

/// Gets the value of the required field with the `name` from its `slot`.
///
/// # Errors
/// Returns an error if the field wasn't set.
pub fn required_field<T, E>(slot: Option<T>, name: &'static str) -> Result<T, E>
where
    E: Error,
{
    slot.ok_or_else(|| E::missing_field(name))
}
