#include "tests.h"

#include <stdlib.h>

/** The number of raw fields the messages are made of. */
#define FIELDS_COUNT 5

/** The number of tags that no message has. */
#define FIELDS_ABSENT_COUNT 4

/** The C layout of a buf. */
typedef struct fields_buf {
    uint8_t *data;
    size_t len;
    size_t capacity;
} fields_buf;

/** A message of some raw fields, decoded as a type that knows some of the tags. */
typedef struct fields_message {
    const pp_type *type;
    const uint16_t *known_tags;
    size_t known_count;
    pp_unknown_field fields[FIELDS_COUNT];
    size_t count;
    pp_bytes bytes;
    void *value;
    pp_arena arena;
} fields_message;

/**
 * The raw fields the messages are made of, in tag order.
 *
 * - The tags are on both sides of 64, which is the last one that is a bit.
 * - Each type knows some of the fields, and the values of the others can be any bytes.
 */
static const pp_unknown_field fields_raw[FIELDS_COUNT] = {
    {1, {(const uint8_t[]){1, 0, 0, 0}, 4}},
    {2, {(const uint8_t[]){2, 0, 0, 0}, 4}},
    {64, {NULL, 0}},
    {65, {(const uint8_t[]){1, 2, 3}, 3}},
    {UINT16_MAX, {(const uint8_t[]){4, 0, 0, 0}, 4}},
};

/** The tags that no message has. */
static const uint16_t fields_absent_tags[FIELDS_ABSENT_COUNT] = {0, 4, 63, 66};

/** Gets whether the type of the `message` knows the `tag`. */
static bool fields_is_known(const fields_message *message, uint16_t tag) {
    for (size_t i = 0; i < message->known_count; i++) {
        if (message->known_tags[i] == tag) {
            return true;
        }
    }
    return false;
}

/** Checks getting the field with the `tag` of the `message`, which is the raw `field` or `NULL`. */
static void fields_check_get(
    const fields_message *message,
    uint16_t tag,
    const pp_unknown_field *field
) {
    bool is_known = fields_is_known(message, tag);
    const void *known = pp_get_field(message->type, message->value, tag);
    if (CHECK((known != NULL) == (field != NULL && is_known)) && known != NULL && field != NULL) {
        uint32_t number;
        memcpy(&number, known, sizeof number);
        CHECK(number == pp_read_u32(field->value.data));
    }
    const pp_unknown_field *unknown = pp_get_unknown_field(message->type, message->value, tag);
    if (CHECK((unknown != NULL) == (field != NULL && !is_known)) && unknown != NULL &&
        field != NULL) {
        size_t len = field->value.len;
        CHECK(unknown->tag == tag && unknown->value.len == len);
        CHECK(len == 0 || memcmp(unknown->value.data, field->value.data, len) == 0);
    }
}

/** Checks getting and removing the field with the `tag` of the `message`. */
static void fields_check_tag(fields_message *message, uint16_t tag) {
    const pp_unknown_field *field = NULL;
    pp_unknown_field left[FIELDS_COUNT];
    size_t left_count = 0;
    for (size_t i = 0; i < message->count; i++) {
        if (message->fields[i].tag == tag) {
            field = &message->fields[i];
        } else {
            left[left_count++] = message->fields[i];
        }
    }
    fields_check_get(message, tag, field);
    pp_bytes expected = support_message(left, left_count, &message->arena);
    support_check_remove(message->type, message->bytes, tag, field != NULL, expected);
}

/** Checks removing the fields of the `message` that its type doesn't know. */
static void fields_check_unknown(fields_message *message) {
    pp_unknown_field left[FIELDS_COUNT];
    size_t left_count = 0;
    for (size_t i = 0; i < message->count; i++) {
        if (fields_is_known(message, message->fields[i].tag)) {
            left[left_count++] = message->fields[i];
        }
    }
    pp_bytes expected = support_message(left, left_count, &message->arena);
    support_check_remove_unknown(message->type, message->bytes, expected);
}

/**
 * Checks each message that has some of the raw fields, as the `type` that knows the `known_tags`.
 */
static void fields_check_messages(
    const pp_type *type,
    const uint16_t *known_tags,
    size_t known_count
) {
    for (unsigned present = 0; present < 1U << FIELDS_COUNT; present++) {
        fields_message message = {
            .type = type,
            .known_tags = known_tags,
            .known_count = known_count,
        };
        for (size_t i = 0; i < FIELDS_COUNT; i++) {
            if ((present >> i & 1) != 0) {
                message.fields[message.count++] = fields_raw[i];
            }
        }
        pp_arena_init(&message.arena);
        message.bytes = support_message(message.fields, message.count, &message.arena);
        message.value = support_alloc(type->size);
        pp_bytes bytes = message.bytes;
        if (CHECK_OK(pp_decode(type, bytes.data, bytes.len, &message.arena, message.value))) {
            for (size_t i = 0; i < FIELDS_COUNT; i++) {
                fields_check_tag(&message, fields_raw[i].tag);
            }
            for (size_t i = 0; i < FIELDS_ABSENT_COUNT; i++) {
                fields_check_tag(&message, fields_absent_tags[i]);
            }
            fields_check_unknown(&message);
        }
        free(message.value);
        pp_arena_free(&message.arena);
    }
}

/** Fields are got and removed in a message whose type knows some of them. */
static void test_some_known_fields(void) {
    static const uint16_t known_tags[] = {2, 4};
    fields_check_messages(&test_messages_versions_VersionOne_type, known_tags, 2);
}

/** Fields are got and removed in a message whose type knows the smallest and the largest tag. */
static void test_high_known_fields(void) {
    static const uint16_t known_tags[] = {1, UINT16_MAX};
    fields_check_messages(&test_messages_tags_EdgeTags_type, known_tags, 2);
}

/** Fields are got and removed in a message whose type knows none of them. */
static void test_no_known_fields(void) {
    fields_check_messages(&test_messages_empty_Empty_type, NULL, 0);
}

/** A message in a field keeps the fields it doesn't know. */
static void test_nested_messages(void) {
    pp_bytes text = {(const uint8_t *)"text", 4};
    pp_bytes unknown = {(const uint8_t *)"unknown", 7};
    pp_arena arena;
    pp_arena_init(&arena);
    const pp_unknown_field label_fields[] = {{1, text}, {2, unknown}};
    const pp_unknown_field fields[] = {{3, support_message(label_fields, 2, &arena)}, {6, unknown}};
    pp_bytes bytes = support_message(fields, 2, &arena);
    support_check_remove_unknown(
        &test_messages_nested_NamedFields_type,
        bytes,
        support_message(fields, 1, &arena)
    );
    test_messages_nested_NamedFields named;
    if (CHECK_OK(test_messages_nested_NamedFields_decode(bytes.data, bytes.len, &arena, &named))) {
        test_messages_nested_NamedFields_remove_unknown_fields(&named);
        CHECK(named.unknown_fields.len == 0);
        CHECK(named.three.present && named.three.value.unknown_fields.len == 1);
    }
    pp_arena_free(&arena);
}

/** A field with an optional value is present in the message when the value itself is absent. */
static void test_optional_fields(void) {
    const pp_type *type = &test_messages_optional_fields_GeneralFields_type;
    test_messages_optional_fields_GeneralFields message = {0};
    message.four.present = true;
    CHECK(pp_get_field(type, &message, 1) == NULL);
    const test_Option_string *four = pp_get_field(type, &message, 4);
    CHECK(four == &message.four.value && !four->present);
    fields_buf buf = {NULL, 0, 0};
    CHECK_OK(pp_buf_from_value(type, &message, &buf));
    CHECK(pp_ref_message_len(buf.data, buf.len) == 1);
    CHECK(pp_buf_remove_message_field(type, &buf, 4) && buf.len == 0);
    CHECK(pp_remove_field(type, &message, 4) && !message.four.present);
    CHECK(!pp_remove_field(type, &message, 4) && !pp_remove_field(type, &message, 1));
    pp_buf_free(&buf);
}

/** The generated functions of a message get and remove the fields of its C value and its buf. */
static void test_generated_functions(void) {
    uint8_t value[] = {5};
    pp_unknown_field unknown[] = {{1, {value, 1}}, {7, {value, 1}}, {90, {NULL, 0}}};
    test_messages_versions_VersionOne one = {{true, 7}, {true, {"n", 1}}, {unknown, 3}};
    test_messages_versions_VersionOneBuf buf;
    CHECK_OK(test_messages_versions_VersionOneBuf_from_value(&one, &buf));

    CHECK(test_messages_versions_VersionOne_get_field(&one, 2) == &one.id.value);
    CHECK(test_messages_versions_VersionOne_get_field(&one, 4) == &one.name.value);
    CHECK(test_messages_versions_VersionOne_get_field(&one, 7) == NULL);
    CHECK(test_messages_versions_VersionOne_get_unknown_field(&one, 7) == &unknown[1]);
    CHECK(test_messages_versions_VersionOne_get_unknown_field(&one, 2) == NULL);

    CHECK(test_messages_versions_VersionOne_remove_field(&one, 2) && !one.id.present);
    CHECK(test_messages_versions_VersionOne_remove_field(&one, 7) && one.unknown_fields.len == 2);
    CHECK(one.unknown_fields.data == unknown && unknown[1].tag == 90);
    CHECK(!test_messages_versions_VersionOne_remove_field(&one, 7));
    CHECK(test_messages_versions_VersionOneBuf_remove_field(&buf, 2));
    CHECK(test_messages_versions_VersionOneBuf_remove_field(&buf, 7));
    CHECK(!test_messages_versions_VersionOneBuf_remove_field(&buf, 7));
    support_check_bytes(&test_messages_versions_VersionOne_type, &one, buf.data, buf.len);

    test_messages_versions_VersionOne_remove_unknown_fields(&one);
    test_messages_versions_VersionOneBuf_remove_unknown_fields(&buf);
    CHECK(one.unknown_fields.len == 0 && one.name.present);
    support_check_bytes(&test_messages_versions_VersionOne_type, &one, buf.data, buf.len);
    test_messages_versions_VersionOneBuf_free(&buf);
}

/** A struct has no tags, so it has no field to get or to remove. */
static void test_structs(void) {
    const pp_type *type = &test_structs_nested_Point_type;
    test_structs_nested_Point point = {1, 2};
    fields_buf buf = {NULL, 0, 0};
    CHECK_OK(pp_buf_from_value(type, &point, &buf));
    CHECK(pp_get_field(type, &point, 1) == NULL);
    CHECK(pp_get_unknown_field(type, &point, 1) == NULL);
    CHECK(!pp_remove_field(type, &point, 1));
    CHECK(!pp_buf_remove_message_field(type, &buf, 1));
    pp_remove_unknown_fields(type, &point);
    pp_buf_remove_unknown_fields(type, &buf);
    support_check_bytes(type, &point, buf.data, buf.len);
    CHECK(point.x == 1 && point.y == 2);
    pp_buf_free(&buf);
}

const test_case field_tests[] = {
    {"some_known_fields", test_some_known_fields},
    {"high_known_fields", test_high_known_fields},
    {"no_known_fields", test_no_known_fields},
    {"nested_messages", test_nested_messages},
    {"optional_fields", test_optional_fields},
    {"generated_functions", test_generated_functions},
    {"structs", test_structs},
};

const size_t field_test_count = sizeof field_tests / sizeof field_tests[0];
