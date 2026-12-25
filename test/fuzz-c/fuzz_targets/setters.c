/**
 * Checks the setters of each type of the test schema with any two encodings of it.
 *
 * The input is the length of the first encoding in two bytes, then both encodings.
 */

#include "fuzz.h"

int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) {
    if (size < 2) {
        return 0;
    }
    size_t both = size - 2;
    size_t len = (size_t)data[0] << 8 | data[1];
    len = len < both ? len : both;
    pp_bytes first = {data + 2, len};
    pp_bytes second = {data + 2 + len, both - len};
    for (size_t i = 0; i < test_packet_type_count; i++) {
        const pp_type *type = test_packet_types[i];
        if (pp_validate(type, first.data, first.len) == PP_OK &&
            pp_validate(type, second.data, second.len) == PP_OK) {
            support_check_setters(type, first, second);
            fuzz_stop_on_failure(type);
        }
    }
    return 0;
}
