/**
 * Runs a target over each input file of its arguments, for a build without libFuzzer.
 *
 * The arguments that start with `-` are the options of libFuzzer, which are skipped.
 */

#include "fuzz.h"

/**
 * Reads the file at the `path` to new memory, and sets its `len`, or gets `NULL`.
 *
 * The memory is of the exact size of the file, so a read past it is caught.
 */
static uint8_t *driver_read(const char *path, size_t *len) {
    FILE *file = fopen(path, "rb");
    if (file == NULL) {
        return NULL;
    }
    uint8_t *data = NULL;
    long size = fseek(file, 0, SEEK_END) == 0 ? ftell(file) : -1;
    if (size >= 0 && fseek(file, 0, SEEK_SET) == 0) {
        *len = (size_t)size;
        data = support_alloc(*len == 0 ? 1 : *len);
        if (fread(data, 1, *len, file) != *len) {
            free(data);
            data = NULL;
        }
    }
    (void)fclose(file);
    return data;
}

int main(int argc, char **argv) {
    for (int i = 1; i < argc; i++) {
        if (argv[i][0] == '-') {
            continue;
        }
        size_t len = 0;
        uint8_t *data = driver_read(argv[i], &len);
        if (data == NULL) {
            (void)fprintf(stderr, "can't read: %s\n", argv[i]);
            return 1;
        }
        (void)LLVMFuzzerTestOneInput(data, len);
        free(data);
    }
    return 0;
}
