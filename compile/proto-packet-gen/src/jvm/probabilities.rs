use proto_packet_tree::ProbabilityType;

/// Gets the name of the runtime type of the `probability`. (ex: `Probability8`)
pub(crate) const fn probability_class(probability: ProbabilityType) -> &'static str {
    match probability {
        ProbabilityType::Probability8 => "Probability8",
        ProbabilityType::Probability16 => "Probability16",
        ProbabilityType::Probability32 => "Probability32",
    }
}

/// Gets the name of the codec of the `probability` in `Scalars`. (ex: `P8`)
pub(crate) const fn probability_codec(probability: ProbabilityType) -> &'static str {
    match probability {
        ProbabilityType::Probability8 => "P8",
        ProbabilityType::Probability16 => "P16",
        ProbabilityType::Probability32 => "P32",
    }
}
