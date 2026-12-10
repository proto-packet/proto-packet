#include <cstdint>
#include <variant>

#include "defaults/boxed_default.hpp"
#include "defaults/list_default.hpp"
#include "defaults/number_default.hpp"
#include "defaults/unknown_default.hpp"
#include "test.hpp"

using app::model::defaults::BoxedDefault;
using app::model::defaults::ListDefault;
using app::model::defaults::NumberDefault;
using app::model::defaults::UnknownDefault;

/// A variant is created with its first case with a default value, which can hold a declared type.
TEST(variant_default_cases) {
    const BoxedDefault boxed;
    CHECK_EQ(std::get<BoxedDefault::Boxed>(boxed.value).value->value, std::uint32_t{0});
    CHECK(*proto_packet::decode<BoxedDefault>(*proto_packet::encode(boxed)) == boxed);

    const ListDefault list;
    CHECK(std::get<ListDefault::Leaves>(list.value).value.empty());

    const NumberDefault number;
    CHECK_EQ(std::get<NumberDefault::Number>(number.value).value, std::uint32_t{0});
}

/// A variant without a case with a default value is created with a case it doesn't know.
TEST(variant_unknown_default) {
    const UnknownDefault value;
    CHECK(std::holds_alternative<proto_packet::UnknownCase>(value.value));
}
