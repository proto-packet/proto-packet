#include "tests.h"

#include <stddef.h>
#include <stdlib.h>

/** The most bytes of a line of the vectors. */
#define FORMS_MAX_LINE 65536

/** The most bytes of a view, which is much more than the views of the test schema need. */
#define FORMS_VIEW_SIZE 256

/** The most test vectors. */
#define FORMS_MAX_VECTORS 1024

/** The bytes of a view, aligned for any C value. */
typedef union forms_view {
    max_align_t align;
    uint8_t bytes[FORMS_VIEW_SIZE];
} forms_view;

/** The C layout of a list, a set or a map. */
typedef struct forms_list {
    const uint8_t *data;
    size_t len;
} forms_list;

/** The C layout of a buf. */
typedef struct forms_buf {
    uint8_t *data;
    size_t len;
    size_t capacity;
} forms_buf;

/** The C layout of a mut. */
typedef struct forms_mut {
    uint8_t *data;
    size_t len;
} forms_mut;

/** A test vector: the bytes of a value of a type, and the value they decode to. */
typedef struct forms_vector {
    const pp_type *type;
    uint8_t *bytes;
    size_t len;
    void *value;
} forms_vector;

/* Values */

/** Gets the pointer at the `at`. */
static const void *forms_pointer(const void *at) {
    const void *pointer;
    memcpy((void *)&pointer, at, sizeof pointer);
    return pointer;
}

/** Gets the `bool` at the `at`. */
static bool forms_bool(const void *at) {
    bool value;
    memcpy(&value, at, sizeof value);
    return value;
}

/** Gets the address of the byte `offset` of the `value`. */
static const uint8_t *forms_at(const void *value, size_t offset) {
    return value == NULL ? NULL : (const uint8_t *)value + offset;
}

/**
 * Gets the value a setter of a field of the `type` at the `member` takes, or `NULL` when absent.
 *
 * - A box is set by the value in it.
 * - An optional field is set by its value, and is cleared by `NULL`.
 */
static const void *forms_set_value(const pp_type *type, const void *member) {
    switch (type->kind) {
        case PP_KIND_BOX:
        case PP_KIND_OPTION_BOX:
            return forms_pointer(member);
        case PP_KIND_OPTION: {
            const pp_option_info *info = type->info;
            return forms_bool(member) ? forms_at(member, info->value_offset) : NULL;
        }
        default:
            return member;
    }
}

/** Checks that the `value` of the `type` encodes to the `len` `bytes`. */
static void forms_check_encodes(
    const pp_type *type,
    const void *value,
    const uint8_t *bytes,
    size_t len
) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes encoded = {NULL, 0};
    if (CHECK_OK(pp_encode_arena(type, value, &arena, &encoded))) {
        if (!CHECK(encoded.len == len && (len == 0 || memcmp(encoded.data, bytes, len) == 0))) {
            (void)fprintf(stderr, "  %s\n", type->name);
        }
    }
    pp_arena_free(&arena);
}

/** Checks that the `len` `bytes` of the `type` decode to a value that is the same as the `value`. */
static void forms_check_decodes(
    const pp_type *type,
    const uint8_t *bytes,
    size_t len,
    const void *value
) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *decoded = support_alloc(type->size);
    if (CHECK_OK(pp_decode(type, bytes, len, &arena, decoded))) {
        int order = 1;
        CHECK_OK(pp_compare(type, decoded, value, &order));
        CHECK(order == 0);
    }
    free(decoded);
    pp_arena_free(&arena);
}

/* Views */

static void forms_check_ref(const pp_type *type, pp_bytes ref, const void *value);

/** Checks that the `view` of a value of the `type` is the view of the C `value`. */
static void forms_check_view(const pp_type *type, const uint8_t *view, const void *value) {
    switch (type->kind) {
        case PP_KIND_STRUCT:
        case PP_KIND_MESSAGE:
        case PP_KIND_VARIANT:
        case PP_KIND_ARRAY:
        case PP_KIND_LIST:
        case PP_KIND_SET:
        case PP_KIND_MAP: {
            pp_bytes ref;
            memcpy(&ref, view, sizeof ref);
            forms_check_ref(type, ref, value);
            return;
        }
        case PP_KIND_OPTION:
        case PP_KIND_OPTION_BOX: {
            const pp_option_info *info = type->info;
            const void *base = forms_set_value(type, value);
            if (CHECK(forms_bool(view) == (base != NULL)) && base != NULL) {
                forms_check_view(info->base, view + info->view_offset, base);
            }
            return;
        }
        case PP_KIND_BOX: {
            const pp_option_info *info = type->info;
            forms_check_view(info->base, view, forms_pointer(value));
            return;
        }
        default: {
            int order = 1;
            CHECK_OK(pp_compare(type, view, value, &order));
            CHECK(order == 0);
            return;
        }
    }
}

/** Checks that the `view` has only zeros. */
static void forms_check_zeros(const forms_view *view) {
    bool is_zeros = true;
    for (size_t i = 0; i < sizeof view->bytes; i++) {
        is_zeros = is_zeros && view->bytes[i] == 0;
    }
    CHECK(is_zeros);
}

/** Checks the views of the fields of the struct `ref` against the C `value`. */
static void forms_check_struct(const pp_type *type, pp_bytes ref, const void *value) {
    const pp_struct_info *info = type->info;
    forms_view view;
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        pp_ref_struct_field(type, ref.data, ref.len, i, &view, sizeof view);
        forms_check_view(field->type, view.bytes, forms_at(value, field->offset));
    }
    pp_ref_struct_field(type, ref.data, ref.len, info->count, &view, sizeof view);
    forms_check_zeros(&view);
}

/** Checks the views of the fields and the unknown fields of the message `ref`. */
static void forms_check_message(const pp_type *type, pp_bytes ref, const void *value) {
    const pp_message_info *info = type->info;
    forms_view view;
    size_t present = 0;
    for (size_t i = 0; i < info->count; i++) {
        const pp_message_field *field = &info->fields[i];
        pp_ref_message_field(type, ref.data, ref.len, field->tag, &view, sizeof view);
        const uint8_t *member = forms_at(value, field->offset);
        forms_check_view(field->type, view.bytes, member);
        present += forms_set_value(field->type, member) != NULL ? 1 : 0;
    }
    pp_unknown_fields unknown;
    memcpy(&unknown, forms_at(value, info->unknown_offset), sizeof unknown);
    pp_arena arena;
    pp_arena_init(&arena);
    pp_unknown_fields fields = {NULL, 0};
    if (CHECK_OK(pp_ref_unknown_fields(type, ref.data, ref.len, &arena, &fields))) {
        CHECK(fields.len == unknown.len);
        for (size_t i = 0; i < fields.len && i < unknown.len; i++) {
            pp_unknown_field a = fields.data[i];
            pp_unknown_field b = unknown.data[i];
            CHECK(a.tag == b.tag && a.value.len == b.value.len);
            CHECK(a.value.len == 0 || memcmp(a.value.data, b.value.data, a.value.len) == 0);
        }
    }
    pp_arena_free(&arena);
    size_t count = pp_ref_message_len(ref.data, ref.len);
    CHECK(count == present + unknown.len);
    uint16_t previous = 0;
    for (size_t i = 0; i < count; i++) {
        pp_unknown_field field = pp_ref_message_field_at(ref.data, ref.len, i);
        pp_bytes found = {NULL, 0};
        CHECK(field.tag > previous);
        CHECK(pp_ref_message_find(ref.data, ref.len, field.tag, &found));
        CHECK(found.data == field.value.data && found.len == field.value.len);
        previous = field.tag;
    }
    CHECK(pp_ref_message_field_at(ref.data, ref.len, count).tag == 0);
}

/** Checks the tag, the case getters and the unknown case of the variant `ref`. */
static void forms_check_variant(const pp_type *type, pp_bytes ref, const void *value) {
    const pp_variant_info *info = type->info;
    uint16_t tag;
    memcpy(&tag, value, sizeof tag);
    CHECK(pp_ref_variant_tag(ref.data, ref.len) == tag);
    const uint8_t *case_value = forms_at(value, info->value_offset);
    bool is_known = false;
    forms_view view;
    for (size_t i = 0; i < info->count; i++) {
        const pp_variant_case *variant_case = &info->cases[i];
        bool is_case =
            pp_ref_variant_case(type, ref.data, ref.len, variant_case->tag, &view, sizeof view);
        CHECK(is_case == (variant_case->tag == tag));
        if (is_case && variant_case->type != NULL) {
            forms_check_view(variant_case->type, view.bytes, case_value);
        } else {
            forms_check_zeros(&view);
        }
        is_known = is_known || is_case;
    }
    pp_bytes unknown = {NULL, 0};
    CHECK(pp_ref_variant_unknown(type, ref.data, ref.len, &unknown) == !is_known);
    if (!is_known) {
        pp_bytes bytes;
        memcpy(&bytes, case_value, sizeof bytes);
        CHECK(unknown.len == bytes.len);
        CHECK(bytes.len == 0 || memcmp(unknown.data, bytes.data, bytes.len) == 0);
    }
}

/** Checks the views of the elements of the array, list or set `ref`, and finds each in a set. */
static void forms_check_elements(const pp_type *type, pp_bytes ref, const void *value) {
    const pp_type *element;
    forms_list list;
    if (type->kind == PP_KIND_ARRAY) {
        const pp_array_info *info = type->info;
        element = info->element;
        list.data = value;
        list.len = info->len;
    } else {
        const pp_list_info *info = type->info;
        element = info->element;
        memcpy(&list, value, sizeof list);
    }
    CHECK(pp_ref_len(type, ref.data, ref.len) == list.len);
    forms_view view;
    for (size_t i = 0; i < list.len; i++) {
        const uint8_t *native = list.data + i * element->size;
        pp_ref_element(type, ref.data, ref.len, i, &view, sizeof view);
        forms_check_view(element, view.bytes, native);
        size_t index = list.len;
        CHECK(pp_ref_find(type, ref.data, ref.len, native, &index) == (type->kind == PP_KIND_SET));
        CHECK(type->kind != PP_KIND_SET || index == i);
    }
    pp_ref_element(type, ref.data, ref.len, list.len, &view, sizeof view);
    forms_check_zeros(&view);
}

/** Checks the views of the keys and the values of the map `ref`, and finds each key. */
static void forms_check_map(const pp_type *type, pp_bytes ref, const void *value) {
    const pp_map_info *info = type->info;
    forms_list map;
    memcpy(&map, value, sizeof map);
    CHECK(pp_ref_len(type, ref.data, ref.len) == map.len);
    forms_view view;
    for (size_t i = 0; i < map.len; i++) {
        const uint8_t *entry = map.data + i * info->entry_size;
        pp_ref_key(type, ref.data, ref.len, i, &view, sizeof view);
        forms_check_view(info->key, view.bytes, entry);
        pp_ref_value(type, ref.data, ref.len, i, &view, sizeof view);
        forms_check_view(info->value, view.bytes, entry + info->value_offset);
        size_t index = map.len;
        CHECK(pp_ref_find(type, ref.data, ref.len, entry, &index));
        CHECK(index == i);
    }
    pp_ref_key(type, ref.data, ref.len, map.len, &view, sizeof view);
    forms_check_zeros(&view);
}

/** Checks that the `ref` is valid, decodes to the C `value`, and has the views of its parts. */
static void forms_check_ref(const pp_type *type, pp_bytes ref, const void *value) {
    if (!CHECK_OK(pp_validate(type, ref.data, ref.len))) {
        return;
    }
    forms_check_decodes(type, ref.data, ref.len, value);
    switch (type->kind) {
        case PP_KIND_STRUCT:
            forms_check_struct(type, ref, value);
            return;
        case PP_KIND_MESSAGE:
            forms_check_message(type, ref, value);
            return;
        case PP_KIND_VARIANT:
            forms_check_variant(type, ref, value);
            return;
        case PP_KIND_MAP:
            forms_check_map(type, ref, value);
            return;
        default:
            forms_check_elements(type, ref, value);
            return;
    }
}

/* Fields */

/** Checks that the `buf` of a message is the `expected` bytes, still at the `data`. */
static void forms_check_removed(const forms_buf *buf, const uint8_t *data, pp_bytes expected) {
    CHECK(buf->data == data && buf->len == expected.len);
    CHECK(expected.len == 0 || memcmp(buf->data, expected.data, expected.len) == 0);
}

void support_check_remove(
    const pp_type *type,
    pp_bytes bytes,
    uint16_t tag,
    bool is_present,
    pp_bytes expected
) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    forms_buf buf = {NULL, 0, 0};
    if (CHECK_OK(pp_decode(type, bytes.data, bytes.len, &arena, value)) &&
        CHECK_OK(pp_buf_new(type, bytes.data, bytes.len, &buf))) {
        const uint8_t *data = buf.data;
        CHECK(pp_remove_field(type, value, tag) == is_present);
        CHECK(pp_buf_remove_message_field(type, &buf, tag) == is_present);
        support_check_bytes(type, value, expected.data, expected.len);
        forms_check_removed(&buf, data, expected);
        CHECK(pp_get_field(type, value, tag) == NULL);
        CHECK(pp_get_unknown_field(type, value, tag) == NULL);
        CHECK(!pp_remove_field(type, value, tag));
        CHECK(!pp_buf_remove_message_field(type, &buf, tag));
        support_check_bytes(type, value, expected.data, expected.len);
        forms_check_removed(&buf, data, expected);
    }
    pp_buf_free(&buf);
    free(value);
    pp_arena_free(&arena);
}

void support_check_remove_unknown(const pp_type *type, pp_bytes bytes, pp_bytes expected) {
    pp_arena arena;
    pp_arena_init(&arena);
    void *value = support_alloc(type->size);
    forms_buf buf = {NULL, 0, 0};
    if (CHECK_OK(pp_decode(type, bytes.data, bytes.len, &arena, value)) &&
        CHECK_OK(pp_buf_new(type, bytes.data, bytes.len, &buf))) {
        const uint8_t *data = buf.data;
        pp_remove_unknown_fields(type, value);
        pp_buf_remove_unknown_fields(type, &buf);
        support_check_bytes(type, value, expected.data, expected.len);
        forms_check_removed(&buf, data, expected);
    }
    pp_buf_free(&buf);
    free(value);
    pp_arena_free(&arena);
}

/**
 * Checks getting and removing each field of the message `ref` by its tag.
 *
 * - A known field is the value of its member in the C `value`.
 * - An unknown field is the one in the list of the `value`.
 */
static void forms_check_fields(const pp_type *type, pp_bytes ref, const void *value) {
    const pp_message_info *info = type->info;
    for (size_t i = 0; i < info->count; i++) {
        const pp_message_field *field = &info->fields[i];
        const void *member = forms_set_value(field->type, forms_at(value, field->offset));
        CHECK(pp_get_field(type, value, field->tag) == member);
        CHECK(pp_get_unknown_field(type, value, field->tag) == NULL);
    }
    pp_unknown_fields unknown;
    memcpy(&unknown, forms_at(value, info->unknown_offset), sizeof unknown);
    size_t count = pp_ref_message_len(ref.data, ref.len);
    pp_unknown_field *fields = support_alloc((count + 1) * sizeof *fields);
    pp_unknown_field *left = support_alloc((count + 1) * sizeof *left);
    size_t known_count = 0;
    for (size_t i = 0; i < count; i++) {
        fields[i] = pp_ref_message_field_at(ref.data, ref.len, i);
        size_t index = i - known_count;
        if (index < unknown.len && unknown.data[index].tag == fields[i].tag) {
            CHECK(pp_get_unknown_field(type, value, fields[i].tag) == &unknown.data[index]);
            CHECK(pp_get_field(type, value, fields[i].tag) == NULL);
        } else {
            left[known_count++] = fields[i];
        }
    }
    pp_arena arena;
    pp_arena_init(&arena);
    support_check_remove_unknown(type, ref, support_message(left, known_count, &arena));
    for (size_t i = 0; i < count; i++) {
        memcpy(left, fields, i * sizeof *left);
        memcpy(left + i, fields + i + 1, (count - i - 1) * sizeof *left);
        pp_bytes expected = support_message(left, count - 1, &arena);
        support_check_remove(type, ref, fields[i].tag, true, expected);
    }
    pp_arena_free(&arena);
    free(left);
    free(fields);
}

/* Forms */

void support_check_written(const uint8_t *data, size_t len, const uint8_t *bytes, size_t size) {
    static const uint8_t fills[] = {0x00, 0xFF, 0xAA};
    uint8_t *target = support_alloc(size + 3);
    for (size_t f = 0; f < sizeof fills; f++) {
        memset(target, fills[f], size + 3);
        size_t written = 0;
        if (CHECK_OK(pp_ref_encode(data, len, target, size + 3, &written))) {
            CHECK(written == size && (size == 0 || memcmp(target, bytes, size) == 0));
            CHECK(target[size] == fills[f] && target[size + 1] == fills[f]);
            CHECK(target[size + 2] == fills[f]);
        }
        if (size > 0) {
            memset(target, fills[f], size);
            CHECK_ERROR(pp_ref_encode(data, len, target, size - 1, &written), PP_ERROR_TOO_SHORT);
            bool is_untouched = true;
            for (size_t i = 0; i + 1 < size; i++) {
                is_untouched = is_untouched && target[i] == fills[f];
            }
            CHECK(is_untouched);
        }
    }
    free(target);
}

/** Checks that the `buf` has the `len` `bytes` of the C `value` of the `type`, and frees it. */
static void forms_check_buf(
    const pp_type *type,
    forms_buf *buf,
    const uint8_t *bytes,
    size_t len,
    const void *value
) {
    CHECK(buf->len == len && buf->capacity >= buf->len);
    CHECK(len == 0 || memcmp(buf->data, bytes, len) == 0);
    forms_check_decodes(type, buf->data, buf->len, value);
    support_check_written(buf->data, buf->len, bytes, len);
    pp_buf_free(buf);
    CHECK(buf->data == NULL && buf->len == 0 && buf->capacity == 0);
}

void support_check_forms(const pp_type *type, const uint8_t *bytes, size_t len, const void *value) {
    bool has_forms = type->kind == PP_KIND_STRUCT || type->kind == PP_KIND_MESSAGE ||
        type->kind == PP_KIND_VARIANT;
    if (!has_forms) {
        return;
    }
    pp_bytes ref = {NULL, 0};
    if (!CHECK_OK(pp_ref_new(type, bytes, len, &ref))) {
        return;
    }
    CHECK(ref.data == bytes && ref.len == len);
    forms_check_ref(type, ref, value);
    if (type->kind == PP_KIND_MESSAGE) {
        forms_check_fields(type, ref, value);
    }
    support_check_written(ref.data, ref.len, bytes, len);

    forms_buf buf = {NULL, 0, 0};
    if (CHECK_OK(pp_buf_new(type, bytes, len, &buf))) {
        forms_check_buf(type, &buf, bytes, len, value);
    }
    if (CHECK_OK(pp_buf_from_value(type, value, &buf))) {
        forms_check_buf(type, &buf, bytes, len, value);
    }
    if (CHECK_OK(pp_buf_copy(ref.data, ref.len, &buf))) {
        forms_check_buf(type, &buf, bytes, len, value);
    }

    uint8_t *copy = support_alloc(len + 1);
    memcpy(copy, bytes, len);
    forms_mut mut = {NULL, 0};
    if (type->kind == PP_KIND_STRUCT && CHECK_OK(pp_mut_new(type, copy, len, &mut))) {
        CHECK(mut.data == copy && mut.len == len);
    } else if (type->kind != PP_KIND_STRUCT) {
        CHECK_ERROR(pp_mut_new(type, copy, len, &mut), PP_ERROR_NULL);
    }
    free(copy);
}

/* Vectors */

/** The test vectors, decoded. */
typedef struct forms_vectors {
    forms_vector data[FORMS_MAX_VECTORS];
    size_t len;
    pp_arena arena;
} forms_vectors;

/** Reads and decodes the test vectors to the `vectors`. */
static void forms_read_vectors(forms_vectors *vectors) {
    vectors->len = 0;
    pp_arena_init(&vectors->arena);
    FILE *file = fopen(PACKET_VECTORS, "r");
    if (!CHECK(file != NULL)) {
        return;
    }
    static char line[FORMS_MAX_LINE];
    while (fgets(line, FORMS_MAX_LINE, file) != NULL && vectors->len < FORMS_MAX_VECTORS) {
        char *type_start = support_find_string(line, "type");
        char *hex_start = support_find_string(line, "hex");
        const char *type_name = support_unescape(type_start);
        const char *hex = support_unescape(hex_start);
        const pp_type *type = type_name == NULL ? NULL : support_type_named(type_name);
        if (!CHECK(type != NULL && hex != NULL)) {
            continue;
        }
        forms_vector *vector = &vectors->data[vectors->len];
        vector->type = type;
        vector->bytes = support_alloc(strlen(hex) / 2 + 1);
        vector->len = support_from_hex(hex, vector->bytes, strlen(hex) / 2);
        vector->value = support_alloc(type->size);
        if (CHECK_OK(pp_decode(type, vector->bytes, vector->len, &vectors->arena, vector->value))) {
            vectors->len++;
        } else {
            free(vector->value);
            free(vector->bytes);
        }
    }
    (void)fclose(file);
    CHECK(vectors->len > 0);
}

/** Frees the `vectors`. */
static void forms_free_vectors(forms_vectors *vectors) {
    for (size_t i = 0; i < vectors->len; i++) {
        free(vectors->data[i].value);
        free(vectors->data[i].bytes);
    }
    pp_arena_free(&vectors->arena);
}

/** Checks that the `len` `bytes` are the encoding of the `expected` value of the `type`. */
static void forms_check_step(
    const pp_type *type,
    const uint8_t *bytes,
    size_t len,
    const void *expected
) {
    CHECK_OK(pp_validate(type, bytes, len));
    forms_check_encodes(type, expected, bytes, len);
}

/** The numbers of each kind of set of a field the setters test makes. */
typedef struct forms_set_counts {
    size_t in_place;
    size_t resized;
    size_t absent;
    size_t present;
    size_t gained;
    size_t lost;
} forms_set_counts;

/** The sets of fields of the setters test. */
static forms_set_counts forms_sets;

/**
 * Counts a set of a field of the `type` from the `old` C value to the `next` one.
 *
 * The set changed the length of the bytes from the `len` to the `next_len`.
 */
static void forms_count_set(
    const pp_type *type,
    const void *old,
    const void *next,
    size_t len,
    size_t next_len
) {
    bool was_present = forms_set_value(type, old) != NULL;
    bool is_present = forms_set_value(type, next) != NULL;
    forms_sets.in_place += len == next_len ? 1 : 0;
    forms_sets.resized += len != next_len ? 1 : 0;
    forms_sets.absent += is_present ? 0 : 1;
    forms_sets.present += is_present ? 1 : 0;
    forms_sets.gained += !was_present && is_present ? 1 : 0;
    forms_sets.lost += was_present && !is_present ? 1 : 0;
}

/**
 * Sets each field of a buf of the struct `a` to the one of the `b`, one at a time.
 *
 * After each, the buf is the encoding of the `a` with the fields of the `b` set so far.
 */
static void forms_set_struct(const forms_vector *a, const forms_vector *b) {
    const pp_type *type = a->type;
    const pp_struct_info *info = type->info;
    forms_buf buf = {NULL, 0, 0};
    if (!CHECK_OK(pp_buf_new(type, a->bytes, a->len, &buf))) {
        return;
    }
    uint8_t *expected = support_alloc(type->size);
    memcpy(expected, a->value, type->size);
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        const uint8_t *member = forms_at(b->value, field->offset);
        size_t len = buf.len;
        CHECK_OK(pp_buf_set_struct_field(type, &buf, i, forms_set_value(field->type, member)));
        forms_count_set(field->type, expected + field->offset, member, len, buf.len);
        memcpy(expected + field->offset, member, field->type->size);
        forms_check_step(type, buf.data, buf.len, expected);
    }
    CHECK(buf.len == b->len && (b->len == 0 || memcmp(buf.data, b->bytes, b->len) == 0));
    free(expected);
    pp_buf_free(&buf);
}

/**
 * Sets each fixed-size field of a mut of the struct `a` to the one of the `b`, one at a time.
 *
 * A field of a variable size can't be set.
 */
static void forms_set_mut(const forms_vector *a, const forms_vector *b) {
    const pp_type *type = a->type;
    const pp_struct_info *info = type->info;
    uint8_t *copy = support_alloc(a->len + 1);
    memcpy(copy, a->bytes, a->len);
    forms_mut mut = {NULL, 0};
    uint8_t *expected = support_alloc(type->size);
    memcpy(expected, a->value, type->size);
    if (CHECK_OK(pp_mut_new(type, copy, a->len, &mut))) {
        for (size_t i = 0; i < info->count; i++) {
            const pp_struct_field *field = &info->fields[i];
            const uint8_t *member = forms_at(b->value, field->offset);
            const void *value = forms_set_value(field->type, member);
            if (field->layout == PP_FIELD_TAIL) {
                CHECK_ERROR(
                    pp_mut_set_struct_field(type, mut.data, mut.len, i, value),
                    PP_ERROR_TOO_LARGE
                );
                continue;
            }
            CHECK_OK(pp_mut_set_struct_field(type, mut.data, mut.len, i, value));
            memcpy(expected + field->offset, member, field->type->size);
            forms_check_step(type, mut.data, mut.len, expected);
        }
    }
    free(expected);
    free(copy);
}

/** Sets each field of a buf of the message `a` to the one of the `b`, one at a time. */
static void forms_set_message(const forms_vector *a, const forms_vector *b) {
    const pp_type *type = a->type;
    const pp_message_info *info = type->info;
    forms_buf buf = {NULL, 0, 0};
    if (!CHECK_OK(pp_buf_new(type, a->bytes, a->len, &buf))) {
        return;
    }
    uint8_t *expected = support_alloc(type->size);
    memcpy(expected, a->value, type->size);
    for (size_t i = 0; i < info->count; i++) {
        const pp_message_field *field = &info->fields[i];
        const uint8_t *member = forms_at(b->value, field->offset);
        size_t len = buf.len;
        CHECK_OK(
            pp_buf_set_message_field(type, &buf, field->tag, forms_set_value(field->type, member))
        );
        forms_count_set(field->type, expected + field->offset, member, len, buf.len);
        memcpy(expected + field->offset, member, field->type->size);
        forms_check_step(type, buf.data, buf.len, expected);
    }
    free(expected);
    pp_buf_free(&buf);
}

/** Sets a buf of the variant `a` to the case of the `b`, when it is known. */
static void forms_set_variant(const forms_vector *a, const forms_vector *b) {
    const pp_type *type = a->type;
    const pp_variant_info *info = type->info;
    uint16_t tag;
    memcpy(&tag, b->value, sizeof tag);
    for (size_t i = 0; i < info->count; i++) {
        const pp_variant_case *variant_case = &info->cases[i];
        if (variant_case->tag != tag) {
            continue;
        }
        forms_buf buf = {NULL, 0, 0};
        if (CHECK_OK(pp_buf_new(type, a->bytes, a->len, &buf))) {
            const void *value = NULL;
            if (variant_case->type != NULL) {
                value = forms_at(b->value, info->value_offset);
            }
            if (variant_case->type != NULL && variant_case->type->kind == PP_KIND_BOX) {
                value = forms_pointer(value);
            }
            CHECK_OK(pp_buf_set_variant_case(type, &buf, tag, value));
            CHECK(buf.len == b->len && memcmp(buf.data, b->bytes, b->len) == 0);
            pp_buf_free(&buf);
        }
    }
}

/** Sets the fields or the case of each test vector to the ones of each vector of its type. */
static void test_setters(void) {
    static forms_vectors vectors;
    forms_read_vectors(&vectors);
    size_t pairs = 0;
    for (size_t i = 0; i < vectors.len; i++) {
        for (size_t j = 0; j < vectors.len; j++) {
            const forms_vector *a = &vectors.data[i];
            const forms_vector *b = &vectors.data[j];
            if (a->type != b->type) {
                continue;
            }
            switch (a->type->kind) {
                case PP_KIND_STRUCT:
                    forms_set_struct(a, b);
                    forms_set_mut(a, b);
                    break;
                case PP_KIND_MESSAGE:
                    forms_set_message(a, b);
                    break;
                case PP_KIND_VARIANT:
                    forms_set_variant(a, b);
                    break;
                default:
                    break;
            }
            pairs++;
        }
    }
    CHECK(pairs > vectors.len);
    CHECK(forms_sets.in_place > 0 && forms_sets.resized > 0);
    CHECK(forms_sets.absent > 0 && forms_sets.present > 0);
    CHECK(forms_sets.gained > 0 && forms_sets.lost > 0);
    (void)printf(
        "  %zu pairs of vectors, %zu sets in place, %zu resized, %zu absent, %zu present, %zu "
        "gained, %zu lost\n",
        pairs,
        forms_sets.in_place,
        forms_sets.resized,
        forms_sets.absent,
        forms_sets.present,
        forms_sets.gained,
        forms_sets.lost
    );
    forms_free_vectors(&vectors);
}

/* Elements */

/** The C layout of a list, a set or a map whose elements can be changed. */
typedef struct forms_owned_list {
    uint8_t *data;
    size_t len;
} forms_owned_list;

/** A field of a struct or a message that holds an array, a list, a set or a map. */
typedef struct forms_collection {
    /** The type of the field, which can be an option or a box of the collection. */
    const pp_type *field_type;

    /** The type of the collection. */
    const pp_type *type;

    /** The offset in the C struct. */
    size_t offset;

    /** The index of a struct field, or the tag of a message field. */
    size_t field;

    /** Whether the field is in the header of a struct. */
    bool in_header;
} forms_collection;

/** The numbers of each kind of change of an element the element setters test makes. */
typedef struct forms_element_counts {
    size_t set;
    size_t added;
    size_t found;
    size_t removed;
    size_t out_of_range;
} forms_element_counts;

/** The changes of elements of the element setters test. */
static forms_element_counts forms_elements_changed;

/** Gets the type of the value a field of the `type` holds, inside its option or its box. */
static const pp_type *forms_base_type(const pp_type *type) {
    if (type->kind == PP_KIND_BOX || type->kind == PP_KIND_OPTION ||
        type->kind == PP_KIND_OPTION_BOX) {
        const pp_option_info *info = type->info;
        return info->base;
    }
    return type;
}

/** Sets the field of the `type` at the `member` to the `value` it holds, so it is present. */
static void forms_put_value(const pp_type *type, uint8_t *member, const void *value) {
    if (type->kind == PP_KIND_BOX || type->kind == PP_KIND_OPTION_BOX) {
        memcpy(member, (const void *)&value, sizeof value);
    } else if (type->kind == PP_KIND_OPTION) {
        const pp_option_info *info = type->info;
        bool present = true;
        memcpy(member, &present, sizeof present);
        memcpy(member + info->value_offset, value, info->base->size);
    } else {
        memcpy(member, value, type->size);
    }
}

/** Gets the field `index` of the struct or the message `type`, when it holds a collection. */
static bool forms_collection_at(const pp_type *type, size_t index, forms_collection *collection) {
    if (type->kind == PP_KIND_STRUCT) {
        const pp_struct_info *info = type->info;
        const pp_struct_field *field = &info->fields[index];
        collection->field_type = field->type;
        collection->offset = field->offset;
        collection->field = index;
        collection->in_header = field->layout != PP_FIELD_TAIL;
    } else {
        const pp_message_info *info = type->info;
        const pp_message_field *field = &info->fields[index];
        collection->field_type = field->type;
        collection->offset = field->offset;
        collection->field = field->tag;
        collection->in_header = false;
    }
    collection->type = forms_base_type(collection->field_type);
    pp_kind kind = collection->type->kind;
    return kind == PP_KIND_ARRAY || kind == PP_KIND_LIST || kind == PP_KIND_SET ||
        kind == PP_KIND_MAP;
}

/** Gets the number of fields of the struct or the message `type`. */
static size_t forms_field_count(const pp_type *type) {
    if (type->kind == PP_KIND_STRUCT) {
        const pp_struct_info *info = type->info;
        return info->count;
    }
    const pp_message_info *info = type->info;
    return info->count;
}

/** Gets the bytes from one element or entry of the collection `type` to the next. */
static size_t forms_stride(const pp_type *type) {
    if (type->kind == PP_KIND_ARRAY) {
        const pp_array_info *info = type->info;
        return info->element->size;
    }
    if (type->kind == PP_KIND_MAP) {
        const pp_map_info *info = type->info;
        return info->entry_size;
    }
    const pp_list_info *info = type->info;
    return info->element->size;
}

/**
 * Gets the elements or the entries of the C `value` of the collection `type`, and their `count`.
 */
static const uint8_t *forms_elements(const pp_type *type, const void *value, size_t *count) {
    *count = 0;
    if (value == NULL) {
        return NULL;
    }
    if (type->kind == PP_KIND_ARRAY) {
        const pp_array_info *info = type->info;
        *count = info->len;
        return value;
    }
    forms_list list;
    memcpy(&list, value, sizeof list);
    *count = list.len;
    return list.data;
}

/**
 * Copies the C `value` of the collection `type` to the `arena`, with its own elements.
 *
 * - A list, a set or a map has room for one more element or entry.
 * - An absent `value` is copied as an empty one.
 */
static uint8_t *forms_copy_collection(const pp_type *type, const void *value, pp_arena *arena) {
    uint8_t *copy = pp_arena_alloc(arena, type->size, type->align);
    if (copy == NULL) {
        return NULL;
    }
    memset(copy, 0, type->size);
    if (value != NULL) {
        memcpy(copy, value, type->size);
    }
    if (type->kind == PP_KIND_ARRAY) {
        return copy;
    }
    forms_owned_list list;
    memcpy(&list, copy, sizeof list);
    size_t stride = forms_stride(type);
    uint8_t *data = pp_arena_alloc(arena, (list.len + 1) * stride, _Alignof(max_align_t));
    if (data == NULL) {
        return NULL;
    }
    if (list.len > 0) {
        memcpy(data, list.data, list.len * stride);
    }
    list.data = data;
    memcpy(copy, &list, sizeof list);
    return copy;
}

/** Gets the elements of the `copy` of a collection of the `type`, which can be changed. */
static forms_owned_list forms_owned(const pp_type *type, uint8_t *copy) {
    forms_owned_list list = {copy, 0};
    if (copy == NULL) {
        return list;
    }
    if (type->kind == PP_KIND_ARRAY) {
        const pp_array_info *info = type->info;
        list.len = info->len;
    } else {
        memcpy(&list, copy, sizeof list);
    }
    return list;
}

/** Removes the first of the elements or the entries, `stride` bytes apart, of the `copy`. */
static void forms_remove_first(uint8_t *copy, forms_owned_list list, size_t stride) {
    if (!CHECK(list.data != NULL && list.len > 0)) {
        return;
    }
    memmove(list.data, list.data + stride, (list.len - 1) * stride);
    list.len--;
    memcpy(copy, &list, sizeof list);
}

/** Finds the C `key` of the `type` in the `count` values at the `data`, `stride` bytes apart. */
static bool forms_find(
    const pp_type *type,
    const uint8_t *data,
    size_t stride,
    size_t count,
    const void *key,
    size_t *index
) {
    for (size_t i = 0; i < count; i++) {
        int order = 1;
        CHECK_OK(pp_compare(type, data + i * stride, key, &order));
        if (order == 0) {
            *index = i;
            return true;
        }
    }
    return false;
}

/**
 * Checks that the `buf` of the vector `a` is the encoding of its value with the `collection` set
 * to the `changed` value, or as it was with none, and frees the buf.
 */
static void forms_check_changed(
    const forms_vector *a,
    const forms_collection *collection,
    const void *changed,
    forms_buf *buf
) {
    uint8_t *expected = support_alloc(a->type->size);
    memcpy(expected, a->value, a->type->size);
    if (changed != NULL) {
        forms_put_value(collection->field_type, expected + collection->offset, changed);
    }
    forms_check_step(a->type, buf->data, buf->len, expected);
    free(expected);
    pp_buf_free(buf);
}

/** Sets the element `index` of the list or the array of the vector `a` to the `element`. */
static void forms_set_element(
    const forms_vector *a,
    const forms_collection *collection,
    size_t index,
    const void *element
) {
    const uint8_t *member = forms_at(a->value, collection->offset);
    pp_arena arena;
    pp_arena_init(&arena);
    uint8_t *changed = forms_copy_collection(
        collection->type,
        forms_set_value(collection->field_type, member),
        &arena
    );
    forms_buf buf = {NULL, 0, 0};
    if (CHECK(changed != NULL) && CHECK_OK(pp_buf_new(a->type, a->bytes, a->len, &buf))) {
        size_t stride = forms_stride(collection->type);
        memcpy(forms_owned(collection->type, changed).data + index * stride, element, stride);
        CHECK_OK(pp_buf_set_element(a->type, &buf, collection->field, index, element));
        forms_check_changed(a, collection, changed, &buf);
        forms_elements_changed.set++;
    }
    if (changed != NULL && collection->in_header) {
        uint8_t *copy = support_alloc(a->len + 1);
        memcpy(copy, a->bytes, a->len);
        CHECK_OK(pp_mut_set_element(a->type, copy, a->len, collection->field, index, element));
        uint8_t *expected = support_alloc(a->type->size);
        memcpy(expected, a->value, a->type->size);
        forms_put_value(collection->field_type, expected + collection->offset, changed);
        forms_check_step(a->type, copy, a->len, expected);
        free(expected);
        free(copy);
    }
    pp_arena_free(&arena);
}

/**
 * Sets the first and the last elements of the list or the array of the vector `a` to the ones of
 * the `b` at the same index, or to the last one of the `b`, and one past the last element.
 */
static void forms_set_elements(
    const forms_vector *a,
    const forms_collection *collection,
    const void *b_value
) {
    size_t count;
    forms_elements(
        collection->type,
        forms_set_value(collection->field_type, forms_at(a->value, collection->offset)),
        &count
    );
    size_t b_count;
    const uint8_t *b_elements = forms_elements(collection->type, b_value, &b_count);
    if (b_count == 0) {
        return;
    }
    size_t stride = forms_stride(collection->type);
    size_t indexes[] = {0, count - 1};
    for (size_t i = 0; i < 2 && count > 0; i++) {
        size_t index = indexes[i];
        size_t from = index < b_count ? index : b_count - 1;
        forms_set_element(a, collection, index, b_elements + from * stride);
    }
    forms_buf buf = {NULL, 0, 0};
    if (CHECK_OK(pp_buf_new(a->type, a->bytes, a->len, &buf))) {
        CHECK_ERROR(
            pp_buf_set_element(a->type, &buf, collection->field, count, b_elements),
            PP_ERROR_INDEX_OUT_OF_RANGE
        );
        forms_check_changed(a, collection, NULL, &buf);
        forms_elements_changed.out_of_range++;
    }
}

/**
 * Adds the first element of the set of the `b` to the set of the vector `a`, and removes the first
 * element of the `a` from it.
 */
static void forms_change_set(
    const forms_vector *a,
    const forms_collection *collection,
    const void *b_value
) {
    const pp_list_info *info = collection->type->info;
    const pp_type *element = info->element;
    const void *value =
        forms_set_value(collection->field_type, forms_at(a->value, collection->offset));
    size_t count;
    const uint8_t *elements = forms_elements(collection->type, value, &count);
    size_t b_count;
    const uint8_t *b_elements = forms_elements(collection->type, b_value, &b_count);
    pp_arena arena;
    pp_arena_init(&arena);
    forms_buf buf = {NULL, 0, 0};
    if (b_count > 0 && CHECK_OK(pp_buf_new(a->type, a->bytes, a->len, &buf))) {
        uint8_t *changed = forms_copy_collection(collection->type, value, &arena);
        forms_owned_list set = forms_owned(collection->type, changed);
        size_t index;
        bool is_in = forms_find(element, set.data, element->size, set.len, b_elements, &index);
        if (!is_in && CHECK(set.data != NULL)) {
            memcpy(set.data + set.len * element->size, b_elements, element->size);
            set.len++;
            memcpy(changed, &set, sizeof set);
            CHECK_OK(pp_sort(collection->type, changed));
        }
        bool added = is_in;
        CHECK_OK(pp_buf_add_element(a->type, &buf, collection->field, b_elements, &added));
        CHECK(added == !is_in);
        forms_check_changed(a, collection, is_in ? NULL : changed, &buf);
        forms_elements_changed.added += is_in ? 0 : 1;
        forms_elements_changed.found += is_in ? 1 : 0;
    }
    if (count > 0 && CHECK_OK(pp_buf_new(a->type, a->bytes, a->len, &buf))) {
        uint8_t *changed = forms_copy_collection(collection->type, value, &arena);
        forms_remove_first(changed, forms_owned(collection->type, changed), element->size);
        bool removed = false;
        CHECK_OK(pp_buf_remove_element(a->type, &buf, collection->field, elements, &removed));
        CHECK(removed);
        forms_check_changed(a, collection, changed, &buf);
        forms_elements_changed.removed++;
    }
    pp_arena_free(&arena);
}

/**
 * Sets the first entry of the map of the `b` in the map of the vector `a`, and removes the first
 * key of the `a` from it.
 */
static void forms_change_map(
    const forms_vector *a,
    const forms_collection *collection,
    const void *b_value
) {
    const pp_map_info *info = collection->type->info;
    const void *value =
        forms_set_value(collection->field_type, forms_at(a->value, collection->offset));
    size_t count;
    const uint8_t *entries = forms_elements(collection->type, value, &count);
    size_t b_count;
    const uint8_t *b_entries = forms_elements(collection->type, b_value, &b_count);
    pp_arena arena;
    pp_arena_init(&arena);
    forms_buf buf = {NULL, 0, 0};
    if (b_count > 0 && CHECK_OK(pp_buf_new(a->type, a->bytes, a->len, &buf))) {
        uint8_t *changed = forms_copy_collection(collection->type, value, &arena);
        forms_owned_list map = forms_owned(collection->type, changed);
        size_t index = map.len;
        bool is_in = forms_find(info->key, map.data, info->entry_size, map.len, b_entries, &index);
        if (CHECK(map.data != NULL)) {
            memcpy(map.data + index * info->entry_size, b_entries, info->entry_size);
            map.len += is_in ? 0 : 1;
            memcpy(changed, &map, sizeof map);
            CHECK_OK(pp_sort(collection->type, changed));
        }
        const void *b_entry_value = b_entries + info->value_offset;
        CHECK_OK(pp_buf_set_entry(a->type, &buf, collection->field, b_entries, b_entry_value));
        forms_check_changed(a, collection, changed, &buf);
        forms_elements_changed.set++;
        forms_elements_changed.added += is_in ? 0 : 1;
        forms_elements_changed.found += is_in ? 1 : 0;
    }
    if (count > 0 && CHECK_OK(pp_buf_new(a->type, a->bytes, a->len, &buf))) {
        uint8_t *changed = forms_copy_collection(collection->type, value, &arena);
        forms_remove_first(changed, forms_owned(collection->type, changed), info->entry_size);
        bool removed = false;
        CHECK_OK(pp_buf_remove_entry(a->type, &buf, collection->field, entries, &removed));
        CHECK(removed);
        forms_check_changed(a, collection, changed, &buf);
        forms_elements_changed.removed++;
    }
    pp_arena_free(&arena);
}

/** Changes an element of each collection of a buf of the vector `a` to one of the `b`. */
static void forms_change_elements(const forms_vector *a, const forms_vector *b) {
    for (size_t i = 0; i < forms_field_count(a->type); i++) {
        forms_collection collection;
        if (!forms_collection_at(a->type, i, &collection)) {
            continue;
        }
        const uint8_t *member = forms_at(b->value, collection.offset);
        const void *b_value = forms_set_value(collection.field_type, member);
        switch (collection.type->kind) {
            case PP_KIND_SET:
                forms_change_set(a, &collection, b_value);
                break;
            case PP_KIND_MAP:
                forms_change_map(a, &collection, b_value);
                break;
            default:
                forms_set_elements(a, &collection, b_value);
                break;
        }
    }
}

/**
 * Sets, adds and removes elements of the collections of each test vector, with the ones of each
 * vector of its type.
 *
 * After each, the buf is the encoding of the value with that element changed.
 */
static void test_element_setters(void) {
    static forms_vectors vectors;
    forms_read_vectors(&vectors);
    for (size_t i = 0; i < vectors.len; i++) {
        for (size_t j = 0; j < vectors.len; j++) {
            const forms_vector *a = &vectors.data[i];
            const forms_vector *b = &vectors.data[j];
            bool has_fields = a->type->kind == PP_KIND_STRUCT || a->type->kind == PP_KIND_MESSAGE;
            if (a->type == b->type && has_fields) {
                forms_change_elements(a, b);
            }
        }
    }
    forms_element_counts *counts = &forms_elements_changed;
    CHECK(counts->set > 0 && counts->added > 0 && counts->found > 0);
    CHECK(counts->removed > 0 && counts->out_of_range > 0);
    (void)printf(
        "  %zu elements set, %zu added, %zu found, %zu removed, %zu out of range\n",
        counts->set,
        counts->added,
        counts->found,
        counts->removed,
        counts->out_of_range
    );
    forms_free_vectors(&vectors);
}

/* View Muts */

/**
 * Copies the arrays in the boxes of the `native` struct of the `type` to the `arena`.
 *
 * So the elements of the copy of a struct are set without changing the struct it was copied from.
 */
static void forms_own_arrays(const pp_type *type, uint8_t *native, pp_arena *arena) {
    const pp_struct_info *info = type->info;
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        const pp_type *base = forms_base_type(field->type);
        bool is_boxed = field->type->kind == PP_KIND_BOX || field->type->kind == PP_KIND_OPTION_BOX;
        if (!is_boxed || base->kind != PP_KIND_ARRAY) {
            continue;
        }
        const void *array = forms_pointer(native + field->offset);
        if (array != NULL) {
            void *copy = pp_arena_alloc(arena, base->size, base->align);
            if (CHECK(copy != NULL)) {
                memcpy(copy, array, base->size);
                memcpy(native + field->offset, (const void *)&copy, sizeof copy);
            }
        }
    }
}

/**
 * Sets each fixed-size field of the struct `a` to the one of the `b`, through a view mut of its C
 * value and of a buf of it, alike.
 */
static void forms_set_view_fields(const forms_vector *a, const forms_vector *b) {
    const pp_type *type = a->type;
    const pp_struct_info *info = type->info;
    forms_buf buf = {NULL, 0, 0};
    if (!CHECK_OK(pp_buf_new(type, a->bytes, a->len, &buf))) {
        return;
    }
    uint8_t *native = support_alloc(type->size);
    memcpy(native, a->value, type->size);
    for (size_t i = 0; i < info->count; i++) {
        const pp_struct_field *field = &info->fields[i];
        const void *value = forms_set_value(field->type, forms_at(b->value, field->offset));
        pp_error expected = field->layout == PP_FIELD_TAIL ? PP_ERROR_TOO_LARGE : PP_OK;
        CHECK_ERROR(pp_view_mut_set_struct_field(type, native, NULL, 0, i, value), expected);
        CHECK_ERROR(
            pp_view_mut_set_struct_field(type, NULL, buf.data, buf.len, i, value),
            expected
        );
        forms_check_step(type, buf.data, buf.len, native);
    }
    free(native);
    pp_buf_free(&buf);
}

/**
 * Sets each element of each array in the header of the struct `a` to the one of the `b`, through a
 * view mut of its C value and of a buf of it, alike.
 */
static void forms_set_view_elements(const forms_vector *a, const forms_vector *b) {
    const pp_type *type = a->type;
    forms_buf buf = {NULL, 0, 0};
    if (!CHECK_OK(pp_buf_new(type, a->bytes, a->len, &buf))) {
        return;
    }
    uint8_t *native = support_alloc(type->size);
    memcpy(native, a->value, type->size);
    pp_arena arena;
    pp_arena_init(&arena);
    forms_own_arrays(type, native, &arena);
    for (size_t i = 0; i < forms_field_count(type); i++) {
        forms_collection collection;
        if (!forms_collection_at(type, i, &collection) || !collection.in_header) {
            continue;
        }
        const void *value = forms_set_value(collection.field_type, native + collection.offset);
        size_t count;
        const uint8_t *elements = forms_elements(
            collection.type,
            forms_set_value(collection.field_type, forms_at(b->value, collection.offset)),
            &count
        );
        if (elements == NULL) {
            continue;
        }
        const pp_array_info *array = collection.type->info;
        pp_error expected = value == NULL ? PP_ERROR_INDEX_OUT_OF_RANGE : PP_OK;
        for (size_t index = 0; index <= count; index++) {
            const void *element = elements + (index < count ? index : 0) * array->element->size;
            if (index == count) {
                expected = PP_ERROR_INDEX_OUT_OF_RANGE;
            }
            CHECK_ERROR(
                pp_view_mut_set_element(type, native, NULL, 0, i, index, element),
                expected
            );
            CHECK_ERROR(
                pp_view_mut_set_element(type, NULL, buf.data, buf.len, i, index, element),
                expected
            );
        }
        forms_check_step(type, buf.data, buf.len, native);
    }
    pp_arena_free(&arena);
    free(native);
    pp_buf_free(&buf);
}

/** Sets the fixed-size fields and elements of each struct vector through its view muts. */
static void test_view_muts(void) {
    static forms_vectors vectors;
    forms_read_vectors(&vectors);
    size_t pairs = 0;
    for (size_t i = 0; i < vectors.len; i++) {
        for (size_t j = 0; j < vectors.len; j++) {
            const forms_vector *a = &vectors.data[i];
            const forms_vector *b = &vectors.data[j];
            if (a->type == b->type && a->type->kind == PP_KIND_STRUCT) {
                forms_set_view_fields(a, b);
                forms_set_view_elements(a, b);
                pairs++;
            }
        }
    }
    CHECK(pairs > 0);
    forms_free_vectors(&vectors);
}

/** Checks that the setters fail on bad values, and leave the buf as it was. */
static void test_setter_errors(void) {
    const pp_type *type = &test_services_GreetRequest_type;
    test_services_GreetRequest request = {{true, {"hi", 2}}, {NULL, 0}};
    forms_buf buf = {NULL, 0, 0};
    CHECK_OK(pp_buf_from_value(type, &request, &buf));
    pp_string bad = {"\xFF", 1};
    CHECK_ERROR(pp_buf_set_message_field(type, &buf, 1, &bad), PP_ERROR_INVALID_UTF8);
    CHECK_ERROR(pp_buf_set_message_field(type, &buf, 2, &bad), PP_ERROR_INVALID_MESSAGE);
    CHECK(buf.len == 12 && memcmp(buf.data + 10, "hi", 2) == 0);
    pp_buf_free(&buf);
}

/** Checks that the `buf` has the encoding of the `value` of the `type`, and frees it. */
static void forms_check_owned(const pp_type *type, void *buf, const void *value) {
    forms_buf owned;
    memcpy(&owned, buf, sizeof owned);
    forms_check_encodes(type, value, owned.data, owned.len);
    pp_buf_free(buf);
}

/** Checks that each text of a struct is set to each other one, which moves the bytes it is from. */
static void test_own_field(void) {
    const pp_string texts[] = {{"one", 3}, {"a text that is longer", 21}, {"three", 5}};
    for (size_t from = 0; from < 3; from++) {
        for (size_t to = 0; to < 3; to++) {
            test_structs_layout_Texts value = {texts[0], texts[1], texts[2]};
            test_structs_layout_TextsBuf buf;
            CHECK_OK(test_structs_layout_TextsBuf_from_value(&value, &buf));
            test_structs_layout_TextsRef ref = test_structs_layout_TextsBuf_ref(&buf);
            const pp_string own[] = {
                test_structs_layout_TextsRef_get_one(ref),
                test_structs_layout_TextsRef_get_two(ref),
                test_structs_layout_TextsRef_get_three(ref),
            };
            CHECK_OK(
                pp_buf_set_struct_field(&test_structs_layout_Texts_type, &buf, to, &own[from])
            );
            pp_string *fields[] = {&value.one, &value.two, &value.three};
            *fields[to] = texts[from];
            forms_check_owned(&test_structs_layout_Texts_type, &buf, &value);
        }
    }
}

/** Checks that a list of a message is set to its own strings in another order, of the same length. */
static void test_own_elements(void) {
    pp_string names[] = {{"a", 1}, {"bcd", 3}};
    test_messages_collections_Collections value = {0};
    value.two.present = true;
    value.two.value = (test_List_string){names, 2};
    test_messages_collections_CollectionsBuf buf;
    CHECK_OK(test_messages_collections_CollectionsBuf_from_value(&value, &buf));
    test_List_stringRef own = test_messages_collections_CollectionsRef_get_two(
                                  test_messages_collections_CollectionsBuf_ref(&buf)
    )
                                  .value;
    pp_string swapped[] = {test_List_stringRef_get(own, 1), test_List_stringRef_get(own, 0)};
    const test_List_string list = {swapped, 2};
    CHECK_OK(test_messages_collections_CollectionsBuf_set_two(&buf, &list));
    pp_string expected[] = {{"bcd", 3}, {"a", 1}};
    value.two.value.data = expected;
    forms_check_owned(&test_messages_collections_Collections_type, &buf, &value);
}

/** Checks that a variant is set to a part of its own value, which moves to the front. */
static void test_own_case(void) {
    pp_string names[] = {{"a", 1}, {"a text that is longer", 21}};
    test_variants_cases_ListCases value = {test_variants_cases_ListCases_Four, {{0}}};
    value.four = (test_Set_string){names, 2};
    test_variants_cases_ListCasesBuf buf;
    CHECK_OK(test_variants_cases_ListCasesBuf_from_value(&value, &buf));
    test_Set_stringRef own = {NULL, 0};
    CHECK(
        test_variants_cases_ListCasesRef_get_four(test_variants_cases_ListCasesBuf_ref(&buf), &own)
    );
    pp_string last = test_Set_stringRef_get(own, 1);
    const test_Set_string set = {&last, 1};
    CHECK_OK(test_variants_cases_ListCasesBuf_set_four(&buf, &set));
    value.four = (test_Set_string){&names[1], 1};
    forms_check_owned(&test_variants_cases_ListCases_type, &buf, &value);
}

const test_case form_tests[] = {
    {"setters", test_setters},
    {"setter_errors", test_setter_errors},
    {"own_field", test_own_field},
    {"own_elements", test_own_elements},
    {"own_case", test_own_case},
    {"element_setters", test_element_setters},
    {"view_muts", test_view_muts},
};

const size_t form_test_count = sizeof form_tests / sizeof form_tests[0];
