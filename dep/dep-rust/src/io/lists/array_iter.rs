use crate::io::Element;
use crate::io::EncodedArray;

/// An iterator of the elements of an encoded array.
#[must_use]
#[derive(Clone, Debug)]
pub struct ArrayIter<'a, T, const N: usize> {
    array: EncodedArray<'a, T, N>,
    index: usize,
}

impl<'a, T, const N: usize> ArrayIter<'a, T, N>
where
    T: Element,
{
    //! Construction

    /// Creates a new iterator of the elements of the `array`.
    pub const fn new(array: EncodedArray<'a, T, N>) -> Self {
        Self { array, index: 0 }
    }
}

impl<'a, T, const N: usize> Iterator for ArrayIter<'a, T, N>
where
    T: Element,
{
    type Item = T::Ref<'a>;

    fn next(&mut self) -> Option<T::Ref<'a>> {
        if self.index < N {
            let element: T::Ref<'a> = unsafe { self.array.get_unchecked(self.index) };
            self.index += 1;
            Some(element)
        } else {
            None
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left: usize = N - self.index;
        (left, Some(left))
    }
}

impl<T, const N: usize> ExactSizeIterator for ArrayIter<'_, T, N> where T: Element {}
