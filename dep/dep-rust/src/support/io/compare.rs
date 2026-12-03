use crate::io::{Element, EncodedEndList, ListRef, encode_to_vec};
use crate::support::STACK_LEN;
use std::cmp::Ordering;

/// Compares the values `a` & `b` by their encoded bytes.
///
/// Returns `None` when neither can be encoded.
///
/// # Note
/// - A message & a variant are ordered by their encoded bytes.
/// - Two readers with different versions of a message can't agree on an order of its fields.
/// - Two readers with different versions of a variant can't agree on an order of its cases.
/// - A value that can't be encoded comes after one that can.
pub fn cmp_encoded<T>(a: &T, b: &T) -> Option<Ordering>
where
    T: Element,
{
    match (encode_to_vec(a), encode_to_vec(b)) {
        (Ok(a), Ok(b)) => Some(a.cmp(&b)),
        (Ok(_), Err(_)) => Some(Ordering::Less),
        (Err(_), Ok(_)) => Some(Ordering::Greater),
        (Err(_), Err(_)) => None,
    }
}

/// Compares the `value` to the encoded `bytes` of a value of its type, by their encoded bytes.
///
/// # Note
/// - A value that can't be encoded comes after one that can.
pub fn cmp_encoded_to_bytes<T>(value: &T, bytes: &[u8]) -> Ordering
where
    T: Element,
{
    match encode_to_vec(value) {
        Ok(encoded) => encoded.as_slice().cmp(bytes),
        Err(_) => Ordering::Greater,
    }
}

/// Compares the values `a` & `b` by their encoded bytes, by writing them.
///
/// # Note
/// - A fixed-size value of at most 64 bytes is written to the stack, & any other to the heap.
/// - A value that can't be encoded comes after one that can.
/// - Two values that can't be encoded are in the order of their type.
pub(crate) fn cmp_written_bytes<T>(a: &T, b: &T) -> Ordering
where
    T: Element,
{
    match T::SIZE {
        Some(size) if size <= STACK_LEN => {
            let mut a_bytes: [u8; STACK_LEN] = [0; STACK_LEN];
            let mut b_bytes: [u8; STACK_LEN] = [0; STACK_LEN];
            unsafe {
                a.encode_source_unchecked(&mut a_bytes);
                b.encode_source_unchecked(&mut b_bytes);
            }
            a_bytes[..size].cmp(&b_bytes[..size])
        }
        _ => cmp_encoded(a, b).unwrap_or_else(|| a.cmp(b)),
    }
}

/// Compares the numbers `a` & `b` by their first `size` bytes, little-endian.
///
/// # Note
/// - Numbers in an encoding are ordered by these bytes. (ex: a count, a tag number or an end)
#[must_use]
pub(crate) fn cmp_le_bytes(a: u64, b: u64, size: usize) -> Ordering {
    debug_assert!(size <= 8);

    a.to_le_bytes()[..size].cmp(&b.to_le_bytes()[..size])
}

/// Compares the elements `a` & `b` by their encoded bytes, which are back to back.
///
/// # Note
/// - The elements are compared one by one & then by their number.
pub(crate) fn cmp_packed_bytes<T>(a: &[T], b: &[T]) -> Ordering
where
    T: Element,
{
    for (a, b) in a.iter().zip(b) {
        let order: Ordering = a.cmp_element_bytes(b);
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// Compares the elements `a` & `b` of a variable size by their encoded bytes.
///
/// Returns `None` when an element can't be encoded.
///
/// # Note
/// - The encoded bytes are the ends & then the elements, after the count when `is_counted`.
/// - The elements of a list are counted, & no elements are no bytes.
/// - The elements of an array aren't counted, & two arrays of a type have as many.
pub(crate) fn cmp_variable_bytes<T>(a: &[T], b: &[T], is_counted: bool) -> Option<Ordering>
where
    T: Element,
{
    if is_counted {
        let order: Ordering = cmp_counts::<T>(a.len(), b.len());
        if order != Ordering::Equal || a.is_empty() {
            return Some(order);
        }
    }
    debug_assert_eq!(a.len(), b.len());
    match cmp_ends(a, b)? {
        Ordering::Equal => Some(cmp_packed_bytes(a, b)),
        order => Some(order),
    }
}

/// Compares the counts `a` & `b` of two lists of the elements `T` by their encoded bytes.
///
/// # Note
/// - A list without elements is no bytes, so it has no count & it is first.
fn cmp_counts<T>(a: usize, b: usize) -> Ordering
where
    T: Element,
{
    if a == 0 || b == 0 {
        return a.min(1).cmp(&b.min(1));
    }
    cmp_le_bytes(a as u64, b as u64, ListRef::<T>::COUNT_SIZE)
}

/// Compares the ends of the variable-size elements `a` & `b`, which are as many, by their bytes.
///
/// Returns `None` when an element can't be encoded.
fn cmp_ends<T>(a: &[T], b: &[T]) -> Option<Ordering>
where
    T: Element,
{
    let size: usize = EncodedEndList::END_SIZE;
    let ends: usize = a.len().saturating_sub(1);
    let (mut a_end, mut b_end): (u64, u64) = ((size * ends) as u64, (size * ends) as u64);
    for (a, b) in a.iter().zip(b).take(ends) {
        a_end += a.source_len().ok()? as u64;
        b_end += b.source_len().ok()? as u64;
        let order: Ordering = cmp_le_bytes(a_end, b_end, size);
        if order != Ordering::Equal {
            return Some(order);
        }
    }
    Some(Ordering::Equal)
}

/// Compares the read elements `a` & `b` of the `T` type, in the order of the type.
///
/// # Note
/// - The type is named in the call, since it can't be inferred from its read elements.
#[inline]
pub fn cmp_refs<T>(a: T::Ref<'_>, b: T::Ref<'_>) -> Ordering
where
    T: Element,
{
    T::cmp_refs(a, b)
}

/// Compares the optional element `a` to the optional read element `b`, in the order of the type.
///
/// # Note
/// - An absent element is first.
pub fn cmp_optional_element<T>(a: Option<&T>, b: Option<T::Ref<'_>>) -> Ordering
where
    T: Element,
{
    match (a, b) {
        (Some(a), Some(b)) => a.cmp_element(b),
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
    }
}

/// Checks if the optional native `value` equals the optional encoded `element` of its type.
///
/// # Note
/// - Two absent values are equal, & an absent value isn't equal to a present one.
/// - The type is inferred from the `value`, so the generated code doesn't name it.
pub fn eq_optional_elements<T>(value: Option<&T>, element: Option<T::Ref<'_>>) -> bool
where
    T: Element,
{
    match (value, element) {
        (Some(value), Some(element)) => value.eq_element(element),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// Compares the sequences `a` & `b` by their pairs of items with the `cmp` fn, & then by length.
///
/// # Note
/// - A sequence comes after the sequences it extends.
pub(crate) fn cmp_sequences<A, B, F>(a: A, b: B, mut cmp: F) -> Ordering
where
    A: ExactSizeIterator,
    B: ExactSizeIterator,
    F: FnMut(A::Item, B::Item) -> Ordering,
{
    let (a_len, b_len): (usize, usize) = (a.len(), b.len());
    for (a, b) in a.zip(b) {
        let order: Ordering = cmp(a, b);
        if order != Ordering::Equal {
            return order;
        }
    }
    a_len.cmp(&b_len)
}
