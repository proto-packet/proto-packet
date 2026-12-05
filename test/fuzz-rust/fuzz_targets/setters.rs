//! Checks the functions that change each generated buf with the fields of any two encodings.

#![no_main]

use libfuzzer_sys::fuzz_target;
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

/// A reference to a native value, as the argument a function of a buf takes.
trait Argument<A> {
    /// Gets the argument.
    fn argument(self) -> A;
}

impl<T: Clone> Argument<T> for &T {
    fn argument(self) -> T {
        self.clone()
    }
}

impl<'a, T> Argument<&'a T> for &'a T {
    fn argument(self) -> &'a T {
        self
    }
}

impl<'a> Argument<&'a str> for &'a String {
    fn argument(self) -> &'a str {
        self.as_str()
    }
}

/// Checks the functions that change the `buf` of the `native` type.
///
/// # Note
/// - The buf starts as the `first` bytes, & its fields are changed to the ones of the `second`.
/// - A function is of a kind, with its name & the names of the functions it is checked with.
/// - A getter is called on a reference, since `min` on a value is the `min` of `Ord`.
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

/// Checks a function that changes a buf, which holds the `first` bytes.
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

    // a setter of the value of an optional field, with the function that clears it & its getter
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

    // a setter of an entry of a map field, with the function that removes it & the getter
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

    // a function that adds an element to a set field, with the one that removes it & the getter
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

include!(concat!(env!("OUT_DIR"), "/setters.rs"));

// The first byte is the length of the first encoding, & the next one is the index of an element.
fuzz_target!(|bytes: &[u8]| {
    if let [len, index, bytes @ ..] = bytes {
        let (first, second): (&[u8], &[u8]) = bytes.split_at(bytes.len().min(usize::from(*len)));
        check_setters(first, second, usize::from(*index));
    }
});
