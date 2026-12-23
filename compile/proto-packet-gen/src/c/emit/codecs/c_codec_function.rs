/// A function of a codec.
pub(super) struct CCodecFunction {
    /// The C type of the result.
    pub(super) returns: &'static str,

    /// The suffix of the name, after the C name of the type and a `_`.
    pub(super) suffix: &'static str,

    /// The parameters.
    pub(super) params: &'static [&'static str],
}

impl CCodecFunction {
    //! Constants

    /// The functions of a codec, in the order of the `pp_codec`.
    pub(super) const ALL: [Self; 3] = [
        Self {
            returns: "pp_error",
            suffix: "measure",
            params: &["const void *data", "int levels", "size_t *len"],
        },
        Self {
            returns: "uint8_t *",
            suffix: "write",
            params: &["const void *data", "uint8_t *p"],
        },
        Self {
            returns: "pp_error",
            suffix: "read",
            params: &[
                "const uint8_t *p",
                "size_t n",
                "pp_arena *arena",
                "int levels",
                "void *data",
            ],
        },
    ];
}
