use crate::io::{Element, EncodedEndList, ListRef, MAX_NESTED_LEVELS, encode_to_vec};
use crate::support::{STACK_LEN, elements_len_nested};
use core::cmp::Ordering;

/// Compares the values `a` and `b` by their encoded bytes.
///
/// Returns `None` when neither can be encoded.
///
/// # Note
/// - A message and a variant are ordered by their encoded bytes.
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

/// Compares the values `a` and `b` by their encoded bytes, by writing them.
///
/// # Note
/// - A fixed-size value of at most 64 bytes is written to the stack, and any other to the heap.
/// - A value that can't be encoded comes after one that can.
/// - Two values that can't be encoded are in the order of their type.
pub(crate) fn cmp_written_bytes<T>(a: &T, b: &T) -> Ordering
where
    T: Element,
{
    match T::SIZE {
        Some(size) if size <= STACK_LEN => match (a.source_len(), b.source_len()) {
            (Ok(_), Ok(_)) => {
                let mut a_bytes: [u8; STACK_LEN] = [0; STACK_LEN];
                let mut b_bytes: [u8; STACK_LEN] = [0; STACK_LEN];
                unsafe {
                    a.encode_source_unchecked(&mut a_bytes);
                    b.encode_source_unchecked(&mut b_bytes);
                }
                a_bytes[..size].cmp(&b_bytes[..size])
            }
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a.cmp(b),
        },
        _ => cmp_encoded(a, b).unwrap_or_else(|| a.cmp(b)),
    }
}

/// Compares the numbers `a` and `b` by their first `size` bytes, little-endian.
///
/// # Note
/// - Numbers in an encoding are ordered by these bytes. (ex: a count, a tag number or an end)
#[must_use]
pub(crate) fn cmp_le_bytes(a: u64, b: u64, size: usize) -> Ordering {
    debug_assert!(size <= 8);

    a.to_le_bytes()[..size].cmp(&b.to_le_bytes()[..size])
}

/// Compares the elements `a` and `b` by their encoded bytes, which are back to back.
///
/// # Note
/// - The elements are compared one by one and then by their number.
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

/// Compares the elements `a` and `b` of a variable size by their encoded bytes.
///
/// Returns `None` when neither can be encoded.
///
/// # Note
/// - The encoded bytes are the ends and then the elements, after the count when `is_counted`.
/// - The elements of a list are counted, and no elements are no bytes.
/// - The elements of an array aren't counted, and two arrays of a type have as many.
/// - A list or an array that can't be encoded comes after one that can.
pub(crate) fn cmp_variable_bytes<T>(a: &[T], b: &[T], is_counted: bool) -> Option<Ordering>
where
    T: Element,
{
    if is_counted && a.len() != b.len() {
        let a_ok: bool = elements_len_nested::<T, _>(a.iter(), MAX_NESTED_LEVELS).is_ok();
        let b_ok: bool = elements_len_nested::<T, _>(b.iter(), MAX_NESTED_LEVELS).is_ok();
        return match (a_ok, b_ok) {
            (true, true) => Some(cmp_counts::<T>(a.len(), b.len())),
            (true, false) => Some(Ordering::Less),
            (false, true) => Some(Ordering::Greater),
            (false, false) => None,
        };
    }
    debug_assert_eq!(a.len(), b.len());
    if a.is_empty() {
        return Some(Ordering::Equal);
    }
    let count_size: u64 = if is_counted {
        ListRef::<T>::COUNT_SIZE as u64
    } else {
        0
    };
    let ends: usize = a.len() - 1;
    let ends_size: u64 = (EncodedEndList::END_SIZE as u64).saturating_mul(ends as u64);
    let (mut a_end, mut b_end): (u64, u64) = (ends_size, ends_size);
    let fits_header: bool = count_size.saturating_add(ends_size) <= u64::from(u32::MAX);
    let (mut a_ok, mut b_ok): (bool, bool) = (fits_header, fits_header);
    let mut end_order: Ordering = Ordering::Equal;
    for (index, (a_elem, b_elem)) in a.iter().zip(b).enumerate() {
        if a_ok {
            match a_elem.source_len() {
                Ok(len) => {
                    a_end = a_end.saturating_add(len as u64);
                    a_ok = count_size.saturating_add(a_end) <= u64::from(u32::MAX);
                }
                Err(_) => a_ok = false,
            }
        }
        if b_ok {
            match b_elem.source_len() {
                Ok(len) => {
                    b_end = b_end.saturating_add(len as u64);
                    b_ok = count_size.saturating_add(b_end) <= u64::from(u32::MAX);
                }
                Err(_) => b_ok = false,
            }
        }
        if a_ok && b_ok && index < ends && end_order.is_eq() {
            end_order = cmp_le_bytes(a_end, b_end, EncodedEndList::END_SIZE);
        }
    }
    match (a_ok, b_ok) {
        (true, true) => Some(end_order.then_with(|| cmp_packed_bytes(a, b))),
        (true, false) => Some(Ordering::Less),
        (false, true) => Some(Ordering::Greater),
        (false, false) => None,
    }
}

/// Compares the counts `a` and `b` of two lists of the elements `T` by their encoded bytes.
///
/// # Note
/// - A list without elements is no bytes, so it has no count and it is first.
fn cmp_counts<T>(a: usize, b: usize) -> Ordering
where
    T: Element,
{
    if a == 0 || b == 0 {
        return a.min(1).cmp(&b.min(1));
    }
    cmp_le_bytes(a as u64, b as u64, ListRef::<T>::COUNT_SIZE)
}

/// Compares the read elements `a` and `b` of the `T` type, in the order of the type.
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
/// - Two absent values are equal, and an absent value isn't equal to a present one.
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

/// Compares the sequences `a` and `b` by their pairs of items with the `cmp` fn, and then by
/// length.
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
