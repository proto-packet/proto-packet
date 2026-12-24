//! Checks the functions that change each generated buf and mut with the fields of any two
//! encodings.

#![no_main]

use libfuzzer_sys::fuzz_target;
use proto_packet::message::FieldRef;
use std::collections::{BTreeMap, BTreeSet};

/// What a getter of a native type gets, as the value its field holds.
trait Held<'a, T: ?Sized> {
    /// Gets the value, if the field has one.
    fn held(self) -> Option<&'a T>;
}

impl<'a, T: ?Sized> Held<'a, T> for &'a T {
    fn held(self) -> Option<&'a T> {
        Some(self)
    }
}

impl<'a, T: ?Sized> Held<'a, T> for Option<&'a T> {
    fn held(self) -> Option<&'a T> {
        self
    }
}

/// What a getter of a native type gets, as the argument that a function of another form takes.
trait Argument<A> {
    /// Gets the argument.
    fn argument(self) -> A;
}

impl<T> Argument<T> for T {
    fn argument(self) -> T {
        self
    }
}

impl<T: Clone> Argument<T> for &T {
    fn argument(self) -> T {
        self.clone()
    }
}

impl<T: Clone> Argument<Box<T>> for &T {
    fn argument(self) -> Box<T> {
        Box::new(self.clone())
    }
}

impl<T: Clone> Argument<Option<T>> for Option<&T> {
    fn argument(self) -> Option<T> {
        self.cloned()
    }
}

impl<T: Clone> Argument<Option<Box<T>>> for Option<&T> {
    fn argument(self) -> Option<Box<T>> {
        self.cloned().map(Box::new)
    }
}

/// Checks the functions that change the `buf` of the `native` type.
///
/// # Note
/// - The buf starts as the `first` bytes, and its fields are changed to the ones of the `second`.
/// - A function is of a kind, with its name and the names of the functions it is checked with.
macro_rules! check_setters {
    (
        $first:expr,
        $second:expr,
        $index:expr,
        $native:ty,
        $ref:ty,
        $buf:ty,
        { $($kind:ident $function:ident($($with:ident),*);)* }
    ) => {{
        if let (Ok(first), Ok(second)) = (<$ref>::new($first), <$ref>::new($second)) {
            let from: &$native = &first.decode();
            let to: &$native = &second.decode();
            $(
                let name: &str = concat!(stringify!($native), "::", stringify!($function));
                let mut buf: $buf = first.to_buf();
                check_function!(
                    $kind $function($($with),*),
                    [buf, name, from, to],
                    [$first, $second, $index, $native, $ref]
                );
            )*
        }
    }};
}

/// Checks the functions that change the `mut` of the `native` struct, and the ones of its
/// `view_mut`.
///
/// # Note
/// - The mut starts as the `first` bytes, and is checked like a buf.
/// - The view is checked over a buf and over a native struct, which both start as the first value.
macro_rules! check_muts {
    (
        $first:expr,
        $second:expr,
        $index:expr,
        $native:ty,
        $ref:ty,
        $buf:ty,
        $mut:ty,
        $view_mut:ty,
        { $($kind:ident $function:ident($get:ident);)* }
    ) => {{
        if let (Ok(first), Ok(second)) = (<$ref>::new($first), <$ref>::new($second)) {
            let from: &$native = &first.decode();
            let to: &$native = &second.decode();
            $(
                let name: &str = concat!(stringify!($mut), "::", stringify!($function));
                let mut bytes: Vec<u8> = $first.to_vec();
                let mut encoded: $mut = <$mut>::new(bytes.as_mut_slice()).expect(name);
                check_function!(
                    $kind $function($get),
                    [encoded, name, from, to],
                    [$first, $second, $index, $native, $ref]
                );

                let name: &str = concat!(stringify!($view_mut), "::", stringify!($function));
                let mut buf: $buf = first.to_buf();
                let mut value: $native = from.clone();
                check_view_function!(
                    $kind $function($get),
                    [buf, value, name, from, to],
                    [$first, $index, $native, $ref, $view_mut]
                );
            )*
        }
    }};
}

/// Checks the functions that remove fields from the `native` message and its `buf`.
///
/// # Note
/// - The message is the `first` bytes, and a field of each message is removed from it.
/// - The field of the `second` message can be one that the message doesn't have.
macro_rules! check_removal {
    ($first:expr, $second:expr, $index:expr, $native:ty, $ref:ty, $buf:ty) => {{
        if let (Ok(first), Ok(second)) = (<$ref>::new($first), <$ref>::new($second)) {
            let name: &str = concat!(stringify!($native), "::remove_field");
            let mut native: $native = first.decode();
            let mut buf: $buf = first.to_buf();
            for message in [first.as_message(), second.as_message()] {
                let tag: u16 = message
                    .get($index % message.len().max(1))
                    .map_or(0, |field: FieldRef<'_>| field.tag());
                let is_present: bool = buf.as_ref().as_message().field(tag).is_some();
                assert_eq!(native.remove_field(tag), is_present, "{}", name);
                assert_eq!(buf.remove_field(tag), is_present, "{}", name);
                assert_eq!(buf, native, "{}", name);
                assert_eq!(
                    buf.as_bytes(),
                    native.encode_to_vec().expect(name),
                    "{}",
                    name
                );
            }

            let name: &str = concat!(stringify!($native), "::remove_unknown_fields");
            native.remove_unknown_fields();
            buf.remove_unknown_fields();
            assert_eq!(buf, native, "{}", name);
            assert_eq!(
                buf.as_bytes(),
                native.encode_to_vec().expect(name),
                "{}",
                name
            );
            let after: $native = <$ref>::new(buf.as_bytes()).expect(name).decode();
            assert!(after.unknown_fields().is_empty(), "{}", name);
        }
    }};
}

/// Checks a function that changes a buf or a mut, which holds the `first` bytes.
///
/// # Note
/// - A change leaves a valid encoding that reads back the value.
/// - A change that is undone leaves the bytes the buf had at first.
/// - A change that fails leaves the bytes as they were.
macro_rules! check_function {
    // a setter of a field that can't fail, with the getter of the field
    (
        set $set:ident($get:ident),
        [$buf:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $second:expr, $index:expr, $native:ty, $ref:ty]
    ) => {{
        $buf.$set($to.$get());
        let after: &$native = &<$ref>::new($buf.as_bytes()).expect($name).decode();
        assert_eq!(after.$get(), $to.$get(), "{}", $name);
        $buf.$set($from.$get());
        assert_eq!($buf.as_bytes(), $first, "{}", $name);
    }};

    // a setter of a field that can fail, with the getter of the field
    (
        try_set $set:ident($get:ident),
        [$buf:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $second:expr, $index:expr, $native:ty, $ref:ty]
    ) => {{
        if $buf.$set($to.$get()).is_ok() {
            let after: &$native = &<$ref>::new($buf.as_bytes()).expect($name).decode();
            assert_eq!(after.$get(), $to.$get(), "{}", $name);
            $buf.$set($from.$get()).expect($name);
        }
        assert_eq!($buf.as_bytes(), $first, "{}", $name);
    }};

    // a setter of the value of an optional field, with the function that clears it and its getter
    (
        optional $set:ident($clear:ident, $get:ident),
        [$buf:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $second:expr, $index:expr, $native:ty, $ref:ty]
    ) => {{
        let set: bool = match $to.$get() {
            Some(value) => $buf.$set(value).is_ok(),
            None => {
                $buf.$clear();
                true
            }
        };
        if set {
            let after: &$native = &<$ref>::new($buf.as_bytes()).expect($name).decode();
            assert_eq!(after.$get(), $to.$get(), "{}", $name);
            match $from.$get() {
                Some(value) => $buf.$set(value).expect($name),
                None => $buf.$clear(),
            }
        }
        assert_eq!($buf.as_bytes(), $first, "{}", $name);
    }};

    // a setter of an element of a list or an array field, with the getter of the field
    (
        at $set:ident($get:ident),
        [$buf:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $second:expr, $index:expr, $native:ty, $ref:ty]
    ) => {{
        let element = $to
            .$get()
            .held()
            .and_then(|e| e.get($index % e.len().max(1)));
        if let Some(element) = element {
            let elements: Vec<_> = $from.$get().held().map(|e| e.to_vec()).unwrap_or_default();
            let set: bool = $buf.$set($index, element.argument()).is_ok();
            assert_eq!(set, $index < elements.len(), "{}", $name);
            if let (true, Some(old)) = (set, elements.get($index)) {
                let mut expected: Vec<_> = elements.clone();
                expected[$index] = element.clone();
                let after: &$native = &<$ref>::new($buf.as_bytes()).expect($name).decode();
                let after: Vec<_> = after.$get().held().map(|e| e.to_vec()).unwrap_or_default();
                assert_eq!(after, expected, "{}", $name);
                $buf.$set($index, old.argument()).expect($name);
            }
            assert_eq!($buf.as_bytes(), $first, "{}", $name);
        }
    }};

    // a setter of an entry of a map field, with the function that removes it and the getter
    (
        entry $set:ident($remove:ident, $get:ident),
        [$buf:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $second:expr, $index:expr, $native:ty, $ref:ty]
    ) => {{
        let entry = $to
            .$get()
            .held()
            .and_then(|entries| entries.iter().nth($index % entries.len().max(1)));
        if let Some((key, value)) = entry {
            let entries: BTreeMap<_, _> = $from.$get().held().cloned().unwrap_or_default();
            let set: bool = $buf.$set(key.argument(), value.argument()).is_ok();
            if set {
                let mut expected: BTreeMap<_, _> = entries.clone();
                expected.insert(key.clone(), value.clone());
                let after: &$native = &<$ref>::new($buf.as_bytes()).expect($name).decode();
                assert_eq!(after.$get().held(), Some(&expected), "{}", $name);
                assert_eq!($buf.$remove(key.argument()).ok(), Some(true), "{}", $name);
                if let Some(old) = entries.get(key) {
                    $buf.$set(key.argument(), old.argument()).expect($name);
                }
                let after: &$native = &<$ref>::new($buf.as_bytes()).expect($name).decode();
                assert_eq!(after.$get().held(), Some(&entries), "{}", $name);
            }
            // an entry that is removed from a map that was absent leaves an empty map
            if !set || $from.$get().held().is_some() {
                assert_eq!($buf.as_bytes(), $first, "{}", $name);
            }
        }
    }};

    // a function that adds an element to a set field, with the one that removes it and the getter
    (
        member $add:ident($remove:ident, $get:ident),
        [$buf:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $second:expr, $index:expr, $native:ty, $ref:ty]
    ) => {{
        let member = $to
            .$get()
            .held()
            .and_then(|members| members.iter().nth($index % members.len().max(1)));
        if let Some(member) = member {
            let members: BTreeSet<_> = $from.$get().held().cloned().unwrap_or_default();
            let added: Option<bool> = $buf.$add(member.argument()).ok();
            if let Some(added) = added {
                assert_eq!(added, !members.contains(member), "{}", $name);
                let mut expected: BTreeSet<_> = members.clone();
                expected.insert(member.clone());
                let after: &$native = &<$ref>::new($buf.as_bytes()).expect($name).decode();
                assert_eq!(after.$get().held(), Some(&expected), "{}", $name);
                assert_eq!(
                    $buf.$remove(member.argument()).ok(),
                    Some(true),
                    "{}",
                    $name
                );
                if !added {
                    assert_eq!($buf.$add(member.argument()).ok(), Some(true), "{}", $name);
                }
                let after: &$native = &<$ref>::new($buf.as_bytes()).expect($name).decode();
                assert_eq!(after.$get().held(), Some(&members), "{}", $name);
            }
            // an element that is removed from a set that was absent leaves an empty set
            if added.is_none() || $from.$get().held().is_some() {
                assert_eq!($buf.as_bytes(), $first, "{}", $name);
            }
        }
    }};

    // a setter of a case of a variant with a value, with the getter of the case
    (
        case $set:ident($get:ident),
        [$buf:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $second:expr, $index:expr, $native:ty, $ref:ty]
    ) => {{
        // the case it has with the value it has changes nothing
        if let Some(value) = $from.$get() {
            $buf.$set(value).expect($name);
            assert_eq!($buf.as_bytes(), $first, "{}", $name);
        }
        if let Some(value) = $to.$get() {
            $buf.$set(value).expect($name);
            assert_eq!($buf.as_bytes(), $second, "{}", $name);
        }
    }};

    // a setter of a case of a variant without a value, with the check of the case
    (
        empty $set:ident($get:ident),
        [$buf:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $second:expr, $index:expr, $native:ty, $ref:ty]
    ) => {{
        // the case it has changes nothing
        if $from.$get() {
            $buf.$set();
            assert_eq!($buf.as_bytes(), $first, "{}", $name);
        }
        if $to.$get() {
            $buf.$set();
            assert_eq!($buf.as_bytes(), $second, "{}", $name);
        }
    }};
}

/// Checks a function of a view that changes a `buf` and a native `value`, which hold the same
/// value.
///
/// # Note
/// - A change leaves the same value in both, which reads back.
/// - A change that is undone or that fails leaves both as they were.
macro_rules! check_view_function {
    // a setter of a field, with the getter of the field
    (
        set $set:ident($get:ident),
        [$buf:ident, $value:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $index:expr, $native:ty, $ref:ty, $view_mut:ty]
    ) => {{
        <$view_mut>::from(&mut $buf).$set($to.$get().argument());
        <$view_mut>::from(&mut $value).$set($to.$get().argument());
        let after: &$native = &$value;
        assert_eq!(after.$get(), $to.$get(), "{}", $name);
        assert_eq!(
            &<$ref>::new($buf.as_bytes()).expect($name).decode(),
            after,
            "{}",
            $name
        );
        <$view_mut>::from(&mut $buf).$set($from.$get().argument());
        <$view_mut>::from(&mut $value).$set($from.$get().argument());
        assert_eq!($buf.as_bytes(), $first, "{}", $name);
        assert_eq!(&$value, $from, "{}", $name);
    }};

    // a setter of an element of an array field, with the getter of the field
    (
        at $set:ident($get:ident),
        [$buf:ident, $value:ident, $name:ident, $from:ident, $to:ident],
        [$first:expr, $index:expr, $native:ty, $ref:ty, $view_mut:ty]
    ) => {{
        let element = $to
            .$get()
            .held()
            .and_then(|e| e.get($index % e.len().max(1)));
        if let Some(element) = element {
            let old = $from.$get().held().and_then(|e| e.get($index));
            let set: bool = <$view_mut>::from(&mut $buf)
                .$set($index, element.argument())
                .is_ok();
            assert_eq!(set, old.is_some(), "{}", $name);
            let set: bool = <$view_mut>::from(&mut $value)
                .$set($index, element.argument())
                .is_ok();
            assert_eq!(set, old.is_some(), "{}", $name);
            let after: &$native = &$value;
            let expected = old.map(|_| element);
            assert_eq!(
                after.$get().held().and_then(|e| e.get($index)),
                expected,
                "{}",
                $name
            );
            assert_eq!(
                &<$ref>::new($buf.as_bytes()).expect($name).decode(),
                after,
                "{}",
                $name
            );
            if let Some(old) = old {
                <$view_mut>::from(&mut $buf)
                    .$set($index, old.argument())
                    .expect($name);
                <$view_mut>::from(&mut $value)
                    .$set($index, old.argument())
                    .expect($name);
            }
            assert_eq!($buf.as_bytes(), $first, "{}", $name);
            assert_eq!(&$value, $from, "{}", $name);
        }
    }};
}

include!(concat!(env!("OUT_DIR"), "/setters.rs"));

// The first two bytes select the type, the next is the first length, and the next is the index.
fuzz_target!(|bytes: &[u8]| {
    if let [lo, hi, len, index, bytes @ ..] = bytes {
        let selector: usize = usize::from(u16::from_le_bytes([*lo, *hi]));
        let (first, second): (&[u8], &[u8]) = bytes.split_at(bytes.len().min(usize::from(*len)));
        check_setters(selector, first, second, usize::from(*index));
    }
});
