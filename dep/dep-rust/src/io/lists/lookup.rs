use crate::io::{BigIntRef, BitsetRef, Element, ListRef, encode_to_vec};
use crate::types::{BigInt, Bitset};
use alloc::string::String;
use alloc::vec::Vec;

/// A value that finds an element of the type `T` in ordered encoded elements.
///
/// # Note
/// - A map ref finds its keys with it, and a set ref finds its elements.
/// - An element finds itself, and a `str` finds a `String`.
///
/// # Safety
/// - [Lookup::index_in] must return `Some(index)` only when `index < elements.len()`.
pub unsafe trait Lookup<T>
where
    T: Element,
{
    /// Finds the value in the ordered `elements`. Gets its index.
    fn index_in(&self, elements: ListRef<'_, T>) -> Option<usize>;
}

/// An element finds itself.
///
/// # Note
/// - An element ordered by its encoded bytes is encoded once, and then found by its bytes.
/// - So it isn't encoded again for each element it is compared to.
/// - An element that can't be encoded isn't one of the encoded elements.
unsafe impl<T> Lookup<T> for T
where
    T: Element,
{
    #[inline]
    fn index_in(&self, elements: ListRef<'_, T>) -> Option<usize> {
        if !T::IS_ORDERED_BY_BYTES {
            return elements
                .search(|probe: T::Ref<'_>| self.cmp_element(probe).reverse())
                .ok();
        }
        let encoded: Vec<u8> = encode_to_vec(self).ok()?;
        let element: T::Ref<'_> = unsafe { T::read_element_unchecked(encoded.as_slice()) };
        elements
            .search(|probe: T::Ref<'_>| T::cmp_refs(probe, element))
            .ok()
    }
}

/// A `str` finds a `String`, since a read `String` is a `&str` in the same order.
unsafe impl Lookup<String> for str {
    #[inline]
    fn index_in(&self, elements: ListRef<'_, String>) -> Option<usize> {
        elements.search(|probe: &str| probe.cmp(self)).ok()
    }
}

/// A `[u8]` finds a `Vec<u8>`, since a read `Vec<u8>` compares lexicographically by bytes.
unsafe impl Lookup<Vec<u8>> for [u8] {
    #[inline]
    fn index_in(&self, elements: ListRef<'_, Vec<u8>>) -> Option<usize> {
        elements
            .search(|probe: ListRef<'_, u8>| probe.as_bytes().cmp(self))
            .ok()
    }
}

/// A [BigIntRef] finds a [BigInt] in the same numeric order.
unsafe impl Lookup<BigInt> for BigIntRef<'_> {
    #[inline]
    fn index_in(&self, elements: ListRef<'_, BigInt>) -> Option<usize> {
        elements.search(|probe: BigIntRef<'_>| probe.cmp(self)).ok()
    }
}

/// A [BitsetRef] finds a [Bitset] in the same bit order.
unsafe impl Lookup<Bitset> for BitsetRef<'_> {
    #[inline]
    fn index_in(&self, elements: ListRef<'_, Bitset>) -> Option<usize> {
        elements.search(|probe: BitsetRef<'_>| probe.cmp(self)).ok()
    }
}
