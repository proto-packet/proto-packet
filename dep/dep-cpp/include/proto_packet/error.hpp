#pragma once

#include <cstdint>
#include <string>
#include <string_view>
#include <system_error>
#include <type_traits>

namespace proto_packet {

/// The reason an encoding, a decoding or a JSON text failed.
enum class Error : std::uint8_t {
    /// No error, which a step that worked gives.
    None,

    /// The bytes end before the value does.
    TooShort,

    /// The bytes go on after the value ends.
    TooLong,

    /// A value is past a limit of the format. (ex: a list of more than `u32::MAX` bytes)
    TooLarge,

    /// A bit that isn't used isn't 0, or a bitset has no end bit.
    InvalidBitPadding,

    /// An end of an end list is out of order or out of the bytes.
    InvalidEnd,

    /// A string isn't well-formed UTF-8.
    InvalidUtf8,

    /// A char isn't a Unicode scalar value.
    InvalidChar,

    /// A NaN isn't the one NaN, or a float is -0.0.
    InvalidFloat,

    /// A decimal has more digits than its precision.
    InvalidFixed,

    /// A `bigint` has more bytes than the fewest.
    InvalidBigInt,

    /// A date is out of the range of a `date`.
    InvalidDate,

    /// A time of day isn't less than a day.
    InvalidTimeOfDay,

    /// A presence byte isn't 0 or 1, or an absent value isn't zeros.
    InvalidOptional,

    /// A bool byte isn't 0 or 1.
    InvalidBool,

    /// A list has a count of 0, or a length that isn't a multiple of its element's size.
    InvalidList,

    /// A map's keys end is out of its bytes, or its keys aren't strictly increasing.
    InvalidMap,

    /// The elements of a set aren't strictly increasing.
    InvalidSet,

    /// A message's header is invalid, or a field it doesn't know has a tag it knows.
    InvalidMessage,

    /// An enum has the tag number 0.
    InvalidEnum,

    /// A variant has the tag number 0, or a case it doesn't know has a tag it knows.
    InvalidVariant,

    /// A value nests more than 64 levels.
    NestedTooDeep,

    /// A JSON text isn't JSON, or a JSON value isn't of the type.
    InvalidJson,

    /// A text isn't in its one form. (ex: a date, a uuid or base-64)
    InvalidText,

    /// A JSON object of a struct is missing a field that isn't optional.
    MissingField,

    /// A JSON object has a field twice.
    RepeatedField,

    /// A JSON map has a key twice, or a JSON set has an element twice.
    RepeatedKey,

    /// A JSON enum or variant has a case it doesn't know, or a JSON variant hasn't one case.
    UnknownCase,

    /// An index is past the last element of a list or an array, or the array is absent.
    IndexOutOfRange,
};

/// Gets the message of the `error`. (ex: `invalid bit padding`)
constexpr std::string_view message(Error error) noexcept {
    switch (error) {
        case Error::None:
            return "no error";
        case Error::TooShort:
            return "too short";
        case Error::TooLong:
            return "too long";
        case Error::TooLarge:
            return "too large";
        case Error::InvalidBitPadding:
            return "invalid bit padding";
        case Error::InvalidEnd:
            return "invalid end";
        case Error::InvalidUtf8:
            return "invalid UTF-8";
        case Error::InvalidChar:
            return "invalid char";
        case Error::InvalidFloat:
            return "invalid float";
        case Error::InvalidFixed:
            return "invalid fixed";
        case Error::InvalidBigInt:
            return "invalid bigint";
        case Error::InvalidDate:
            return "invalid date";
        case Error::InvalidTimeOfDay:
            return "invalid time of day";
        case Error::InvalidOptional:
            return "invalid optional value";
        case Error::InvalidBool:
            return "invalid bool";
        case Error::InvalidList:
            return "invalid list";
        case Error::InvalidMap:
            return "invalid map";
        case Error::InvalidSet:
            return "invalid set";
        case Error::InvalidMessage:
            return "invalid message";
        case Error::InvalidEnum:
            return "invalid enum";
        case Error::InvalidVariant:
            return "invalid variant";
        case Error::NestedTooDeep:
            return "too many nested levels";
        case Error::InvalidJson:
            return "invalid JSON";
        case Error::InvalidText:
            return "invalid text";
        case Error::MissingField:
            return "a missing field";
        case Error::RepeatedField:
            return "a repeated field";
        case Error::RepeatedKey:
            return "a repeated key";
        case Error::UnknownCase:
            return "an unknown case";
        case Error::IndexOutOfRange:
            return "the index is past the last element";
    }
    return "unknown error";
}

/// The error category of [Error], so an error is a `std::error_code`.
class ErrorCategory final : public std::error_category {
public:
    const char* name() const noexcept override {
        return "proto_packet";
    }

    std::string message(int code) const override {
        return std::string(proto_packet::message(static_cast<Error>(code)));
    }
};

/// Gets the error category of [Error].
inline const std::error_category& error_category() noexcept {
    static const ErrorCategory category;
    return category;
}

/// Creates the error code of the `error`.
inline std::error_code make_error_code(Error error) noexcept {
    return {static_cast<int>(error), error_category()};
}

} // namespace proto_packet

template <>
struct std::is_error_code_enum<proto_packet::Error> : std::true_type {};
