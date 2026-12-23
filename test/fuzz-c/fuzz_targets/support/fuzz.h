/**
 * The entry point of each fuzz target, which libFuzzer or the driver calls.
 */

#ifndef FUZZ_H
#define FUZZ_H

#include "support.h"

#include <stdlib.h>

/**
 * Checks the `size` bytes at the `data` as an input of the target, and aborts when a check fails.
 */
int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size);

/** Aborts when a check of the input failed, and names the `type` it failed for. */
static inline void fuzz_stop_on_failure(const pp_type *type) {
    if (support_failures() > 0) {
        (void)fprintf(stderr, "  type: %s\n", type->name);
        abort();
    }
}

#endif
