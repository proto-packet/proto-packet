#include "tests.h"

#include <stdlib.h>

/** A generator of pseudo-random numbers, so a test goes through many orders of changes. */
typedef struct builders_steps {
    uint64_t state;
} builders_steps;

/** Gets the next number below the `limit`. */
static uint64_t builders_next(builders_steps *steps, uint64_t limit) {
    steps->state = steps->state * 6364136223846793005ULL + 1442695040888963407ULL;
    return (steps->state >> 33) % limit;
}

/** Gets the next number of 64 bits, from three steps. */
static uint64_t builders_next_bits(builders_steps *steps) {
    uint64_t high = builders_next(steps, 1ULL << 31) << 33;
    uint64_t middle = builders_next(steps, 1ULL << 31) << 2;
    return high | middle | builders_next(steps, 4);
}

/**
 * Checks that the `len` `bytes` are the encoding of the `value` of the `type`, and decode to it.
 */
static void builders_check_bytes(
    const pp_type *type,
    const uint8_t *bytes,
    size_t len,
    const void *value
) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes encoded = {NULL, 0};
    void *decoded = support_alloc(type->size);
    if (CHECK_OK(pp_encode_arena(type, value, &arena, &encoded))) {
        CHECK(encoded.len == len && (len == 0 || memcmp(encoded.data, bytes, len) == 0));
    }
    if (CHECK_OK(pp_decode(type, bytes, len, &arena, decoded))) {
        int order = 1;
        CHECK_OK(pp_compare(type, decoded, value, &order));
        CHECK(order == 0);
    }
    free(decoded);
    pp_arena_free(&arena);
}

/**
 * Checks a C value that borrows the data of the program, as a builder does.
 *
 * - It encodes in one pass to a target of any fill, writing each of its bytes and no others.
 * - Its buf has its bytes.
 */
static void builders_check(const pp_type *type, const void *value) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes bytes = {NULL, 0};
    if (CHECK_OK(pp_encode_arena(type, value, &arena, &bytes))) {
        static const uint8_t fills[] = {0x00, 0xFF, 0xAA};
        uint8_t *target = support_alloc(bytes.len + 3);
        for (size_t f = 0; f < sizeof fills; f++) {
            memset(target, fills[f], bytes.len + 3);
            size_t len = 0;
            CHECK_OK(pp_encode(type, value, target, bytes.len + 3, &len));
            CHECK(len == bytes.len && (len == 0 || memcmp(target, bytes.data, len) == 0));
            CHECK(target[len] == fills[f] && target[len + 1] == fills[f]);
            CHECK(target[len + 2] == fills[f]);
            if (bytes.len > 0) {
                CHECK_ERROR(
                    pp_encode(type, value, target, bytes.len - 1, &len),
                    PP_ERROR_TOO_SHORT
                );
            }
        }
        free(target);
        test_services_GreetRequestBuf buf = {NULL, 0, 0};
        if (CHECK_OK(pp_buf_from_value(type, value, &buf))) {
            builders_check_bytes(type, buf.data, buf.len, value);
            pp_buf_free(&buf);
        }
    }
    pp_arena_free(&arena);
}

/* Refs */

/** A ref of a message gets its fields in place, and lists the ones its type doesn't know. */
static void test_message_ref(void) {
    test_services_GreetRequest request = {{true, {"Ada", 3}}, {NULL, 0}};
    test_services_GreetRequestBuf buf;
    if (!CHECK_OK(test_services_GreetRequestBuf_from_value(&request, &buf))) {
        return;
    }
    test_services_GreetRequestRef ref = test_services_GreetRequestBuf_ref(&buf);
    test_Option_string name = test_services_GreetRequestRef_get_name(ref);
    CHECK(name.present && name.value.len == 3 && memcmp(name.value.data, "Ada", 3) == 0);
    CHECK((const void *)name.value.data == (const void *)(buf.data + 10));

    uint8_t bytes[] = {1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 7};
    test_services_GreetRequestRef unknown;
    if (CHECK_OK(test_services_GreetRequestRef_new(bytes, sizeof bytes, &unknown))) {
        CHECK(!test_services_GreetRequestRef_get_name(unknown).present);
        pp_arena arena;
        pp_arena_init(&arena);
        pp_unknown_fields fields;
        CHECK_OK(test_services_GreetRequestRef_unknown_fields(unknown, &arena, &fields));
        CHECK(fields.len == 1 && fields.data[0].tag == 256 && fields.data[0].value.len == 1);
        CHECK(fields.data[0].value.data == bytes + 12);
        test_services_GreetRequest decoded;
        CHECK_OK(test_services_GreetRequestRef_decode(unknown, &arena, &decoded));
        CHECK(!decoded.name.present && decoded.unknown_fields.len == 1);
        pp_arena_free(&arena);
    }
    bytes[11] = 0;
    bytes[10] = 2;
    pp_arena arena;
    pp_arena_init(&arena);
    test_services_GreetRequest decoded;
    pp_error error = test_services_GreetRequest_decode(bytes, sizeof bytes, &arena, &decoded);
    CHECK(error != PP_OK);
    CHECK_ERROR(test_services_GreetRequestRef_new(bytes, sizeof bytes, &unknown), error);
    CHECK(unknown.data == NULL && unknown.len == 0);
    pp_arena_free(&arena);
    test_services_GreetRequestBuf_free(&buf);
}

/** A ref of a struct gets its nested structs as refs, and its optional fields as options. */
static void test_struct_ref(void) {
    test_structs_nested_StructFields value = {
        {1, 2},
        {true, {3, 4}},
        {{{0}}, {"x", 1}},
        {false, {{{0}}, {NULL, 0}}},
    };
    test_structs_nested_StructFieldsBuf buf;
    if (!CHECK_OK(test_structs_nested_StructFieldsBuf_from_value(&value, &buf))) {
        return;
    }
    test_structs_nested_StructFieldsRef ref = test_structs_nested_StructFieldsBuf_ref(&buf);
    test_structs_nested_PointRef one = test_structs_nested_StructFieldsRef_get_one(ref);
    CHECK(test_structs_nested_PointRef_get_x(one) == 1);
    CHECK(test_structs_nested_PointRef_get_y(one) == 2);
    test_Option_structs_nested_PointRef two = test_structs_nested_StructFieldsRef_get_two(ref);
    CHECK(two.present && test_structs_nested_PointRef_get_y(two.value) == 4);
    test_structs_types_SpecialTypesRef three = test_structs_nested_StructFieldsRef_get_three(ref);
    pp_string text = test_structs_types_SpecialTypesRef_get_two(three);
    CHECK(text.len == 1 && text.data[0] == 'x');
    CHECK(!test_structs_nested_StructFieldsRef_get_four(ref).present);

    test_structs_nested_Point point = {5, 6};
    CHECK_OK(test_structs_nested_StructFieldsBuf_clear_two(&buf));
    CHECK_OK(test_structs_nested_StructFieldsBuf_set_one(&buf, &point));
    value.two.present = false;
    value.one = point;
    builders_check_bytes(&test_structs_nested_StructFields_type, buf.data, buf.len, &value);
    test_structs_nested_StructFields decoded;
    pp_arena arena;
    pp_arena_init(&arena);
    CHECK_OK(test_structs_nested_StructFieldsBuf_decode(&buf, &arena, &decoded));
    CHECK(decoded.one.x == 5 && !decoded.two.present);
    pp_arena_free(&arena);
    test_structs_nested_StructFieldsBuf_free(&buf);
}

/** A mut sets the fields of a fixed size in the bytes it borrows. */
static void test_struct_mut(void) {
    test_structs_nested_StructFields value = {
        {1, 2},
        {false, {0, 0}},
        {{{0}}, {"text", 4}},
        {false, {{{0}}, {NULL, 0}}},
    };
    test_structs_nested_StructFieldsBuf buf;
    if (!CHECK_OK(test_structs_nested_StructFieldsBuf_from_value(&value, &buf))) {
        return;
    }
    size_t len = buf.len;
    test_structs_nested_StructFieldsMut mut = test_structs_nested_StructFieldsBuf_mut(&buf);
    test_structs_nested_Point point = {7, UINT32_MAX};
    CHECK_OK(test_structs_nested_StructFieldsMut_set_two(mut, &point));
    CHECK_OK(test_structs_nested_StructFieldsMut_clear_two(mut));
    CHECK_OK(test_structs_nested_StructFieldsMut_set_two(mut, &point));
    CHECK_OK(test_structs_nested_StructFieldsMut_set_one(mut, &point));
    CHECK(buf.len == len);
    value.one = point;
    value.two.present = true;
    value.two.value = point;
    builders_check_bytes(&test_structs_nested_StructFields_type, buf.data, buf.len, &value);

    uint8_t bytes[8] = {0};
    test_structs_nested_PointMut point_mut;
    if (CHECK_OK(test_structs_nested_PointMut_new(bytes, sizeof bytes, &point_mut))) {
        CHECK_OK(test_structs_nested_PointMut_set_x(point_mut, 0x01020304));
        CHECK_OK(test_structs_nested_PointMut_set_y(point_mut, 9));
        test_structs_nested_PointRef point_ref = test_structs_nested_PointMut_ref(point_mut);
        CHECK(test_structs_nested_PointRef_get_x(point_ref) == 0x01020304);
        CHECK(bytes[0] == 4 && bytes[3] == 1 && bytes[4] == 9);
        uint8_t encoded[8];
        size_t written = 0;
        CHECK_OK(test_structs_nested_PointMut_encode(point_mut, encoded, sizeof encoded, &written));
        CHECK(written == 8 && memcmp(encoded, bytes, 8) == 0);
    }
    test_structs_nested_StructFieldsBuf_free(&buf);
}

/** A ref of a variant gets its tag and the value of its case, or the bytes of an unknown case. */
static void test_variant_ref(void) {
    test_variants_shapes_ShapeBuf buf = {NULL, 0, 0};
    CHECK_OK(test_variants_shapes_ShapeBuf_set_circle(&buf, 7));
    test_variants_shapes_ShapeRef ref = test_variants_shapes_ShapeBuf_ref(&buf);
    uint32_t radius = 0;
    CHECK(test_variants_shapes_ShapeRef_tag(ref) == test_variants_shapes_Shape_Circle);
    CHECK(test_variants_shapes_ShapeRef_get_circle(ref, &radius) && radius == 7);
    test_structs_nested_PointRef square;
    CHECK(!test_variants_shapes_ShapeRef_get_square(ref, &square) && square.data == NULL);

    test_structs_nested_Point point = {1, 2};
    CHECK_OK(test_variants_shapes_ShapeBuf_set_square(&buf, &point));
    ref = test_variants_shapes_ShapeBuf_ref(&buf);
    CHECK(test_variants_shapes_ShapeRef_get_square(ref, &square));
    CHECK(test_structs_nested_PointRef_get_y(square) == 2);
    CHECK(!test_variants_shapes_ShapeRef_get_circle(ref, &radius) && radius == 0);
    test_variants_shapes_ShapeBuf_free(&buf);

    uint8_t bytes[] = {7, 0, 0xAB};
    pp_bytes unknown = {NULL, 0};
    if (CHECK_OK(test_variants_shapes_ShapeRef_new(bytes, sizeof bytes, &ref))) {
        CHECK(test_variants_shapes_ShapeRef_tag(ref) == 7);
        CHECK(test_variants_shapes_ShapeRef_unknown(ref, &unknown));
        CHECK(unknown.len == 1 && unknown.data == bytes + 2);
    }
}

/** The views of collections get their elements and entries, and find keys. */
static void test_collection_views(void) {
    uint32_t numbers[] = {1, 2, 3};
    test_Map_string_u32_Entry entries[] = {{{"a", 1}, 10}, {{"bb", 2}, 20}};
    test_messages_collections_Entry keys[] = {
        {{true, {"k", 1}}, {false, 0}, {NULL, 0}},
        {{true, {"k", 1}}, {true, 1}, {NULL, 0}},
    };
    test_messages_collections_Collections value;
    memset(&value, 0, sizeof value);
    value.one.present = true;
    value.one.value.data = numbers;
    value.one.value.len = 3;
    value.five.present = true;
    value.five.value[9] = true;
    value.seven.present = true;
    value.seven.value.data = entries;
    value.seven.value.len = 2;
    value.ten.present = true;
    value.ten.value.data = keys;
    value.ten.value.len = 2;
    test_messages_collections_CollectionsBuf buf;
    if (!CHECK_OK(test_messages_collections_CollectionsBuf_from_value(&value, &buf))) {
        return;
    }
    test_messages_collections_CollectionsRef ref =
        test_messages_collections_CollectionsBuf_ref(&buf);
    test_Option_List_u32Ref one = test_messages_collections_CollectionsRef_get_one(ref);
    CHECK(one.present && test_List_u32Ref_len(one.value) == 3);
    CHECK(test_List_u32Ref_get(one.value, 2) == 3 && test_List_u32Ref_get(one.value, 3) == 0);
    test_Option_Array10_boolRef five = test_messages_collections_CollectionsRef_get_five(ref);
    CHECK(five.present && test_Array10_boolRef_len(five.value) == 10);
    CHECK(test_Array10_boolRef_get(five.value, 9) && !test_Array10_boolRef_get(five.value, 8));

    test_Option_Map_string_u32Ref seven = test_messages_collections_CollectionsRef_get_seven(ref);
    size_t index = 0;
    CHECK(seven.present && test_Map_string_u32Ref_len(seven.value) == 2);
    CHECK(test_Map_string_u32Ref_key(seven.value, 1).len == 2);
    CHECK(test_Map_string_u32Ref_value(seven.value, 1) == 20);
    CHECK(test_Map_string_u32Ref_find(seven.value, support_string("bb"), &index) && index == 1);
    CHECK(!test_Map_string_u32Ref_find(seven.value, support_string("b"), &index));

    test_Option_Set_messages_collections_EntryRef ten =
        test_messages_collections_CollectionsRef_get_ten(ref);
    CHECK(ten.present && test_Set_messages_collections_EntryRef_len(ten.value) == 2);
    CHECK(test_Set_messages_collections_EntryRef_find(ten.value, &keys[1], &index) && index == 1);
    test_messages_collections_EntryRef entry =
        test_Set_messages_collections_EntryRef_get(ten.value, 0);
    test_Option_string key = test_messages_collections_EntryRef_get_key(entry);
    CHECK(key.present && key.value.len == 1);
    CHECK(!test_messages_collections_CollectionsRef_get_two(ref).present);
    test_messages_collections_CollectionsBuf_free(&buf);
}

/* Bufs */

/** A field that is added or removed moves the others in place, and the buf stays the encoding. */
static void test_integer_fields(void) {
    builders_steps steps = {7};
    for (int run = 0; run < 20; run++) {
        test_messages_fields_IntegerFields native;
        memset(&native, 0, sizeof native);
        test_messages_fields_IntegerFieldsBuf buf;
        if (!CHECK_OK(test_messages_fields_IntegerFieldsBuf_from_value(&native, &buf))) {
            return;
        }
        for (int step = 0; step < 100; step++) {
            uint64_t field = builders_next(&steps, 10);
            bool present = builders_next(&steps, 3) != 0;
            uint64_t bits = present ? builders_next_bits(&steps) : 0;
            pp_u128 wide = {~bits, bits};
            pp_i128 signed_wide = {~bits, (int64_t)bits};
            pp_error error = PP_OK;
            switch (field) {
                case 0:
                    native.one.present = present;
                    native.one.value = (uint8_t)bits;
                    error = present
                        ? test_messages_fields_IntegerFieldsBuf_set_one(&buf, (uint8_t)bits)
                        : test_messages_fields_IntegerFieldsBuf_clear_one(&buf);
                    break;
                case 1:
                    native.two.present = present;
                    native.two.value = (uint16_t)bits;
                    error = present
                        ? test_messages_fields_IntegerFieldsBuf_set_two(&buf, (uint16_t)bits)
                        : test_messages_fields_IntegerFieldsBuf_clear_two(&buf);
                    break;
                case 2:
                    native.three.present = present;
                    native.three.value = (uint32_t)bits;
                    error = present
                        ? test_messages_fields_IntegerFieldsBuf_set_three(&buf, (uint32_t)bits)
                        : test_messages_fields_IntegerFieldsBuf_clear_three(&buf);
                    break;
                case 3:
                    native.four.present = present;
                    native.four.value = bits;
                    error = present ? test_messages_fields_IntegerFieldsBuf_set_four(&buf, bits)
                                    : test_messages_fields_IntegerFieldsBuf_clear_four(&buf);
                    break;
                case 4:
                    native.five.present = present;
                    native.five.value = present ? wide : native.five.value;
                    error = present ? test_messages_fields_IntegerFieldsBuf_set_five(&buf, wide)
                                    : test_messages_fields_IntegerFieldsBuf_clear_five(&buf);
                    break;
                case 5:
                    native.six.present = present;
                    native.six.value = (int8_t)bits;
                    error = present
                        ? test_messages_fields_IntegerFieldsBuf_set_six(&buf, (int8_t)bits)
                        : test_messages_fields_IntegerFieldsBuf_clear_six(&buf);
                    break;
                case 6:
                    native.seven.present = present;
                    native.seven.value = (int16_t)bits;
                    error = present
                        ? test_messages_fields_IntegerFieldsBuf_set_seven(&buf, (int16_t)bits)
                        : test_messages_fields_IntegerFieldsBuf_clear_seven(&buf);
                    break;
                case 7:
                    native.eight.present = present;
                    native.eight.value = (int32_t)bits;
                    error = present
                        ? test_messages_fields_IntegerFieldsBuf_set_eight(&buf, (int32_t)bits)
                        : test_messages_fields_IntegerFieldsBuf_clear_eight(&buf);
                    break;
                case 8:
                    native.nine.present = present;
                    native.nine.value = (int64_t)bits;
                    error = present
                        ? test_messages_fields_IntegerFieldsBuf_set_nine(&buf, (int64_t)bits)
                        : test_messages_fields_IntegerFieldsBuf_clear_nine(&buf);
                    break;
                default:
                    native.ten.present = present;
                    native.ten.value = present ? signed_wide : native.ten.value;
                    error = present
                        ? test_messages_fields_IntegerFieldsBuf_set_ten(&buf, signed_wide)
                        : test_messages_fields_IntegerFieldsBuf_clear_ten(&buf);
                    break;
            }
            CHECK_OK(error);
            builders_check_bytes(
                &test_messages_fields_IntegerFields_type,
                buf.data,
                buf.len,
                &native
            );
        }
        test_messages_fields_IntegerFieldsBuf again;
        CHECK_OK(test_messages_fields_IntegerFieldsBuf_new(buf.data, buf.len, &again));
        test_messages_fields_IntegerFieldsBuf_free(&again);
        test_messages_fields_IntegerFieldsBuf_free(&buf);
    }
}

/** The values of a field of a variable size move in place too. */
static void test_collection_fields(void) {
    builders_steps steps = {11};
    uint32_t numbers[3] = {0, 1, 2};
    pp_string texts[3] = {{"", 0}, {"x", 1}, {"xx", 2}};
    for (int run = 0; run < 20; run++) {
        test_messages_collections_Collections native;
        memset(&native, 0, sizeof native);
        test_messages_collections_CollectionsBuf buf;
        if (!CHECK_OK(test_messages_collections_CollectionsBuf_from_value(&native, &buf))) {
            return;
        }
        for (int step = 0; step < 100; step++) {
            bool present = builders_next(&steps, 3) != 0;
            size_t len = (size_t)builders_next(&steps, 4);
            pp_error error = PP_OK;
            switch (builders_next(&steps, 3)) {
                case 0: {
                    test_List_u32 list = {numbers, len};
                    native.one.present = present;
                    native.one.value = list;
                    error = present ? test_messages_collections_CollectionsBuf_set_one(&buf, &list)
                                    : test_messages_collections_CollectionsBuf_clear_one(&buf);
                    break;
                }
                case 1: {
                    test_List_string list = {texts, len};
                    native.two.present = present;
                    native.two.value = list;
                    error = present ? test_messages_collections_CollectionsBuf_set_two(&buf, &list)
                                    : test_messages_collections_CollectionsBuf_clear_two(&buf);
                    break;
                }
                default: {
                    uint16_t four[3] = {(uint16_t)len, (uint16_t)len, (uint16_t)len};
                    native.four.present = present;
                    memcpy(native.four.value, four, sizeof four);
                    error = present ? test_messages_collections_CollectionsBuf_set_four(&buf, four)
                                    : test_messages_collections_CollectionsBuf_clear_four(&buf);
                    break;
                }
            }
            CHECK_OK(error);
            builders_check_bytes(
                &test_messages_collections_Collections_type,
                buf.data,
                buf.len,
                &native
            );
        }
        test_messages_collections_CollectionsBuf again;
        CHECK_OK(test_messages_collections_CollectionsBuf_new(buf.data, buf.len, &again));
        test_messages_collections_CollectionsBuf_free(&again);
        test_messages_collections_CollectionsBuf_free(&buf);
    }
}

/* Builders */

/** The fields of a message declared in another order than their tags are written by tag. */
static void test_message_tags(void) {
    test_messages_tags_UnorderedTags tags = {
        {true, {"c", 1}},
        {true, {"a", 1}},
        {true, {"bb", 2}},
        {NULL, 0},
    };
    builders_check(&test_messages_tags_UnorderedTags_type, &tags);
    tags.one.present = false;
    tags.two.value.len = 0;
    builders_check(&test_messages_tags_UnorderedTags_type, &tags);
}

/** A case of a variant borrows its value too. */
static void test_variants(void) {
    test_variants_shapes_Shape shape;
    memset(&shape, 0, sizeof shape);
    shape.tag = test_variants_shapes_Shape_Circle;
    shape.circle = UINT32_MAX;
    builders_check(&test_variants_shapes_Shape_type, &shape);
    shape.tag = test_variants_shapes_Shape_Text;
    shape.text = support_string("hi");
    builders_check(&test_variants_shapes_Shape_type, &shape);
    shape.tag = test_variants_shapes_Shape_Flag;
    shape.flag = true;
    builders_check(&test_variants_shapes_Shape_type, &shape);

    uint8_t bytes[] = {1, 2, 3};
    test_variants_cases_ListCases cases;
    memset(&cases, 0, sizeof cases);
    cases.tag = test_variants_cases_ListCases_Two;
    cases.two.data = bytes;
    cases.two.len = sizeof bytes;
    builders_check(&test_variants_cases_ListCases_type, &cases);
}

/** An optional value holds the source of its value, and the keys of a map must be in order. */
static void test_sources_of_values(void) {
    uint8_t bytes[] = {4, 5};
    test_messages_optional_fields_ListFields lists;
    memset(&lists, 0, sizeof lists);
    lists.one.present = true;
    lists.two.present = true;
    lists.two.value.present = true;
    lists.two.value.value.data = bytes;
    lists.two.value.value.len = sizeof bytes;
    lists.three.present = true;
    builders_check(&test_messages_optional_fields_ListFields_type, &lists);

    test_Map_string_u8_Entry entries[] = {{{"b", 1}, 1}, {{"a", 1}, 2}};
    test_variants_cases_ListCases cases;
    memset(&cases, 0, sizeof cases);
    cases.tag = test_variants_cases_ListCases_Three;
    cases.three.data = entries;
    cases.three.len = 2;
    size_t len = 0;
    CHECK_ERROR(test_variants_cases_ListCases_encoded_len(&cases, &len), PP_ERROR_INVALID_MAP);
    entries[0].key = entries[1].key;
    CHECK_ERROR(test_variants_cases_ListCases_encoded_len(&cases, &len), PP_ERROR_INVALID_MAP);
}

const test_case builder_tests[] = {
    {"message_ref", test_message_ref},
    {"struct_ref", test_struct_ref},
    {"struct_mut", test_struct_mut},
    {"variant_ref", test_variant_ref},
    {"collection_views", test_collection_views},
    {"integer_fields", test_integer_fields},
    {"collection_fields", test_collection_fields},
    {"message_tags", test_message_tags},
    {"variants", test_variants},
    {"sources_of_values", test_sources_of_values},
};

const size_t builder_test_count = sizeof builder_tests / sizeof builder_tests[0];
