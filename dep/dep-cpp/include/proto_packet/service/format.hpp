#pragma once

#include <cstddef>
#include <cstdint>
#include <initializer_list>
#include <optional>
#include <string_view>

#include <proto_packet/detail/bytes.hpp>

namespace proto_packet {

/// The format of the request and the response of a call.
enum class Format : std::uint8_t {
    /// The binary encoding, which is the default.
    Binary,

    /// JSON, as the types write and read it.
    Json,
};

/// Gets the name of the `format`. (ex: `json`)
constexpr std::string_view name(Format format) noexcept {
    switch (format) {
        case Format::Binary:
            return "binary";
        case Format::Json:
            return "json";
    }
    return {};
}

/// Gets the media type of the `format`. (ex: `application/json`)
constexpr std::string_view media_type(Format format) noexcept {
    switch (format) {
        case Format::Binary:
            return "application/octet-stream";
        case Format::Json:
            return "application/json";
    }
    return {};
}

} // namespace proto_packet

namespace proto_packet::detail {

/// Checks if the char `c` is ASCII white space.
constexpr bool is_ascii_space(char c) noexcept {
    return c == ' ' || (c >= '\t' && c <= '\r');
}

/// Gets the `text` without the ASCII white space at its start and its end.
constexpr std::string_view trim_ascii(std::string_view text) noexcept {
    while (!text.empty() && is_ascii_space(text.front())) {
        text.remove_prefix(1);
    }
    while (!text.empty() && is_ascii_space(text.back())) {
        text.remove_suffix(1);
    }
    return text;
}

/// Gets the char `c`, in lowercase if it is an ASCII letter.
constexpr char to_ascii_lower(char c) noexcept {
    return c >= 'A' && c <= 'Z' ? static_cast<char>(c - 'A' + 'a') : c;
}

/// Checks if the `a` and `b` texts are equal, when the case of the ASCII letters is ignored.
constexpr bool equal_ignoring_ascii_case(std::string_view a, std::string_view b) noexcept {
    if (a.size() != b.size()) {
        return false;
    }
    for (std::size_t i = 0; i < a.size(); ++i) {
        if (to_ascii_lower(a[i]) != to_ascii_lower(b[i])) {
            return false;
        }
    }
    return true;
}

} // namespace proto_packet::detail

namespace proto_packet {

/// Gets the format with the `name`. (ex: `json`)
constexpr std::optional<Format> format_from_name(std::string_view name) noexcept {
    for (const Format format : {Format::Binary, Format::Json}) {
        if (proto_packet::name(format) == name) {
            return format;
        }
    }
    return std::nullopt;
}

/// Gets the format with the `media_type`. (ex: `application/json; charset=utf-8`)
///
/// # Note
/// - The parameters of the media type are ignored, and so is its case.
/// - The white space around the media type is ASCII white space.
constexpr std::optional<Format> format_from_media_type(std::string_view media_type) noexcept {
    const std::string_view essence =
        detail::trim_ascii(detail::slice(media_type, 0, media_type.find(';')));
    for (const Format format : {Format::Binary, Format::Json}) {
        if (detail::equal_ignoring_ascii_case(proto_packet::media_type(format), essence)) {
            return format;
        }
    }
    return std::nullopt;
}

} // namespace proto_packet
