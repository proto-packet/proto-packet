use crate::Error;
use crate::io::Element;
use crate::message::{MessageRef, UnknownFields};
use crate::support::cmp_le_bytes;
use std::cmp::Ordering;

/// Gets the encoded length of the `value` of a field, when a message has the field.
///
/// # Errors
/// Returns an error if the `value` can't be encoded.
#[inline]
pub fn field_len<T>(value: Option<&T>) -> Result<Option<usize>, Error>
where
    T: Element,
{
    value.map(T::source_len).transpose()
}

/// Compares the values `a` & `b` of a field of two messages by their encoded bytes.
///
/// # Note
/// - The values are compared when both messages have the field.
/// - Messages that don't both have the field are equal.
#[inline]
pub fn cmp_field_bytes<T>(a: Option<&T>, b: Option<&T>) -> Ordering
where
    T: Element,
{
    match (a, b) {
        (Some(a), Some(b)) => a.cmp_element_bytes(b),
        _ => Ordering::Equal,
    }
}

/// Compares two native messages `a` & `b` by their encoded bytes, without writing them.
///
/// # Note
/// - The `tags` are the tag numbers of the fields of the message type, in order.
/// - Each message is given as the lengths of the fields it has, & its unknown fields.
/// - The `cmp_known` function compares the values of the field at an index of the `tags`.
/// - Both messages have the field that `cmp_known` compares.
/// - The bytes are compared in their order: the count, the tags, the ends & then the values.
/// - So the values are only compared when both messages have the same fields & ends.
/// - With the same ends, every value but the last has the same length in both messages.
pub fn cmp_messages<const N: usize, F>(
    tags: &[u16; N],
    a: (&[Option<usize>; N], &UnknownFields),
    b: (&[Option<usize>; N], &UnknownFields),
    cmp_known: F,
) -> Ordering
where
    F: Fn(usize) -> Ordering,
{
    let a_fields: Fields<'_> = Fields::new(tags, a.0, a.1);
    let b_fields: Fields<'_> = Fields::new(tags, b.0, b.1);
    let (a_count, b_count): (usize, usize) = (a_fields.clone().count(), b_fields.clone().count());
    if a_count == 0 || b_count == 0 {
        return a_count.min(1).cmp(&b_count.min(1));
    }
    cmp_le_bytes(a_count as u64, b_count as u64, MessageRef::TAG_SIZE)
        .then_with(|| cmp_tags(a_fields.clone(), b_fields.clone()))
        .then_with(|| cmp_ends(a_fields.clone(), b_fields.clone(), a_count - 1))
        .then_with(|| cmp_values(a_fields, b_fields, cmp_known))
}

/// Compares the tags of the fields `a` & `b` of two messages, which have as many, by their bytes.
fn cmp_tags(a: Fields<'_>, b: Fields<'_>) -> Ordering {
    a.zip(b)
        .map(|(a, b): (Field<'_>, Field<'_>)| {
            cmp_le_bytes(u64::from(a.tag), u64::from(b.tag), MessageRef::TAG_SIZE)
        })
        .find(|order: &Ordering| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

/// Compares the `ends` of the fields `a` & `b` of two messages by their bytes.
///
/// # Note
/// - The ends count from the start of the end list.
fn cmp_ends(a: Fields<'_>, b: Fields<'_>, ends: usize) -> Ordering {
    let start: u64 = (MessageRef::END_SIZE * ends) as u64;
    let (mut a_end, mut b_end): (u64, u64) = (start, start);
    a.zip(b)
        .take(ends)
        .map(|(a, b): (Field<'_>, Field<'_>)| {
            a_end += a.len as u64;
            b_end += b.len as u64;
            cmp_le_bytes(a_end, b_end, MessageRef::END_SIZE)
        })
        .find(|order: &Ordering| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

/// Compares the values of the fields `a` & `b` of two messages, which have the same fields.
///
/// # Note
/// - The `cmp_known` function compares the values of the field at an index of the tags.
fn cmp_values<F>(a: Fields<'_>, b: Fields<'_>, cmp_known: F) -> Ordering
where
    F: Fn(usize) -> Ordering,
{
    a.zip(b)
        .map(|(a, b): (Field<'_>, Field<'_>)| match (a.value, b.value) {
            (Value::Known(index), Value::Known(_)) => cmp_known(index),
            (Value::Unknown(a), Value::Unknown(b)) => a.cmp(b),
            _ => Ordering::Equal,
        })
        .find(|order: &Ordering| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

/// A field of a native message, with its encoded length.
#[derive(Copy, Clone, Debug)]
struct Field<'a> {
    tag: u16,
    len: usize,
    value: Value<'a>,
}

/// The value of a field of a native message.
#[derive(Copy, Clone, Debug)]
enum Value<'a> {
    /// The field of the message type at the index of its tags.
    Known(usize),

    /// The bytes of a field the message type doesn't have.
    Unknown(&'a [u8]),
}

/// The fields of a native message, in the order of their tag numbers.
#[derive(Clone, Debug)]
struct Fields<'a> {
    tags: &'a [u16],
    lens: &'a [Option<usize>],
    unknown: &'a [(u16, Vec<u8>)],
    known_index: usize,
    unknown_index: usize,
}

impl<'a> Fields<'a> {
    //! Construction

    /// Creates the fields of a message from the `lens` of the `tags` & the `unknown` fields.
    fn new<const N: usize>(
        tags: &'a [u16; N],
        lens: &'a [Option<usize>; N],
        unknown: &'a UnknownFields,
    ) -> Self {
        Self {
            tags,
            lens,
            unknown: unknown.as_slice(),
            known_index: 0,
            unknown_index: 0,
        }
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = Field<'a>;

    fn next(&mut self) -> Option<Field<'a>> {
        while self.known_index < self.tags.len() && self.lens[self.known_index].is_none() {
            self.known_index += 1;
        }
        let known: Option<u16> = self.tags.get(self.known_index).copied();
        let unknown: Option<&'a (u16, Vec<u8>)> = self.unknown.get(self.unknown_index);
        match (known, unknown) {
            (Some(tag), Some((unknown_tag, _))) if tag < *unknown_tag => Some(self.next_known(tag)),
            (Some(tag), None) => Some(self.next_known(tag)),
            (_, Some((tag, value))) => {
                self.unknown_index += 1;
                Some(Field {
                    tag: *tag,
                    len: value.len(),
                    value: Value::Unknown(value.as_slice()),
                })
            }
            (None, None) => None,
        }
    }
}

impl<'a> Fields<'a> {
    //! Known Fields

    /// Gets the next field of the message type, which has the `tag`.
    fn next_known(&mut self, tag: u16) -> Field<'a> {
        let index: usize = self.known_index;
        self.known_index += 1;
        Field {
            tag,
            len: self.lens[index].unwrap_or(0),
            value: Value::Known(index),
        }
    }
}
