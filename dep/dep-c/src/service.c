#include "pp_internal.h"

/* Formats */

/** Every format. */
static const pp_format pp_formats[] = {PP_FORMAT_BINARY, PP_FORMAT_JSON};

/** Checks if the `c` is an ASCII space, which Rust's `str::trim` trims. */
static bool pp_is_space(char c) {
    return c == ' ' || (c >= '\t' && c <= '\r');
}

char pp_ascii_lower(char c) {
    return c >= 'A' && c <= 'Z' ? (char)(c - 'A' + 'a') : c;
}

/** Checks if the `len` bytes of the `text` are the lowercase `name`, in any case if `any_case`. */
static bool pp_is_name(const char *text, size_t len, const char *name, bool any_case) {
    if (strlen(name) != len) {
        return false;
    }
    for (size_t i = 0; i < len; i++) {
        char c = any_case ? pp_ascii_lower(text[i]) : text[i];
        if (c != name[i]) {
            return false;
        }
    }
    return true;
}

bool pp_format_from_name(const char *name, size_t len, pp_format *format) {
    if (name == NULL || format == NULL) {
        return false;
    }
    for (size_t i = 0; i < sizeof pp_formats / sizeof pp_formats[0]; i++) {
        if (pp_is_name(name, len, pp_format_name(pp_formats[i]), false)) {
            *format = pp_formats[i];
            return true;
        }
    }
    return false;
}

bool pp_format_from_media_type(const char *media_type, size_t len, pp_format *format) {
    if (media_type == NULL || format == NULL) {
        return false;
    }
    size_t end = 0;
    while (end < len && media_type[end] != ';') {
        end++;
    }
    size_t start = 0;
    while (start < end && pp_is_space(media_type[start])) {
        start++;
    }
    while (end > start && pp_is_space(media_type[end - 1])) {
        end--;
    }
    for (size_t i = 0; i < sizeof pp_formats / sizeof pp_formats[0]; i++) {
        const char *name = pp_format_media_type(pp_formats[i]);
        if (pp_is_name(media_type + start, end - start, name, true)) {
            *format = pp_formats[i];
            return true;
        }
    }
    return false;
}

const char *pp_format_name(pp_format format) {
    switch (format) {
        case PP_FORMAT_BINARY:
            return "binary";
        case PP_FORMAT_JSON:
            return "json";
    }
    return NULL;
}

const char *pp_format_media_type(pp_format format) {
    switch (format) {
        case PP_FORMAT_BINARY:
            return "application/octet-stream";
        case PP_FORMAT_JSON:
            return "application/json";
    }
    return NULL;
}

/* Errors */

const char *pp_reason_text(pp_service_error_reason reason) {
    switch (reason) {
        case PP_REASON_BAD_REQUEST:
            return "400 Bad Request";
        case PP_REASON_UNAUTHORIZED:
            return "401 Unauthorized";
        case PP_REASON_FORBIDDEN:
            return "403 Forbidden";
        case PP_REASON_NOT_FOUND:
            return "404 Not Found";
        case PP_REASON_METHOD_NOT_ALLOWED:
            return "405 Method Not Allowed";
        case PP_REASON_REQUEST_TIMEOUT:
            return "408 Request Timeout";
        case PP_REASON_CONFLICT:
            return "409 Conflict";
        case PP_REASON_UNSUPPORTED_MEDIA_TYPE:
            return "415 Unsupported Media Type";
        case PP_REASON_TOO_MANY_REQUESTS:
            return "429 Too Many Requests";
        case PP_REASON_INTERNAL_SERVER_ERROR:
            return "500 Internal Server Error";
        case PP_REASON_NOT_IMPLEMENTED:
            return "501 Not Implemented";
        case PP_REASON_BAD_GATEWAY:
            return "502 Bad Gateway";
        case PP_REASON_SERVICE_UNAVAILABLE:
            return "503 Service Unavailable";
        case PP_REASON_GATEWAY_TIMEOUT:
            return "504 Gateway Timeout";
    }
    return NULL;
}

const char *pp_reason_phrase(pp_service_error_reason reason) {
    const char *text = pp_reason_text(reason);
    // the text is the 3 digits of the status code & a space, & then the phrase
    return text == NULL ? NULL : text + 4;
}

pp_service_error_reason pp_known_reason(pp_service_error_reason reason) {
    return pp_reason_text(reason) == NULL ? PP_REASON_INTERNAL_SERVER_ERROR : reason;
}

size_t pp_service_error_text(const char *head, const char *message, char *buffer, size_t capacity) {
    const char *parts[] = {head, ": ", message};
    size_t count = message == NULL ? 1 : 3;
    size_t len = 0;
    for (size_t i = 0; i < count; i++) {
        size_t part_len = strlen(parts[i]);
        if (len < capacity) {
            size_t room = capacity - 1 - len;
            memcpy(buffer + len, parts[i], part_len < room ? part_len : room);
        }
        len += part_len;
    }
    if (capacity > 0) {
        buffer[len < capacity ? len : capacity - 1] = '\0';
    }
    return len;
}

pp_error pp_service_fail(
    pp_service_error *error,
    pp_service_error_reason reason,
    const char *message
) {
    if (error == NULL) {
        return PP_ERROR_NULL;
    }
    error->reason = reason;
    error->message = message;
    return PP_ERROR_SERVICE;
}

pp_error pp_write_service_error(
    const pp_service_error *error,
    char *buffer,
    size_t capacity,
    size_t *len
) {
    if (error == NULL || len == NULL || (buffer == NULL && capacity > 0)) {
        return PP_ERROR_NULL;
    }
    const char *text = pp_reason_text(pp_known_reason(error->reason));
    *len = pp_service_error_text(text, error->message, buffer, capacity);
    return *len < capacity ? PP_OK : PP_ERROR_TOO_SHORT;
}

/* Calls */

/** Finds the index of the call with the `name` of the `info`, & gets whether there is one. */
static bool pp_find_call(const pp_service_info *info, const char *name, size_t *index) {
    for (size_t i = 0; i < info->count; i++) {
        if (strcmp(info->calls[i].name, name) == 0) {
            *index = i;
            return true;
        }
    }
    return false;
}

/** Decodes the `len` bytes of the `request` in the `format` to the `value` of the `type`. */
static pp_error pp_decode_request(
    const pp_type *type,
    pp_format format,
    const uint8_t *request,
    size_t len,
    pp_arena *arena,
    void *value
) {
    if (format == PP_FORMAT_JSON) {
        return pp_read_json(type, (const char *)request, len, arena, value);
    }
    return pp_decode(type, request, len, arena, value);
}

/** Encodes the `value` of the `type` in the `format` to the `response` in the `arena`. */
static pp_error pp_encode_response(
    const pp_type *type,
    pp_format format,
    const void *value,
    pp_arena *arena,
    pp_bytes *response
) {
    if (format == PP_FORMAT_JSON) {
        pp_string json = {NULL, 0};
        pp_error error = pp_write_json_arena(type, value, arena, &json);
        response->data = (const uint8_t *)json.data;
        response->len = json.len;
        return error;
    }
    return pp_encode_arena(type, value, arena, response);
}

/**
 * Gets the `error` of decoding a request or encoding a response as a failed call.
 *
 * - An error of the value is the `reason`, with the text of the error as the message.
 * - The arena being out of memory is not, since the request & the response can be fine.
 */
static pp_error pp_call_error(
    pp_error error,
    pp_service_error_reason reason,
    pp_service_error *out
) {
    if (error == PP_OK || error == PP_ERROR_OUT_OF_MEMORY) {
        return error;
    }
    return pp_service_fail(out, reason, pp_error_text(error));
}

pp_error pp_service_handle(
    const pp_service *service,
    void *context,
    const char *call,
    pp_format format,
    const uint8_t *request,
    size_t len,
    pp_arena *arena,
    pp_bytes *response,
    pp_service_error *error
) {
    if (service == NULL || service->info == NULL || service->implementation == NULL ||
        call == NULL || (request == NULL && len > 0) || arena == NULL || response == NULL ||
        error == NULL) {
        return PP_ERROR_NULL;
    }
    response->data = NULL;
    response->len = 0;
    error->reason = PP_REASON_INTERNAL_SERVER_ERROR;
    error->message = NULL;
    const pp_service_info *info = service->info;
    size_t index;
    if (!pp_find_call(info, call, &index)) {
        return pp_service_fail(error, PP_REASON_NOT_FOUND, NULL);
    }
    if (pp_format_name(format) == NULL) {
        return pp_service_fail(error, PP_REASON_UNSUPPORTED_MEDIA_TYPE, NULL);
    }
    const pp_service_call *found = &info->calls[index];
    void *request_value = pp_arena_alloc(arena, found->request->size, found->request->align);
    void *response_value = pp_arena_zeros(arena, found->response->size, found->response->align);
    if (request_value == NULL || response_value == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_error result = pp_decode_request(found->request, format, request, len, arena, request_value);
    result = pp_call_error(result, PP_REASON_BAD_REQUEST, error);
    if (result != PP_OK) {
        return result;
    }
    const void *implementation = service->implementation;
    result =
        info->call(implementation, context, index, request_value, arena, response_value, error);
    if (result != PP_OK) {
        return result;
    }
    result = pp_encode_response(found->response, format, response_value, arena, response);
    return pp_call_error(result, PP_REASON_INTERNAL_SERVER_ERROR, error);
}
