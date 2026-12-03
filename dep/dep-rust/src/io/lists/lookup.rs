use crate::io::{Element, ListRef, encode_to_vec};

/// A value that finds an element of the type `T` in ordered encoded elements.
///
/// # Note
/// - A map ref finds its keys with it, & a set ref finds its elements.
/// - An element finds itself, & a `str` finds a `String`.
pub trait Lookup<T>
where
    T: Element,
{
    /// Finds the value in the ordered `elements`. Gets its index.
    fn index_in(&self, elements: ListRef<'_, T>) -> Option<usize>;
}

/// An element finds itself.
///
/// # Note
/// - An element ordered by its encoded bytes is encoded once, & then found by its bytes.
/// - So it isn't encoded again for each element it is compared to.
/// - An element that can't be encoded isn't one of the encoded elements.
impl<T> Lookup<T> for T
where
    T: Element,
{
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
impl Lookup<String> for str {
    fn index_in(&self, elements: ListRef<'_, String>) -> Option<usize> {
        elements.search(|probe: &str| probe.cmp(self)).ok()
    }
}
