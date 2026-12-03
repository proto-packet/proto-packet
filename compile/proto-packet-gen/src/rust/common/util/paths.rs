use crate::rust::RustGenerator;

impl RustGenerator {
    //! Paths

    /// The path of the `build` module of the runtime.
    pub(crate) const BUILD: &str = "proto_packet::build";

    /// The path of the `io` module of the runtime.
    pub(crate) const IO: &str = "proto_packet::io";

    /// The path of the `support` module of the runtime, with what generated code uses.
    pub(crate) const SUPPORT: &str = "proto_packet::support";

    /// The name of the `support` module of the runtime in a function that imports it.
    pub(crate) const SUPPORT_LOCAL: &str = "support";

    /// The path of the `message` module of the runtime.
    pub(crate) const MESSAGE: &str = "proto_packet::message";

    /// The path of the `variant` module of the runtime.
    pub(crate) const VARIANT: &str = "proto_packet::variant";

    /// The path of the `service` module of the runtime.
    pub(crate) const SERVICE: &str = "proto_packet::service";

    /// The path of the serde crate in the runtime.
    pub(crate) const SERDE: &str = "proto_packet::serde";

    /// The path of the module of the runtime with the serde forms.
    pub(crate) const SERIAL: &str = "proto_packet::serial";

    /// The path of the `types` module of the runtime.
    pub(crate) const TYPES: &str = "proto_packet::types";

    /// The path of the error of the runtime.
    pub(crate) const ERROR: &str = "proto_packet::Error";

    /// The path of the type of an order.
    pub(crate) const ORDERING: &str = "std::cmp::Ordering";

    /// The path of the type of a tag number.
    pub(crate) const TAG_NUMBER: &str = "std::num::NonZeroU16";
}

impl RustGenerator {
    //! Tag Numbers

    /// Gets the expression of the `tag_number` of a field or a case.
    ///
    /// # Note
    /// - The tag number is made when the code is compiled, so it can't panic.
    pub(crate) fn tag_number_expression(&self, tag_number: u16) -> String {
        format!(
            "const {{ {}::new({tag_number}).unwrap() }}",
            Self::TAG_NUMBER
        )
    }
}
