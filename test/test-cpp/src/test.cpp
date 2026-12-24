#include "test.hpp"

#include <cstddef>
#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

namespace test {

void fail(const char* file, int line, const std::string& message) {
    throw Failure{std::string(file) + ":" + std::to_string(line) + ": " + message};
}

std::vector<std::uint8_t> bytes(std::string_view hex) {
    std::vector<std::uint8_t> result;
    for (std::size_t i = 0; i + 1 < hex.size(); i += 2) {
        result.push_back(
            static_cast<std::uint8_t>(std::stoul(std::string(hex.substr(i, 2)), nullptr, 16)));
    }
    return result;
}

std::vector<std::uint8_t> message(const std::vector<proto_packet::FieldRef>& fields) {
    std::vector<std::uint8_t> result;
    if (fields.empty()) {
        return result;
    }
    const auto put = [&](std::uint64_t value, int size) {
        for (int i = 0; i < size; ++i) {
            result.push_back(static_cast<std::uint8_t>(value >> (8 * i)));
        }
    };
    std::uint64_t high = 0;
    std::uint64_t bits = 0;
    for (const proto_packet::FieldRef& field : fields) {
        if (field.tag > 64) {
            ++high;
        } else {
            bits |= std::uint64_t{1} << (field.tag - 1);
        }
    }
    put(high, 2);
    put(bits, 8);
    for (const proto_packet::FieldRef& field : fields) {
        if (field.tag > 64) {
            put(field.tag, 2);
        }
    }
    std::uint64_t end = 4 * (fields.size() - 1);
    for (std::size_t i = 0; i + 1 < fields.size(); ++i) {
        end += fields[i].value.size();
        put(end, 4);
    }
    for (const proto_packet::FieldRef& field : fields) {
        result.insert(result.end(), field.value.begin(), field.value.end());
    }
    return result;
}

} // namespace test
