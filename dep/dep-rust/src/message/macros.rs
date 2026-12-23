/// Creates the builder of a message with the fields that are given, and every other field absent.
///
/// # Note
/// - A field is given as `name: value`.
/// - A field that can be absent at run time is given as `name?: value`, with an `Option` value.
/// - The builder borrows the data it is given, so it is written with no native message.
/// - So nothing is allocated or copied before the bytes are written.
/// - The fields that aren't given are known when the code is compiled.
/// - So nothing is done for the fields that aren't given when the builder is encoded.
/// - The builder is named by its path, like `UserBuilder` or `api::UserBuilder`.
///
/// # Example
/// ```ignore
/// let bytes: Vec<u8> = message!(UserBuilder {
///     id: 7,
///     name: user.name.as_str(),
///     age?: user.age,
/// })
/// .encode_to_vec()?;
/// ```
#[macro_export]
macro_rules! message {
    (@fields [$($builder:tt)+] [$($done:tt)*] $field:ident ?: $value:expr, $($rest:tt)*) => {
        $crate::message!(@fields [$($builder)+] [$($done)* $field: $value,] $($rest)*)
    };
    (@fields [$($builder:tt)+] [$($done:tt)*] $field:ident ?: $value:expr) => {
        $crate::message!(@fields [$($builder)+] [$($done)* $field: $value,])
    };
    (@fields [$($builder:tt)+] [$($done:tt)*] $field:ident ?, $($rest:tt)*) => {
        $crate::message!(@fields [$($builder)+] [$($done)* $field: $field,] $($rest)*)
    };
    (@fields [$($builder:tt)+] [$($done:tt)*] $field:ident ?) => {
        $crate::message!(@fields [$($builder)+] [$($done)* $field: $field,])
    };
    (@fields [$($builder:tt)+] [$($done:tt)*] $field:ident : $value:expr, $($rest:tt)*) => {
        $crate::message!(
            @fields [$($builder)+]
            [$($done)* $field: $crate::support::core::option::Option::Some($value),]
            $($rest)*
        )
    };
    (@fields [$($builder:tt)+] [$($done:tt)*] $field:ident : $value:expr) => {
        $crate::message!(
            @fields [$($builder)+]
            [$($done)* $field: $crate::support::core::option::Option::Some($value),]
        )
    };
    (@fields [$($builder:tt)+] [$($done:tt)*] $field:ident, $($rest:tt)*) => {
        $crate::message!(
            @fields [$($builder)+]
            [$($done)* $field: $crate::support::core::option::Option::Some($field),]
            $($rest)*
        )
    };
    (@fields [$($builder:tt)+] [$($done:tt)*] $field:ident) => {
        $crate::message!(
            @fields [$($builder)+]
            [$($done)* $field: $crate::support::core::option::Option::Some($field),]
        )
    };
    (@fields [$($builder:tt)+] [$($done:tt)*]) => {{
        #[allow(clippy::needless_update)]
        let builder = $($builder)+ {
            $($done)*
            ..$crate::support::core::default::Default::default()
        };
        builder
    }};
    (:: $($builder:ident)::+ { $($fields:tt)* }) => {
        $crate::message!(@fields [:: $($builder)::+] [] $($fields)*)
    };
    ($($builder:ident)::+ { $($fields:tt)* }) => {
        $crate::message!(@fields [$($builder)::+] [] $($fields)*)
    };
}
