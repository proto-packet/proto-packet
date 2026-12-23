use super::CBody;
use crate::c::{CContext, CGenerator, CMember, CType, CTypeDec, CValue};
use crate::variant_tag_order;
use proto_packet_tree::TypeDec;

impl CGenerator {
    //! Variant Codecs

    /// Gets the bodies of the codec of the variant of the `type_dec`.
    pub(super) fn variant_codec(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
    ) -> [CBody; 3] {
        let TypeDec::Variant(variant) = type_dec.type_dec else {
            return Default::default();
        };
        let name: &str = context.type_dec_name(type_dec);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let cases: Vec<(String, Option<CValue>)> = variant_tag_order(variant)
            .iter()
            .map(|index: &usize| {
                let member: &CMember<'_> = &members[*index];
                let place: String = format!("value->{}", member.member);
                let value: Option<CValue> = member
                    .c_type
                    .as_ref()
                    .map(|c_type: &CType| CValue::of_member(place, c_type));
                (member.constant.clone(), value)
            })
            .collect();
        [
            Self::variant_measure(context, name, &cases),
            Self::variant_write(context, name, &cases),
            Self::variant_read(context, name, &cases),
        ]
    }

    /// Gets the body of the function that measures the variant with the C `name`.
    fn variant_measure(
        context: &CContext<'_>,
        name: &str,
        cases: &[(String, Option<CValue>)],
    ) -> CBody {
        let mut body: CBody = CBody::of_measure(name);
        body.add_line("size_t size = 2;");
        let mut arms: Vec<(String, Vec<String>)> = vec![(
            "0".to_string(),
            vec!["return PP_ERROR_INVALID_VARIANT;".to_string()],
        )];
        for (constant, value) in cases {
            let mut lines: Vec<String> = value
                .as_ref()
                .map(|value: &CValue| value.measure(context, Some("size")))
                .unwrap_or_default();
            lines.push("break;".to_string());
            arms.push((constant.clone(), lines));
        }
        let default: Vec<String> = vec![
            "PP_TRY(pp_check_unknown(value->unknown, &size));".to_string(),
            "break;".to_string(),
        ];
        body.add_switch("value->tag", arms, default);
        body.add_line("return pp_check_size(size, len);");
        body
    }

    /// Gets the body of the function that writes the variant with the C `name`.
    fn variant_write(
        context: &CContext<'_>,
        name: &str,
        cases: &[(String, Option<CValue>)],
    ) -> CBody {
        let mut body: CBody = CBody::of_write(name);
        body.add_line("uint8_t *q = pp_put_u16(p, value->tag);");
        let arms: Vec<(String, Vec<String>)> = cases
            .iter()
            .map(|(constant, value): &(String, Option<CValue>)| {
                let end: String = match value {
                    Some(value) => value.put(context, "q"),
                    None => "q".to_string(),
                };
                (constant.clone(), vec![format!("return {end};")])
            })
            .collect();
        let default: Vec<String> = vec!["return pp_put_unknown(q, value->unknown);".to_string()];
        body.add_switch("value->tag", arms, default);
        body
    }

    /// Gets the body of the function that reads the variant with the C `name`.
    ///
    /// # Note
    /// - The bytes are checked in the order the runtime checks them, so the errors are the same.
    fn variant_read(
        context: &CContext<'_>,
        name: &str,
        cases: &[(String, Option<CValue>)],
    ) -> CBody {
        let mut body: CBody = CBody::of_read(name);
        body.add_fail("n < 2", "PP_ERROR_TOO_SHORT");
        body.add_line("value->tag = pp_read_u16(p);");
        let mut arms: Vec<(String, Vec<String>)> = vec![(
            "0".to_string(),
            vec!["return PP_ERROR_INVALID_VARIANT;".to_string()],
        )];
        for (constant, value) in cases {
            let lines: Vec<String> = match value {
                Some(value) => {
                    let mut lines: Vec<String> = value.load(context, "p + 2", "n - 2", false);
                    lines.push("return PP_OK;".to_string());
                    lines
                }
                None => vec!["return pp_check_len(n, 2);".to_string()],
            };
            arms.push((constant.clone(), lines));
        }
        let default: Vec<String> =
            vec!["return pp_load_unknown(p + 2, n - 2, arena, &value->unknown);".to_string()];
        body.add_switch("value->tag", arms, default);
        body
    }
}
