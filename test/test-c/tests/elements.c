#include "tests.h"

#include <stddef.h>
#include <stdlib.h>

/* Types */

/** An entry of a `map<u8, bool>`, which no type of the test schema has as a field. */
typedef struct elements_bit_entry {
    uint8_t key;
    bool value;
} elements_bit_entry;

/** A `map<u8, bool>`. */
typedef struct elements_bit_map {
    const elements_bit_entry *data;
    size_t len;
} elements_bit_map;

/** A struct with a `map<u8, bool>` field. */
typedef struct elements_bits {
    elements_bit_map map;
} elements_bits;

static const pp_map_info elements_bit_map_info = {
    &pp_u8_type,
    &pp_bool_type,
    sizeof(elements_bit_entry),
    _Alignof(elements_bit_entry),
    offsetof(elements_bit_entry, value),
};

static const pp_type elements_bit_map_type = {
    PP_KIND_MAP,
    sizeof(elements_bit_map),
    _Alignof(elements_bit_map),
    PP_VARIABLE_SIZE,
    "map<u8, bool>",
    &elements_bit_map_info,
    NULL,
};

static const pp_struct_field elements_bits_fields[] = {
    {
        "map",
        &elements_bit_map_type,
        offsetof(elements_bits, map),
        PP_FIELD_TAIL,
        0,
        PP_PRESENCE_REQUIRED,
        0,
        0,
        0,
    },
};

static const pp_struct_info elements_bits_info = {1, elements_bits_fields, 0, 0, 1, 0, 0};

static const pp_type elements_bits_type = {
    PP_KIND_STRUCT,
    sizeof(elements_bits),
    _Alignof(elements_bits),
    PP_VARIABLE_SIZE,
    "Bits",
    &elements_bits_info,
    NULL,
};

/* Values */

/** The two elements of the list of arrays of the `ArrayFields` the tests set. */
static uint32_t elements_pairs[2][2] = {{1, 2}, {3, 4}};

/** A string that isn't UTF-8. */
static const pp_string elements_bad = {"\xFF", 1};

/** Checks that the `len` `bytes` are valid, and are the encoding of the `value` of the `type`. */
static void elements_check_bytes(
    const pp_type *type,
    const uint8_t *bytes,
    size_t len,
    const void *value
) {
    CHECK_OK(pp_validate(type, bytes, len));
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

/** Checks that the C values `a` and `b` of the `type` are the same. */
static void elements_check_same(const pp_type *type, const void *a, const void *b) {
    int order = 1;
    CHECK_OK(pp_compare(type, a, b, &order));
    CHECK(order == 0);
}

/** Gets the `ArrayFields` the tests set the elements of. */
static test_structs_arrays_ArrayFields elements_arrays(void) {
    test_structs_arrays_ArrayFields value;
    memset(&value, 0, sizeof value);
    value.one[0] = 1.0F;
    value.one[1] = 2.0F;
    value.one[2] = 3.0F;
    value.two[0] = true;
    value.three[0] = (test_structs_nested_Point){1, 2};
    value.three[1] = (test_structs_nested_Point){3, 4};
    for (uint8_t i = 0; i < 6; i++) {
        value.four[i / 3][i % 3] = (uint8_t)(i + 1);
    }
    value.six = (test_List_Array2_u32){elements_pairs, 2};
    value.seven[0] = support_string("a");
    value.seven[1] = support_string("bc");
    return value;
}

/** Sets the elements of the arrays in the header of the `ArrayFields` through the `view`. */
static void elements_set_header(test_structs_arrays_ArrayFieldsViewMut view) {
    test_structs_nested_Point point = {7, 7};
    uint8_t zeros[3] = {0, 0, 0};
    CHECK_OK(test_structs_arrays_ArrayFieldsViewMut_set_one_at(view, 1, 9.0F));
    CHECK_OK(test_structs_arrays_ArrayFieldsViewMut_set_two_at(view, 1, true));
    CHECK_OK(test_structs_arrays_ArrayFieldsViewMut_set_three_at(view, 0, &point));
    CHECK_OK(test_structs_arrays_ArrayFieldsViewMut_set_four_at(view, 1, zeros));
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsViewMut_set_two_at(view, 2, true),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
}

/* Tests */

/** An element of an array is set in place in the header, and by writing the field in the tail. */
static void test_array_elements(void) {
    const pp_type *type = &test_structs_arrays_ArrayFields_type;
    test_structs_arrays_ArrayFields arrays = elements_arrays();
    test_structs_arrays_ArrayFields expected = elements_arrays();
    expected.one[1] = 9.0F;
    expected.two[1] = true;
    expected.three[0] = (test_structs_nested_Point){7, 7};
    memset(expected.four[1], 0, sizeof expected.four[1]);

    // an element of an array in the header is set in place by a mut
    test_structs_arrays_ArrayFieldsBuf buf = {NULL, 0, 0};
    test_structs_arrays_ArrayFieldsBuf copy = {NULL, 0, 0};
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_from_value(&arrays, &copy));
    test_structs_arrays_ArrayFieldsMut mut = test_structs_arrays_ArrayFieldsBuf_mut(&copy);
    test_structs_nested_Point point = {7, 7};
    uint8_t zeros[3] = {0, 0, 0};
    CHECK_OK(test_structs_arrays_ArrayFieldsMut_set_one_at(mut, 1, 9.0F));
    CHECK_OK(test_structs_arrays_ArrayFieldsMut_set_two_at(mut, 1, true));
    CHECK_OK(test_structs_arrays_ArrayFieldsMut_set_three_at(mut, 0, &point));
    CHECK_OK(test_structs_arrays_ArrayFieldsMut_set_four_at(mut, 1, zeros));
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsMut_set_one_at(mut, 3, 0.0F),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    elements_check_bytes(type, copy.data, copy.len, &expected);
    test_structs_arrays_ArrayFieldsBuf_free(&copy);

    // and alike by a view mut of the C value, of a buf and of a mut
    test_structs_arrays_ArrayFields native = elements_arrays();
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_from_value(&arrays, &buf));
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_from_value(&arrays, &copy));
    elements_set_header(test_structs_arrays_ArrayFields_view_mut(&native));
    elements_set_header(test_structs_arrays_ArrayFieldsBuf_view_mut(&buf));
    mut = test_structs_arrays_ArrayFieldsBuf_mut(&copy);
    elements_set_header(test_structs_arrays_ArrayFieldsMut_view_mut(mut));
    elements_check_same(type, &native, &expected);
    elements_check_bytes(type, buf.data, buf.len, &expected);
    elements_check_bytes(type, copy.data, copy.len, &expected);
    test_structs_arrays_ArrayFieldsBuf_free(&buf);
    test_structs_arrays_ArrayFieldsBuf_free(&copy);

    // an element of a list or an array in the tail is set by writing the field again
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_from_value(&arrays, &buf));
    uint32_t nines[2] = {9, 9};
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_set_six_at(&buf, 1, nines));
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_set_seven_at(&buf, 0, support_string("long text")));
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsBuf_set_six_at(&buf, 2, nines),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsBuf_set_seven_at(&buf, 2, support_string("")),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsBuf_set_seven_at(&buf, 1, elements_bad),
        PP_ERROR_INVALID_UTF8
    );
    uint32_t pairs[2][2] = {{1, 2}, {9, 9}};
    expected = elements_arrays();
    expected.six.data = pairs;
    expected.seven[0] = support_string("long text");
    elements_check_bytes(type, buf.data, buf.len, &expected);
    test_structs_arrays_ArrayFieldsBuf_free(&buf);
}

/** An absent array has no elements, and an absent map gets its first entry. */
static void test_optional_elements(void) {
    const pp_type *type = &test_structs_arrays_ArrayFields_type;
    test_structs_arrays_ArrayFields arrays = elements_arrays();

    // an absent array has no elements in any form
    test_structs_arrays_ArrayFields native = elements_arrays();
    test_structs_arrays_ArrayFieldsViewMut view = test_structs_arrays_ArrayFields_view_mut(&native);
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsViewMut_set_five_at(view, 0, 1),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    test_structs_arrays_ArrayFieldsBuf buf = {NULL, 0, 0};
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_from_value(&arrays, &buf));
    test_structs_arrays_ArrayFieldsMut mut = test_structs_arrays_ArrayFieldsBuf_mut(&buf);
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsMut_set_five_at(mut, 0, 1),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsBuf_set_five_at(&buf, 0, 1),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    uint8_t one[] = {1};
    test_List_u8 list = {one, 1};
    CHECK_ERROR(
        test_structs_arrays_ArrayFieldsBuf_set_eight_at(&buf, 0, &list),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    elements_check_bytes(type, buf.data, buf.len, &arrays);
    test_structs_arrays_ArrayFieldsBuf_free(&buf);

    // an element of a present array is set in every form
    uint8_t two[] = {2};
    uint8_t sevens[] = {7, 7};
    test_structs_arrays_ArrayFields present = elements_arrays();
    present.five = (test_Option_Array4_u16){true, {1, 2, 3, 4}};
    present.eight.present = true;
    present.eight.value[0] = (test_List_u8){one, 1};
    present.eight.value[1] = (test_List_u8){two, 1};
    test_structs_arrays_ArrayFields expected = present;
    expected.five.value[1] = 9;
    expected.eight.value[0] = (test_List_u8){sevens, 2};
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_from_value(&present, &buf));
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_set_five_at(&buf, 1, 9));
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_set_eight_at(&buf, 0, &expected.eight.value[0]));
    elements_check_bytes(type, buf.data, buf.len, &expected);
    test_structs_arrays_ArrayFieldsBuf_free(&buf);

    // the element that is in the header is set through a view mut too
    native = present;
    CHECK_OK(test_structs_arrays_ArrayFieldsBuf_from_value(&present, &buf));
    test_structs_arrays_ArrayFieldsViewMut views[] = {
        test_structs_arrays_ArrayFields_view_mut(&native),
        test_structs_arrays_ArrayFieldsBuf_view_mut(&buf),
    };
    for (size_t i = 0; i < 2; i++) {
        CHECK_OK(test_structs_arrays_ArrayFieldsViewMut_set_five_at(views[i], 1, 9));
        CHECK_ERROR(
            test_structs_arrays_ArrayFieldsViewMut_set_five_at(views[i], 4, 9),
            PP_ERROR_INDEX_OUT_OF_RANGE
        );
    }
    CHECK(native.five.value[1] == 9);
    elements_check_bytes(type, buf.data, buf.len, &native);
    test_structs_arrays_ArrayFieldsBuf_free(&buf);

    // an absent map gets its first entry, and a key is never removed from it
    const pp_type *maps = &test_structs_maps_MapFields_type;
    test_structs_maps_MapFields absent;
    memset(&absent, 0, sizeof absent);
    test_structs_maps_MapFieldsBuf map_buf = {NULL, 0, 0};
    CHECK_OK(test_structs_maps_MapFieldsBuf_from_value(&absent, &map_buf));
    pp_uuid key = {{1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16}};
    float value[2] = {1.0F, 2.0F};
    bool removed = true;
    CHECK_OK(test_structs_maps_MapFieldsBuf_remove_six_entry(&map_buf, key, &removed));
    CHECK(!removed);
    elements_check_bytes(maps, map_buf.data, map_buf.len, &absent);
    CHECK_OK(test_structs_maps_MapFieldsBuf_set_six_entry(&map_buf, key, value));
    test_Map_uuid_Array2_f32_Entry entry = {key, {1.0F, 2.0F}};
    test_structs_maps_MapFields with_entry = absent;
    with_entry.six = (test_Option_Map_uuid_Array2_f32){true, {&entry, 1}};
    elements_check_bytes(maps, map_buf.data, map_buf.len, &with_entry);
    test_structs_maps_MapFieldsBuf_free(&map_buf);
}

/** A key is added to a map in order, and a key that is there gets the new value or is removed. */
static void test_map_entries(void) {
    const pp_type *type = &test_structs_maps_MapFields_type;
    test_Map_u32_u64_Entry ones[] = {{1, 10}, {3, 30}};
    test_Map_string_string_Entry twos[] = {{{"b", 1}, {"x", 1}}};
    test_Map_u32_structs_empty_Empty_Entry sevens[] = {{4, {0}}};
    test_structs_maps_MapFields native;
    memset(&native, 0, sizeof native);
    native.one = (test_Map_u32_u64){ones, 2};
    native.two = (test_Map_string_string){twos, 1};
    native.seven = (test_Map_u32_structs_empty_Empty){sevens, 1};
    test_structs_maps_MapFieldsBuf buf = {NULL, 0, 0};
    CHECK_OK(test_structs_maps_MapFieldsBuf_from_value(&native, &buf));

    // a key is added in order, and a key that is there gets the new value
    test_Map_u32_u64_Entry added[] = {{2, 20}, {3, 33}, {0, 0}, {9, UINT64_MAX}};
    for (size_t i = 0; i < 4; i++) {
        CHECK_OK(test_structs_maps_MapFieldsBuf_set_one_entry(&buf, added[i].key, added[i].value));
    }
    CHECK_OK(
        test_structs_maps_MapFieldsBuf_set_two_entry(&buf, support_string("a"), support_string("y"))
    );
    test_structs_nested_Point point = {1, 2};
    test_structs_types_SpecialTypes special = {{{1}}, {"v", 1}};
    CHECK_OK(test_structs_maps_MapFieldsBuf_set_three_entry(&buf, &point, &special));
    test_structs_empty_Empty empty = {0};
    CHECK_OK(test_structs_maps_MapFieldsBuf_set_seven_entry(&buf, 2, &empty));
    test_Map_u32_u64_Entry expected_ones[] = {{0, 0}, {1, 10}, {2, 20}, {3, 33}, {9, UINT64_MAX}};
    test_Map_string_string_Entry expected_twos[] = {{{"a", 1}, {"y", 1}}, {{"b", 1}, {"x", 1}}};
    test_Map_structs_nested_Point_structs_types_SpecialTypes_Entry threes[] = {{point, special}};
    test_Map_u32_structs_empty_Empty_Entry expected_sevens[] = {{2, {0}}, {4, {0}}};
    test_structs_maps_MapFields expected = native;
    expected.one = (test_Map_u32_u64){expected_ones, 5};
    expected.two = (test_Map_string_string){expected_twos, 2};
    expected.three = (test_Map_structs_nested_Point_structs_types_SpecialTypes){threes, 1};
    expected.seven = (test_Map_u32_structs_empty_Empty){expected_sevens, 2};
    elements_check_bytes(type, buf.data, buf.len, &expected);

    // a removed key is gone, and a key that isn't there changes nothing
    bool removed = false;
    CHECK_OK(test_structs_maps_MapFieldsBuf_remove_one_entry(&buf, 1, &removed));
    CHECK(removed);
    CHECK_OK(test_structs_maps_MapFieldsBuf_remove_one_entry(&buf, 5, &removed));
    CHECK(!removed);
    CHECK_OK(test_structs_maps_MapFieldsBuf_remove_two_entry(&buf, support_string("a"), &removed));
    CHECK(removed);
    CHECK_OK(test_structs_maps_MapFieldsBuf_remove_two_entry(&buf, support_string("b"), NULL));
    CHECK_OK(test_structs_maps_MapFieldsBuf_remove_two_entry(&buf, elements_bad, &removed));
    CHECK(!removed);
    test_Map_u32_u64_Entry left[] = {{0, 0}, {2, 20}, {3, 33}, {9, UINT64_MAX}};
    expected.one = (test_Map_u32_u64){left, 4};
    expected.two = (test_Map_string_string){NULL, 0};
    elements_check_bytes(type, buf.data, buf.len, &expected);

    // a key or a value that can't be encoded fails, and leaves the map as it was
    CHECK_ERROR(
        test_structs_maps_MapFieldsBuf_set_two_entry(&buf, elements_bad, support_string("z")),
        PP_ERROR_INVALID_UTF8
    );
    CHECK_ERROR(
        test_structs_maps_MapFieldsBuf_set_two_entry(&buf, support_string("z"), elements_bad),
        PP_ERROR_INVALID_UTF8
    );
    elements_check_bytes(type, buf.data, buf.len, &expected);
    test_structs_maps_MapFieldsBuf_free(&buf);
}

/** An element is added to a set in order, and an element that is there is found or removed. */
static void test_set_elements(void) {
    const pp_type *type = &test_structs_sets_SetFields_type;
    uint32_t ones[] = {1, 3};
    pp_string twos[] = {{"b", 1}};
    test_structs_sets_SetFields native;
    memset(&native, 0, sizeof native);
    native.one = (test_Set_u32){ones, 2};
    native.two = (test_Set_string){twos, 1};
    test_structs_sets_SetFieldsBuf buf = {NULL, 0, 0};
    CHECK_OK(test_structs_sets_SetFieldsBuf_from_value(&native, &buf));

    // an element is added in order once, and an absent set gets its first element
    bool added = false;
    CHECK_OK(test_structs_sets_SetFieldsBuf_add_one_element(&buf, 2, &added));
    CHECK(added);
    CHECK_OK(test_structs_sets_SetFieldsBuf_add_one_element(&buf, 3, &added));
    CHECK(!added);
    CHECK_OK(test_structs_sets_SetFieldsBuf_add_two_element(&buf, support_string("a"), NULL));
    pp_uuid id = {{7}};
    CHECK_OK(test_structs_sets_SetFieldsBuf_add_six_element(&buf, id, &added));
    CHECK(added);
    uint32_t expected_ones[] = {1, 2, 3};
    pp_string expected_twos[] = {{"a", 1}, {"b", 1}};
    test_structs_sets_SetFields expected = native;
    expected.one = (test_Set_u32){expected_ones, 3};
    expected.two = (test_Set_string){expected_twos, 2};
    expected.six = (test_Option_Set_uuid){true, {&id, 1}};
    elements_check_bytes(type, buf.data, buf.len, &expected);

    // a removed element is gone, and a set that is left empty stays present
    bool removed = false;
    CHECK_OK(test_structs_sets_SetFieldsBuf_remove_one_element(&buf, 1, &removed));
    CHECK(removed);
    CHECK_OK(test_structs_sets_SetFieldsBuf_remove_one_element(&buf, 5, &removed));
    CHECK(!removed);
    CHECK_OK(test_structs_sets_SetFieldsBuf_remove_six_element(&buf, id, &removed));
    CHECK(removed);
    expected.one = (test_Set_u32){expected_ones + 1, 2};
    expected.six = (test_Option_Set_uuid){true, {NULL, 0}};
    elements_check_bytes(type, buf.data, buf.len, &expected);

    // an element that can't be encoded fails to be added, and isn't in the set
    CHECK_ERROR(
        test_structs_sets_SetFieldsBuf_add_two_element(&buf, elements_bad, &added),
        PP_ERROR_INVALID_UTF8
    );
    CHECK(!added);
    CHECK_OK(test_structs_sets_SetFieldsBuf_remove_two_element(&buf, elements_bad, &removed));
    CHECK(!removed);
    elements_check_bytes(type, buf.data, buf.len, &expected);
    test_structs_sets_SetFieldsBuf_free(&buf);
}

/** Checks the setters of the `first` value of the `type` with the parts of the `second`. */
static void elements_check_pair(const pp_type *type, const void *first, const void *second) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes a = {NULL, 0};
    pp_bytes b = {NULL, 0};
    if (CHECK_OK(pp_encode_arena(type, first, &arena, &a)) &&
        CHECK_OK(pp_encode_arena(type, second, &arena, &b))) {
        support_check_setters(type, a, b);
    }
    pp_arena_free(&arena);
}

/** A bit is added to and removed from each index of a set and of the values of a map. */
static void test_bit_elements(void) {
    bool bits[] = {false, true};
    const test_Set_bool sets[] = {{NULL, 0}, {bits, 1}, {bits + 1, 1}, {bits, 2}};
    for (size_t i = 0; i < 4; i++) {
        for (size_t j = 0; j < 4; j++) {
            test_structs_sets_SetFields first;
            memset(&first, 0, sizeof first);
            first.eight = sets[i];
            test_structs_sets_SetFields second = first;
            second.eight = sets[j];
            elements_check_pair(&test_structs_sets_SetFields_type, &first, &second);
        }
    }

    // the keys of the second map are before, between and after the ones of the first
    elements_bit_entry odd[17];
    elements_bit_entry even[18];
    for (uint8_t i = 0; i < 18; i++) {
        even[i] = (elements_bit_entry){(uint8_t)(2 * i), i % 3 == 0};
        if (i < 17) {
            odd[i] = (elements_bit_entry){(uint8_t)(2 * i + 1), i % 3 != 1};
        }
    }
    for (size_t len = 0; len <= 17; len++) {
        const elements_bits first = {{odd, len}};
        const elements_bits second = {{even, len + 1}};
        elements_check_pair(&elements_bits_type, &first, &second);
        elements_check_pair(&elements_bits_type, &first, &first);
    }
}

/** The element setters of a message buf, which are of its lists, its arrays, its sets and its maps. */
static void test_message_elements(void) {
    const pp_type *type = &test_messages_collections_Collections_type;
    test_messages_collections_Collections empty;
    memset(&empty, 0, sizeof empty);
    test_messages_collections_CollectionsBuf buf = {NULL, 0, 0};
    CHECK_OK(test_messages_collections_CollectionsBuf_from_value(&empty, &buf));

    // an absent field has no elements, and an absent map gets its first entry
    CHECK_ERROR(
        test_messages_collections_CollectionsBuf_set_one_at(&buf, 0, 1),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    CHECK_ERROR(
        test_messages_collections_CollectionsBuf_set_four_at(&buf, 0, 1),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    test_messages_collections_Entry entry;
    memset(&entry, 0, sizeof entry);
    CHECK_ERROR(
        test_messages_collections_CollectionsBuf_set_nine_at(&buf, 0, &entry),
        PP_ERROR_INDEX_OUT_OF_RANGE
    );
    CHECK_OK(
        test_messages_collections_CollectionsBuf_set_seven_entry(&buf, support_string("k"), 5)
    );

    uint32_t ones[] = {1, 2, 3};
    test_List_u32 one = {ones, 3};
    CHECK_OK(test_messages_collections_CollectionsBuf_set_one(&buf, &one));
    CHECK_OK(test_messages_collections_CollectionsBuf_set_one_at(&buf, 2, 9));
    pp_string twos[] = {{"a", 1}, {"b", 1}};
    test_List_string two = {twos, 2};
    CHECK_OK(test_messages_collections_CollectionsBuf_set_two(&buf, &two));
    CHECK_OK(test_messages_collections_CollectionsBuf_set_two_at(&buf, 0, support_string("long")));
    test_List_messages_collections_Entry three = {&entry, 1};
    CHECK_OK(test_messages_collections_CollectionsBuf_set_three(&buf, &three));
    test_messages_collections_Entry set_entry = entry;
    set_entry.key = (test_Option_string){true, {"e", 1}};
    set_entry.value = (test_Option_u32){true, 4};
    CHECK_OK(test_messages_collections_CollectionsBuf_set_three_at(&buf, 0, &set_entry));
    uint16_t fours[] = {1, 2, 3};
    CHECK_OK(test_messages_collections_CollectionsBuf_set_four(&buf, fours));
    CHECK_OK(test_messages_collections_CollectionsBuf_set_four_at(&buf, 1, 7));
    bool added = false;
    CHECK_OK(test_messages_collections_CollectionsBuf_add_ten_element(&buf, &set_entry, &added));
    CHECK(added);
    CHECK_OK(test_messages_collections_CollectionsBuf_add_ten_element(&buf, &set_entry, &added));
    CHECK(!added);

    uint32_t expected_ones[] = {1, 2, 9};
    pp_string expected_twos[] = {{"long", 4}, {"b", 1}};
    test_Map_string_u32_Entry sevens[] = {{{"k", 1}, 5}};
    test_messages_collections_Collections expected = empty;
    expected.one = (test_Option_List_u32){true, {expected_ones, 3}};
    expected.two = (test_Option_List_string){true, {expected_twos, 2}};
    expected.three = (test_Option_List_messages_collections_Entry){true, {&set_entry, 1}};
    expected.four = (test_Option_Array3_u16){true, {1, 7, 3}};
    expected.seven = (test_Option_Map_string_u32){true, {sevens, 1}};
    expected.ten = (test_Option_Set_messages_collections_Entry){true, {&set_entry, 1}};
    elements_check_bytes(type, buf.data, buf.len, &expected);

    // removing the last entry or element leaves an empty map or set
    bool removed = false;
    CHECK_OK(test_messages_collections_CollectionsBuf_remove_seven_entry(
        &buf,
        support_string("k"),
        &removed
    ));
    CHECK(removed);
    CHECK_OK(
        test_messages_collections_CollectionsBuf_remove_ten_element(&buf, &set_entry, &removed)
    );
    CHECK(removed);
    expected.seven = (test_Option_Map_string_u32){true, {NULL, 0}};
    expected.ten = (test_Option_Set_messages_collections_Entry){true, {NULL, 0}};
    elements_check_bytes(type, buf.data, buf.len, &expected);
    test_messages_collections_CollectionsBuf_free(&buf);
}

/** The trees of a chain, each holding the next as its one child, and the last holding none. */
static test_structs_lists_Tree elements_trees[PP_MAX_NESTED_LEVELS + 1];

/** Gets a tree of the `depth`, from the chain of trees. */
static test_structs_lists_Tree *elements_tree(size_t depth) {
    for (size_t i = 0; i < PP_MAX_NESTED_LEVELS + 1; i++) {
        elements_trees[i].value = (uint32_t)i;
        elements_trees[i].children = (test_List_structs_lists_Tree){NULL, 0};
        if (i < PP_MAX_NESTED_LEVELS) {
            elements_trees[i].children = (test_List_structs_lists_Tree){&elements_trees[i + 1], 1};
        }
    }
    return &elements_trees[PP_MAX_NESTED_LEVELS + 1 - depth];
}

/** An element that is set in a list is a level below the first, like its field. */
static void test_element_levels(void) {
    const pp_type *type = &test_structs_lists_Tree_type;
    test_structs_lists_TreeBuf buf = {NULL, 0, 0};
    CHECK_OK(test_structs_lists_TreeBuf_from_value(elements_tree(2), &buf));
    CHECK_OK(test_structs_lists_TreeBuf_set_children_at(&buf, 0, elements_tree(1)));
    test_structs_lists_Tree root = *elements_tree(2);
    root.children.data = elements_tree(1);
    elements_check_bytes(type, buf.data, buf.len, &root);

    CHECK_OK(
        test_structs_lists_TreeBuf_set_children_at(&buf, 0, elements_tree(PP_MAX_NESTED_LEVELS - 1))
    );
    root.children.data = elements_tree(PP_MAX_NESTED_LEVELS - 1);
    elements_check_bytes(type, buf.data, buf.len, &root);
    CHECK_ERROR(
        test_structs_lists_TreeBuf_set_children_at(&buf, 0, elements_tree(PP_MAX_NESTED_LEVELS)),
        PP_ERROR_NESTED_TOO_DEEP
    );
    elements_check_bytes(type, buf.data, buf.len, &root);
    test_structs_lists_TreeBuf_free(&buf);
}

/** A view mut sets the fixed-size fields of a C value, a buf and a mut alike, with their boxes. */
static void test_view_mut_fields(void) {
    const pp_type *type = &test_boxing_BoxedFields_type;
    test_boxing_Point point = {1, 2};
    uint16_t threes[3] = {1, 2, 3};
    pp_string fours[2] = {{"a", 1}, {"b", 1}};
    test_boxing_BoxedFields value = {&point, NULL, threes, fours, test_boxing_Color_Red};
    test_boxing_BoxedFieldsBuf buf = {NULL, 0, 0};
    test_boxing_BoxedFieldsBuf copy = {NULL, 0, 0};
    CHECK_OK(test_boxing_BoxedFieldsBuf_from_value(&value, &buf));
    CHECK_OK(test_boxing_BoxedFieldsBuf_from_value(&value, &copy));
    uint16_t native_threes[3] = {1, 2, 3};
    test_boxing_BoxedFields native = value;
    native.three = native_threes;
    test_boxing_BoxedFieldsViewMut views[] = {
        test_boxing_BoxedFields_view_mut(&native),
        test_boxing_BoxedFieldsBuf_view_mut(&buf),
        test_boxing_BoxedFieldsMut_view_mut(test_boxing_BoxedFieldsBuf_mut(&copy)),
    };

    // a boxed field of the C value keeps the pointer, and an encoded one copies the value
    test_boxing_Point one = {3, 4};
    test_boxing_Point two = {5, 6};
    uint16_t sevens[3] = {7, 7, 7};
    for (size_t i = 0; i < 3; i++) {
        CHECK_OK(test_boxing_BoxedFieldsViewMut_set_one(views[i], &one));
        CHECK_OK(test_boxing_BoxedFieldsViewMut_set_two(views[i], &two));
        CHECK_OK(test_boxing_BoxedFieldsViewMut_set_three_at(views[i], 2, 9));
        CHECK_ERROR(
            test_boxing_BoxedFieldsViewMut_set_three_at(views[i], 3, 9),
            PP_ERROR_INDEX_OUT_OF_RANGE
        );
    }
    CHECK(native.one == &one && native.two == &two && native_threes[2] == 9);
    uint16_t expected_threes[3] = {1, 2, 9};
    test_boxing_BoxedFields expected = {&one, &two, expected_threes, fours, test_boxing_Color_Red};
    elements_check_same(type, &native, &expected);
    elements_check_bytes(type, buf.data, buf.len, &expected);
    elements_check_bytes(type, copy.data, copy.len, &expected);

    // a field is cleared, and the whole array is set
    for (size_t i = 0; i < 3; i++) {
        CHECK_OK(test_boxing_BoxedFieldsViewMut_clear_two(views[i]));
        CHECK_OK(test_boxing_BoxedFieldsViewMut_set_three(views[i], sevens));
    }
    expected.two = NULL;
    expected.three = sevens;
    elements_check_same(type, &native, &expected);
    elements_check_bytes(type, buf.data, buf.len, &expected);
    elements_check_bytes(type, copy.data, copy.len, &expected);
    test_boxing_BoxedFieldsBuf_free(&buf);
    test_boxing_BoxedFieldsBuf_free(&copy);
}

/** A view mut checks a value like a mut does, and leaves the C value as it was when it fails. */
static void test_view_mut_errors(void) {
    const pp_type *type = &test_time_of_day_TimeOfDayFields_type;
    test_time_of_day_TimeOfDayFields value;
    memset(&value, 0, sizeof value);
    value.one = 1;
    value.four[1] = 2;
    test_time_of_day_TimeOfDayFields native = value;
    test_time_of_day_TimeOfDayFieldsBuf buf = {NULL, 0, 0};
    CHECK_OK(test_time_of_day_TimeOfDayFieldsBuf_from_value(&value, &buf));
    test_time_of_day_TimeOfDayFieldsViewMut views[] = {
        test_time_of_day_TimeOfDayFields_view_mut(&native),
        test_time_of_day_TimeOfDayFieldsBuf_view_mut(&buf),
    };
    pp_timeofday day = 86400000000000ULL;
    pp_timeofday days[2] = {0, day};
    for (size_t i = 0; i < 2; i++) {
        test_time_of_day_TimeOfDayFieldsViewMut view = views[i];
        CHECK_ERROR(
            test_time_of_day_TimeOfDayFieldsViewMut_set_one(view, day),
            PP_ERROR_INVALID_TIME_OF_DAY
        );
        CHECK_ERROR(
            test_time_of_day_TimeOfDayFieldsViewMut_set_two(view, day),
            PP_ERROR_INVALID_TIME_OF_DAY
        );
        CHECK_ERROR(
            test_time_of_day_TimeOfDayFieldsViewMut_set_four(view, days),
            PP_ERROR_INVALID_TIME_OF_DAY
        );
        CHECK_ERROR(
            test_time_of_day_TimeOfDayFieldsViewMut_set_four_at(view, 0, day),
            PP_ERROR_INVALID_TIME_OF_DAY
        );
        CHECK_ERROR(
            test_time_of_day_TimeOfDayFieldsViewMut_set_four_at(view, 2, day),
            PP_ERROR_INDEX_OUT_OF_RANGE
        );
    }
    elements_check_same(type, &native, &value);
    elements_check_bytes(type, buf.data, buf.len, &value);
    test_time_of_day_TimeOfDayFieldsBuf_free(&buf);
}

const test_case element_tests[] = {
    {"array_elements", test_array_elements},
    {"optional_elements", test_optional_elements},
    {"map_entries", test_map_entries},
    {"set_elements", test_set_elements},
    {"bit_elements", test_bit_elements},
    {"message_elements", test_message_elements},
    {"element_levels", test_element_levels},
    {"view_mut_fields", test_view_mut_fields},
    {"view_mut_errors", test_view_mut_errors},
};

const size_t element_test_count = sizeof element_tests / sizeof element_tests[0];
