#include <cstddef>
#include <cstdint>
#include <variant>

#include "app/model/defaults/boxed_default.hpp"
#include "app/model/defaults/chain.hpp"
#include "app/model/defaults/expr.hpp"
#include "app/model/defaults/link.hpp"
#include "app/model/defaults/list_default.hpp"
#include "app/model/defaults/looped.hpp"
#include "app/model/defaults/looped_list.hpp"
#include "app/model/defaults/number_default.hpp"
#include "app/model/defaults/shade.hpp"
#include "app/model/defaults/shaded.hpp"
#include "app/model/defaults/shaded_link.hpp"
#include "app/model/defaults/shades.hpp"
#include "app/model/defaults/unknown_default.hpp"
#include "test.hpp"

using app::model::defaults::BoxedDefault;
using app::model::defaults::Chain;
using app::model::defaults::Expr;
using app::model::defaults::Link;
using app::model::defaults::ListDefault;
using app::model::defaults::Looped;
using app::model::defaults::LoopedList;
using app::model::defaults::NumberDefault;
using app::model::defaults::Shade;
using app::model::defaults::Shaded;
using app::model::defaults::ShadedLink;
using app::model::defaults::Shades;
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

/// A variant is created with a case that doesn't lead back to it, which is its first alternative.
TEST(variant_ending_default) {
    const Chain chain;
    CHECK_EQ(chain.value.index(), std::size_t{0});
    CHECK(std::holds_alternative<Chain::End>(chain.value));
    CHECK(std::holds_alternative<Chain::End>(Link{}.rest.value));
    const Chain next{Chain::Next{Link{}}};
    CHECK(*proto_packet::decode<Chain>(*proto_packet::encode(next)) == next);

    const LoopedList list;
    CHECK(std::get<LoopedList::Items>(list.value).value.empty());
    CHECK(std::holds_alternative<LoopedList::Items>(Looped{}.list.value));

    const Expr expr;
    CHECK_EQ(std::get<Expr::Number>(expr.value).value, std::int64_t{0});
}

/// A variant whose default case is an enum is its first case, with a case that leads back to it.
TEST(variant_enum_default) {
    const Shaded shaded;
    CHECK(std::get<Shaded::Shade>(shaded.value).value == Shade::Light);
    CHECK(std::get<Shaded::Shade>(ShadedLink{}.rest.value).value == Shade::Light);
    const Shaded next{Shaded::Next{ShadedLink{}}};
    CHECK(*proto_packet::decode<Shaded>(*proto_packet::encode(next)) == next);
}

/// A boxed array of enums is filled with the first case.
TEST(boxed_enum_array_default) {
    const Shades shades;
    CHECK(*shades.shades == proto_packet::filled<2>(Shade::Light));
    CHECK(*proto_packet::decode<Shades>(*proto_packet::encode(shades)) == shades);
}
