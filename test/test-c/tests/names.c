#include "tests.h"

#include "packet.h"

/** A struct and a field renamed in C have their new names, and their schema names in JSON. */
static void test_renames(void) {
    names_Vec2 point = {1, 2, 3};
    point.first = 4;
    point.int_ = 5;
    point.errno_ = 6;
    char json[128];
    size_t len;
    CHECK_OK(names_Vec2_write_json(&point, json, sizeof json, &len));
    CHECK(strcmp(json, "{\"x\":4,\"int\":5,\"errno\":6}") == 0);
    CHECK(strcmp(names_Vec2_type.name, "names.Point") == 0);
    names_Camel camel = {7};
    CHECK(camel.foo_bar == 7);
    CHECK_OK(names_Camel_write_json(&camel, json, sizeof json, &len));
    CHECK(strcmp(json, "{\"fooBar\":7}") == 0);
}

/** A field named like the unknown fields of a message has a `_`. */
static void test_message_members(void) {
    names_Labels labels = {0};
    labels.unknown_fields_.present = true;
    labels.unknown_fields_.value = 1;
    labels.title.present = true;
    labels.title.value = support_string("a");
    char json[128];
    size_t len;
    CHECK_OK(names_Labels_write_json(&labels, json, sizeof json, &len));
    CHECK(strcmp(json, "{\"unknown_fields\":1,\"name\":\"a\"}") == 0);
}

/** A case named like the tag or the unknown cases of a variant has a `_`, as has a keyword. */
static void test_variant_members(void) {
    names_Choice choice = {names_Choice_Tag, {0}};
    choice.tag_ = 1;
    char json[128];
    size_t len;
    CHECK_OK(names_Choice_write_json(&choice, json, sizeof json, &len));
    CHECK(strcmp(json, "{\"Tag\":1}") == 0);
    choice.tag = names_Choice_Int;
    choice.int_ = 2;
    CHECK_OK(names_Choice_write_json(&choice, json, sizeof json, &len));
    CHECK(strcmp(json, "{\"Number\":2}") == 0);
    choice.tag = names_Choice_Unknown;
    choice.unknown_ = support_string("u");
    CHECK_OK(names_Choice_write_json(&choice, json, sizeof json, &len));
    CHECK(strcmp(json, "{\"Unknown\":\"u\"}") == 0);
    choice.tag = names_Choice_Static;
    CHECK_OK(names_Choice_write_json(&choice, json, sizeof json, &len));
    CHECK(strcmp(json, "\"Static\"") == 0);
}

/** An enum and a case renamed in C have their new names, and their schema names in JSON. */
static void test_enum_renames(void) {
    names_Tone tone = names_Tone_Deep;
    char json[16];
    size_t len;
    CHECK(tone == 2 && names_Tone_Light == 1);
    CHECK_OK(names_Tone_write_json(&tone, json, sizeof json, &len));
    CHECK(strcmp(json, "\"Dark\"") == 0);
}

/** A type renamed in C has its new name, so it doesn't conflict with a type of the same C name. */
static void test_type_conflicts(void) {
    my_mod_Item item = {1};
    my_mod_ModItem mod_item = {2};
    CHECK(item.value == 1 && mod_item.value == 2);
    CHECK(strcmp(my_mod_Item_type.name, "my.mod.Item") == 0);
    CHECK(strcmp(my_mod_ModItem_type.name, "my_mod.Item") == 0);
    CHECK(packet_type_count == 10);
}

const test_case name_tests[] = {
    {"renames", test_renames},
    {"message_members", test_message_members},
    {"variant_members", test_variant_members},
    {"enum_renames", test_enum_renames},
    {"type_conflicts", test_type_conflicts},
};

const size_t name_test_count = sizeof name_tests / sizeof name_tests[0];
