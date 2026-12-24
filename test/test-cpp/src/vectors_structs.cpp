#include <array>
#include <span>

#include "structs/arrays/array_fields.hpp"
#include "structs/bitsets/bitset_fields.hpp"
#include "structs/empty/empty.hpp"
#include "structs/fields/float_fields.hpp"
#include "structs/fields/general_fields.hpp"
#include "structs/fields/integer_fields.hpp"
#include "structs/fields/list_fields.hpp"
#include "structs/fields/named_fields.hpp"
#include "structs/fields/time_fields.hpp"
#include "structs/keys/key_order.hpp"
#include "structs/keys/labeled.hpp"
#include "structs/keys/pair.hpp"
#include "structs/layout/flag_holder.hpp"
#include "structs/layout/flags.hpp"
#include "structs/layout/many_bits.hpp"
#include "structs/layout/odd_arrays.hpp"
#include "structs/layout/text_holder.hpp"
#include "structs/layout/texts.hpp"
#include "structs/lists/list_fields.hpp"
#include "structs/lists/tree.hpp"
#include "structs/maps/map_fields.hpp"
#include "structs/names/clear_names.hpp"
#include "structs/names/function_names.hpp"
#include "structs/names/keyword_names.hpp"
#include "structs/nested/point.hpp"
#include "structs/nested/struct_fields.hpp"
#include "structs/plain/glyph.hpp"
#include "structs/plain/letters.hpp"
#include "structs/plain/padded.hpp"
#include "structs/plain/plain_lists.hpp"
#include "structs/plain/triangle.hpp"
#include "structs/plain/vector.hpp"
#include "structs/plain/weighted.hpp"
#include "structs/plain/wide.hpp"
#include "structs/sets/set_fields.hpp"
#include "structs/types/special_types.hpp"

#include "fields.hpp"
#include "vectors.hpp"

namespace test {

std::span<const NamedChecks> struct_checks() {
    static constexpr std::array<NamedChecks, 36> registry = {{
        {"structs.arrays.ArrayFields", checks<::structs::arrays::ArrayFields>},
        {"structs.bitsets.BitsetFields", checks<::structs::bitsets::BitsetFields>},
        {"structs.empty.Empty", checks<::structs::empty::Empty>},
        {"structs.fields.FloatFields", checks<::structs::fields::FloatFields>},
        {"structs.fields.GeneralFields", checks<::structs::fields::GeneralFields>},
        {"structs.fields.IntegerFields", checks<::structs::fields::IntegerFields>},
        {"structs.fields.ListFields", checks<::structs::fields::ListFields>},
        {"structs.fields.NamedFields", checks<::structs::fields::NamedFields>},
        {"structs.fields.TimeFields", checks<::structs::fields::TimeFields>},
        {"structs.keys.KeyOrder", checks<::structs::keys::KeyOrder>},
        {"structs.keys.Labeled", checks<::structs::keys::Labeled>},
        {"structs.keys.Pair", checks<::structs::keys::Pair>},
        {"structs.layout.FlagHolder", checks<::structs::layout::FlagHolder>},
        {"structs.layout.Flags", checks<::structs::layout::Flags>},
        {"structs.layout.ManyBits", checks<::structs::layout::ManyBits>},
        {"structs.layout.OddArrays", checks<::structs::layout::OddArrays>},
        {"structs.layout.TextHolder", checks<::structs::layout::TextHolder>},
        {"structs.layout.Texts", checks<::structs::layout::Texts>},
        {"structs.lists.ListFields", checks<::structs::lists::ListFields>},
        {"structs.lists.Tree", checks<::structs::lists::Tree>},
        {"structs.maps.MapFields", checks<::structs::maps::MapFields>},
        {"structs.names.ClearNames", checks<::structs::names::ClearNames>},
        {"structs.names.FunctionNames", checks<::structs::names::FunctionNames>},
        {"structs.names.KeywordNames", checks<::structs::names::KeywordNames>},
        {"structs.nested.Point", checks<::structs::nested::Point>},
        {"structs.nested.StructFields", checks<::structs::nested::StructFields>},
        {"structs.plain.Glyph", checks<::structs::plain::Glyph>},
        {"structs.plain.Letters", checks<::structs::plain::Letters>},
        {"structs.plain.Padded", checks<::structs::plain::Padded>},
        {"structs.plain.PlainLists", checks<::structs::plain::PlainLists>},
        {"structs.plain.Triangle", checks<::structs::plain::Triangle>},
        {"structs.plain.Vector", checks<::structs::plain::Vector>},
        {"structs.plain.Weighted", checks<::structs::plain::Weighted>},
        {"structs.plain.Wide", checks<::structs::plain::Wide>},
        {"structs.sets.SetFields", checks<::structs::sets::SetFields>},
        {"structs.types.SpecialTypes", checks<::structs::types::SpecialTypes>},
    }};
    return registry;
}

} // namespace test
