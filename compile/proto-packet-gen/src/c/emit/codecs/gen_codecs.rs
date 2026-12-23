use super::{CBody, CCodecFunction};
use crate::c::{CContext, CGenerator, CTypeDec};
use proto_packet_tree::TypeDec;

impl CGenerator {
    //! Codecs
    //!
    //! A codec measures, writes and reads a struct, a message or a variant in straight lines.
    //! The runtime calls it through the `pp_type` of the type.

    /// Checks if the `type_dec` has a codec.
    pub(crate) fn has_codec(type_dec: &CTypeDec<'_>) -> bool {
        matches!(
            type_dec.type_dec,
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Variant(_)
        )
    }

    /// Writes the declarations of the functions of the codecs, so each can call any other.
    pub(crate) fn write_codec_decs(&self, context: &CContext<'_>, code: &mut String) {
        for type_dec in context.type_decs() {
            if Self::has_codec(type_dec) {
                let name: &str = context.type_dec_name(type_dec);
                code.push('\n');
                for function in &CCodecFunction::ALL {
                    self.write_codec_head(name, function, ");", code);
                }
            }
        }
    }

    /// Writes the head of the codec `function` of the type with the C `name`, and the `end`.
    fn write_codec_head(
        &self,
        name: &str,
        function: &CCodecFunction,
        end: &str,
        code: &mut String,
    ) {
        let space: &str = if function.returns.ends_with('*') {
            ""
        } else {
            " "
        };
        let head: String = format!(
            "static {}{space}{name}_{}(",
            function.returns, function.suffix
        );
        let params: Vec<String> = function
            .params
            .iter()
            .map(|param: &&str| param.to_string())
            .collect();
        self.write_list(code, 0, head.as_str(), &params, end, false);
    }

    /// Writes the functions and the `pp_codec` of the codec of the `type_dec`, if it has one.
    pub(crate) fn write_codec(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        if !Self::has_codec(type_dec) {
            return;
        }
        let name: &str = context.type_dec_name(type_dec);
        let bodies: [CBody; 3] = match type_dec.type_dec {
            TypeDec::Struct(_) => self.struct_codec(context, type_dec),
            TypeDec::Message(_) => self.message_codec(context, type_dec),
            _ => self.variant_codec(context, type_dec),
        };
        for (function, body) in CCodecFunction::ALL.iter().zip(bodies) {
            code.push('\n');
            self.write_codec_head(name, function, ") {", code);
            for line in body.into_used(function).lines() {
                self.write_statement(code, line.level + 1, line.code.as_str());
            }
            code.push_str("}\n");
        }
        code.push('\n');
        let items: Vec<String> = CCodecFunction::ALL
            .iter()
            .map(|function: &CCodecFunction| format!("{name}_{}", function.suffix))
            .collect();
        let head: String = format!("static const pp_codec {name}_codec = {{");
        self.write_list(code, 0, head.as_str(), &items, "};", true);
    }

    /// Gets the C expression of the `offset` from the `p`.
    pub(super) fn at(p: &str, offset: usize) -> String {
        if offset == 0 {
            p.to_string()
        } else {
            format!("{p} + {offset}")
        }
    }
}
