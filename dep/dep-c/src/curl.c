#include "proto_packet_curl.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Bodies */

/** The body of a response, which grows as libcurl reads it. */
typedef struct pp_curl_body {
    uint8_t *data;
    size_t len;
    size_t capacity;
    size_t limit;
    bool too_large;
    bool out_of_memory;
} pp_curl_body;

/** Appends the `count` bytes of the `data` to the `pp_curl_body` that is the `state`. */
static size_t pp_curl_write(char *data, size_t size, size_t count, void *state) {
    pp_curl_body *body = state;
    if (size != 0 && count > SIZE_MAX / size) {
        body->too_large = true;
        return 0;
    }
    size_t len = size * count;
    if (len > body->limit - body->len) {
        body->too_large = true;
        return 0;
    }
    if (len == 0) {
        return 0;
    }
    if (len > body->capacity - body->len) {
        size_t capacity = body->capacity == 0 ? 256 : body->capacity;
        if (capacity > body->limit) {
            capacity = body->limit;
        }
        while (len > capacity - body->len) {
            capacity = capacity <= body->limit / 2 ? capacity * 2 : body->limit;
        }
        uint8_t *grown = realloc(body->data, capacity);
        if (grown == NULL) {
            body->out_of_memory = true;
            return 0;
        }
        body->data = grown;
        body->capacity = capacity;
    }
    memcpy(body->data + body->len, data, len);
    body->len += len;
    return len;
}

/** Copies the `len` bytes of the `data` to the `arena` with a `0` after them, as the `copy`. */
static pp_error pp_curl_copy(const void *data, size_t len, pp_arena *arena, char **copy) {
    *copy = pp_arena_alloc(arena, len + 1, 1);
    if (*copy == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    if (len != 0) {
        memcpy(*copy, data, len);
    }
    (*copy)[len] = '\0';
    return PP_OK;
}

/* Validation */

/** Fails the call as a transport error with the `message`. */
static pp_error pp_curl_fail(pp_client_error *error, const char *message) {
    error->message = message;
    return pp_client_fail(error, PP_CLIENT_TRANSPORT, PP_OK);
}

static char pp_curl_ascii_lower(char c) {
    return c >= 'A' && c <= 'Z' ? (char)(c - 'A' + 'a') : c;
}

static bool pp_curl_same_name(const char *a, const char *b) {
    for (; *a != '\0' && *b != '\0'; a++, b++) {
        if (pp_curl_ascii_lower(*a) != pp_curl_ascii_lower(*b)) {
            return false;
        }
    }
    return *a == *b;
}

static bool pp_curl_has_prefix_ignore_case(const char *text, size_t len, const char *prefix) {
    size_t prefix_len = strlen(prefix);
    if (len < prefix_len) {
        return false;
    }
    for (size_t i = 0; i < prefix_len; i++) {
        if (pp_curl_ascii_lower(text[i]) != prefix[i]) {
            return false;
        }
    }
    return true;
}

/** Checks if `c` is an RFC 9110 header token character. */
static bool pp_curl_is_tchar(char c) {
    if ((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
        return true;
    }
    return strchr("!#$%&'*+-.^_`|~", c) != NULL;
}

/** Checks if the header `name` is a valid non-empty HTTP token. */
static bool pp_curl_is_valid_header_name(const char *name) {
    if (name[0] == '\0') {
        return false;
    }
    for (const char *p = name; *p != '\0'; p++) {
        if (!pp_curl_is_tchar(*p)) {
            return false;
        }
    }
    return true;
}

/** Checks if the header `value` has no CR, LF, or other control characters. */
static bool pp_curl_is_valid_header_value(const char *value) {
    for (const char *p = value; *p != '\0'; p++) {
        unsigned char c = (unsigned char)*p;
        if ((c < 0x20 && c != '\t') || c == 0x7F) {
            return false;
        }
    }
    return true;
}

/** Checks if `segment` is a single safe URL path segment. */
static bool pp_curl_is_valid_segment(const char *segment) {
    if (segment[0] == '\0' || strcmp(segment, ".") == 0 || strcmp(segment, "..") == 0) {
        return false;
    }
    for (const char *p = segment; *p != '\0'; p++) {
        unsigned char c = (unsigned char)*p;
        if (c <= 0x20 || c == 0x7F || c == '/' || c == '\\' || c == '?' || c == '#' || c == '%') {
            return false;
        }
    }
    return true;
}

/** Checks if `base` of length `len` is a valid HTTP or HTTPS base URL without query or fragment. */
static bool pp_curl_is_valid_base(const char *base, size_t len) {
    size_t scheme_len = 0;
    if (pp_curl_has_prefix_ignore_case(base, len, "http://")) {
        scheme_len = 7;
    } else if (pp_curl_has_prefix_ignore_case(base, len, "https://")) {
        scheme_len = 8;
    } else {
        return false;
    }
    if (len <= scheme_len || base[scheme_len] == '/') {
        return false;
    }
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)base[i];
        if (c <= 0x20 || c == 0x7F || c == '?' || c == '#') {
            return false;
        }
    }
    return true;
}

/* Requests */

/** Gets the `url` of the `call` of the `service` at the `base` URL, in the `arena`. */
static pp_error pp_curl_url(
    const char *base,
    const char *service,
    const char *call,
    pp_arena *arena,
    char **url,
    pp_client_error *error
) {
    if (!pp_curl_is_valid_segment(service)) {
        return pp_curl_fail(error, "invalid service name");
    }
    if (!pp_curl_is_valid_segment(call)) {
        return pp_curl_fail(error, "invalid call name");
    }
    size_t base_len = strlen(base);
    while (base_len != 0 && base[base_len - 1] == '/') {
        base_len--;
    }
    if (!pp_curl_is_valid_base(base, base_len)) {
        return pp_curl_fail(error, "invalid base URL");
    }
    size_t service_len = strlen(service);
    size_t call_len = strlen(call);
    if (base_len > SIZE_MAX - service_len - 3 || base_len + service_len > SIZE_MAX - call_len - 3) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    size_t len = base_len + service_len + call_len + 2;
    char *out = pp_arena_alloc(arena, len + 1, 1);
    if (out == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    memcpy(out, base, base_len);
    out[base_len] = '/';
    memcpy(out + base_len + 1, service, service_len);
    out[base_len + 1 + service_len] = '/';
    memcpy(out + base_len + 2 + service_len, call, call_len);
    out[len] = '\0';
    *url = out;
    return PP_OK;
}

/** Appends the header with the `name` and the `value` to the `list`, with its line in the `arena`. */
static pp_error pp_curl_header(
    struct curl_slist **list,
    const char *name,
    const char *value,
    pp_arena *arena
) {
    size_t name_len = strlen(name);
    size_t value_len = strlen(value);
    if (name_len > SIZE_MAX - value_len - 3) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    size_t len = name_len + value_len + 2;
    char *line = pp_arena_alloc(arena, len + 1, 1);
    if (line == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    memcpy(line, name, name_len);
    line[name_len] = ':';
    line[name_len + 1] = ' ';
    memcpy(line + name_len + 2, value, value_len);
    line[len] = '\0';
    struct curl_slist *appended = curl_slist_append(*list, line);
    if (appended == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    *list = appended;
    return PP_OK;
}

/**
 * Gets the `list` of the headers of a call of the `transport`, in the `arena`.
 *
 * Without the `Expect` header, libcurl sends a large request without waiting for the server.
 */
static pp_error pp_curl_headers(
    const pp_curl_transport *transport,
    pp_arena *arena,
    struct curl_slist **list,
    pp_client_error *error
) {
    *list = NULL;
    pp_error result = PP_OK;
    for (size_t i = 0; result == PP_OK && i < transport->header_count; i++) {
        const pp_http_header *header = &transport->headers[i];
        if (header->name == NULL || header->value == NULL) {
            result = PP_ERROR_NULL;
        } else if (
            !pp_curl_is_valid_header_name(header->name) ||
            !pp_curl_is_valid_header_value(header->value)
        ) {
            result = pp_curl_fail(error, "invalid HTTP header");
        } else if (!pp_curl_same_name(header->name, "Content-Type")) {
            result = pp_curl_header(list, header->name, header->value, arena);
        }
    }
    if (result == PP_OK) {
        const char *media_type = pp_format_media_type(transport->format);
        result = pp_curl_header(list, "Content-Type", media_type, arena);
    }
    struct curl_slist *expect = result == PP_OK ? curl_slist_append(*list, "Expect:") : NULL;
    if (expect == NULL) {
        curl_slist_free_all(*list);
        *list = NULL;
        return result == PP_OK ? PP_ERROR_OUT_OF_MEMORY : result;
    }
    *list = expect;
    return PP_OK;
}

/** Posts the `len` bytes of the `request` to the `url` with the `headers`, into the `body`. */
static CURLcode pp_curl_post(
    CURL *handle,
    bool is_owned,
    const char *url,
    const struct curl_slist *headers,
    const uint8_t *request,
    size_t len,
    pp_curl_body *body
) {
    static const char empty[] = "";
    CURLcode code = CURLE_OK;
    if (is_owned) {
        code = curl_easy_setopt(handle, CURLOPT_FOLLOWLOCATION, 0L);
        if (code == CURLE_OK) {
#if defined(LIBCURL_VERSION_NUM) && LIBCURL_VERSION_NUM >= 0x075500
            code = curl_easy_setopt(handle, CURLOPT_PROTOCOLS_STR, "http,https");
#else
            code = curl_easy_setopt(
                handle,
                CURLOPT_PROTOCOLS,
                (long)(CURLPROTO_HTTP | CURLPROTO_HTTPS)
            );
#endif
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_CONNECTTIMEOUT, 10L);
        }
        if (code == CURLE_OK) {
            code = curl_easy_setopt(handle, CURLOPT_TIMEOUT, 30L);
        }
    }
    if (code == CURLE_OK) {
        code = curl_easy_setopt(handle, CURLOPT_URL, url);
    }
    if (code == CURLE_OK) {
        code = curl_easy_setopt(handle, CURLOPT_HTTPHEADER, headers);
    }
    if (code == CURLE_OK) {
        code = curl_easy_setopt(handle, CURLOPT_POSTFIELDSIZE_LARGE, (curl_off_t)len);
    }
    if (code == CURLE_OK) {
        code =
            curl_easy_setopt(handle, CURLOPT_POSTFIELDS, len == 0 ? empty : (const char *)request);
    }
    if (code == CURLE_OK) {
        code = curl_easy_setopt(handle, CURLOPT_WRITEFUNCTION, pp_curl_write);
    }
    if (code == CURLE_OK) {
        code = curl_easy_setopt(handle, CURLOPT_WRITEDATA, body);
    }
    if (code == CURLE_OK) {
        code = curl_easy_perform(handle);
    }
    // the handle doesn't keep what the call owns
    (void)curl_easy_setopt(handle, CURLOPT_HTTPHEADER, NULL);
    (void)curl_easy_setopt(handle, CURLOPT_POSTFIELDS, NULL);
    (void)curl_easy_setopt(handle, CURLOPT_WRITEFUNCTION, NULL);
    (void)curl_easy_setopt(handle, CURLOPT_WRITEDATA, NULL);
    return code;
}

/* Responses */

/**
 * Gets the `response` of a call from its `status` and its `body`, in the `arena`.
 *
 * A status that is a reason is a service error, with a UTF-8 body preserved as its message.
 */
static pp_error pp_curl_response(
    long status,
    const pp_curl_body *body,
    pp_arena *arena,
    pp_bytes *response,
    pp_client_error *error
) {
    if (status == 200) {
        char *copy = NULL;
        pp_error result = pp_curl_copy(body->data, body->len, arena, &copy);
        response->data = (const uint8_t *)copy;
        response->len = result == PP_OK ? body->len : 0;
        return result;
    }
    const pp_service_error_reason reason = (pp_service_error_reason)status;
    const char *phrase = status > 0 && status < 600 ? pp_reason_phrase(reason) : NULL;
    if (phrase == NULL) {
        char *message = pp_arena_alloc(arena, 32, 1);
        if (message == NULL) {
            return PP_ERROR_OUT_OF_MEMORY;
        }
        (void)snprintf(message, 32, "unexpected status: %ld", status);
        return pp_curl_fail(error, message);
    }
    error->service.reason = reason;
    error->service.message = NULL;
    size_t checked_len = 0;
    bool valid_text = body->len > 0 && memchr(body->data, '\0', body->len) == NULL &&
        pp_check_string((pp_string){(const char *)body->data, body->len}, &checked_len) == PP_OK;
    if (valid_text) {
        size_t phrase_len = strlen(phrase);
        const uint8_t *msg_data = body->data;
        size_t msg_len = body->len;
        bool has_message = true;
        if (body->len >= phrase_len && memcmp(body->data, phrase, phrase_len) == 0) {
            if (body->len == phrase_len) {
                has_message = false;
            } else if (
                body->len >= phrase_len + 2 && memcmp(body->data + phrase_len, ": ", 2) == 0
            ) {
                msg_data = body->data + phrase_len + 2;
                msg_len = body->len - phrase_len - 2;
            }
        }
        if (has_message) {
            char *message = NULL;
            pp_error result = pp_curl_copy(msg_data, msg_len, arena, &message);
            if (result != PP_OK) {
                return result;
            }
            error->service.message = message;
        }
    }
    return pp_client_fail(error, PP_CLIENT_SERVICE, PP_ERROR_SERVICE);
}

/* Calls */

/** Makes the call with the `handle` and the `headers`, and gets its response from its status. */
static pp_error pp_curl_send(
    CURL *handle,
    bool is_owned,
    size_t max_response_bytes,
    const char *url,
    const struct curl_slist *headers,
    const uint8_t *request,
    size_t len,
    pp_arena *arena,
    pp_bytes *response,
    pp_client_error *error
) {
    size_t limit = max_response_bytes == 0 ? PP_CURL_RESPONSE_LIMIT : max_response_bytes;
    pp_curl_body body = {NULL, 0, 0, limit, false, false};
    CURLcode code = pp_curl_post(handle, is_owned, url, headers, request, len, &body);
    long status = 0;
    if (code == CURLE_OK) {
        code = curl_easy_getinfo(handle, CURLINFO_RESPONSE_CODE, &status);
    }
    pp_error result = PP_OK;
    if (body.out_of_memory) {
        result = PP_ERROR_OUT_OF_MEMORY;
    } else if (body.too_large) {
        result = pp_curl_fail(error, "response exceeds size limit");
    } else if (code != CURLE_OK) {
        result = pp_curl_fail(error, curl_easy_strerror(code));
    } else {
        result = pp_curl_response(status, &body, arena, response, error);
    }
    free(body.data);
    return result;
}

/** Calls the `call` of the `service` with the `pp_curl_transport` that is the `state`. */
static pp_error pp_curl_call(
    void *state,
    const char *service,
    const char *call,
    const uint8_t *request,
    size_t len,
    pp_arena *arena,
    pp_bytes *response,
    pp_client_error *error
) {
    const pp_curl_transport *transport = state;
    if (transport == NULL || transport->url == NULL ||
        (transport->headers == NULL && transport->header_count != 0) || service == NULL ||
        call == NULL || (request == NULL && len != 0) || arena == NULL || response == NULL ||
        error == NULL) {
        return PP_ERROR_NULL;
    }
    response->data = NULL;
    response->len = 0;
    if (pp_format_media_type(transport->format) == NULL) {
        return pp_curl_fail(error, "the format of the transport isn't a format");
    }
    char *url = NULL;
    pp_error result = pp_curl_url(transport->url, service, call, arena, &url, error);
    struct curl_slist *headers = NULL;
    if (result == PP_OK) {
        result = pp_curl_headers(transport, arena, &headers, error);
    }
    if (result != PP_OK) {
        return result;
    }
    bool is_owned = transport->handle == NULL;
    CURL *handle = is_owned ? curl_easy_init() : transport->handle;
    if (handle == NULL) {
        result = pp_curl_fail(error, "libcurl can't make a handle");
    } else {
        result = pp_curl_send(
            handle,
            is_owned,
            transport->max_response_bytes,
            url,
            headers,
            request,
            len,
            arena,
            response,
            error
        );
    }
    if (is_owned) {
        curl_easy_cleanup(handle);
    }
    curl_slist_free_all(headers);
    return result;
}

pp_transport pp_curl_transport_get(pp_curl_transport *curl) {
    pp_format format = curl == NULL ? PP_FORMAT_BINARY : curl->format;
    pp_transport transport = {curl, pp_curl_call, format};
    return transport;
}
