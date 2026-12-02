use crate::serial::{De, Serial};
use serde::de::{Error, Expected, SeqAccess};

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

/// Sets the `slot` of the field with the `name` to the `value`.
///
/// # Note
/// - An absent `value` leaves the `slot` as it is.
///
/// # Errors
/// Returns an error if the field was already set.
pub fn set_field<T, E>(slot: &mut Option<T>, value: Option<T>, name: &'static str) -> Result<(), E>
where
    E: Error,
{
    if let Some(value) = value {
        if slot.is_some() {
            return Err(E::duplicate_field(name));
        }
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
