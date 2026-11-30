use crate::DecodeError;
use crate::io::{ArrayView, EncodedArray};
use crate::io::{Element, EncodedBitset, EncodedList, ListView};
use crate::io::{EncodedMap, MapView};
use crate::io::{
    array_len, array_len_nested, check_bool, check_char, check_enum, check_exact_len, check_f32,
    check_f64, check_utf8, decode_bool_byte_unchecked, decode_char_unchecked,
    decode_date_unchecked, decode_duration_unchecked, decode_enum_unchecked, decode_f32_unchecked,
    decode_f64_unchecked, decode_i8_unchecked, decode_i16_unchecked, decode_i32_unchecked,
    decode_i64_unchecked, decode_i128_unchecked, decode_microtime_unchecked,
    decode_millitime_unchecked, decode_nanotime_unchecked, decode_plain_elements_unchecked,
    decode_raw_f32_unchecked, decode_raw_f64_unchecked, decode_u8_unchecked, decode_u16_unchecked,
    decode_u32_unchecked, decode_u64_unchecked, decode_u128_unchecked, decode_uuid_unchecked,
    encode_bool_byte_unchecked, encode_char_unchecked, encode_date_unchecked,
    encode_duration_unchecked, encode_enum_unchecked, encode_f32_unchecked, encode_f64_unchecked,
    encode_i8_unchecked, encode_i16_unchecked, encode_i32_unchecked, encode_i64_unchecked,
    encode_i128_unchecked, encode_list_unchecked, encode_map_unchecked, encode_microtime_unchecked,
    encode_millitime_unchecked, encode_nanotime_unchecked, encode_plain_elements_unchecked,
    encode_raw_f32_unchecked, encode_raw_f64_unchecked, encode_string_unchecked,
    encode_tail_array_unchecked, encode_u8_unchecked, encode_u16_unchecked, encode_u32_unchecked,
    encode_u64_unchecked, encode_u128_unchecked, encode_uuid_unchecked, list_len, list_len_nested,
    map_len, map_len_nested, most_levels,
};
use crate::io::{cmp_packed_bytes, cmp_variable_bytes, cmp_written_bytes};
use crate::types::{
    Bitset, Date, Duration, Enum, Float32, Float64, Microtime, Millitime, Nanotime, RawFloat32,
    RawFloat64, Uuid,
};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Checks nothing, for a type whose every value of the right size is valid.
const fn check_none(_bytes: &[u8], _offset: usize) -> Result<(), DecodeError> {
    Ok(())
}

/// Checks nothing, for back-to-back values of a type whose every value is valid.
const fn check_all_none(_bytes: &[u8]) -> Result<(), DecodeError> {
    Ok(())
}

/// Checks the `bytes` of back-to-back `bool` values, which are each 0 or 1.
///
/// # Note
/// - Every byte is 0 or 1 when all of them together have no other bit.
/// - So there is one test after the loop, instead of one for each byte.
fn check_all_bools(bytes: &[u8]) -> Result<(), DecodeError> {
    let bits: u8 = bytes.iter().fold(0, |bits: u8, byte: &u8| bits | *byte);
    if bits <= 1 {
        Ok(())
    } else {
        Err(DecodeError::InvalidBool)
    }
}

/// Checks the `bytes` of back-to-back `char` values, in one loop with one test after it.
fn check_all_chars(bytes: &[u8]) -> Result<(), DecodeError> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<4>().0 {
        is_valid &= char::from_u32(unsafe { decode_u32_unchecked(value, 0) }).is_some();
    }
    if is_valid {
        Ok(())
    } else {
        Err(DecodeError::InvalidChar)
    }
}

/// Checks the `bytes` of back-to-back `f32` values, in one loop with one test after it.
fn check_all_f32(bytes: &[u8]) -> Result<(), DecodeError> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<4>().0 {
        is_valid &= Float32::is_valid_bits(unsafe { decode_u32_unchecked(value, 0) });
    }
    if is_valid {
        Ok(())
    } else {
        Err(DecodeError::InvalidFloat)
    }
}

/// Checks the `bytes` of back-to-back `f64` values, in one loop with one test after it.
fn check_all_f64(bytes: &[u8]) -> Result<(), DecodeError> {
    let mut is_valid: bool = true;
    for value in bytes.as_chunks::<8>().0 {
        is_valid &= Float64::is_valid_bits(unsafe { decode_u64_unchecked(value, 0) });
    }
    if is_valid {
        Ok(())
    } else {
        Err(DecodeError::InvalidFloat)
    }
}

/// Compares the `list` to the read `element`, by their elements.
///
/// # Note
/// - A list comes after the lists it extends.
fn cmp_list_to_ref<T>(list: &[T], element: EncodedList<'_, T>) -> Ordering
where
    T: Element,
{
    for (a, b) in list.iter().zip(element.iter()) {
        let order: Ordering = a.cmp_element(b);
        if order != Ordering::Equal {
            return order;
        }
    }
    list.len().cmp(&element.len())
}

/// Compares two read lists, by their elements. A list comes after the lists it extends.
fn cmp_list_refs<T>(a: EncodedList<'_, T>, b: EncodedList<'_, T>) -> Ordering
where
    T: Element,
{
    for (a, b) in a.iter().zip(b.iter()) {
        let order: Ordering = T::cmp_refs(a, b);
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// Implements the element of a fixed-size type that is read & written whole.
///
/// # Note
/// - The `check` validates the value at an offset of the bytes.
/// - The `check_all` validates values that are back to back.
/// - The `is_bit` flag is for a type that is a bit in an array.
/// - Each of these types is plain: a value in memory is as large as its encoding.
/// - A value of a plain type has the same bytes as its encoding on a little-endian target.
/// - So back-to-back values are decoded by a copy.
macro_rules! impl_value_element {
    ($type:ty, $size:literal, $read:ident, $write:ident, $check:ident, $check_all:ident) => {
        impl_value_element!($type, $size, $read, $write, $check, $check_all, false);
    };
    (
        $type:ty,
        $size:literal,
        $read:ident,
        $write:ident,
        $check:ident,
        $check_all:ident,
        $is_bit:literal
    ) => {
        impl Element for $type {
            type Ref<'a> = $type;

            type View<'a> = $type;

            const SIZE: Option<usize> = Some($size);

            const LEVELS: Option<usize> = Some(0);

            const IS_BIT: bool = $is_bit;

            #[inline]
            fn validate_element(bytes: &[u8]) -> Result<(), DecodeError> {
                check_exact_len(bytes, $size)?;
                $check(bytes, 0)
            }

            #[inline]
            fn validate_elements(bytes: &[u8]) -> Result<(), DecodeError> {
                $check_all(bytes)
            }

            #[inline]
            unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
                unsafe { $read(bytes, 0) }
            }

            #[inline]
            fn decode_element(element: Self::Ref<'_>) -> Self {
                element
            }

            #[inline]
            unsafe fn decode_elements_unchecked(bytes: &[u8]) -> Vec<Self> {
                unsafe { decode_plain_elements_unchecked(bytes) }
            }

            #[inline]
            fn element_view(&self) -> Self::View<'_> {
                *self
            }

            #[inline]
            fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
                element
            }

            #[inline]
            fn eq_element(&self, element: Self::Ref<'_>) -> bool {
                *self == element
            }

            #[inline]
            fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
                self.cmp(&element)
            }

            #[inline]
            fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
                a.cmp(&b)
            }

            #[inline]
            fn element_len(&self) -> Result<usize, DecodeError> {
                Ok($size)
            }

            #[inline]
            unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize {
                unsafe { $write(*self, target, 0) };
                $size
            }

            #[inline]
            unsafe fn encode_elements_unchecked(elements: &[Self], target: &mut [u8]) -> usize {
                unsafe { encode_plain_elements_unchecked(elements, target) }
            }
        }
    };
}

impl_value_element!(
    u8,
    1,
    decode_u8_unchecked,
    encode_u8_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    u16,
    2,
    decode_u16_unchecked,
    encode_u16_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    u32,
    4,
    decode_u32_unchecked,
    encode_u32_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    u64,
    8,
    decode_u64_unchecked,
    encode_u64_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    u128,
    16,
    decode_u128_unchecked,
    encode_u128_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i8,
    1,
    decode_i8_unchecked,
    encode_i8_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i16,
    2,
    decode_i16_unchecked,
    encode_i16_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i32,
    4,
    decode_i32_unchecked,
    encode_i32_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i64,
    8,
    decode_i64_unchecked,
    encode_i64_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    i128,
    16,
    decode_i128_unchecked,
    encode_i128_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    bool,
    1,
    decode_bool_byte_unchecked,
    encode_bool_byte_unchecked,
    check_bool,
    check_all_bools,
    true
);
impl_value_element!(
    char,
    4,
    decode_char_unchecked,
    encode_char_unchecked,
    check_char,
    check_all_chars
);
impl_value_element!(
    Float32,
    4,
    decode_f32_unchecked,
    encode_f32_unchecked,
    check_f32,
    check_all_f32
);
impl_value_element!(
    Float64,
    8,
    decode_f64_unchecked,
    encode_f64_unchecked,
    check_f64,
    check_all_f64
);
impl_value_element!(
    RawFloat32,
    4,
    decode_raw_f32_unchecked,
    encode_raw_f32_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    RawFloat64,
    8,
    decode_raw_f64_unchecked,
    encode_raw_f64_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Uuid,
    16,
    decode_uuid_unchecked,
    encode_uuid_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Millitime,
    8,
    decode_millitime_unchecked,
    encode_millitime_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Microtime,
    8,
    decode_microtime_unchecked,
    encode_microtime_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Nanotime,
    8,
    decode_nanotime_unchecked,
    encode_nanotime_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Date,
    4,
    decode_date_unchecked,
    encode_date_unchecked,
    check_none,
    check_all_none
);
impl_value_element!(
    Duration,
    8,
    decode_duration_unchecked,
    encode_duration_unchecked,
    check_none,
    check_all_none
);

impl<T> Element for T
where
    T: Enum,
{
    type Ref<'a> = T;

    type View<'a> = T;

    const SIZE: Option<usize> = Some(2);

    const LEVELS: Option<usize> = Some(0);

    const IS_NEVER_ZERO: bool = true;

    #[inline]
    fn validate_element(bytes: &[u8]) -> Result<(), DecodeError> {
        check_exact_len(bytes, 2)?;
        check_enum(bytes, 0)
    }

    #[inline]
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { decode_enum_unchecked(bytes, 0) }
    }

    #[inline]
    fn decode_element(element: Self::Ref<'_>) -> Self {
        element
    }

    #[inline]
    fn element_view(&self) -> Self::View<'_> {
        *self
    }

    #[inline]
    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        element
    }

    #[inline]
    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        *self == element
    }

    #[inline]
    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        self.cmp(&element)
    }

    #[inline]
    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        a.cmp(&b)
    }

    #[inline]
    fn element_len(&self) -> Result<usize, DecodeError> {
        Ok(2)
    }

    #[inline]
    unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_enum_unchecked(*self, target, 0) };
        2
    }
}

impl Element for String {
    type Ref<'a> = &'a str;

    type View<'a> = &'a str;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = Some(0);

    const IS_TEXT: bool = true;

    #[inline]
    fn validate_element(bytes: &[u8]) -> Result<(), DecodeError> {
        check_utf8(bytes)
    }

    #[inline]
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { std::str::from_utf8_unchecked(bytes) }
    }

    #[inline]
    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.to_string()
    }

    #[inline]
    fn element_view(&self) -> Self::View<'_> {
        self.as_str()
    }

    #[inline]
    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        element
    }

    #[inline]
    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        self == element
    }

    #[inline]
    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        self.as_str().cmp(element)
    }

    #[inline]
    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        a.cmp(b)
    }

    #[inline]
    fn cmp_bytes(&self, other: &Self) -> Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }

    #[inline]
    fn element_len(&self) -> Result<usize, DecodeError> {
        Ok(self.len())
    }

    #[inline]
    unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_string_unchecked(self.as_str(), target, 0) }
    }
}

/// A bitset is the count of unused bits in its last byte, then its bits. (see [EncodedBitset])
impl Element for Bitset {
    type Ref<'a> = EncodedBitset<'a>;

    type View<'a> = EncodedBitset<'a>;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = Some(0);

    #[inline]
    fn validate_element(bytes: &[u8]) -> Result<(), DecodeError> {
        EncodedBitset::validate(bytes)
    }

    #[inline]
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { EncodedBitset::new_unchecked(bytes) }
    }

    #[inline]
    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    #[inline]
    fn element_view(&self) -> Self::View<'_> {
        self.as_encoded()
    }

    #[inline]
    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        element
    }

    #[inline]
    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        self.as_encoded() == element
    }

    #[inline]
    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        self.as_encoded().cmp(&element)
    }

    #[inline]
    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        a.cmp(&b)
    }

    #[inline]
    fn element_len(&self) -> Result<usize, DecodeError> {
        Ok(self.as_encoded().encoded_len())
    }

    #[inline]
    unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { self.as_encoded().encode_unchecked(target) }
    }
}

impl<T> Element for Vec<T>
where
    T: Element,
{
    type Ref<'a> = EncodedList<'a, T>;

    type View<'a> = ListView<'a, T>;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = T::LEVELS;

    fn validate_element(bytes: &[u8]) -> Result<(), DecodeError> {
        EncodedList::<T>::validate(bytes)
    }

    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), DecodeError> {
        EncodedList::<T>::validate_nested(bytes, levels)
    }

    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { EncodedList::new_unchecked(bytes) }
    }

    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    fn element_view(&self) -> Self::View<'_> {
        ListView::Native(self.as_slice())
    }

    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        ListView::Encoded(element)
    }

    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        ListView::Native(self.as_slice()) == ListView::Encoded(element)
    }

    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        cmp_list_to_ref(self.as_slice(), element)
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        cmp_list_refs(a, b)
    }

    fn cmp_bytes(&self, other: &Self) -> Ordering {
        let order: Option<Ordering> = match T::SIZE {
            Some(size) if size > 0 => Some(cmp_packed_bytes(self, other)),
            _ => cmp_variable_bytes(self, other, true),
        };
        order.unwrap_or_else(|| cmp_written_bytes(self, other))
    }

    fn element_len(&self) -> Result<usize, DecodeError> {
        list_len(self.as_slice())
    }

    fn element_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        list_len_nested(self.as_slice(), levels)
    }

    unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_list_unchecked(self.as_slice(), target, 0) }
    }
}

impl<T, const N: usize> Element for [T; N]
where
    T: Element,
{
    type Ref<'a> = EncodedArray<'a, T, N>;

    type View<'a> = ArrayView<'a, T, N>;

    const SIZE: Option<usize> = EncodedArray::<T, N>::SIZE;

    const LEVELS: Option<usize> = T::LEVELS;

    fn validate_element(bytes: &[u8]) -> Result<(), DecodeError> {
        EncodedArray::<T, N>::validate(bytes)
    }

    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), DecodeError> {
        EncodedArray::<T, N>::validate_nested(bytes, levels)
    }

    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { EncodedArray::new_unchecked(bytes) }
    }

    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    fn decode_element_boxed(element: Self::Ref<'_>) -> Box<Self> {
        element.decode_boxed()
    }

    fn element_view(&self) -> Self::View<'_> {
        ArrayView::Native(self)
    }

    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        ArrayView::Encoded(element)
    }

    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        ArrayView::Native(self) == ArrayView::Encoded(element)
    }

    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        for (a, b) in self.iter().zip(element.iter()) {
            let order: Ordering = a.cmp_element(b);
            if order != Ordering::Equal {
                return order;
            }
        }
        Ordering::Equal
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        for (a, b) in a.iter().zip(b.iter()) {
            let order: Ordering = T::cmp_refs(a, b);
            if order != Ordering::Equal {
                return order;
            }
        }
        Ordering::Equal
    }

    fn cmp_bytes(&self, other: &Self) -> Ordering {
        // an array of bits is written to compare, & an array of elements of no size is no bytes
        let order: Option<Ordering> = match T::SIZE {
            _ if T::IS_BIT => None,
            Some(0) => Some(Ordering::Equal),
            Some(_) => Some(cmp_packed_bytes(self, other)),
            None => cmp_variable_bytes(self, other, false),
        };
        order.unwrap_or_else(|| cmp_written_bytes(self, other))
    }

    fn element_len(&self) -> Result<usize, DecodeError> {
        array_len(Some(self))
    }

    fn element_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        array_len_nested(Some(self), levels)
    }

    unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_tail_array_unchecked(Some(self), target, 0) }
    }
}

impl<K, V> Element for BTreeMap<K, V>
where
    K: Element,
    V: Element,
{
    type Ref<'a> = EncodedMap<'a, K, V>;

    type View<'a> = MapView<'a, K, V>;

    const SIZE: Option<usize> = None;

    const LEVELS: Option<usize> = most_levels(K::LEVELS, V::LEVELS);

    fn validate_element(bytes: &[u8]) -> Result<(), DecodeError> {
        EncodedMap::<K, V>::validate(bytes)
    }

    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), DecodeError> {
        EncodedMap::<K, V>::validate_nested(bytes, levels)
    }

    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        unsafe { EncodedMap::new_unchecked(bytes) }
    }

    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.decode()
    }

    fn element_view(&self) -> Self::View<'_> {
        MapView::Native(self)
    }

    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        MapView::Encoded(element)
    }

    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        MapView::Native(self) == MapView::Encoded(element)
    }

    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        for ((key, value), (key_ref, value_ref)) in self.iter().zip(element.iter()) {
            let order: Ordering = key
                .cmp_element(key_ref)
                .then_with(|| value.cmp_element(value_ref));
            if order != Ordering::Equal {
                return order;
            }
        }
        self.len().cmp(&element.len())
    }

    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        for ((a_key, a_value), (b_key, b_value)) in a.iter().zip(b.iter()) {
            let order: Ordering =
                K::cmp_refs(a_key, b_key).then_with(|| V::cmp_refs(a_value, b_value));
            if order != Ordering::Equal {
                return order;
            }
        }
        a.len().cmp(&b.len())
    }

    fn element_len(&self) -> Result<usize, DecodeError> {
        map_len(Some(self))
    }

    fn element_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        map_len_nested(Some(self), levels)
    }

    unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize {
        unsafe { encode_map_unchecked(Some(self), target, 0) }
    }
}

/// An optional element is its presence byte & then its value.
///
/// # Note
/// - The value of an absent element is zeros, or no bytes.
/// - The presence byte is 1 when the element is present.
/// - A type that is never all zeros has no presence byte. (see [Element::IS_NEVER_ZERO])
/// - An element without a presence byte is absent when its value is zeros or no bytes.
/// - An absent element sorts first, & its bytes do too.
impl<T> Element for Option<T>
where
    T: Element,
{
    type Ref<'a> = Option<T::Ref<'a>>;

    type View<'a> = Option<T::View<'a>>;

    const SIZE: Option<usize> = match T::SIZE {
        Some(size) if T::IS_NEVER_ZERO => Some(size),
        Some(size) => Some(size.saturating_add(1)),
        None => None,
    };

    const LEVELS: Option<usize> = T::LEVELS;

    const IS_ORDERED_BY_BYTES: bool = T::IS_ORDERED_BY_BYTES;

    #[inline]
    fn validate_element(bytes: &[u8]) -> Result<(), DecodeError> {
        match optional_value::<T>(bytes)? {
            Some(value) => T::validate_element(value),
            None => Ok(()),
        }
    }

    #[inline]
    fn validate_nested_element(bytes: &[u8], levels: usize) -> Result<(), DecodeError> {
        match optional_value::<T>(bytes)? {
            Some(value) => T::validate_nested_element(value, levels),
            None => Ok(()),
        }
    }

    #[inline]
    unsafe fn read_element_unchecked(bytes: &[u8]) -> Self::Ref<'_> {
        if T::IS_NEVER_ZERO {
            if bytes.iter().all(|byte: &u8| *byte == 0) {
                None
            } else {
                Some(unsafe { T::read_element_unchecked(bytes) })
            }
        } else if unsafe { *bytes.get_unchecked(0) } == PRESENT {
            Some(unsafe { T::read_element_unchecked(bytes.get_unchecked(1..)) })
        } else {
            None
        }
    }

    #[inline]
    fn decode_element(element: Self::Ref<'_>) -> Self {
        element.map(T::decode_element)
    }

    #[inline]
    fn element_view(&self) -> Self::View<'_> {
        self.as_ref().map(T::element_view)
    }

    #[inline]
    fn ref_view(element: Self::Ref<'_>) -> Self::View<'_> {
        element.map(T::ref_view)
    }

    #[inline]
    fn eq_element(&self, element: Self::Ref<'_>) -> bool {
        match (self, element) {
            (Some(value), Some(element)) => value.eq_element(element),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        }
    }

    #[inline]
    fn cmp_element(&self, element: Self::Ref<'_>) -> Ordering {
        match (self, element) {
            (Some(value), Some(element)) => value.cmp_element(element),
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
        }
    }

    #[inline]
    fn cmp_refs(a: Self::Ref<'_>, b: Self::Ref<'_>) -> Ordering {
        match (a, b) {
            (Some(a), Some(b)) => T::cmp_refs(a, b),
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
        }
    }

    #[inline]
    fn cmp_bytes(&self, other: &Self) -> Ordering {
        // an absent value is a `0` byte, zeros or no bytes, which are before any present value
        match (self, other) {
            (Some(a), Some(b)) => a.cmp_bytes(b),
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
        }
    }

    #[inline]
    fn element_len(&self) -> Result<usize, DecodeError> {
        let value: usize = match self {
            Some(value) => value.element_len()?,
            None => T::SIZE.unwrap_or(0),
        };
        Ok(value + presence_size::<T>())
    }

    #[inline]
    fn element_len_nested(&self, levels: usize) -> Result<usize, DecodeError> {
        let value: usize = match self {
            Some(value) => value.element_len_nested(levels)?,
            None => T::SIZE.unwrap_or(0),
        };
        Ok(value + presence_size::<T>())
    }

    #[inline]
    unsafe fn encode_element_unchecked(&self, target: &mut [u8]) -> usize {
        let offset: usize = presence_size::<T>();
        if offset == 1 {
            unsafe { encode_u8_unchecked(u8::from(self.is_some()), target, 0) };
        }
        let value: &mut [u8] = unsafe { target.get_unchecked_mut(offset..) };
        let len: usize = match self {
            Some(present) => unsafe { present.encode_element_unchecked(value) },
            None => {
                let size: usize = T::SIZE.unwrap_or(0);
                unsafe { value.get_unchecked_mut(..size) }.fill(0);
                size
            }
        };
        offset + len
    }
}

/// The presence byte of a present optional element.
const PRESENT: u8 = 1;

/// The presence byte of an absent optional element.
const ABSENT: u8 = 0;

/// Gets the size of the presence byte of an optional element of the type `T`, or 0 without one.
#[inline]
const fn presence_size<T>() -> usize
where
    T: Element,
{
    if T::IS_NEVER_ZERO { 0 } else { 1 }
}

/// Gets the bytes of the value of the optional element of the type `T` in the `bytes`.
///
/// Returns `None` if the element is absent.
///
/// # Errors
/// - The presence byte is not 0 or 1.
/// - An absent element is not zeros or not empty.
#[inline]
fn optional_value<T>(bytes: &[u8]) -> Result<Option<&[u8]>, DecodeError>
where
    T: Element,
{
    let absent_len: usize = T::SIZE.unwrap_or(0);
    let is_zeros = |value: &[u8]| -> bool {
        value.len() == absent_len && value.iter().all(|byte: &u8| *byte == 0)
    };
    if T::IS_NEVER_ZERO {
        return Ok(if is_zeros(bytes) { None } else { Some(bytes) });
    }
    match bytes.split_first() {
        Some((&PRESENT, value)) => Ok(Some(value)),
        Some((&ABSENT, value)) if is_zeros(value) => Ok(None),
        _ => Err(DecodeError::InvalidOptional),
    }
}
