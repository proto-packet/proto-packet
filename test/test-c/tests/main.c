#include "tests.h"

int main(void) {
    support_run("vectors", vector_tests, vector_test_count);
    support_run("structs", struct_tests, struct_test_count);
    support_run("messages", message_tests, message_test_count);
    support_run("variants", variant_tests, variant_test_count);
    support_run("enums", enum_tests, enum_test_count);
    support_run("levels", level_tests, level_test_count);
    support_run("names", name_tests, name_test_count);
    support_run("numbers", number_tests, number_test_count);
    support_run("json", json_tests, json_test_count);
    support_run("memory", memory_tests, memory_test_count);
    support_run("services", service_tests, service_test_count);
    support_run("forms", form_tests, form_test_count);
    support_run("fields", field_tests, field_test_count);
    support_run("builders", builder_tests, builder_test_count);
    support_run("elements", element_tests, element_test_count);
    support_run("dependencies", dependency_tests, dependency_test_count);
    int failures = support_failures();
    (void)printf("%d failed checks\n", failures);
    return failures == 0 ? 0 : 1;
}
