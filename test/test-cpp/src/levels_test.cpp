#include <array>
#include <cstddef>
#include <cstdint>
#include <type_traits>
#include <utility>
#include <vector>

#include "boxing/expression.hpp"
#include "boxing/node.hpp"
#include "fields.hpp"
#include "levels/messages/vine.hpp"
#include "levels/structs/branch.hpp"
#include "levels/structs/pot.hpp"
#include "levels/structs/twig.hpp"
#include "levels/variants/fruit.hpp"
#include "test.hpp"

using boxing::Expression;
using boxing::Node;
using levels::messages::Vine;
using levels::structs::Branch;
using levels::structs::Bud;
using levels::structs::Leaf;
using levels::structs::Pot;
using levels::structs::Twig;
using levels::variants::Fruit;
using proto_packet::Error;
using proto_packet::codec::List;
using proto_packet::codec::Type;

namespace {

/// Creates a list of `count` nodes, each holding the next.
Node node(int count) {
    Node node;
    for (int i = 1; i < count; ++i) {
        node = Node{.value = 0, .next = std::move(node)};
    }
    return node;
}

/// Creates `count` vines, each holding the next.
Vine vine(int count) {
    Vine vine;
    for (int i = 1; i < count; ++i) {
        Vine next;
        next.next = std::move(vine);
        vine = std::move(next);
    }
    return vine;
}

/// Creates `count` expressions, each negating the next, & the last a number.
Expression expression(int count) {
    Expression expression;
    for (int i = 1; i < count; ++i) {
        expression = Expression{Expression::Negate{std::move(expression)}};
    }
    return expression;
}

/// Checks that a value of 64 levels is written & read, & one of 65 levels isn't.
template <typename T>
void check_levels(const T& most, const T& deeper) {
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(most);
    CHECK(*proto_packet::decode<T>(bytes) == most);
    CHECK(*proto_packet::from_json<T>(*proto_packet::to_json(most)) == most);
    CHECK_ERROR(proto_packet::encode(deeper), proto_packet::Error::NestedTooDeep);

    // the bytes of a value that is too deep
    std::vector<std::uint8_t> deeper_bytes;
    if constexpr (std::is_same_v<T, Node>) {
        for (int i = 0; i < 65; ++i) {
            const std::uint8_t has_next = i + 1 < 65 ? 1 : 0;
            deeper_bytes.insert(deeper_bytes.end(), {0, 0, 0, 0, has_next});
        }
    } else if constexpr (std::is_same_v<T, Vine>) {
        for (int i = 1; i < 65; ++i) {
            deeper_bytes.insert(deeper_bytes.begin(), {0, 0, 0x10, 0, 0, 0, 0, 0, 0, 0});
        }
    } else {
        deeper_bytes = {1, 0, 0, 0, 0, 0, 0, 0, 0, 0};
        for (int i = 1; i < 65; ++i) {
            deeper_bytes.insert(deeper_bytes.begin(), {2, 0});
        }
    }
    CHECK_ERROR(proto_packet::decode<T>(deeper_bytes), proto_packet::Error::NestedTooDeep);
}

/// The leaf of the values that are the last of a list of values.
const Leaf leaf{.value = 7};

/// A bud of one level.
const Bud bare{};

/// A bud of two levels.
const Bud full{.leaf = leaf};

/// Creates a list of `count` values, each holding the next with `hold(next)`, to the `last`.
template <typename T, typename F>
T chain(int count, const T& last, const F& hold) {
    T value = last;
    for (int i = 1; i < count; ++i) {
        value = hold(std::move(value));
    }
    return value;
}

/// Creates the branch that holds the `next` one.
Branch hold_branch(Branch next) {
    Branch branch;
    branch.next = std::move(next);
    return branch;
}

/// Creates the vine that holds the `next` one.
Vine hold_vine(Vine next) {
    Vine vine;
    vine.next = std::move(next);
    return vine;
}

/// Creates the fruit that holds the `next` one.
Fruit hold_fruit(Fruit next) {
    return Fruit{Fruit::Inner{std::move(next)}};
}

/// Gets the bytes of the `value`, which are written without a check of its levels.
template <typename T>
std::vector<std::uint8_t> unchecked_bytes(const T& value) {
    std::size_t len = 0;
    CHECK_EQ(Type<T>::measure(value, len, 1000), Error::None);
    std::vector<std::uint8_t> bytes(len);
    Type<T>::write(value, bytes.data());
    return bytes;
}

/// Checks that every writer & reader takes the `valid` value, & rejects the `invalid` one.
///
/// # Note
/// - The `invalid` value has a level too many.
/// - The builder of a value is checked unless it can't be made of the value.
template <typename T>
void check_nested(const T& valid, const T& invalid) {
    const std::vector<std::uint8_t> bytes = test::encoded(valid);
    CHECK(test::decoded<T>(bytes) == valid);
    CHECK_OK(test::RefOf<T>::from_bytes(bytes));
    CHECK(*proto_packet::from_json<T>(*proto_packet::to_json(valid)) == valid);
    test::Arena arena;
    const test::BuilderOf<T> builder = test::build_of(valid, arena);
    if (!arena.is_lossy()) {
        test::check_encodes<T>(builder, bytes);
    }

    const std::vector<std::uint8_t> deeper = unchecked_bytes(invalid);
    CHECK_ERROR(proto_packet::encode(invalid), Error::NestedTooDeep);
    CHECK_ERROR(proto_packet::decode<T>(deeper), Error::NestedTooDeep);
    CHECK_ERROR(test::RefOf<T>::from_bytes(deeper), Error::NestedTooDeep);
    CHECK_ERROR(proto_packet::from_json<T>(*proto_packet::to_json(invalid)), Error::NestedTooDeep);
    if (!arena.is_lossy()) {
        CHECK_ERROR(proto_packet::build::encode<T>(test::build_of(invalid, arena)),
                    Error::NestedTooDeep);
    }
}

/// Checks the list of the most values that hold each `last` value, & one more, with `hold`.
///
/// # Note
/// - Each test case is the last value & the levels it has.
template <typename T, typename F>
void check_last_values(const std::vector<std::pair<T, int>>& test_cases, const F& hold) {
    for (const auto& [last, levels] : test_cases) {
        const int count = 65 - levels;
        check_nested(chain(count, last, hold), chain(count + 1, last, hold));
    }
}

/// Creates a `T` with only its `field` set to the `value`.
template <typename T, typename M, typename V>
T with(M T::* field, V value) {
    T result;
    result.*field = std::move(value);
    return result;
}

} // namespace

/// A struct, a message & a variant are each a level, & a value has at most 64.
TEST(nested_levels) {
    check_levels(node(64), node(65));
    check_levels(vine(64), vine(65));
    check_levels(expression(64), expression(65));
}

/// A type that can't run out of levels doesn't take them, & its most levels are checked instead.
TEST(types_that_do_not_count) {
    static_assert(!Type<Leaf>::takes_levels && Type<Leaf>::most_levels == 1);
    static_assert(!Type<Twig>::takes_levels && Type<Twig>::most_levels == 2);
    static_assert(!Type<Pot>::takes_levels && Type<Pot>::most_levels == 3);

    // a type that holds itself counts, & so does a type it holds whose values differ in levels
    static_assert(Type<Branch>::takes_levels);
    static_assert(Type<Vine>::takes_levels);
    static_assert(Type<Fruit>::takes_levels);
    static_assert(Type<Bud>::takes_levels);

    // a list isn't a level, so each element is checked by the most levels of its type
    using Twigs = List<Type<Twig>>;
    const std::vector<Twig> twigs = {Twig{.leaf = Leaf{.value = 1}},
                                     Twig{.leaf = Leaf{.value = 2}}};
    std::size_t len = 0;
    CHECK_EQ(proto_packet::codec::measure_value<Twigs>(twigs, len, 2), Error::None);
    CHECK_EQ(len, std::size_t{8});
    CHECK_EQ(proto_packet::codec::measure_value<Twigs>(twigs, len, 1), Error::NestedTooDeep);
    std::vector<std::uint8_t> bytes;
    CHECK_EQ(proto_packet::codec::encode_to<Twigs>(twigs, bytes), Error::None);
    CHECK_EQ(proto_packet::codec::check_value<Twigs>(bytes, 2), Error::None);
    CHECK_EQ(proto_packet::codec::check_value<Twigs>(bytes, 1), Error::NestedTooDeep);
    CHECK_EQ(proto_packet::codec::check_value<Twigs>({}, 0), Error::None);

    // a value with fewer levels than the most of its type is checked the same
    const Pot pot{};
    CHECK_EQ(proto_packet::codec::measure_value<Type<Pot>>(pot, len, 3), Error::None);
    CHECK_EQ(proto_packet::codec::measure_value<Type<Pot>>(pot, len, 2), Error::NestedTooDeep);
    const std::vector<std::uint8_t> pot_bytes = test::encoded(pot);
    CHECK_EQ(proto_packet::codec::check_value<Type<Pot>>(pot_bytes, 3), Error::None);
    CHECK_EQ(proto_packet::codec::check_value<Type<Pot>>(pot_bytes, 2), Error::NestedTooDeep);
}

/// A struct that holds itself checks the levels of each kind of field, a level below it.
TEST(fields_of_a_struct_that_holds_itself) {
    const std::vector<std::pair<Branch, int>> test_cases = {
        {Branch{}, 1},
        {with(&Branch::leaf, leaf), 2},
        {with(&Branch::twig, Twig{.leaf = leaf}), 3},
        {with(&Branch::bud, bare), 2},
        {with(&Branch::bud, full), 3},
        {with(&Branch::pair, std::array<Bud, 2>{bare, bare}), 2},
        {with(&Branch::pair, std::array<Bud, 2>{bare, full}), 3},
        {with(&Branch::buds, std::vector<Bud>{bare, bare}), 2},
        {with(&Branch::buds, std::vector<Bud>{bare, bare, full}), 3},
        {with(&Branch::labels, proto_packet::Map<std::uint8_t, Bud>{{1, bare}, {2, bare}}), 2},
        {with(&Branch::labels, proto_packet::Map<std::uint8_t, Bud>{{1, full}, {2, bare}}), 3},
    };
    check_last_values(test_cases, hold_branch);
}

/// A message that holds itself checks the levels of each kind of field, a level below it.
TEST(fields_of_a_message_that_holds_itself) {
    // a field the message doesn't know, whose value isn't counted
    Vine unknown;
    unknown.unknown_fields.insert(9, std::vector<std::uint8_t>(15, 0));

    const std::vector<std::pair<Vine, int>> test_cases = {
        {Vine{}, 1},
        {with(&Vine::length, std::uint32_t{1}), 1},
        {with(&Vine::leaf, leaf), 2},
        {with(&Vine::bud, bare), 2},
        {with(&Vine::bud, full), 3},
        {with(&Vine::buds, std::vector<Bud>{}), 1},
        {with(&Vine::buds, std::vector<Bud>{bare, bare}), 2},
        {with(&Vine::buds, std::vector<Bud>{bare, full}), 3},
        {unknown, 1},
    };
    check_last_values(test_cases, hold_vine);
}

/// A variant that holds itself checks the levels of each kind of case, a level below it.
TEST(cases_of_a_variant_that_holds_itself) {
    // a case the variant doesn't know, whose value isn't counted
    const std::vector<std::uint8_t> buds(15, 0);
    const Fruit unknown{proto_packet::UnknownCase{.tag = 9, .value = buds}};

    const std::vector<std::pair<Fruit, int>> test_cases = {
        {Fruit{Fruit::Seed{1}}, 1},
        {Fruit{Fruit::Leaf{leaf}}, 2},
        {Fruit{Fruit::Bud{bare}}, 2},
        {Fruit{Fruit::Bud{full}}, 3},
        {Fruit{Fruit::Buds{}}, 1},
        {Fruit{Fruit::Buds{{bare, bare}}}, 2},
        {Fruit{Fruit::Buds{{full, bare}}}, 3},
        {unknown, 1},
    };
    check_last_values(test_cases, hold_fruit);
}
