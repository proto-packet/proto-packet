use crate::typescript::FileContext;
use crate::{is_byte, pascal_case};
use proto_packet_tree::{TimeType, TypeTag};

impl FileContext<'_> {
    //! Codecs

    /// Gets the expression of the codec of the `type_tag`. (ex: `pp.u8`, `Point` or `listPoint`)
    ///
    /// # Note
    /// - A composite type has a codec in a constant of the module, named after its type.
    /// - A list or an array of `u8` is the `Uint8Array` of `pp.bytes` or of `pp.byteArray`.
    /// - A `fixed<P, S>` has a codec in a constant too, since it is made with `P` and `S`.
    pub(crate) fn codec(&mut self, type_tag: &TypeTag) -> String {
        if let Some(scalar) = Self::scalar_codec(type_tag) {
            return format!("pp.{scalar}");
        }
        match type_tag {
            TypeTag::Named(name) => self.named(name.to_ref()),
            TypeTag::List { base } if is_byte(base) => "pp.bytes".to_string(),
            _ => self.composite_codec(type_tag),
        }
    }

    /// Gets the name of the constant of the codec of the composite `type_tag`, and adds it when
    /// new.
    fn composite_codec(&mut self, type_tag: &TypeTag) -> String {
        if let Some(name) = self.codec_names.get(type_tag) {
            return name.clone();
        }
        let (callee, args): (&str, Vec<String>) = match type_tag {
            TypeTag::List { base } => ("pp.list", vec![self.element(base)]),
            TypeTag::Array { len, base } if is_byte(base) => {
                ("pp.byteArray", vec![len.to_string()])
            }
            TypeTag::Array { len, base } => ("pp.array", vec![self.element(base), len.to_string()]),
            TypeTag::Set { base } => ("pp.set", vec![self.element(base)]),
            TypeTag::Map { key, value } => ("pp.map", vec![self.element(key), self.element(value)]),
            TypeTag::Option { base } if matches!(**base, TypeTag::Option { .. }) => {
                ("pp.nestedOption", vec![self.element(base)])
            }
            TypeTag::Option { base } => ("pp.option", vec![self.element(base)]),
            TypeTag::Fixed(fixed) => (
                "pp.fixed",
                vec![fixed.precision().to_string(), fixed.scale().to_string()],
            ),
            _ => return self.codec(type_tag),
        };
        let name: String = self.codec_name(type_tag);
        self.codecs.push((name.clone(), callee, args));
        self.codec_names.insert(type_tag.clone(), name.clone());
        name
    }

    /// Gets the expression of the codec of an element of a composite type.
    ///
    /// # Note
    /// - A named type is a function that gets its codec, since it can be defined later.
    fn element(&mut self, type_tag: &TypeTag) -> String {
        let codec: String = self.codec(type_tag);
        if matches!(type_tag, TypeTag::Named(_)) {
            format!("() => {codec}")
        } else {
            codec
        }
    }

    /// Gets a new name of the constant of the codec of the composite `type_tag`.
    ///
    /// # Note
    /// - The name is the type in camel case. (ex: `mapStringListU8` for `map<string, []u8>`)
    /// - Only its first letter is lowered, so an escaped type keeps its `_`. (ex: `listMap_`)
    /// - A name taken by another type gets a number. (ex: `listPoint2`)
    fn codec_name(&mut self, type_tag: &TypeTag) -> String {
        let pascal: String = self.type_word(type_tag);
        let mut chars: std::str::Chars<'_> = pascal.chars();
        let base: String = match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_lowercase(), chars.as_str()),
            None => String::default(),
        };
        let mut name: String = base.clone();
        let mut index: usize = 2;
        while self.names.contains(name.as_str()) {
            name = format!("{base}{index}");
            index += 1;
        }
        self.names.insert(name.clone());
        name
    }

    /// Gets the word of the `type_tag` in Pascal case, for the name of a codec. (ex: `ListU8`)
    ///
    /// # Note
    /// - A `fixed<P, S>` has its `P` and its `S`. (ex: `Fixed10_2`)
    fn type_word(&mut self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(general) => pascal_case(general.name()),
            TypeTag::Integer(integer) => pascal_case(integer.name()),
            TypeTag::Float(float) => pascal_case(float.name()),
            TypeTag::Time(TimeType::TimeOfDay) => "TimeOfDay".to_string(),
            TypeTag::Time(time) => pascal_case(time.name()),
            TypeTag::Named(name) => self.named(name.to_ref()),
            TypeTag::List { base } if is_byte(base) => "Bytes".to_string(),
            TypeTag::List { base } => format!("List{}", self.type_word(base)),
            TypeTag::Array { len, base } => format!("Array{len}{}", self.type_word(base)),
            TypeTag::Set { base } => format!("Set{}", self.type_word(base)),
            TypeTag::Map { key, value } => {
                format!("Map{}{}", self.type_word(key), self.type_word(value))
            }
            TypeTag::Option { base } => format!("Option{}", self.type_word(base)),
            TypeTag::Fixed(fixed) => format!("Fixed{}_{}", fixed.precision(), fixed.scale()),
            TypeTag::Probability(probability) => pascal_case(probability.name()),
        }
    }

    /// Gets the name of the runtime codec of the scalar `type_tag`. (ex: `u8` for `pp.u8`)
    pub(crate) fn scalar_codec(type_tag: &TypeTag) -> Option<&'static str> {
        Some(match type_tag {
            TypeTag::General(general) => general.name(),
            TypeTag::Integer(integer) => integer.name(),
            TypeTag::Float(float) => float.name(),
            TypeTag::Probability(probability) => probability.name(),
            TypeTag::Time(TimeType::TimeOfDay) => "timeOfDay",
            TypeTag::Time(time) => time.name(),
            _ => return None,
        })
    }
}
