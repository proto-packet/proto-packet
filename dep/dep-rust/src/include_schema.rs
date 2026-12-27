/// Includes the code that `proto_packet_build::compile` generates in the build script of a crate.
///
/// # Note
/// - The code must be in the root of the crate, since its paths start there.
#[macro_export]
macro_rules! include_schema {
    () => {
        ::core::include!(::core::concat!(
            ::core::env!("OUT_DIR"),
            "/proto-packet/lib.rs"
        ));
    };
}
