#pragma once

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <ranges>
#include <set>
#include <span>
#include <string>
#include <string_view>
#include <tuple>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include <proto_packet/proto_packet.hpp>

#include "test.hpp"

// The checks are given deprecated types too, which are tested without their warnings.
PROTO_PACKET_ALLOW_DEPRECATED_BEGIN

namespace test {

/// The codec of the generated type `T`.
template <typename T>
using CodecOf = proto_packet::codec::Type<T>;

/// Checks if the generated type `T` has forms: it is a struct, a message or a variant.
template <typename T>
concept HasForms = requires { typename CodecOf<T>::Ref; };

/// Checks if the generated type `T` has a builder, so it isn't its own builder.
template <typename T>
concept HasBuilder = requires { typename CodecOf<T>::Builder; };

/// Checks if the generated type `T` is a message.
template <typename T>
concept IsMessage =
    HasForms<T> && std::is_base_of_v<proto_packet::codec::MessageTraits, CodecOf<T>>;

/// Checks if the generated type `T` is a variant.
template <typename T>
concept IsVariant =
    HasForms<T> && std::is_base_of_v<proto_packet::codec::VariantTraits, CodecOf<T>>;

/// The ref of the generated type `T`.
template <typename T>
using RefOf = CodecOf<T>::Ref;

/// The buf of the generated type `T`.
template <typename T>
using BufOf = decltype(std::declval<const RefOf<T>&>().to_buf());

/// Checks if the generated type `T` is a struct, which has a mut.
template <typename T>
concept HasMut = requires(BufOf<T>& buf) { buf.as_mut(); };

/// The mut of the generated struct `T`.
template <typename T>
using MutOf = decltype(std::declval<BufOf<T>&>().as_mut());

/// The fields of a generated struct or message `T`, or the cases of a generated variant.
///
/// # Note
/// - `fields()` gets a tuple of each [Field] of a struct or a message, in their order.
/// - `cases()` gets a tuple of each [ValueCase] and [EmptyCase] of a variant, in their order.
template <typename T>
struct Fields;

/// A field of a struct or a message: the `member` of the native type, and the functions of its
/// forms.
///
/// # Note
/// - `get(ref)` gets the field of a ref.
/// - `set(form, source)` sets the field of a buf or a mut, if the form has the setter.
/// - `clear(form)` clears an optional field of a buf or a mut, if the form has the function.
template <typename M, typename G, typename S, typename C>
struct Field {
    M member;
    G get;
    S set;
    C clear;
};

/// Creates the field of the `member` and the functions of its forms. (see [Field])
template <typename M, typename G, typename S, typename C>
Field<M, G, S, C> field(M member, G get, S set, C clear) {
    return {.member = member, .get = get, .set = set, .clear = clear};
}

/// A case of a variant with a value: its native struct `Case`, and the functions of its forms.
///
/// # Note
/// - `get(ref)` gets the value of the case of a ref, if the variant is the case.
/// - `set(buf, source)` sets a buf to the case.
template <typename Case, typename G, typename S>
struct ValueCase {
    G get;
    S set;
};

/// Creates a case with a value. (see [ValueCase])
template <typename Case, typename G, typename S>
ValueCase<Case, G, S> value_case(G get, S set) {
    return {.get = get, .set = set};
}

/// A case of a variant without a value: its native struct `Case`, and the functions of its forms.
///
/// # Note
/// - `get(ref)` checks if a ref is the case.
/// - `set(buf)` sets a buf to the case.
template <typename Case, typename G, typename S>
struct EmptyCase {
    G get;
    S set;
};

/// Creates a case without a value. (see [EmptyCase])
template <typename Case, typename G, typename S>
EmptyCase<Case, G, S> empty_case(G get, S set) {
    return {.get = get, .set = set};
}

/// Checks if the type `T` is a `std::optional`.
template <typename T>
inline constexpr bool is_optional = false;

template <typename T>
inline constexpr bool is_optional<std::optional<T>> = true;

/// Checks if the type `T` is a `proto_packet::Box`.
template <typename T>
inline constexpr bool is_box = false;

template <typename T>
inline constexpr bool is_box<proto_packet::Box<T>> = true;

/// Checks if the type `T` is a view of a list.
template <typename T>
inline constexpr bool is_list_ref = false;

template <typename E>
inline constexpr bool is_list_ref<proto_packet::ListRef<E>> = true;

/// Checks if the type `T` is a view of a set.
template <typename T>
inline constexpr bool is_set_ref = false;

template <typename E>
inline constexpr bool is_set_ref<proto_packet::SetRef<E>> = true;

/// Checks if the type `T` is a view of a map.
template <typename T>
inline constexpr bool is_map_ref = false;

template <typename K, typename V>
inline constexpr bool is_map_ref<proto_packet::MapRef<K, V>> = true;

/// Checks if the type `T` is a span of bytes.
template <typename T>
inline constexpr bool is_span = false;

template <std::size_t S>
inline constexpr bool is_span<std::span<const std::uint8_t, S>> = true;

/// Gets a copy of the `bytes`.
inline std::vector<std::uint8_t> copy(proto_packet::Bytes bytes) {
    return {bytes.begin(), bytes.end()};
}

/// Gets the bytes of the `value`, which encodes.
template <typename T>
std::vector<std::uint8_t> encoded(const T& value) {
    const proto_packet::Result<std::vector<std::uint8_t>> bytes = proto_packet::encode(value);
    CHECK_OK(bytes);
    return *bytes;
}

/// Gets the value that the `bytes` decode to, which they do.
template <typename T>
T decoded(proto_packet::Bytes bytes) {
    proto_packet::Result<T> value = proto_packet::decode<T>(bytes);
    CHECK_OK(value);
    return std::move(*value);
}

/// Checks that the `source` of a value of the generated type `T` encodes to the `bytes`.
///
/// # Note
/// - Its encoded length is exact, and it writes every byte of a target and nothing past them.
/// - A target that is a byte too short fails with nothing written to it.
template <typename T, typename S>
void check_encodes(const S& source, const std::vector<std::uint8_t>& bytes) {
    const proto_packet::Result<std::size_t> len = proto_packet::build::encoded_len<T>(source);
    CHECK_OK(len);
    CHECK_EQ(*len, bytes.size());
    const proto_packet::Result<std::vector<std::uint8_t>> encoded =
        proto_packet::build::encode<T>(source);
    CHECK_OK(encoded);
    CHECK_EQ(*encoded, bytes);
    for (const std::uint8_t fill : std::array<std::uint8_t, 3>{0x00, 0xFF, 0xAA}) {
        std::vector<std::uint8_t> target(bytes.size() + 3, fill);
        const proto_packet::Result<std::size_t> written =
            proto_packet::build::encode_to<T>(source, target);
        CHECK_OK(written);
        CHECK_EQ(*written, bytes.size());
        CHECK(std::ranges::equal(std::span(target).first(bytes.size()), bytes));
        CHECK(std::ranges::all_of(std::span(target).subspan(bytes.size()),
                                  [&](std::uint8_t byte) {
                                      return byte == fill;
                                  }));
        if (!bytes.empty()) {
            std::vector<std::uint8_t> short_target(bytes.size() - 1, fill);
            CHECK_ERROR(proto_packet::build::encode_to<T>(source, short_target),
                        proto_packet::Error::TooShort);
            CHECK(std::ranges::all_of(short_target,
                                      [&](std::uint8_t byte) {
                                          return byte == fill;
                                      }));
        }
    }
}

/// The builders that the builders of a test refer to, which live as long as it.
class Arena {
public:
    /// Holds the `builder`. Gets it.
    template <typename B>
    const B& hold(B builder) {
        auto held = std::make_shared<const B>(std::move(builder));
        const B& result = *held;
        held_.push_back(std::move(held));
        return result;
    }

    /// Marks a value that a builder can't be made of: one with unknown fields or an unknown case.
    void lose() noexcept {
        is_lossy_ = true;
    }

    /// Checks if a value that a builder can't be made of was met.
    bool is_lossy() const noexcept {
        return is_lossy_;
    }

private:
    std::vector<std::shared_ptr<const void>> held_;
    bool is_lossy_ = false;
};

/// The type a builder holds for a native value of the type `N`. (see [BuilderOf])
template <typename N>
struct BuilderType {
    using type = N;
};

/// The type a builder holds for a native value of the type `N`.
///
/// # Note
/// - A number, an enum and a type that is its own builder are their native values.
template <typename N>
using BuilderOf = BuilderType<N>::type;

template <typename N>
    requires HasBuilder<N>
struct BuilderType<N> {
    using type = CodecOf<N>::Builder;
};

template <>
struct BuilderType<std::string> {
    using type = std::string_view;
};

template <>
struct BuilderType<proto_packet::BigInt> {
    using type = proto_packet::BigIntRef;
};

template <>
struct BuilderType<std::vector<std::uint8_t>> {
    using type = proto_packet::Bytes;
};

template <std::size_t S>
struct BuilderType<std::array<std::uint8_t, S>> {
    using type = std::span<const std::uint8_t, S>;
};

template <typename E>
struct BuilderType<std::vector<E>> {
    using type = proto_packet::build::List<BuilderOf<E>>;
};

template <typename E, std::size_t S>
struct BuilderType<std::array<E, S>> {
    using type = proto_packet::build::List<BuilderOf<E>>;
};

template <typename E, typename C>
struct BuilderType<std::set<E, C>> {
    using type = proto_packet::build::Set<BuilderOf<E>>;
};

template <typename K, typename V, typename C>
struct BuilderType<std::map<K, V, C>> {
    using type = proto_packet::build::Map<BuilderOf<K>, BuilderOf<V>>;
};

template <typename E>
struct BuilderType<std::optional<E>> {
    using type = std::optional<BuilderOf<E>>;
};

template <typename E>
struct BuilderType<proto_packet::Box<E>> {
    using type = std::conditional_t<HasForms<E>, std::reference_wrapper<const BuilderOf<E>>,
                                    BuilderOf<E>>;
};

template <typename N>
BuilderOf<N> build_of(const N& value, Arena& arena);

/// Gets the builder of the native struct or message `value`, with the builder of each field.
template <typename N>
BuilderOf<N> fields_builder(const N& value, Arena& arena) {
    if constexpr (IsMessage<N>) {
        if (!value.unknown_fields.empty()) {
            arena.lose();
        }
    }
    return std::apply(
        [&](const auto&... fields) {
            return BuilderOf<N>{build_of(value.*(fields.member), arena)...};
        },
        Fields<N>::fields());
}

/// Gets the builder of the case at the index `I` of a variant, from its native `value`.
template <typename B, std::size_t I, typename C>
B case_builder(const C& value, Arena& arena) {
    using Case = std::variant_alternative_t<I, decltype(B::value)>;
    if constexpr (requires { value.value; }) {
        return B{.value = Case{build_of(value.value, arena)}};
    } else {
        return B{.value = Case{}};
    }
}

/// Gets a builder of a variant of any case that needs no value, as a builder of no value.
///
/// - A `requires` checks the case, since libstdc++ fixes its trait while the builder is incomplete.
template <typename B, std::size_t I = 0>
B any_case() {
    using Value = decltype(B::value);
    using Case = std::variant_alternative_t<I, Value>;
    if constexpr (I + 1 == std::variant_size_v<Value> || requires { Case{}; }) {
        return B{.value = Case{}};
    } else {
        return any_case<B, I + 1>();
    }
}

/// Gets the builder of the native variant `value`, with the builder of its case.
template <typename N, std::size_t... I>
BuilderOf<N> variant_builder(const N& value, Arena& arena, std::index_sequence<I...>) {
    using B = BuilderOf<N>;
    std::optional<B> builder;
    static_cast<void>(
        ((value.value.index() == I &&
          (builder.emplace(case_builder<B, I>(std::get<I>(value.value), arena)), true)) ||
         ...));
    if (!builder) {
        arena.lose();
        builder.emplace(any_case<B>());
    }
    return std::move(*builder);
}

/// Gets the builder of the native `value`, which refers to the value and the `arena`.
template <typename N>
BuilderOf<N> build_of(const N& value, Arena& arena) {
    using B = BuilderOf<N>;
    if constexpr (std::is_same_v<B, N>) {
        return value;
    } else if constexpr (is_optional<N>) {
        if (!value) {
            return std::nullopt;
        }
        return B(std::in_place, build_of(*value, arena));
    } else if constexpr (is_box<N>) {
        if constexpr (HasForms<std::remove_cvref_t<decltype(*value)>>) {
            return std::cref(arena.hold(build_of(*value, arena)));
        } else {
            return build_of(*value, arena);
        }
    } else if constexpr (IsVariant<N>) {
        return variant_builder(value, arena,
                               std::make_index_sequence<std::variant_size_v<decltype(B::value)>>());
    } else if constexpr (HasBuilder<N>) {
        return fields_builder(value, arena);
    } else if constexpr (std::is_constructible_v<B, const N&>) {
        return B(value);
    } else if constexpr (requires { value.begin()->second; }) {
        return B::mapped(value, [&arena](const auto& entry) {
            return std::pair(build_of(entry.first, arena), build_of(entry.second, arena));
        });
    } else {
        return B::mapped(value, [&arena](const auto& element) {
            return build_of(element, arena);
        });
    }
}

template <typename R, typename N>
void check_same(const R& ref, const N& native);

/// Checks that each element of the view of a list or an array is the same as the `native` one.
template <typename E, typename N>
void check_list(const proto_packet::ListRef<E>& ref, const N& native) {
    CHECK_EQ(ref.size(), std::size(native));
    CHECK_EQ(ref.empty(), std::empty(native));
    std::size_t index = 0;
    for (const auto& element : native) {
        check_same(ref[index], element);
        ++index;
    }
    index = 0;
    for (const auto element : ref) {
        check_same(element, native[index]);
        ++index;
    }
    CHECK_EQ(static_cast<std::size_t>(std::ranges::distance(ref)), ref.size());
}

/// Checks that each element of the view of a set is the same as the `native` one, and is found.
template <typename E, typename N>
void check_set(const proto_packet::SetRef<E>& ref, const N& native) {
    CHECK_EQ(ref.size(), native.size());
    CHECK_EQ(ref.empty(), native.empty());
    CHECK_EQ(ref.elements().size(), native.size());
    std::size_t index = 0;
    for (const auto& element : native) {
        check_same(ref[index], element);
        check_same(ref.elements()[index], element);
        const typename proto_packet::SetRef<E>::Key& key = element;
        CHECK(ref.contains(key));
        CHECK(ref.find(key) == ref.begin() + static_cast<std::ptrdiff_t>(index));
        ++index;
    }
    CHECK_EQ(static_cast<std::size_t>(std::ranges::distance(ref)), ref.size());
}

/// Checks that each entry of the view of a map is the same as the `native` one, and is found.
template <typename K, typename V, typename N>
void check_map(const proto_packet::MapRef<K, V>& ref, const N& native) {
    CHECK_EQ(ref.size(), native.size());
    CHECK_EQ(ref.empty(), native.empty());
    std::size_t index = 0;
    for (const auto& [key, value] : native) {
        const auto [ref_key, ref_value] = ref[index];
        check_same(ref_key, key);
        check_same(ref_value, value);
        check_same(ref.keys()[index], key);
        check_same(ref.values()[index], value);
        const typename proto_packet::MapRef<K, V>::Key& lookup = key;
        CHECK(ref.contains(lookup));
        CHECK(ref.find(lookup) == ref.begin() + static_cast<std::ptrdiff_t>(index));
        const auto found = ref.get(lookup);
        CHECK(found.has_value());
        check_same(*found, value);
        ++index;
    }
    CHECK_EQ(static_cast<std::size_t>(std::ranges::distance(ref)), ref.size());
}

/// Checks that the unknown fields of a message are the same as the `native` ones.
inline void check_unknown_fields(const proto_packet::UnknownFieldsRef& ref,
                                 const proto_packet::UnknownFields& native) {
    CHECK_EQ(ref.size(), native.size());
    CHECK_EQ(ref.empty(), native.empty());
    auto it = ref.begin();
    for (const proto_packet::UnknownField& field : native) {
        CHECK(it != ref.end());
        CHECK_EQ((*it).tag, field.tag);
        CHECK_EQ(copy((*it).value), field.value);
        const std::optional<proto_packet::Bytes> found = ref.find(field.tag);
        CHECK(found.has_value());
        CHECK_EQ(copy(*found), field.value);
        ++it;
    }
    CHECK(it == ref.end());
}

/// Checks that each getter of the `ref` of a struct or a message gets the field of the `native`.
template <typename N>
void check_fields(const RefOf<N>& ref, const N& native) {
    std::apply(
        [&](const auto&... fields) {
            (check_same(fields.get(ref), native.*(fields.member)), ...);
        },
        Fields<N>::fields());
    if constexpr (IsMessage<N>) {
        check_unknown_fields(ref.unknown_fields(), native.unknown_fields);
    }
}

/// Checks the getter of a case of a variant with a value, against the `native` variant.
template <typename Case, typename G, typename S, typename R, typename N>
void check_case(const ValueCase<Case, G, S>& value_case, const R& ref, const N& native) {
    const auto value = value_case.get(ref);
    const Case* const held = std::get_if<Case>(&native.value);
    CHECK_EQ(value.has_value(), held != nullptr);
    if (value && held != nullptr) {
        check_same(*value, held->value);
    }
}

/// Checks the getter of a case of a variant without a value, against the `native` variant.
template <typename Case, typename G, typename S, typename R, typename N>
void check_case(const EmptyCase<Case, G, S>& empty_case, const R& ref, const N& native) {
    CHECK_EQ(empty_case.get(ref), std::holds_alternative<Case>(native.value));
}

/// Checks that each getter of the `ref` of a variant gets the case of the `native` variant.
template <typename N>
void check_cases(const RefOf<N>& ref, const N& native) {
    std::apply([&](const auto&... cases) {
        (check_case(cases, ref, native), ...);
    },
               Fields<N>::cases());
    CHECK(std::ranges::equal(ref.value_bytes(), ref.bytes().subspan(2)));
    if (const auto* const unknown = std::get_if<proto_packet::UnknownCase>(&native.value)) {
        CHECK_EQ(ref.tag(), unknown->tag);
        CHECK_EQ(copy(ref.value_bytes()), unknown->value);
    }
}

/// Checks that a value got from a ref is the same as the `native` value, deeply.
///
/// # Note
/// - A nested ref decodes to the native value, and each of its getters is checked too.
/// - A view of a list, a set or a map has the same elements, which it finds by their keys.
template <typename R, typename N>
void check_same(const R& ref, const N& native) {
    if constexpr (is_box<N>) {
        check_same(ref, *native);
    } else if constexpr (is_optional<R>) {
        CHECK_EQ(ref.has_value(), native.has_value());
        if (ref && native) {
            check_same(*ref, *native);
        }
    } else if constexpr (HasForms<N>) {
        CHECK(ref.decode() == native);
        CHECK_EQ(copy(ref.bytes()), encoded(native));
        if constexpr (IsVariant<N>) {
            check_cases(ref, native);
        } else {
            check_fields(ref, native);
        }
    } else if constexpr (is_list_ref<R>) {
        check_list(ref, native);
    } else if constexpr (is_set_ref<R>) {
        check_set(ref, native);
    } else if constexpr (is_map_ref<R>) {
        check_map(ref, native);
    } else if constexpr (std::is_same_v<R, std::string_view>) {
        CHECK_EQ(ref, std::string_view(native));
    } else if constexpr (std::is_same_v<R, proto_packet::Bytes> || is_span<R>) {
        CHECK(std::ranges::equal(ref, native));
    } else {
        CHECK(proto_packet::equal<R>(ref, native));
    }
}

/// Checks that a visit of the native struct or message `value` gets each field, in their order.
///
/// # Note
/// - Each field is the member itself, with the name it has in the JSON of the value.
/// - A field of a struct has a tag number of 0. (see [check_tags] for a message)
template <typename T>
void check_visit(const T& value) {
    const std::vector<const void*> members = std::apply(
        [&](const auto&... fields) {
            return std::vector<const void*>{&(value.*(fields.member))...};
        },
        Fields<T>::fields());
    std::vector<const void*> visited;
    std::vector<std::string> names;
    proto_packet::for_each_field(value, [&](const proto_packet::FieldInfo& info,
                                            const auto& field) {
        visited.push_back(&field);
        CHECK_EQ(info.tag == 0, !IsMessage<T>);
        if constexpr (is_optional<std::remove_cvref_t<decltype(field)>>) {
            if (!field) {
                return;
            }
        }
        names.emplace_back(info.name);
    });
    CHECK(visited == members);

    if constexpr (IsMessage<T>) {
        for (const proto_packet::UnknownField& field : value.unknown_fields) {
            names.push_back(std::to_string(field.tag));
        }
    }
    std::vector<std::string> keys;
    const proto_packet::Result<std::string> json = proto_packet::to_json(value);
    CHECK_OK(json);
    proto_packet::JsonReader in(*json);
    CHECK_EQ(proto_packet::codec::read_object(in,
                                              [&](std::string_view key) {
                                                  keys.emplace_back(key);
                                                  return in.skip();
                                              }),
             proto_packet::Error::None);
    CHECK(names == keys);
}

/// Checks that each field of the `bytes` of a message `T` is found and removed by its tag number.
///
/// # Note
/// - The tag numbers are those of the bytes, those the type knows and some others.
/// - The bytes without a field are the encoding of the other fields.
template <typename T>
void check_tags(const std::vector<std::uint8_t>& bytes) {
    const proto_packet::MessageRef message(proto_packet::detail::trusted, bytes);
    const std::vector<proto_packet::FieldRef> fields(message.begin(), message.end());
    CHECK_EQ(test::message(fields), bytes);

    const T value = decoded<T>(bytes);
    const RefOf<T> ref(proto_packet::detail::trusted, bytes);
    const std::set<std::uint16_t> known(CodecOf<T>::tags.begin(), CodecOf<T>::tags.end());
    std::set<std::uint16_t> tags = {0, 4, 63, 66, 0xFFFF};
    tags.insert(known.begin(), known.end());
    for (const proto_packet::FieldRef& field : fields) {
        tags.insert(field.tag);
    }
    for (const std::uint16_t tag : tags) {
        std::vector<proto_packet::FieldRef> others;
        std::optional<proto_packet::Bytes> found;
        for (const proto_packet::FieldRef& field : fields) {
            if (field.tag == tag) {
                found = field.value;
            } else {
                others.push_back(field);
            }
        }
        const std::vector<std::uint8_t> expected = test::message(others);

        T native = value;
        CHECK_EQ(proto_packet::erase_field(native, tag), found.has_value());
        CHECK_EQ(encoded(native), expected);
        BufOf<T> buf = ref.to_buf();
        CHECK_EQ(buf.erase_field(tag), found.has_value());
        CHECK_EQ(copy(buf.bytes()), expected);

        const bool is_unknown = found && !known.contains(tag);
        const proto_packet::UnknownField* const field = value.unknown_fields.find(tag);
        CHECK_EQ(field != nullptr, is_unknown);
        CHECK_EQ(ref.unknown_fields().find(tag).has_value(), is_unknown);
        if (field != nullptr && found) {
            CHECK_EQ(field->value, copy(*found));
        }
    }

    std::vector<proto_packet::FieldRef> others;
    for (const proto_packet::FieldRef& field : fields) {
        if (known.contains(field.tag)) {
            others.push_back(field);
        }
    }
    const std::vector<std::uint8_t> expected = test::message(others);
    T native = value;
    native.unknown_fields.clear();
    CHECK_EQ(encoded(native), expected);
    BufOf<T> buf = ref.to_buf();
    buf.clear_unknown_fields();
    CHECK_EQ(copy(buf.bytes()), expected);
}

/// Checks that a ref, a buf and a mut of the changed `bytes` of a `T` are made iff they decode.
template <typename T>
void check_forms_accept(const std::vector<std::uint8_t>& bytes, bool decodes) {
    if constexpr (HasForms<T>) {
        CHECK_EQ(RefOf<T>::from_bytes(bytes).has_value(), decodes);
        CHECK_EQ(BufOf<T>::from_bytes(bytes).has_value(), decodes);
        if constexpr (HasMut<T>) {
            std::vector<std::uint8_t> target = bytes;
            CHECK_EQ(MutOf<T>::from_bytes(target).has_value(), decodes);
        }
    }
}

/// Checks every form of a `T` made of its encoded `bytes`, of the native value and of each other.
///
/// # Note
/// - The ref's getters get the native fields, and every form encodes to the bytes.
/// - The builder of the native value's fields encodes to the bytes, if it has no unknown fields.
/// - Each field of a struct or a message is visited, and each field of a message is removed.
template <typename T>
void check_forms(const std::vector<std::uint8_t>& bytes) {
    if constexpr (HasForms<T>) {
        const T value = decoded<T>(bytes);
        check_encodes<T>(value, bytes);

        const proto_packet::Result<RefOf<T>> ref = RefOf<T>::from_bytes(bytes);
        CHECK_OK(ref);
        CHECK_EQ(copy(ref->bytes()), bytes);
        CHECK(ref->decode() == value);
        check_same(*ref, value);
        check_encodes<T>(*ref, bytes);
        CHECK_EQ(copy(ref->to_buf().bytes()), bytes);

        const proto_packet::Result<BufOf<T>> buf = BufOf<T>::from_bytes(bytes);
        CHECK_OK(buf);
        CHECK_EQ(copy(buf->bytes()), bytes);
        CHECK(buf->decode() == value);
        CHECK_EQ(copy(buf->as_ref().bytes()), bytes);
        check_encodes<T>(*buf, bytes);
        for (const proto_packet::Result<BufOf<T>>& from :
             {BufOf<T>::from(value), BufOf<T>::from(*ref), BufOf<T>::from(*buf)}) {
            CHECK_OK(from);
            CHECK_EQ(copy(from->bytes()), bytes);
            CHECK(from->decode() == value);
        }
        CHECK_EQ(BufOf<T>(*buf).into_bytes(), bytes);

        if constexpr (HasMut<T>) {
            std::vector<std::uint8_t> target = bytes;
            const proto_packet::Result<MutOf<T>> mut = MutOf<T>::from_bytes(target);
            CHECK_OK(mut);
            CHECK_EQ(copy(mut->bytes()), bytes);
            CHECK(mut->decode() == value);
            CHECK_EQ(copy(mut->as_ref().bytes()), bytes);
        }

        if constexpr (!IsVariant<T>) {
            check_visit(value);
        }
        if constexpr (IsMessage<T>) {
            check_tags<T>(bytes);
        }

        if constexpr (HasBuilder<T>) {
            Arena arena;
            const BuilderOf<T> builder = build_of(value, arena);
            const proto_packet::Result<std::vector<std::uint8_t>> built =
                proto_packet::build::encode<T>(builder);
            if (!arena.is_lossy()) {
                check_encodes<T>(builder, bytes);
            } else if (built) {
                CHECK(RefOf<T>::from_bytes(*built).has_value());
            }
        }
    }
}

/// The type of a value in a box, or the type `V` itself if it isn't a box.
template <typename V>
struct Unboxed {
    using type = V;
};

template <typename V>
struct Unboxed<proto_packet::Box<V>> {
    using type = V;
};

/// The type of the source a setter is given for a native field of the type `V`.
///
/// # Note
/// - A field that `is_optional_field` can be cleared, and is set to the value it holds.
template <typename V, bool is_optional_field>
struct SetSource {
    using type = Unboxed<V>::type;
};

template <typename V>
struct SetSource<V, true> {
    using type = Unboxed<typename V::value_type>::type;
};

/// Sets the `field` of the `form` to the `value` of the field in a native value.
///
/// # Note
/// - An absent optional value clears the field.
/// - A boxed value is set as the value in the box.
template <typename F, typename Form, typename V>
void set_field(const F& field, Form& form, const V& value) {
    if constexpr (std::is_invocable_v<decltype(field.clear), Form&>) {
        if (value) {
            if constexpr (is_box<std::remove_cvref_t<decltype(*value)>>) {
                CHECK_EQ(field.set(form, **value), proto_packet::Error::None);
            } else {
                CHECK_EQ(field.set(form, *value), proto_packet::Error::None);
            }
        } else {
            field.clear(form);
        }
    } else if constexpr (is_box<V>) {
        CHECK_EQ(field.set(form, *value), proto_packet::Error::None);
    } else {
        CHECK_EQ(field.set(form, value), proto_packet::Error::None);
    }
}

/// Checks the setter of the `field` of a buf of the `first` value, with the `second` value's field.
///
/// # Note
/// - The bytes are those of the `first` value with the field changed.
/// - A mut is checked too, if it has the setter.
template <typename T, typename F>
void check_setter(const T& first, const T& second, const F& field) {
    const auto& value = second.*(field.member);
    T expected = first;
    expected.*(field.member) = value;
    const std::vector<std::uint8_t> bytes = encoded(expected);

    proto_packet::Result<BufOf<T>> buf = BufOf<T>::from(first);
    CHECK_OK(buf);
    set_field(field, *buf, value);
    CHECK_EQ(copy(buf->bytes()), bytes);
    CHECK(buf->decode() == expected);

    if constexpr (HasMut<T>) {
        using Source = std::remove_cvref_t<decltype(value)>;
        using Set = SetSource<Source, std::is_invocable_v<decltype(field.clear), BufOf<T>&>>::type;
        if constexpr (std::is_invocable_v<decltype(field.set), MutOf<T>&, const Set&>) {
            std::vector<std::uint8_t> target = encoded(first);
            proto_packet::Result<MutOf<T>> mut = MutOf<T>::from_bytes(target);
            CHECK_OK(mut);
            set_field(field, *mut, value);
            CHECK_EQ(target, bytes);
        }
    }
}

/// Sets the buf of a variant to the case of the native `value`, if it is the case.
template <typename Case, typename G, typename S, typename B, typename N>
void set_case(const ValueCase<Case, G, S>& value_case, B& buf, const N& value) {
    if (const Case* const held = std::get_if<Case>(&value.value)) {
        if constexpr (is_box<std::remove_cvref_t<decltype(held->value)>>) {
            CHECK_EQ(value_case.set(buf, *held->value), proto_packet::Error::None);
        } else {
            CHECK_EQ(value_case.set(buf, held->value), proto_packet::Error::None);
        }
    }
}

/// Sets the buf of a variant to the case of the native `value`, if it is the case.
template <typename Case, typename G, typename S, typename B, typename N>
void set_case(const EmptyCase<Case, G, S>& empty_case, B& buf, const N& value) {
    if (std::holds_alternative<Case>(value.value)) {
        empty_case.set(buf);
    }
}

/// Checks the setters of a buf of a `T` made of the `first` bytes, with the values of the `second`.
///
/// # Note
/// - Each field of a struct or a message is set on its own, to the field of the second value.
/// - A variant is set to the case of the second value, which it then is.
template <typename T>
void check_setters(const std::vector<std::uint8_t>& first,
                   const std::vector<std::uint8_t>& second) {
    if constexpr (HasForms<T>) {
        const T first_value = decoded<T>(first);
        const T second_value = decoded<T>(second);
        if constexpr (IsVariant<T>) {
            if (std::holds_alternative<proto_packet::UnknownCase>(second_value.value)) {
                return;
            }
            proto_packet::Result<BufOf<T>> buf = BufOf<T>::from_bytes(first);
            CHECK_OK(buf);
            std::apply([&](const auto&... cases) {
                (set_case(cases, *buf, second_value), ...);
            },
                       Fields<T>::cases());
            CHECK_EQ(copy(buf->bytes()), second);
            CHECK(buf->decode() == second_value);
        } else {
            std::apply(
                [&](const auto&... fields) {
                    (check_setter(first_value, second_value, fields), ...);
                },
                Fields<T>::fields());
        }
    }
}

} // namespace test

PROTO_PACKET_ALLOW_DEPRECATED_END
