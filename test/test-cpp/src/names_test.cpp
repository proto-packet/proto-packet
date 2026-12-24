#include <cstdint>
#include <string>
#include <variant>

#include "app/model/class/holder.hpp"
#include "app/model/names/choice.hpp"
#include "app/model/names/fields.hpp"
#include "app/model/names/tone.hpp"
#include "test.hpp"

using app::model::class_::Holder;
using app::model::names::Choice;
using app::model::names::Fields;
using app::model::names::FieldsBuf;
using app::model::names::Tone;

namespace {

/// Gets the names of the fields of the `value`, each after a space.
template <typename T>
std::string field_names(const T& value) {
    std::string names;
    proto_packet::for_each_field(value, [&](const proto_packet::FieldInfo& info, const auto&) {
        names += ' ';
        names += info.name;
    });
    return names;
}

} // namespace

/// A name that is a keyword or a name of the standard library ends with `_` in C++.
TEST(escaped_names) {
    Holder holder;
    holder.keywords.class_ = 1;
    holder.keywords.int_ = 2;
    holder.keywords.std_ = 3;
    holder.keywords.assert_ = 4;
    const std::string json = *proto_packet::to_json(holder);
    CHECK_EQ(json,
             std::string(
                 R"({"keywords":{"class":1,"int":2,"std":3,"assert":4},"renamed":{"x":0,"y":0}})"));
    CHECK(*proto_packet::from_json<Holder>(json) == holder);

    Fields fields;
    fields.unknown_fields_ = 1;
    fields.delete_ = "a";
    CHECK(fields.unknown_fields.insert(3, {}));
    CHECK_EQ(*proto_packet::to_json(fields),
             std::string(R"({"unknown_fields":1,"delete":"a","3":""})"));
    CHECK_EQ(field_names(fields), std::string(" unknown_fields delete"));
}

/// A function of a field named like a function of its buf ends with `_`.
TEST(escaped_functions) {
    Fields fields;
    fields.unknown_fields_ = 1;
    CHECK(fields.unknown_fields.insert(3, {}));
    FieldsBuf buf = *FieldsBuf::from(fields);
    buf.clear_unknown_fields();
    CHECK(buf.as_ref().unknown_fields().empty());
    CHECK(buf.as_ref().unknown_fields_() == 1);
    buf.clear_unknown_fields_();
    CHECK(buf.bytes().empty());
}

/// A name renamed in C++ has its new name in C++, and its schema name in JSON.
TEST(renamed_names) {
    Holder holder;
    holder.renamed.first = 5;
    CHECK(proto_packet::to_json(holder)->ends_with(R"("renamed":{"x":5,"y":0}})"));
    CHECK_EQ(field_names(holder.renamed), std::string(" x y"));

    const Choice choice{Choice::Int{7}};
    CHECK_EQ(*proto_packet::to_json(choice), std::string(R"({"Number":7})"));
    const Choice shade{Choice::Shade{Tone::Deep}};
    CHECK_EQ(*proto_packet::to_json(shade), std::string(R"({"Shade":"Dark"})"));
    CHECK(*proto_packet::from_json<Choice>(R"({"Shade":"Dark"})") == shade);
}
