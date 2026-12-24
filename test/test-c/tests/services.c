#include "tests.h"

#include "packet.h"

#include <arpa/inet.h>
#include <netinet/in.h>
#include <proto_packet_curl.h>
#include <proto_packet_microhttpd.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

/** The most bytes of a line of the service vectors, and of the bytes of a request or a response. */
#define SERVICES_MAX_LINE 1024

/** The media type of the body of an error. */
#define SERVICES_TEXT "text/plain; charset=utf-8"

/* Greeter */

/** Greets the name, and fails with `BadRequest` without one. */
static pp_error greeter_greet(
    void *state,
    void *context,
    const test_services_GreetRequest *request,
    pp_arena *arena,
    test_services_GreetResponse *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    if (!request->name.present) {
        return pp_service_fail(error, PP_REASON_BAD_REQUEST, NULL);
    }
    pp_string name = request->name.value;
    size_t len = name.len + 8;
    char *text = pp_arena_alloc(arena, len + 1, 1);
    if (text == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    const char *data = name.len == 0 ? "" : name.data;
    (void)snprintf(text, len + 1, "Hello, %.*s!", (int)name.len, data);
    response->greeting.present = true;
    response->greeting.value.data = text;
    response->greeting.value.len = len;
    return PP_OK;
}

/** Moves the point by one in both coordinates. */
static pp_error greeter_step(
    void *state,
    void *context,
    const test_structs_nested_Point *request,
    pp_arena *arena,
    test_structs_nested_Point *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    response->x = request->x + 1;
    response->y = request->y + 1;
    return PP_OK;
}

/** Gets the color with the tag number, or no color for 0. */
static pp_error greeter_color(
    void *state,
    void *context,
    const uint16_t *request,
    pp_arena *arena,
    test_Option_enums_colors_Color *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    response->present = *request != 0;
    response->value = *request;
    return PP_OK;
}

/** Adds the numbers. */
static pp_error greeter_sum(
    void *state,
    void *context,
    const test_List_u32 *request,
    pp_arena *arena,
    uint64_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    uint64_t sum = 0;
    for (size_t i = 0; i < request->len; i++) {
        sum += request->data[i];
    }
    *response = sum;
    return PP_OK;
}

/** The greeter of the tests. */
static const test_services_Greeter greeter = {
    NULL,
    greeter_greet,
    greeter_step,
    greeter_color,
    greeter_sum,
};

/* Names */

/** Adds 1. */
static pp_error keywords_type(
    void *state,
    void *context,
    const uint32_t *request,
    pp_arena *arena,
    uint32_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = *request + 1;
    return PP_OK;
}

/** Adds 2. */
static pp_error keywords_self(
    void *state,
    void *context,
    const uint32_t *request,
    pp_arena *arena,
    uint32_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = *request + 2;
    return PP_OK;
}

/** Adds 3. */
static pp_error keywords_handle(
    void *state,
    void *context,
    const uint32_t *request,
    pp_arena *arena,
    uint32_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = *request + 3;
    return PP_OK;
}

/** Adds 4. */
static pp_error keywords_new(
    void *state,
    void *context,
    const uint32_t *request,
    pp_arena *arena,
    uint32_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = *request + 4;
    return PP_OK;
}

/** The service with calls named like keywords and like functions of the tests. */
static const test_services_Names keywords = {
    .state = NULL,
    .type = keywords_type,
    .self = keywords_self,
    .handle = keywords_handle,
    .new_ = keywords_new,
};

/** Gets 100 times the number of the item. */
static pp_error items_price(
    void *state,
    void *context,
    const uint32_t *request,
    pp_arena *arena,
    uint64_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = (uint64_t)*request * 100;
    return PP_OK;
}

/** The items of the tests. */
static const test_sub_services_Items items = {.state = NULL, .price = items_price};

/** The carts of the tests, which have one more item than their numbers. */
static const test_sub_services_Carts carts = {.state = NULL, .count = keywords_type};

/** The service without calls of the tests. */
static const test_services_Silent silent = {NULL};

/* Adding Names */

/** Adds the number that is the `context`. */
static pp_error adding_call(
    void *state,
    void *context,
    const uint32_t *request,
    pp_arena *arena,
    uint32_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)arena;
    (void)error;
    *response = *request + *(const uint32_t *)context;
    return PP_OK;
}

/** The service of the tests with a context, which is the number its calls add to a request. */
static const test_services_Names adding =
    {NULL, adding_call, adding_call, adding_call, adding_call};

/**
 * Authorizes a call of `services.Names` whose key, the `Authorization` header, is its context.
 *
 * The `new` call needs a key of at least 100.
 */
static pp_error number_keys(
    void *state,
    const char *service,
    const char *call,
    const pp_http_request *request,
    pp_arena *arena,
    void **context,
    pp_service_error *error
) {
    (void)state;
    CHECK(strcmp(service, "services.Names") == 0);
    const char *key = pp_http_find_header(request, "authorization");
    if (key == NULL) {
        return pp_service_fail(error, PP_REASON_UNAUTHORIZED, NULL);
    }
    char *end = NULL;
    unsigned long number = strtoul(key, &end, 10);
    if (end == key || *end != '\0' || number > UINT32_MAX) {
        return pp_service_fail(error, PP_REASON_UNAUTHORIZED, NULL);
    }
    if (strcmp(call, "new") == 0 && number < 100) {
        return pp_service_fail(error, PP_REASON_FORBIDDEN, NULL);
    }
    uint32_t *found = pp_arena_alloc(arena, sizeof *found, _Alignof(uint32_t));
    if (found == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    *found = (uint32_t)number;
    *context = found;
    return PP_OK;
}

/* Failures */

/** How a call of a failing service fails: its result, and its error when it is a service error. */
typedef struct failure {
    pp_error result;
    pp_service_error error;
} failure;

/** Fails as the `failure` that is the `state` says. */
static pp_error failing_call(
    void *state,
    void *context,
    const uint32_t *request,
    pp_arena *arena,
    uint32_t *response,
    pp_service_error *error
) {
    (void)context;
    (void)request;
    (void)arena;
    *response = 0;
    const failure *how = state;
    if (how->result == PP_ERROR_SERVICE) {
        return pp_service_fail(error, how->error.reason, how->error.message);
    }
    return how->result;
}

/** Greets with text that isn't UTF-8, which can't be encoded. */
static pp_error greet_badly(
    void *state,
    void *context,
    const test_services_GreetRequest *request,
    pp_arena *arena,
    test_services_GreetResponse *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)request;
    (void)arena;
    (void)error;
    response->greeting.present = true;
    response->greeting.value.data = "\xFF";
    response->greeting.value.len = 1;
    return PP_OK;
}

/* Lookup */

/** Gets the request and 2. */
static pp_error lookup_state(
    void *state,
    void *context,
    const uint8_t *request,
    pp_arena *arena,
    uint8_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = (uint8_t)(*request + 2);
    return PP_OK;
}

/** Gets the request. */
static pp_error lookup_context(
    void *state,
    void *context,
    const uint8_t *request,
    pp_arena *arena,
    uint8_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = *request;
    return PP_OK;
}

/** Gets the request and 1. */
static pp_error lookup_int(
    void *state,
    void *context,
    const uint8_t *request,
    pp_arena *arena,
    uint8_t *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = (uint8_t)(*request + 1);
    return PP_OK;
}

/** Gets the request. */
static pp_error lookup_find(
    void *state,
    void *context,
    const double *request,
    pp_arena *arena,
    double *response,
    pp_service_error *error
) {
    (void)state;
    (void)context;
    (void)arena;
    (void)error;
    *response = *request;
    return PP_OK;
}

/** The service renamed in C of the tests. */
static const names_Lookup lookup = {
    .state = NULL,
    .state_ = lookup_state,
    .context = lookup_context,
    .int_ = lookup_int,
    .find = lookup_find,
};

/* Support */

/** Checks if the `len` `bytes` are the `expected_len` bytes of the `expected`. */
static bool services_is_bytes(
    const void *bytes,
    size_t len,
    const void *expected,
    size_t expected_len
) {
    return len == expected_len && (len == 0 || memcmp(bytes, expected, len) == 0);
}

/** Checks if the `bytes` are the `text`. */
static bool services_is_text(pp_bytes bytes, const char *text) {
    return services_is_bytes(bytes.data, bytes.len, text, strlen(text));
}

/**
 * Checks that the `call` of the `service` with the `len` bytes of the `request` in the `format`
 * responds with the `expected_len` bytes of the `expected`.
 */
static void services_check_call(
    const pp_service *service,
    const char *call,
    pp_format format,
    const void *request,
    size_t len,
    const void *expected,
    size_t expected_len
) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes response;
    pp_service_error error;
    pp_error result =
        pp_service_handle(service, NULL, call, format, request, len, &arena, &response, &error);
    if (CHECK_OK(result)) {
        if (!CHECK(services_is_bytes(response.data, response.len, expected, expected_len))) {
            (void)fprintf(stderr, "  call: %s\n", call);
        }
    }
    pp_arena_free(&arena);
}

/** Checks that the JSON `call` of the `service` with the `request` responds with the `expected`. */
static void services_check_json_call(
    const pp_service *service,
    const char *call,
    const char *request,
    const char *expected
) {
    services_check_call(
        service,
        call,
        PP_FORMAT_JSON,
        request,
        strlen(request),
        expected,
        strlen(expected)
    );
}

/**
 * Checks that the `call` of the `service` with the `len` bytes of the `request` in the `format`
 * fails with the `reason` and the `message`.
 */
static void services_check_error(
    const pp_service *service,
    const char *call,
    pp_format format,
    const void *request,
    size_t len,
    pp_service_error_reason reason,
    const char *message
) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes response;
    pp_service_error error;
    pp_error result =
        pp_service_handle(service, NULL, call, format, request, len, &arena, &response, &error);
    if (CHECK_ERROR(result, PP_ERROR_SERVICE)) {
        bool is_message = message == NULL
            ? error.message == NULL
            : error.message != NULL && strcmp(error.message, message) == 0;
        if (!CHECK(error.reason == reason && is_message)) {
            const char *found = error.message == NULL ? "" : error.message;
            (void)fprintf(stderr, "  call: %s, error: %d %s\n", call, (int)error.reason, found);
        }
        CHECK(response.data == NULL && response.len == 0);
    }
    pp_arena_free(&arena);
}

/** Checks that the info has the `name` and the `count` `calls`. */
static void services_check_info(
    const pp_service_info *info,
    const char *name,
    const char *const *calls,
    size_t count
) {
    CHECK(strcmp(info->name, name) == 0);
    if (CHECK(info->count == count)) {
        for (size_t i = 0; i < count; i++) {
            CHECK(strcmp(info->calls[i].name, calls[i]) == 0);
        }
    }
}

/* Calls */

/** A service has its name in the schema, and the names of its calls in declaration order. */
static void test_names(void) {
    const char *const greeter_calls[] = {"greet", "step", "color", "sum"};
    services_check_info(&test_services_Greeter_info, "services.Greeter", greeter_calls, 4);
    const pp_service_call *calls = test_services_Greeter_info.calls;
    CHECK(calls[0].request == &test_services_GreetRequest_type);
    CHECK(calls[0].response == &test_services_GreetResponse_type);
    CHECK(calls[2].request == &pp_u16_type);
    CHECK(calls[2].response == &test_Option_enums_colors_Color_type);
    CHECK(calls[3].request == &test_List_u32_type && calls[3].response == &pp_u64_type);
    const char *const names_calls[] = {"type", "self", "handle", "new"};
    services_check_info(&test_services_Names_info, "services.Names", names_calls, 4);
    services_check_info(&test_services_Silent_info, "services.Silent", NULL, 0);
    CHECK(test_services_Silent_info.calls == NULL && test_services_Silent_info.call == NULL);
    pp_service service = test_services_Greeter_service(&greeter);
    CHECK(service.info == &test_services_Greeter_info && service.implementation == &greeter);
}

/** A call decodes its request, and encodes its response, which can be of any type. */
static void test_calls(void) {
    pp_arena arena;
    pp_arena_init(&arena);
    test_services_GreetRequest request = {{true, {"Ada", 3}}, {NULL, 0}};
    pp_bytes bytes;
    pp_bytes response;
    pp_service_error error;
    CHECK_OK(test_services_GreetRequest_encode_arena(&request, &arena, &bytes));
    CHECK_OK(test_services_Greeter_handle(
        &greeter,
        NULL,
        "greet",
        PP_FORMAT_BINARY,
        bytes.data,
        bytes.len,
        &arena,
        &response,
        &error
    ));
    test_services_GreetResponse greeting;
    if (CHECK_OK(
            test_services_GreetResponse_decode(response.data, response.len, &arena, &greeting)
        )) {
        pp_string text = greeting.greeting.value;
        CHECK(greeting.greeting.present && text.len == 11);
        CHECK(memcmp(text.data, "Hello, Ada!", 11) == 0);
    }
    pp_arena_free(&arena);

    pp_service service = test_services_Greeter_service(&greeter);
    const uint8_t point[] = {1, 0, 0, 0, 2, 0, 0, 0};
    const uint8_t stepped[] = {2, 0, 0, 0, 3, 0, 0, 0};
    services_check_call(&service, "step", PP_FORMAT_BINARY, point, 8, stepped, 8);

    // a response is any type, like a request: an optional enum is its tag number, or zero
    const uint8_t green[] = {2, 0};
    const uint8_t none[] = {0, 0};
    services_check_call(&service, "color", PP_FORMAT_BINARY, green, 2, green, 2);
    services_check_call(&service, "color", PP_FORMAT_BINARY, none, 2, none, 2);

    // a list is its elements
    const uint8_t numbers[] = {1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0};
    const uint8_t sum[] = {6, 0, 0, 0, 0, 0, 0, 0};
    services_check_call(&service, "sum", PP_FORMAT_BINARY, numbers, 12, sum, 8);
}

/** A call fails with a service error, with the text of why a request is bad as its message. */
static void test_errors(void) {
    pp_service service = test_services_Greeter_service(&greeter);
    const pp_format binary = PP_FORMAT_BINARY;

    // a call the service doesn't have, which is case-sensitive and isn't a reserved name
    services_check_error(&service, "missing", binary, NULL, 0, PP_REASON_NOT_FOUND, NULL);
    services_check_error(&service, "Greet", binary, NULL, 0, PP_REASON_NOT_FOUND, NULL);
    services_check_error(&service, "farewell", binary, NULL, 0, PP_REASON_NOT_FOUND, NULL);

    // a request that isn't valid for the call, with the reason it isn't as the message
    const uint8_t short_point[] = {1, 2, 3};
    services_check_error(
        &service,
        "step",
        binary,
        short_point,
        3,
        PP_REASON_BAD_REQUEST,
        "too short"
    );
    const uint8_t bad_name[] = {0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xFF};
    services_check_error(
        &service,
        "greet",
        binary,
        bad_name,
        11,
        PP_REASON_BAD_REQUEST,
        "invalid UTF-8"
    );

    // an error of the call itself
    services_check_error(&service, "greet", binary, NULL, 0, PP_REASON_BAD_REQUEST, NULL);

    pp_service silent_service = test_services_Silent_service(&silent);
    services_check_error(&silent_service, "anything", binary, NULL, 0, PP_REASON_NOT_FOUND, NULL);
}

/** A call fails with the error of its implementation, or of the response it can't encode. */
static void test_implementation_errors(void) {
    const uint8_t one[] = {1, 0, 0, 0};
    const pp_format binary = PP_FORMAT_BINARY;

    // a call whose function is `NULL`
    test_services_Greeter partial = {.step = greeter_step};
    pp_service service = test_services_Greeter_service(&partial);
    services_check_error(&service, "sum", binary, NULL, 0, PP_REASON_NOT_IMPLEMENTED, NULL);
    const uint8_t point[] = {1, 0, 0, 0, 2, 0, 0, 0};
    const uint8_t stepped[] = {2, 0, 0, 0, 3, 0, 0, 0};
    services_check_call(&service, "step", binary, point, 8, stepped, 8);

    // a service error passes through as it is
    failure how = {PP_ERROR_SERVICE, {PP_REASON_CONFLICT, "taken"}};
    test_services_Names failing = {&how, failing_call, failing_call, failing_call, failing_call};
    service = test_services_Names_service(&failing);
    services_check_error(&service, "type", binary, one, 4, PP_REASON_CONFLICT, "taken");

    // any other error fails as it is
    how.result = PP_ERROR_INVALID_UTF8;
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes response;
    pp_service_error error;
    CHECK_ERROR(
        pp_service_handle(&service, NULL, "type", binary, one, 4, &arena, &response, &error),
        PP_ERROR_INVALID_UTF8
    );
    pp_arena_free(&arena);

    // a response that can't be encoded fails as 500 without leaking the internal reason
    test_services_Greeter bad = greeter;
    bad.greet = greet_badly;
    service = test_services_Greeter_service(&bad);
    const char *name = "{\"name\":\"Ada\"}";
    services_check_error(
        &service,
        "greet",
        PP_FORMAT_JSON,
        name,
        strlen(name),
        PP_REASON_INTERNAL_SERVER_ERROR,
        NULL
    );
}

/** A call fails as it is when the arena or an argument is missing. */
static void test_call_memory(void) {
    pp_service service = test_services_Greeter_service(&greeter);
    const uint8_t point[] = {1, 0, 0, 0, 2, 0, 0, 0};
    const pp_format binary = PP_FORMAT_BINARY;
    pp_bytes response;
    pp_service_error error;

    // a request that the arena has no memory for is not a bad request
    _Alignas(max_align_t) uint8_t buffer[8];
    pp_arena arena;
    pp_arena_init_buffer(&arena, buffer, sizeof buffer);
    CHECK_ERROR(
        pp_service_handle(&service, NULL, "step", binary, point, 8, &arena, &response, &error),
        PP_ERROR_OUT_OF_MEMORY
    );
    CHECK_ERROR(
        pp_service_handle(&service, NULL, "step", binary, point, 8, NULL, &response, &error),
        PP_ERROR_NULL
    );
    CHECK_ERROR(
        pp_service_handle(&service, NULL, NULL, binary, point, 8, &arena, &response, &error),
        PP_ERROR_NULL
    );
    CHECK_ERROR(
        pp_service_handle(NULL, NULL, "step", binary, point, 8, &arena, &response, &error),
        PP_ERROR_NULL
    );
    CHECK_ERROR(pp_service_fail(NULL, PP_REASON_CONFLICT, NULL), PP_ERROR_NULL);
}

/** A JSON call reads its request, and writes its response, in the JSON of the types. */
static void test_json_calls(void) {
    pp_service service = test_services_Greeter_service(&greeter);
    services_check_json_call(
        &service,
        "greet",
        "{\"name\":\"Ada\"}",
        "{\"greeting\":\"Hello, Ada!\"}"
    );
    services_check_json_call(&service, "step", "{\"x\":1,\"y\":2}", "{\"x\":2,\"y\":3}");
    services_check_json_call(&service, "color", "2", "\"Green\"");
    services_check_json_call(&service, "color", "0", "null");

    // a `u64` is text
    services_check_json_call(&service, "sum", "[1,2,3]", "\"6\"");

    // a request that isn't a value of the type
    const char *missing = "{\"x\":1}";
    services_check_error(
        &service,
        "step",
        PP_FORMAT_JSON,
        missing,
        strlen(missing),
        PP_REASON_BAD_REQUEST,
        "a JSON object is missing a field"
    );
    services_check_error(
        &service,
        "sum",
        PP_FORMAT_JSON,
        "[1,",
        3,
        PP_REASON_BAD_REQUEST,
        "invalid JSON"
    );
}

/** A float is read as the nearest one, so it reads back from the JSON it is written as. */
static void test_json_floats(void) {
    double value = 6.55e78;
    char json[64];
    size_t len;
    CHECK_OK(pp_write_json(&pp_f64_type, &value, json, sizeof json, &len));
    pp_service service = names_Lookup_service(&lookup);
    services_check_call(&service, "get", PP_FORMAT_JSON, json, len, json, len);
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes response;
    pp_service_error error;
    double read = 0;
    const uint8_t *request = (const uint8_t *)json;
    CHECK_OK(pp_service_handle(
        &service,
        NULL,
        "get",
        PP_FORMAT_JSON,
        request,
        len,
        &arena,
        &response,
        &error
    ));
    CHECK_OK(pp_read_json(&pp_f64_type, (const char *)response.data, response.len, &arena, &read));
    CHECK(read == value);
    pp_arena_free(&arena);
}

/** A format has a name and a media type, and is found from either. */
static void test_formats(void) {
    const pp_format formats[] = {PP_FORMAT_BINARY, PP_FORMAT_JSON};
    for (size_t i = 0; i < 2; i++) {
        pp_format found = PP_FORMAT_JSON;
        const char *name = pp_format_name(formats[i]);
        CHECK(pp_format_from_name(name, strlen(name), &found) && found == formats[i]);
        const char *media_type = pp_format_media_type(formats[i]);
        found = PP_FORMAT_JSON;
        CHECK(pp_format_from_media_type(media_type, strlen(media_type), &found));
        CHECK(found == formats[i]);
    }
    CHECK(strcmp(pp_format_name(PP_FORMAT_JSON), "json") == 0);
    CHECK(strcmp(pp_format_media_type(PP_FORMAT_BINARY), "application/octet-stream") == 0);
    pp_format found = PP_FORMAT_BINARY;
    CHECK(!pp_format_from_name("yml", 3, &found));
    CHECK(!pp_format_from_name("JSON", 4, &found));
    CHECK(!pp_format_from_name("jsonx", 5, &found) && found == PP_FORMAT_BINARY);
    const char *media_type = "Application/JSON; charset=utf-8";
    CHECK(pp_format_from_media_type(media_type, strlen(media_type), &found));
    CHECK(found == PP_FORMAT_JSON);
    found = PP_FORMAT_BINARY;
    CHECK(pp_format_from_media_type(" application/json ", 18, &found) && found == PP_FORMAT_JSON);
    CHECK(!pp_format_from_media_type("text/plain", 10, &found));
    CHECK(!pp_format_from_media_type("", 0, &found));

    // a value that isn't a format has no name, and isn't supported by a call
    // NOLINTNEXTLINE(clang-analyzer-optin.core.EnumCastOutOfRange)
    const pp_format other = (pp_format)7;
    CHECK(pp_format_name(other) == NULL && pp_format_media_type(other) == NULL);
    pp_service service = test_services_Greeter_service(&greeter);
    services_check_error(&service, "sum", other, NULL, 0, PP_REASON_UNSUPPORTED_MEDIA_TYPE, NULL);
}

/** A call named like a keyword or a function has the name in the schema, and a C name. */
static void test_calls_named_like_keywords(void) {
    pp_service service = test_services_Names_service(&keywords);
    const char *const calls[] = {"type", "self", "handle", "new"};
    for (uint8_t i = 0; i < 4; i++) {
        const uint8_t request[] = {1, 0, 0, 0};
        const uint8_t response[] = {(uint8_t)(i + 2), 0, 0, 0};
        services_check_call(&service, calls[i], PP_FORMAT_BINARY, request, 4, response, 4);
    }
}

/** A service and a call renamed in C keep their names in the schema. */
static void test_renames(void) {
    const char *const calls[] = {"state", "context", "int", "get"};
    services_check_info(&names_Lookup_info, "names.Finder", calls, 4);
    pp_service service = names_Lookup_service(&lookup);
    const uint8_t seven[] = {7};
    const uint8_t eight[] = {8};
    const uint8_t nine[] = {9};
    services_check_call(&service, "state", PP_FORMAT_BINARY, seven, 1, nine, 1);
    services_check_call(&service, "context", PP_FORMAT_BINARY, seven, 1, seven, 1);
    services_check_call(&service, "int", PP_FORMAT_BINARY, seven, 1, eight, 1);
    services_check_json_call(&service, "get", "1.5", "1.5");
    services_check_error(&service, "find", PP_FORMAT_BINARY, NULL, 0, PP_REASON_NOT_FOUND, NULL);
}

/* Vectors */

/** Finds the test service with the `name`, or `NULL`. */
static const pp_service *services_named(
    const pp_service *services,
    size_t count,
    const char *name
) {
    for (size_t i = 0; i < count; i++) {
        if (strcmp(services[i].info->name, name) == 0) {
            return &services[i];
        }
    }
    return NULL;
}

/** Gets the bytes of the `text` of a vector in the `format`, and their number. */
static size_t services_vector_bytes(pp_format format, const char *text, uint8_t *bytes) {
    if (format == PP_FORMAT_BINARY) {
        return support_from_hex(text, bytes, SERVICES_MAX_LINE);
    }
    size_t len = strlen(text);
    for (size_t i = 0; i < len; i++) {
        bytes[i] = (uint8_t)text[i];
    }
    return len;
}

/** Checks the vector of the `call` of the `service`, with its `request` and its `response` or `status`. */
static void services_check_vector(
    const pp_service *service,
    const char *call,
    pp_format format,
    const char *request,
    const char *response,
    long status
) {
    static uint8_t request_bytes[SERVICES_MAX_LINE];
    static uint8_t response_bytes[SERVICES_MAX_LINE];
    size_t request_len = services_vector_bytes(format, request, request_bytes);
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes found;
    pp_service_error error;
    pp_error result = pp_service_handle(
        service,
        NULL,
        call,
        format,
        request_bytes,
        request_len,
        &arena,
        &found,
        &error
    );
    bool is_expected = false;
    if (response == NULL) {
        is_expected = result == PP_ERROR_SERVICE && (long)error.reason == status;
    } else {
        size_t len = services_vector_bytes(format, response, response_bytes);
        is_expected =
            result == PP_OK && services_is_bytes(found.data, found.len, response_bytes, len);
    }
    if (!CHECK(is_expected)) {
        (void)fprintf(
            stderr,
            "  vector: %s %s %s %s\n",
            service->info->name,
            call,
            pp_format_name(format),
            request
        );
    }
    pp_arena_free(&arena);
}

/** Checks each call of the test services that the test project of each language checks too. */
static void test_vectors(void) {
    FILE *file = fopen(PACKET_SERVICE_VECTORS, "r");
    if (!CHECK(file != NULL)) {
        return;
    }
    const pp_service services[] = {
        test_services_Greeter_service(&greeter),
        test_services_Names_service(&keywords),
        test_services_Silent_service(&silent),
    };
    static char line[SERVICES_MAX_LINE];
    size_t count = 0;
    while (fgets(line, SERVICES_MAX_LINE, file) != NULL) {
        CHECK(strchr(line, '\n') != NULL);
        const char *status = strstr(line, "\"status\":");
        long code = status == NULL ? 0 : strtol(status + strlen("\"status\":"), NULL, 10);
        char *service_start = support_find_string(line, "service");
        char *call_start = support_find_string(line, "call");
        char *format_start = support_find_string(line, "format");
        char *request_start = support_find_string(line, "request");
        char *response_start = support_find_string(line, "response");
        const char *service_name = support_unescape(service_start);
        const char *call = support_unescape(call_start);
        const char *format_name = support_unescape(format_start);
        const char *request = support_unescape(request_start);
        const char *response = support_unescape(response_start);
        if (!CHECK(
                service_name != NULL && call != NULL && format_name != NULL && request != NULL
            )) {
            continue;
        }
        pp_format format;
        CHECK(response != NULL || code != 0);
        CHECK(pp_format_from_name(format_name, strlen(format_name), &format));
        const pp_service *service = services_named(services, 3, service_name);
        if (CHECK(service != NULL)) {
            services_check_vector(service, call, format, request, response, code);
        }
        count++;
    }
    CHECK(count == 42);
    (void)fclose(file);
}

/* HTTP */

/**
 * Posts the `len` bytes of the `body` to the `path` and the `query` of the `service`.
 *
 * The request has the `content_type`, and the `response` is in the `arena`.
 */
static pp_error services_post(
    const pp_service *service,
    const char *path,
    const char *query,
    const char *content_type,
    const void *body,
    size_t len,
    pp_arena *arena,
    pp_http_response *response
) {
    pp_http_request request = {"POST", path, query, content_type, {body, len}, 0, NULL};
    return pp_http_handle(service, &request, arena, response);
}

/**
 * Posts the `len` bytes of the `body` to the `path` and the `query` of the `service`, with the
 * `key`.
 *
 * - The `key` is the `Authorization` header when it isn't `NULL`.
 * - The `authorizer` authorizes the call, and the `response` is in the `arena`.
 */
static pp_error services_post_with_key(
    const pp_service *service,
    const pp_http_authorizer *authorizer,
    const char *path,
    const char *query,
    const char *key,
    const void *body,
    size_t len,
    pp_arena *arena,
    pp_http_response *response
) {
    const pp_http_header headers[] = {{"Accept", "*/*"}, {"Authorization", key}};
    size_t count = key == NULL ? 1 : 2;
    pp_http_request request = {"POST", path, query, NULL, {body, len}, count, headers};
    return pp_http_handle_authorized(service, authorizer, &request, arena, response);
}

/** Checks that the `response` is the `status`, with the `content_type` and the `body`. */
static void services_check_response(
    const pp_http_response *response,
    uint16_t status,
    const char *content_type,
    const char *body
) {
    if (!CHECK(response->status == status)) {
        (void)fprintf(stderr, "  status: %d, expected: %d\n", response->status, status);
    }
    CHECK(strcmp(response->content_type, content_type) == 0);
    CHECK(services_is_text(response->body, body));
}

/** A call is a `POST` of the request to the path of the call, and an error is its status. */
static void test_routes(void) {
    pp_service service = test_services_Greeter_service(&greeter);
    pp_arena arena;
    pp_arena_init(&arena);
    pp_http_response response;
    const char *path = "/services.Greeter/step";
    const uint8_t point[] = {5, 0, 0, 0, 6, 0, 0, 0};
    CHECK_OK(services_post(&service, path, NULL, NULL, point, 8, &arena, &response));
    CHECK(response.status == 200);
    test_structs_nested_Point stepped = {0, 0};
    CHECK_OK(
        test_structs_nested_Point_decode(response.body.data, response.body.len, &arena, &stepped)
    );
    CHECK(stepped.x == 6 && stepped.y == 7);

    // an error is its status, with its reason phrase and its message as the body
    CHECK_ERROR(
        services_post(&service, path, NULL, NULL, point, 1, &arena, &response),
        PP_ERROR_SERVICE
    );
    services_check_response(&response, 400, SERVICES_TEXT, "Bad Request: too short");

    // a path that isn't a call
    const char *const paths[] = {
        "/services.Greeter/missing",
        "/services.Greeter/farewell",
        "/services.Greeter/step/",
        "/services.Greeter",
        "/services.Greeter/",
        "/services.Greete/step",
        "services.Greeter/step",
        "/",
        "",
    };
    for (size_t i = 0; i < sizeof paths / sizeof paths[0]; i++) {
        CHECK_ERROR(
            services_post(&service, paths[i], NULL, NULL, NULL, 0, &arena, &response),
            PP_ERROR_SERVICE
        );
        services_check_response(&response, 404, SERVICES_TEXT, "Not Found");
    }

    // another method on the path of a call, and on a path that isn't a call
    pp_http_request request = {"GET", path, NULL, NULL, {NULL, 0}, 0, NULL};
    CHECK_ERROR(pp_http_handle(&service, &request, &arena, &response), PP_ERROR_SERVICE);
    services_check_response(&response, 405, SERVICES_TEXT, "Method Not Allowed");
    request.path = "/services.Greeter/missing";
    CHECK_ERROR(pp_http_handle(&service, &request, &arena, &response), PP_ERROR_SERVICE);
    services_check_response(&response, 404, SERVICES_TEXT, "Not Found");
    pp_arena_free(&arena);
}

/** The format of a call is the `fmt` parameter, else the content type, else binary. */
static void test_route_formats(void) {
    pp_service service = test_services_Greeter_service(&greeter);
    pp_arena arena;
    pp_arena_init(&arena);
    pp_http_response response;
    const char *path = "/services.Greeter/step";
    const uint8_t point[] = {5, 0, 0, 0, 6, 0, 0, 0};
    const uint8_t stepped[] = {6, 0, 0, 0, 7, 0, 0, 0};
    const char *json = "{\"x\":5,\"y\":6}";
    const char *json_stepped = "{\"x\":6,\"y\":7}";
    size_t json_len = strlen(json);

    // the `fmt` query parameter is the format, which is binary without it
    const char *const binary_queries[] = {NULL, "", "fmt=binary", "fmt=binary&fmt=json"};
    for (size_t i = 0; i < 4; i++) {
        const char *query = binary_queries[i];
        CHECK_OK(services_post(&service, path, query, NULL, point, 8, &arena, &response));
        CHECK(response.status == 200);
        CHECK(strcmp(response.content_type, "application/octet-stream") == 0);
        CHECK(services_is_bytes(response.body.data, response.body.len, stepped, 8));
    }
    const char *const json_queries[] = {"fmt=json", "a=b&fmt=json", "fmtx=binary&fmt=json"};
    for (size_t i = 0; i < 3; i++) {
        const char *query = json_queries[i];
        CHECK_OK(services_post(&service, path, query, NULL, json, json_len, &arena, &response));
        services_check_response(&response, 200, "application/json", json_stepped);
    }

    // a format that isn't supported
    const char *const unsupported[] = {"fmt=yml", "fmt=", "a=b&fmt=JSON"};
    for (size_t i = 0; i < 3; i++) {
        const char *query = unsupported[i];
        CHECK_ERROR(
            services_post(&service, path, query, NULL, json, json_len, &arena, &response),
            PP_ERROR_SERVICE
        );
        services_check_response(&response, 415, SERVICES_TEXT, "Unsupported Media Type");
    }

    // the content type is the format without the `fmt` parameter, which is used first
    // its parameters are ignored, even with a byte that isn't ASCII
    typedef struct content_type_case {
        const char *query;
        const char *content_type;
        bool is_json;
        uint16_t status;
    } content_type_case;

    const content_type_case cases[] = {
        {NULL, "application/json", true, 200},
        {NULL, "application/octet-stream", false, 200},
        {"fmt=binary", "application/json", false, 200},
        {NULL, "text/plain", true, 415},
        {NULL, "", true, 415},
        {NULL, "Application/JSON ; charset=utf-8", true, 200},
        {NULL, "application/json; title=\xFF", true, 200},
        {NULL, "application/json\xFF", true, 415},
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        const content_type_case *c = &cases[i];
        const void *body = c->is_json ? (const void *)json : (const void *)point;
        size_t len = c->is_json ? json_len : 8;
        pp_error result =
            services_post(&service, path, c->query, c->content_type, body, len, &arena, &response);
        CHECK(result == (c->status == 200 ? PP_OK : PP_ERROR_SERVICE));
        if (!CHECK(response.status == c->status)) {
            (void)fprintf(stderr, "  content type: %s\n", c->content_type);
        }
    }

    // a JSON request that isn't valid
    CHECK_ERROR(
        services_post(&service, path, "fmt=json", NULL, point, 8, &arena, &response),
        PP_ERROR_SERVICE
    );
    CHECK(response.status == 400);
    pp_arena_free(&arena);
}

/** The context of a call is from its authorizer, which gets the call. */
static void test_route_authorization(void) {
    pp_service service = test_services_Names_service(&adding);
    const pp_http_authorizer authorizer = {NULL, number_keys};
    pp_arena arena;
    pp_arena_init(&arena);
    pp_http_response response;
    const uint8_t one[] = {1, 0, 0, 0};

    typedef struct key_case {
        const char *call;
        const char *key;
        uint16_t status;
        const char *body;
    } key_case;

    const key_case cases[] = {
        {"type", "10", 200, "\x0B\x00\x00\x00"},
        {"new", "100", 200, "\x65\x00\x00\x00"},
        {"type", NULL, 401, "Unauthorized"},
        {"type", "ten", 401, "Unauthorized"},
        {"new", "10", 403, "Forbidden"},
        {"missing", "10", 404, "Not Found"},
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        const key_case *c = &cases[i];
        char path[64];
        (void)snprintf(path, sizeof path, "/services.Names/%s", c->call);
        pp_error result = services_post_with_key(
            &service,
            &authorizer,
            path,
            NULL,
            c->key,
            one,
            4,
            &arena,
            &response
        );
        CHECK(result == (c->status == 200 ? PP_OK : PP_ERROR_SERVICE));
        bool is_body = c->status == 200
            ? services_is_bytes(response.body.data, response.body.len, c->body, 4)
            : services_is_text(response.body, c->body);
        if (!CHECK(response.status == c->status && is_body)) {
            (void)fprintf(stderr, "  call: %s, key: %s\n", c->call, c->key == NULL ? "" : c->key);
        }
    }

    // a call is authorized before its format is checked and its request is read
    const char *path = "/services.Names/type";
    const char *const queries[] = {NULL, "fmt=yml"};
    for (size_t i = 0; i < 2; i++) {
        CHECK_ERROR(
            services_post_with_key(
                &service,
                &authorizer,
                path,
                queries[i],
                NULL,
                one,
                1,
                &arena,
                &response
            ),
            PP_ERROR_SERVICE
        );
        CHECK(response.status == 401);
    }
    CHECK_ERROR(
        services_post_with_key(&service, &authorizer, path, NULL, "10", one, 1, &arena, &response),
        PP_ERROR_SERVICE
    );
    CHECK(response.status == 400);

    // an authorizer without a function gives each call a `NULL` context
    const pp_http_authorizer none = {NULL, NULL};
    pp_service keywords_service = test_services_Names_service(&keywords);
    CHECK_OK(services_post_with_key(
        &keywords_service,
        &none,
        path,
        NULL,
        NULL,
        one,
        4,
        &arena,
        &response
    ));
    CHECK(response.status == 200);
    pp_arena_free(&arena);
}

/** Each reason is an HTTP status, which it is shown as and answered with. */
static void test_error_reasons(void) {
    typedef struct reason_case {
        pp_service_error_reason reason;
        int code;
        const char *phrase;
    } reason_case;

    const reason_case reasons[] = {
        {PP_REASON_BAD_REQUEST, 400, "Bad Request"},
        {PP_REASON_UNAUTHORIZED, 401, "Unauthorized"},
        {PP_REASON_FORBIDDEN, 403, "Forbidden"},
        {PP_REASON_NOT_FOUND, 404, "Not Found"},
        {PP_REASON_METHOD_NOT_ALLOWED, 405, "Method Not Allowed"},
        {PP_REASON_REQUEST_TIMEOUT, 408, "Request Timeout"},
        {PP_REASON_CONFLICT, 409, "Conflict"},
        {PP_REASON_UNSUPPORTED_MEDIA_TYPE, 415, "Unsupported Media Type"},
        {PP_REASON_TOO_MANY_REQUESTS, 429, "Too Many Requests"},
        {PP_REASON_INTERNAL_SERVER_ERROR, 500, "Internal Server Error"},
        {PP_REASON_NOT_IMPLEMENTED, 501, "Not Implemented"},
        {PP_REASON_BAD_GATEWAY, 502, "Bad Gateway"},
        {PP_REASON_SERVICE_UNAVAILABLE, 503, "Service Unavailable"},
        {PP_REASON_GATEWAY_TIMEOUT, 504, "Gateway Timeout"},
    };
    failure how = {PP_ERROR_SERVICE, {PP_REASON_BAD_REQUEST, NULL}};
    test_services_Names failing = {&how, failing_call, failing_call, failing_call, failing_call};
    pp_service service = test_services_Names_service(&failing);
    const uint8_t one[] = {1, 0, 0, 0};
    pp_arena arena;
    pp_arena_init(&arena);
    for (size_t i = 0; i < sizeof reasons / sizeof reasons[0]; i++) {
        const reason_case *c = &reasons[i];
        char expected[64];
        (void)snprintf(expected, sizeof expected, "%d %s", c->code, c->phrase);
        CHECK((int)c->reason == c->code);
        CHECK(strcmp(pp_reason_phrase(c->reason), c->phrase) == 0);
        CHECK(strcmp(pp_reason_text(c->reason), expected) == 0);

        // a message says more than the reason
        pp_service_error error = {c->reason, NULL};
        char text[64];
        size_t len;
        CHECK_OK(pp_write_service_error(&error, text, sizeof text, &len));
        CHECK(strcmp(text, expected) == 0 && len == strlen(expected));
        error.message = "why";
        CHECK_OK(pp_write_service_error(&error, text, sizeof text, &len));
        CHECK(strncmp(text, expected, strlen(expected)) == 0);
        CHECK(strcmp(text + strlen(expected), ": why") == 0);

        how.error = error;
        pp_http_response response;
        CHECK_ERROR(
            services_post(&service, "/services.Names/type", NULL, NULL, one, 4, &arena, &response),
            PP_ERROR_SERVICE
        );
        CHECK(response.status == c->code);
        (void)snprintf(text, sizeof text, "%s: why", c->phrase);
        CHECK(services_is_text(response.body, text));
    }
    pp_arena_free(&arena);
}

/** An error of another reason is an internal server error, and so is an error of another kind. */
static void test_other_errors(void) {
    // NOLINTNEXTLINE(clang-analyzer-optin.core.EnumCastOutOfRange)
    const pp_service_error_reason other = (pp_service_error_reason)299;
    CHECK(pp_reason_phrase(other) == NULL && pp_reason_text(other) == NULL);
    pp_service_error error = {other, "why"};
    char text[64];
    size_t len;
    CHECK_OK(pp_write_service_error(&error, text, sizeof text, &len));
    CHECK(strcmp(text, "500 Internal Server Error: why") == 0);

    // a buffer that is too short has the text that fits, and the length it needs
    CHECK_ERROR(pp_write_service_error(&error, text, 4, &len), PP_ERROR_TOO_SHORT);
    CHECK(strcmp(text, "500") == 0 && len == 30);
    CHECK_ERROR(pp_write_service_error(&error, NULL, 0, &len), PP_ERROR_TOO_SHORT);
    CHECK(len == 30);
    CHECK_ERROR(pp_write_service_error(&error, NULL, 1, &len), PP_ERROR_NULL);

    failure how = {PP_ERROR_SERVICE, error};
    test_services_Names failing = {&how, failing_call, failing_call, failing_call, failing_call};
    pp_service service = test_services_Names_service(&failing);
    const uint8_t one[] = {1, 0, 0, 0};
    const char *path = "/services.Names/type";
    pp_arena arena;
    pp_arena_init(&arena);
    pp_http_response response;
    CHECK_ERROR(
        services_post(&service, path, NULL, NULL, one, 4, &arena, &response),
        PP_ERROR_SERVICE
    );
    services_check_response(&response, 500, SERVICES_TEXT, "Internal Server Error: why");

    // an error that isn't a service error is 500, without its text, and is what the call gets
    how.result = PP_ERROR_INVALID_UTF8;
    CHECK_ERROR(
        services_post(&service, path, NULL, NULL, one, 4, &arena, &response),
        PP_ERROR_INVALID_UTF8
    );
    services_check_response(&response, 500, SERVICES_TEXT, "Internal Server Error");

    // a call without its arguments is 500
    CHECK_ERROR(services_post(&service, path, NULL, NULL, one, 4, NULL, &response), PP_ERROR_NULL);
    services_check_response(&response, 500, SERVICES_TEXT, "Internal Server Error");
    CHECK_ERROR(pp_http_handle(&service, NULL, &arena, &response), PP_ERROR_NULL);
    services_check_response(&response, 500, SERVICES_TEXT, "Internal Server Error");
    CHECK_ERROR(pp_http_handle(&service, NULL, &arena, NULL), PP_ERROR_NULL);
    pp_arena_free(&arena);
}

/* Clients */

/** Answers every call with the `pp_bytes` that is the `state`. */
static pp_error fixed_call(
    void *state,
    const char *service,
    const char *call,
    const uint8_t *request,
    size_t len,
    pp_arena *arena,
    pp_bytes *response,
    pp_client_error *error
) {
    (void)service;
    (void)call;
    (void)request;
    (void)len;
    (void)arena;
    (void)error;
    *response = *(const pp_bytes *)state;
    return PP_OK;
}

/** Checks that the `result` and the `error` of a call are a service error with the `reason`. */
static void services_check_client_reason(
    pp_error result,
    const pp_client_error *error,
    pp_service_error_reason reason
) {
    if (CHECK_ERROR(result, PP_ERROR_CLIENT)) {
        if (!CHECK(error->kind == PP_CLIENT_SERVICE && error->service.reason == reason)) {
            (void)fprintf(
                stderr,
                "  kind: %d, reason: %d\n",
                (int)error->kind,
                (int)error->service.reason
            );
        }
    }
}

/** Checks that the `client` gets the price of an item. */
static void services_check_items(test_sub_services_ItemsClient client) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_client_error error;
    uint32_t item = 3;
    uint64_t price = 0;
    CHECK_OK(test_sub_services_ItemsClient_price(&client, &item, &arena, &price, &error));
    CHECK(price == 300);
    pp_arena_free(&arena);
}

/** The client of a sub-service has the transport of its client. */
static void test_sub_service_clients(void) {
    pp_local_transport local = {test_sub_services_Items_service(&items), NULL, PP_FORMAT_BINARY};
    test_sub_services_ShopClient shop = {pp_local_transport_get(&local)};
    test_sub_services_CartsClient carts_client = test_sub_services_ShopClient_carts(&shop);
    services_check_items(test_sub_services_ShopClient_items(&shop));
    services_check_items(test_sub_services_CartsClient_items(&carts_client));
    pp_arena arena;
    pp_arena_init(&arena);
    pp_client_error error;
    uint32_t cart = 5;
    uint32_t count = 0;
    pp_error result =
        test_sub_services_CartsClient_count(&carts_client, &cart, &arena, &count, &error);
    services_check_client_reason(result, &error, PP_REASON_NOT_FOUND);

    // a service with calls and a sub-service
    pp_local_transport other = {test_sub_services_Carts_service(&carts), NULL, PP_FORMAT_BINARY};
    test_sub_services_ShopClient other_shop = {pp_local_transport_get(&other)};
    carts_client = test_sub_services_ShopClient_carts(&other_shop);
    CHECK_OK(test_sub_services_CartsClient_count(&carts_client, &cart, &arena, &count, &error));
    CHECK(count == 6);

    // a sub-service of another schema file
    pp_local_transport names = {test_services_Names_service(&keywords), NULL, PP_FORMAT_BINARY};
    test_sub_services_ShopClient names_shop = {pp_local_transport_get(&names)};
    test_services_NamesClient names_client = test_sub_services_ShopClient_names(&names_shop);
    CHECK_OK(test_services_NamesClient_handle(&names_client, &cart, &arena, &count, &error));
    CHECK(count == 8);
    pp_arena_free(&arena);

    // sub-services named like the members of a client and like keywords
    test_sub_services_SubNamesClient sub_names = {pp_local_transport_get(&local)};
    services_check_items(test_sub_services_SubNamesClient_transport(&sub_names));
    services_check_items(test_sub_services_SubNamesClient_new(&sub_names));
    services_check_items(test_sub_services_SubNamesClient_type(&sub_names));
    services_check_items(test_sub_services_SubNamesClient_self(&sub_names));
    services_check_items(test_sub_services_SubNamesClient_property(&sub_names));
    services_check_items(test_sub_services_SubNamesClient_goods(&sub_names));
}

/** A client makes each call through its transport, and gets its response or its error. */
static void test_clients(void) {
    pp_local_transport local = {test_services_Greeter_service(&greeter), NULL, PP_FORMAT_BINARY};
    test_services_GreeterClient client = {pp_local_transport_get(&local)};
    pp_arena arena;
    pp_arena_init(&arena);
    pp_client_error error;

    test_services_GreetRequest request = {{true, {"Ada", 3}}, {NULL, 0}};
    test_services_GreetResponse greeting;
    if (CHECK_OK(test_services_GreeterClient_greet(&client, &request, &arena, &greeting, &error))) {
        pp_string text = greeting.greeting.value;
        CHECK(
            greeting.greeting.present && services_is_bytes(text.data, text.len, "Hello, Ada!", 11)
        );
    }
    test_structs_nested_Point point = {1, 2};
    test_structs_nested_Point stepped;
    CHECK_OK(test_services_GreeterClient_step(&client, &point, &arena, &stepped, &error));
    CHECK(stepped.x == 2 && stepped.y == 3);
    uint16_t tag = 2;
    test_Option_enums_colors_Color color;
    CHECK_OK(test_services_GreeterClient_color(&client, &tag, &arena, &color, &error));
    CHECK(color.present && color.value == test_enums_colors_Color_Green);
    tag = 0;
    CHECK_OK(test_services_GreeterClient_color(&client, &tag, &arena, &color, &error));
    CHECK(!color.present);
    uint32_t numbers[] = {1, 2, 3};
    test_List_u32 list = {numbers, 3};
    uint64_t sum = 0;
    CHECK_OK(test_services_GreeterClient_sum(&client, &list, &arena, &sum, &error));
    CHECK(sum == 6);

    // an error of the call
    test_services_GreetRequest nameless = {{false, {NULL, 0}}, {NULL, 0}};
    pp_error result =
        test_services_GreeterClient_greet(&client, &nameless, &arena, &greeting, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);

    // the functions of a client are named like the members of the service
    pp_local_transport names = {test_services_Names_service(&keywords), NULL, PP_FORMAT_BINARY};
    test_services_NamesClient names_client = {pp_local_transport_get(&names)};
    uint32_t one = 1;
    uint32_t found[4] = {0, 0, 0, 0};
    CHECK_OK(test_services_NamesClient_type(&names_client, &one, &arena, &found[0], &error));
    CHECK_OK(test_services_NamesClient_self(&names_client, &one, &arena, &found[1], &error));
    CHECK_OK(test_services_NamesClient_handle(&names_client, &one, &arena, &found[2], &error));
    CHECK_OK(test_services_NamesClient_new_(&names_client, &one, &arena, &found[3], &error));
    CHECK(found[0] == 2 && found[1] == 3 && found[2] == 4 && found[3] == 5);
    pp_arena_free(&arena);
}

/** A client makes each call in the format of its transport. */
static void test_json_clients(void) {
    pp_local_transport local = {test_services_Greeter_service(&greeter), NULL, PP_FORMAT_JSON};
    pp_transport transport = pp_local_transport_get(&local);
    CHECK(transport.format == PP_FORMAT_JSON);
    test_services_GreeterClient client = {transport};
    pp_arena arena;
    pp_arena_init(&arena);
    pp_client_error error;

    // a call is in the format of the transport
    test_services_GreetRequest request = {{true, {"Ada", 3}}, {NULL, 0}};
    test_services_GreetResponse greeting;
    if (CHECK_OK(test_services_GreeterClient_greet(&client, &request, &arena, &greeting, &error))) {
        pp_string text = greeting.greeting.value;
        CHECK(
            greeting.greeting.present && services_is_bytes(text.data, text.len, "Hello, Ada!", 11)
        );
    }
    test_structs_nested_Point point = {1, 2};
    test_structs_nested_Point stepped;
    CHECK_OK(test_services_GreeterClient_step(&client, &point, &arena, &stepped, &error));
    CHECK(stepped.x == 2 && stepped.y == 3);
    uint16_t tag = 2;
    test_Option_enums_colors_Color color;
    CHECK_OK(test_services_GreeterClient_color(&client, &tag, &arena, &color, &error));
    CHECK(color.present && color.value == test_enums_colors_Color_Green);
    uint32_t numbers[] = {1, 2, 3};
    test_List_u32 list = {numbers, 3};
    uint64_t sum = 0;
    CHECK_OK(test_services_GreeterClient_sum(&client, &list, &arena, &sum, &error));
    CHECK(sum == 6);
    test_services_GreetRequest nameless = {{false, {NULL, 0}}, {NULL, 0}};
    pp_error result =
        test_services_GreeterClient_greet(&client, &nameless, &arena, &greeting, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);

    // a response that isn't JSON of the type
    const char *json = "{\"x\":1}";
    pp_bytes fixed = {(const uint8_t *)json, strlen(json)};
    test_services_GreeterClient fixed_client = {{&fixed, fixed_call, PP_FORMAT_JSON}};
    CHECK_ERROR(
        test_services_GreeterClient_step(&fixed_client, &point, &arena, &stepped, &error),
        PP_ERROR_CLIENT
    );
    CHECK(error.kind == PP_CLIENT_INVALID_RESPONSE && error.cause == PP_ERROR_JSON_MISSING_FIELD);
    CHECK(stepped.x == 0 && stepped.y == 0);
    pp_arena_free(&arena);
}

/** A client fails with the kind of its error. */
static void test_client_errors(void) {
    pp_arena arena;
    pp_arena_init(&arena);
    pp_client_error error;

    // a local transport gives every call the same context
    uint32_t ten = 10;
    pp_local_transport local = {test_services_Names_service(&adding), &ten, PP_FORMAT_BINARY};
    pp_transport transport = pp_local_transport_get(&local);
    test_services_NamesClient client = {transport};
    uint32_t one = 1;
    uint32_t found = 0;
    CHECK_OK(test_services_NamesClient_type(&client, &one, &arena, &found, &error));
    CHECK(found == 11);

    // a local transport only has its own service
    const uint8_t request[] = {1, 0, 0, 0};
    pp_bytes response;
    pp_error result = transport.call(
        transport.state,
        "services.Greeter",
        "type",
        request,
        4,
        &arena,
        &response,
        &error
    );
    services_check_client_reason(result, &error, PP_REASON_NOT_FOUND);
    result =
        transport
            .call(transport.state, "services.Names", "missing", NULL, 0, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_NOT_FOUND);

    // a request that can't be encoded
    pp_local_transport greeter_local = {
        test_services_Greeter_service(&greeter),
        NULL,
        PP_FORMAT_BINARY,
    };
    test_services_GreeterClient greeter_client = {pp_local_transport_get(&greeter_local)};
    test_services_GreetRequest bad_name = {{true, {"\xFF", 1}}, {NULL, 0}};
    test_services_GreetResponse greeting;
    CHECK_ERROR(
        test_services_GreeterClient_greet(&greeter_client, &bad_name, &arena, &greeting, &error),
        PP_ERROR_CLIENT
    );
    CHECK(error.kind == PP_CLIENT_INVALID_REQUEST && error.cause == PP_ERROR_INVALID_UTF8);

    // a response that isn't a value of the type
    const uint8_t bytes[] = {1, 2, 3};
    pp_bytes fixed = {bytes, 3};
    test_services_GreeterClient fixed_client = {{&fixed, fixed_call, PP_FORMAT_BINARY}};
    test_structs_nested_Point point = {1, 2};
    test_structs_nested_Point stepped;
    CHECK_ERROR(
        test_services_GreeterClient_step(&fixed_client, &point, &arena, &stepped, &error),
        PP_ERROR_CLIENT
    );
    CHECK(error.kind == PP_CLIENT_INVALID_RESPONSE && error.cause == PP_ERROR_TOO_SHORT);
    CHECK(stepped.x == 0 && stepped.y == 0);
    pp_arena_free(&arena);
}

/** Checks that the `result` and the `error` of a call are a transport error with the `message`. */
static void services_check_transport_error(
    pp_error result,
    const pp_client_error *error,
    const char *message
) {
    if (CHECK_ERROR(result, PP_ERROR_CLIENT)) {
        CHECK(
            error->kind == PP_CLIENT_TRANSPORT && error->message != NULL &&
            (message == NULL || strcmp(error->message, message) == 0)
        );
    }
}

/* HTTP */

/** The most bytes of the body of a request of the `services.Names` server of the HTTP tests. */
#define SERVICES_NAMES_LIMIT 16

/** The authorizer of the `services.Names` server of the HTTP tests. */
static const pp_http_authorizer services_keys = {NULL, number_keys};

/** A daemon of the HTTP tests, which serves on this machine in a thread of its own. */
typedef struct services_daemon {
    pp_microhttpd_server server;
    struct MHD_Daemon *daemon;

    /** The URL of the server. (ex: `http://127.0.0.1:52000`) */
    char url[32];
} services_daemon;

/** Starts the `daemon` of its server on a free port of `127.0.0.1`, and gets whether it started. */
static bool services_start(services_daemon *daemon) {
    int listening = socket(AF_INET, SOCK_STREAM, 0);
    if (listening < 0) {
        return false;
    }
    struct sockaddr_in address;
    memset(&address, 0, sizeof address);
    address.sin_family = AF_INET;
    (void)inet_pton(AF_INET, "127.0.0.1", &address.sin_addr);
    socklen_t len = sizeof address;
    if (bind(listening, (struct sockaddr *)&address, len) != 0 || listen(listening, 16) != 0 ||
        getsockname(listening, (struct sockaddr *)&address, &len) != 0) {
        close(listening);
        return false;
    }
    struct MHD_OptionItem options[] = {
        {MHD_OPTION_LISTEN_SOCKET, listening, NULL},
        {MHD_OPTION_END, 0, NULL},
    };
    unsigned int flags = MHD_USE_INTERNAL_POLLING_THREAD;
    daemon->daemon = pp_microhttpd_start(&daemon->server, flags, 0, options);
    if (daemon->daemon == NULL) {
        close(listening);
        return false;
    }
    unsigned port = ntohs(address.sin_port);
    (void)snprintf(daemon->url, sizeof daemon->url, "http://127.0.0.1:%u", port);
    return true;
}

/**
 * Starts the daemons of the HTTP tests, and gets whether they started.
 *
 * - `services.Greeter` greets, with the default limit of a body.
 * - `services.Names` adds the key of its authorizer, with a limit of `SERVICES_NAMES_LIMIT`.
 */
static bool services_start_all(services_daemon *greeter_daemon, services_daemon *names_daemon) {
    greeter_daemon->server = (pp_microhttpd_server){
        test_services_Greeter_service(&greeter),
        NULL,
        0,
    };
    names_daemon->server = (pp_microhttpd_server){
        test_services_Names_service(&adding),
        &services_keys,
        SERVICES_NAMES_LIMIT,
    };
    if (!services_start(greeter_daemon)) {
        return false;
    }
    if (!services_start(names_daemon)) {
        MHD_stop_daemon(greeter_daemon->daemon);
        return false;
    }
    return true;
}

/** A client over HTTP posts each call to the server, and gets its response or its error. */
static void test_http_clients(void) {
    services_daemon greeter_daemon;
    services_daemon names_daemon;
    if (!CHECK(services_start_all(&greeter_daemon, &names_daemon))) {
        return;
    }
    CHECK(curl_global_init(CURL_GLOBAL_DEFAULT) == CURLE_OK);
    pp_arena arena;
    pp_arena_init(&arena);
    pp_client_error error;

    // a call goes to the server, and its headers go with it
    pp_curl_transport transport = {greeter_daemon.url, 0, NULL, NULL, PP_FORMAT_BINARY, 0};
    test_services_GreeterClient greeter_client = {pp_curl_transport_get(&transport)};
    test_structs_nested_Point point = {1, 2};
    test_structs_nested_Point stepped;
    CHECK_OK(test_services_GreeterClient_step(&greeter_client, &point, &arena, &stepped, &error));
    CHECK(stepped.x == 2 && stepped.y == 3);
    uint32_t numbers[] = {1, 2, 3};
    test_List_u32 list = {numbers, 3};
    uint64_t sum = 0;
    CHECK_OK(test_services_GreeterClient_sum(&greeter_client, &list, &arena, &sum, &error));
    CHECK(sum == 6);
    const pp_http_header key[] = {{"Authorization", "10"}};
    pp_curl_transport keyed = {names_daemon.url, 1, key, curl_easy_init(), PP_FORMAT_BINARY, 0};
    test_services_NamesClient client = {pp_curl_transport_get(&keyed)};
    uint32_t one = 1;
    uint32_t found = 0;
    CHECK_OK(test_services_NamesClient_type(&client, &one, &arena, &found, &error));
    CHECK(found == 11);
    CHECK_OK(test_services_NamesClient_self(&client, &one, &arena, &found, &error));
    CHECK(found == 11);

    // an error is the reason of its status, with its message from the body
    pp_error result = test_services_NamesClient_new_(&client, &one, &arena, &found, &error);
    services_check_client_reason(result, &error, PP_REASON_FORBIDDEN);
    pp_curl_transport unkeyed_transport = {names_daemon.url, 0, NULL, NULL, PP_FORMAT_BINARY, 0};
    test_services_NamesClient unkeyed = {pp_curl_transport_get(&unkeyed_transport)};
    result = test_services_NamesClient_type(&unkeyed, &one, &arena, &found, &error);
    services_check_client_reason(result, &error, PP_REASON_UNAUTHORIZED);
    pp_transport raw = pp_curl_transport_get(&transport);
    const uint8_t short_point[] = {1};
    pp_bytes response;
    result =
        raw.call(&transport, "services.Greeter", "step", short_point, 1, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);
    CHECK(error.service.message != NULL && strcmp(error.service.message, "too short") == 0);
    result =
        raw.call(&transport, "services.Greeter", "missing", NULL, 0, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_NOT_FOUND);

    // a call in JSON, and its error
    pp_curl_transport json = {greeter_daemon.url, 0, NULL, NULL, PP_FORMAT_JSON, 0};
    test_services_GreeterClient json_client = {pp_curl_transport_get(&json)};
    CHECK_OK(test_services_GreeterClient_step(&json_client, &point, &arena, &stepped, &error));
    CHECK(stepped.x == 2 && stepped.y == 3);
    CHECK_OK(test_services_GreeterClient_sum(&json_client, &list, &arena, &sum, &error));
    CHECK(sum == 6);
    test_services_GreetRequest nameless = {{false, {NULL, 0}}, {NULL, 0}};
    test_services_GreetResponse greeting;
    result = test_services_GreeterClient_greet(&json_client, &nameless, &arena, &greeting, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);
    pp_transport raw_json = pp_curl_transport_get(&json);
    const uint8_t text[] = {'[', '1', ']'};
    result = raw_json.call(&json, "services.Greeter", "step", text, 3, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);

    // a server that isn't there
    pp_curl_transport closed = {"http://127.0.0.1:1/", 0, NULL, NULL, PP_FORMAT_BINARY, 0};
    test_services_GreeterClient closed_client = {pp_curl_transport_get(&closed)};
    result = test_services_GreeterClient_step(&closed_client, &point, &arena, &stepped, &error);
    services_check_transport_error(result, &error, NULL);

    curl_easy_cleanup(keyed.handle);
    curl_global_cleanup();
    pp_arena_free(&arena);
    MHD_stop_daemon(names_daemon.daemon);
    MHD_stop_daemon(greeter_daemon.daemon);
}

/** Takes the `count` bytes of a response that libcurl reads, and keeps none of them. */
static size_t services_discard(const char *data, size_t size, size_t count, void *state) {
    (void)data;
    (void)state;
    return size * count;
}

/** Opens a connection to the server of the `daemon`, and gets its socket or -1. */
static int services_connect(const services_daemon *daemon) {
    struct sockaddr_in address;
    memset(&address, 0, sizeof address);
    address.sin_family = AF_INET;
    const char *port = strrchr(daemon->url, ':') + 1;
    address.sin_port = htons((uint16_t)strtoul(port, NULL, 10));
    (void)inet_pton(AF_INET, "127.0.0.1", &address.sin_addr);
    int connection = socket(AF_INET, SOCK_STREAM, 0);
    struct timeval timeout = {10, 0};
    if (connection < 0 ||
        setsockopt(connection, SOL_SOCKET, SO_RCVTIMEO, &timeout, sizeof timeout) != 0 ||
        connect(connection, (struct sockaddr *)&address, sizeof address) != 0) {
        close(connection);
        return -1;
    }
    return connection;
}

/** Sends the `len` bytes of the `data` on the `connection`, and gets whether they were sent. */
static bool services_send_all(int connection, const char *data, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        ssize_t count = send(connection, data + sent, len - sent, 0);
        if (count <= 0) {
            return false;
        }
        sent += (size_t)count;
    }
    return true;
}

/**
 * Sends a call without a key on the `connection`, and gets whether the response is a 401.
 *
 * The `parts` of its body have 300,000 bytes each, and are sent one after another.
 */
static bool services_refused(int connection, const char *headers, int parts) {
    static const char part[300000];
    const struct timespec pause = {0, 50000000};
    char head[256];
    int len = snprintf(
        head,
        sizeof head,
        "POST /services.Names/type HTTP/1.1\r\nHost: test\r\n%s\r\n\r\n",
        headers
    );
    bool sent = services_send_all(connection, head, (size_t)len);
    for (int i = 0; sent && i < parts; i++) {
        // the server has the time to refuse the call before the next part
        (void)nanosleep(&pause, NULL);
        sent = services_send_all(connection, part, sizeof part);
    }
    static const char start[] = "HTTP/1.1 401 ";
    static const char end[] = "\r\n\r\nUnauthorized";
    char response[1024];
    size_t read = 0;
    while (sent && read < sizeof response) {
        if (recv(connection, response + read, 1, 0) != 1) {
            return false;
        }
        read += 1;
        if (read >= sizeof end - 1 &&
            memcmp(response + read - (sizeof end - 1), end, sizeof end - 1) == 0) {
            return memcmp(response, start, sizeof start - 1) == 0;
        }
    }
    return false;
}

/** The body of a refused call is read and dropped, so the client gets the response. */
static void test_refused_bodies(void) {
    services_daemon daemon;
    daemon.server = (pp_microhttpd_server){test_services_Names_service(&adding), &services_keys, 0};
    if (!CHECK(services_start(&daemon))) {
        return;
    }

    // the connection is kept for the next call, so the whole body is read
    int connection = services_connect(&daemon);
    if (CHECK(connection >= 0)) {
        CHECK(services_refused(connection, "Content-Length: 600000", 2));
        CHECK(services_refused(connection, "Content-Length: 600000", 2));
        CHECK(
            services_refused(connection, "Transfer-Encoding: chunked\r\nExpect: 100-continue", 0)
        );
        close(connection);
    }

    // nothing is read of a body whose length is more than the limit
    connection = services_connect(&daemon);
    if (CHECK(connection >= 0)) {
        CHECK(services_refused(connection, "Content-Length: 1000000000", 0));
        close(connection);
    }
    MHD_stop_daemon(daemon.daemon);
}

/**
 * Sends a request with the `method` and the `body` to the `url`, and gets its status.
 *
 * - The `body` can be `NULL`, and else is sent with the `Content-Type` that libcurl gives a form.
 * - The `allows_post` is whether the response has `Allow: POST`.
 * - The status is 0 when the request can't be sent.
 */
static long services_send(
    const char *method,
    const char *url,
    const char *body,
    bool *allows_post
) {
    *allows_post = false;
    CURL *handle = curl_easy_init();
    if (handle == NULL) {
        return 0;
    }
    CURLcode code = curl_easy_setopt(handle, CURLOPT_URL, url);
    if (code == CURLE_OK) {
        code = curl_easy_setopt(handle, CURLOPT_CUSTOMREQUEST, method);
    }
    if (code == CURLE_OK && body != NULL) {
        code = curl_easy_setopt(handle, CURLOPT_POSTFIELDS, body);
    }
    if (code == CURLE_OK) {
        code = curl_easy_setopt(handle, CURLOPT_WRITEFUNCTION, services_discard);
    }
    if (code == CURLE_OK) {
        code = curl_easy_perform(handle);
    }
    long status = 0;
    if (code == CURLE_OK) {
        (void)curl_easy_getinfo(handle, CURLINFO_RESPONSE_CODE, &status);
        struct curl_header *allow = NULL;
        *allows_post =
            curl_easy_header(handle, "Allow", 0, CURLH_HEADER, -1, &allow) == CURLHE_OK &&
            strcmp(allow->value, "POST") == 0;
    }
    curl_easy_cleanup(handle);
    return status;
}

/** A server maps the method, the path, the query, the headers and the body of a request to its call. */
static void test_http_server(void) {
    services_daemon greeter_daemon;
    services_daemon names_daemon;
    if (!CHECK(services_start_all(&greeter_daemon, &names_daemon))) {
        return;
    }
    CHECK(curl_global_init(CURL_GLOBAL_DEFAULT) == CURLE_OK);
    char url[96];
    bool allows_post = false;

    // the format of the query comes before the content type
    const char *point = "{\"x\":1,\"y\":2}";
    const char *greeter_url = greeter_daemon.url;
    (void)snprintf(url, sizeof url, "%s/services.Greeter/step?fmt=json", greeter_url);
    CHECK(services_send("POST", url, point, &allows_post) == 200);
    (void)snprintf(url, sizeof url, "%s/services.Greeter/step?fmt=yaml", greeter_url);
    CHECK(services_send("POST", url, point, &allows_post) == 415);

    // another method, and a path that isn't a call
    (void)snprintf(url, sizeof url, "%s/services.Greeter/step", greeter_url);
    CHECK(services_send("GET", url, NULL, &allows_post) == 405 && allows_post);
    CHECK(services_send("POST", url, NULL, &allows_post) == 400 && !allows_post);
    (void)snprintf(url, sizeof url, "%s/services.Greeter/missing", greeter_url);
    CHECK(services_send("POST", url, NULL, &allows_post) == 404);

    // a large body comes in parts
    pp_arena arena;
    pp_arena_init(&arena);
    pp_client_error error;
    pp_curl_transport transport = {greeter_url, 0, NULL, NULL, PP_FORMAT_BINARY, 0};
    test_services_GreeterClient client = {pp_curl_transport_get(&transport)};
    const size_t count = 100000;
    uint32_t *numbers = support_alloc(count * sizeof *numbers);
    for (size_t i = 0; i < count; i++) {
        numbers[i] = (uint32_t)i + 1;
    }
    test_List_u32 list = {numbers, count};
    uint64_t sum = 0;
    CHECK_OK(test_services_GreeterClient_sum(&client, &list, &arena, &sum, &error));
    CHECK(sum == (uint64_t)count * (count + 1) / 2);
    free(numbers);

    // a body of the limit is read, and a longer one is a status that isn't a reason
    const pp_http_header key[] = {{"Authorization", "10"}};
    pp_curl_transport keyed = {names_daemon.url, 1, key, NULL, PP_FORMAT_BINARY, 0};
    pp_transport raw = pp_curl_transport_get(&keyed);
    const uint8_t request[SERVICES_NAMES_LIMIT + 1] = {0};
    pp_bytes response;
    size_t len = SERVICES_NAMES_LIMIT;
    pp_error result =
        raw.call(&keyed, "services.Names", "type", request, len, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);
    result =
        raw.call(&keyed, "services.Names", "type", request, len + 1, &arena, &response, &error);
    services_check_transport_error(result, &error, "unexpected status: 413");

    // route, method, auth, and format are checked before body limit triggers 413
    pp_curl_transport unkeyed = {names_daemon.url, 0, NULL, NULL, PP_FORMAT_BINARY, 0};
    pp_transport unkeyed_raw = pp_curl_transport_get(&unkeyed);
    result =
        unkeyed_raw
            .call(&unkeyed, "services.Names", "type", request, len + 1, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_UNAUTHORIZED);
    result =
        raw.call(&keyed, "services.Names", "missing", request, len + 1, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_NOT_FOUND);
    (void)snprintf(url, sizeof url, "%s/services.Names/type", names_daemon.url);
    CHECK(
        services_send("PUT", url, "0123456789abcdef0123456789", &allows_post) == 405 && allows_post
    );

    curl_global_cleanup();
    pp_arena_free(&arena);
    MHD_stop_daemon(names_daemon.daemon);
    MHD_stop_daemon(greeter_daemon.daemon);
}

/** Serves custom HTTP responses to test client hardening invariants. */
static enum MHD_Result services_probe_handler(
    void *state,
    struct MHD_Connection *connection,
    const char *url,
    const char *method,
    const char *version,
    const char *upload_data,
    size_t *upload_data_size,
    void **request_state
) {
    (void)state;
    (void)method;
    (void)version;
    (void)upload_data;
    static char probe_marker;
    if (*request_state == NULL) {
        *request_state = &probe_marker;
        return MHD_YES;
    }
    if (*upload_data_size != 0) {
        *upload_data_size = 0;
        return MHD_YES;
    }
    unsigned int status = 404;
    const char *body = "Not Found";
    size_t len = strlen(body);
    const char *location = NULL;
    char ct_buf[128];
    if (strcmp(url, "/probe/redirect") == 0) {
        status = 302;
        body = "Found";
        len = 5;
        location = "/probe/big";
    } else if (strcmp(url, "/probe/plain") == 0) {
        status = 400;
        body = "custom reason";
        len = strlen(body);
    } else if (strcmp(url, "/probe/bare") == 0) {
        status = 400;
        body = "Bad Request";
        len = strlen(body);
    } else if (strcmp(url, "/probe/invalid_utf8") == 0) {
        status = 400;
        body = "\xFF\xFE";
        len = 2;
    } else if (strcmp(url, "/probe/big") == 0) {
        status = 200;
        body = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        len = 64;
    } else if (strcmp(url, "/probe/ct") == 0) {
        const char *ct =
            MHD_lookup_connection_value(connection, MHD_HEADER_KIND, MHD_HTTP_HEADER_CONTENT_TYPE);
        status = 200;
        if (ct == NULL) {
            body = "";
            len = 0;
        } else {
            len = (size_t)snprintf(ct_buf, sizeof ct_buf, "%s", ct);
            if (len >= sizeof ct_buf) {
                len = sizeof ct_buf - 1;
            }
            body = ct_buf;
        }
    }
    uint8_t *copy = malloc(len + 1);
    if (copy == NULL) {
        return MHD_NO;
    }
    if (len != 0) {
        memcpy(copy, body, len);
    }
    copy[len] = 0;
    struct MHD_Response *response =
        MHD_create_response_from_buffer_with_free_callback(len, copy, free);
    if (response == NULL) {
        free(copy);
        return MHD_NO;
    }
    if (location != NULL) {
        (void)MHD_add_response_header(response, "Location", location);
    }
    enum MHD_Result result = MHD_queue_response(connection, status, response);
    MHD_destroy_response(response);
    return result;
}

/** Tests HTTP client hardening for headers, URLs, redirects, response limits, and error bodies. */
static void test_http_hardening(void) {
    int listening = socket(AF_INET, SOCK_STREAM, 0);
    if (!CHECK(listening >= 0)) {
        return;
    }
    struct sockaddr_in address;
    memset(&address, 0, sizeof address);
    address.sin_family = AF_INET;
    (void)inet_pton(AF_INET, "127.0.0.1", &address.sin_addr);
    socklen_t address_len = sizeof address;
    if (!CHECK(
            bind(listening, (struct sockaddr *)&address, address_len) == 0 &&
            listen(listening, 16) == 0 &&
            getsockname(listening, (struct sockaddr *)&address, &address_len) == 0
        )) {
        close(listening);
        return;
    }
    struct MHD_Daemon *daemon = MHD_start_daemon(
        MHD_USE_INTERNAL_POLLING_THREAD,
        0,
        NULL,
        NULL,
        services_probe_handler,
        NULL,
        MHD_OPTION_LISTEN_SOCKET,
        listening,
        MHD_OPTION_END
    );
    if (!CHECK(daemon != NULL)) {
        close(listening);
        return;
    }
    char probe_url[64];
    (void)snprintf(probe_url, sizeof probe_url, "http://127.0.0.1:%u", ntohs(address.sin_port));

    CHECK(curl_global_init(CURL_GLOBAL_DEFAULT) == CURLE_OK);
    pp_arena arena;
    pp_arena_init(&arena);
    pp_bytes response;
    pp_client_error error;

    // invalid base URLs and segments are rejected as transport errors
    static const char *const bad_urls[] = {
        "file:///etc/passwd",
        "http://127.0.0.1:80?x=1",
        "http://127.0.0.1:80#frag",
        "http://",
        "not-a-url",
    };
    for (size_t i = 0; i < sizeof bad_urls / sizeof bad_urls[0]; i++) {
        pp_curl_transport bad = {bad_urls[i], 0, NULL, NULL, PP_FORMAT_BINARY, 0};
        pp_transport raw = pp_curl_transport_get(&bad);
        pp_error result = raw.call(&bad, "probe", "big", NULL, 0, &arena, &response, &error);
        services_check_transport_error(result, &error, NULL);
    }
    pp_curl_transport base = {probe_url, 0, NULL, NULL, PP_FORMAT_BINARY, 0};
    pp_transport raw = pp_curl_transport_get(&base);
    static const char *const bad_segments[] = {"", ".", "..", "a/b", "a?b", "a#b", "a%20b", "a\nb"};
    for (size_t i = 0; i < sizeof bad_segments / sizeof bad_segments[0]; i++) {
        pp_error result =
            raw.call(&base, bad_segments[i], "big", NULL, 0, &arena, &response, &error);
        services_check_transport_error(result, &error, NULL);
        result = raw.call(&base, "probe", bad_segments[i], NULL, 0, &arena, &response, &error);
        services_check_transport_error(result, &error, NULL);
    }

    // CRLF and invalid headers are rejected, and NULL header fields return PP_ERROR_NULL
    const pp_http_header crlf_name[] = {{"X-Bad\r\nEvil", "1"}};
    pp_curl_transport bad_hdr = {probe_url, 1, crlf_name, NULL, PP_FORMAT_BINARY, 0};
    pp_transport bad_raw = pp_curl_transport_get(&bad_hdr);
    services_check_transport_error(
        bad_raw.call(&bad_hdr, "probe", "big", NULL, 0, &arena, &response, &error),
        &error,
        NULL
    );
    const pp_http_header crlf_val[] = {{"X-Good", "ok\r\nInjected: 1"}};
    bad_hdr.headers = crlf_val;
    services_check_transport_error(
        bad_raw.call(&bad_hdr, "probe", "big", NULL, 0, &arena, &response, &error),
        &error,
        NULL
    );
    const pp_http_header null_hdr[] = {{NULL, "1"}};
    bad_hdr.headers = null_hdr;
    CHECK_ERROR(
        bad_raw.call(&bad_hdr, "probe", "big", NULL, 0, &arena, &response, &error),
        PP_ERROR_NULL
    );

    // redirects are not followed
    services_check_transport_error(
        raw.call(&base, "probe", "redirect", NULL, 0, &arena, &response, &error),
        &error,
        "unexpected status: 302"
    );

    // response size limit is enforced
    pp_curl_transport capped = {probe_url, 0, NULL, NULL, PP_FORMAT_BINARY, 16};
    pp_transport capped_raw = pp_curl_transport_get(&capped);
    services_check_transport_error(
        capped_raw.call(&capped, "probe", "big", NULL, 0, &arena, &response, &error),
        &error,
        "response exceeds size limit"
    );

    // non-200 error bodies are preserved when valid UTF-8 and dropped when bare or invalid UTF-8
    pp_error result = raw.call(&base, "probe", "plain", NULL, 0, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);
    CHECK(error.service.message != NULL && strcmp(error.service.message, "custom reason") == 0);
    result = raw.call(&base, "probe", "bare", NULL, 0, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);
    CHECK(error.service.message == NULL);
    result = raw.call(&base, "probe", "invalid_utf8", NULL, 0, &arena, &response, &error);
    services_check_client_reason(result, &error, PP_REASON_BAD_REQUEST);
    CHECK(error.service.message == NULL);

    // user Content-Type header cannot override transport format Content-Type
    const pp_http_header spoof[] = {{"content-type", "text/plain"}};
    pp_curl_transport json_spoof = {probe_url, 1, spoof, NULL, PP_FORMAT_JSON, 0};
    pp_transport json_raw = pp_curl_transport_get(&json_spoof);
    CHECK_OK(json_raw.call(&json_spoof, "probe", "ct", NULL, 0, &arena, &response, &error));
    CHECK(
        response.len == strlen("application/json") &&
        memcmp(response.data, "application/json", response.len) == 0
    );

    curl_global_cleanup();
    pp_arena_free(&arena);
    MHD_stop_daemon(daemon);
}

const test_case service_tests[] = {
    {"names", test_names},
    {"calls", test_calls},
    {"errors", test_errors},
    {"implementation_errors", test_implementation_errors},
    {"call_memory", test_call_memory},
    {"json_calls", test_json_calls},
    {"json_floats", test_json_floats},
    {"formats", test_formats},
    {"calls_named_like_keywords", test_calls_named_like_keywords},
    {"renames", test_renames},
    {"vectors", test_vectors},
    {"routes", test_routes},
    {"route_formats", test_route_formats},
    {"route_authorization", test_route_authorization},
    {"error_reasons", test_error_reasons},
    {"other_errors", test_other_errors},
    {"clients", test_clients},
    {"sub_service_clients", test_sub_service_clients},
    {"json_clients", test_json_clients},
    {"client_errors", test_client_errors},
    {"http_clients", test_http_clients},
    {"http_server", test_http_server},
    {"refused_bodies", test_refused_bodies},
    {"http_hardening", test_http_hardening},
};

const size_t service_test_count = sizeof service_tests / sizeof service_tests[0];
