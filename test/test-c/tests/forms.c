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

/** A test vector: the bytes of a value of a type, & the value they decode to. */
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
 * - An optional field is set by its value, & is cleared by `NULL`.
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

/** Checks the views of the fields & the unknown fields of the message `ref`. */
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

/** Checks the tag, the case getters & the unknown case of the variant `ref`. */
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

/** Checks the views of the elements of the array, list or set `ref`, & finds each in a set. */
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

/** Checks the views of the keys & the values of the map `ref`, & finds each key. */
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

/** Checks that the `ref` is valid, decodes to the C `value`, & has the views of its parts. */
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

/** Checks that the `buf` has the `len` `bytes` of the C `value` of the `type`, & frees it. */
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

/** Reads & decodes the test vectors to the `vectors`. */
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

/** Checks that the setters fail on bad values, & leave the buf as it was. */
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

const test_case form_tests[] = {
    {"setters", test_setters},
    {"setter_errors", test_setter_errors},
};

const size_t form_test_count = sizeof form_tests / sizeof form_tests[0];
