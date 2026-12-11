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
    bool out_of_memory;
} pp_curl_body;

/** Appends the `count` bytes of the `data` to the `pp_curl_body` that is the `state`. */
static size_t pp_curl_write(char *data, size_t size, size_t count, void *state) {
    pp_curl_body *body = state;
    size_t len = size * count;
    if (len > body->capacity - body->len) {
        size_t capacity = body->capacity == 0 ? 256 : body->capacity;
        while (len > capacity - body->len && capacity <= SIZE_MAX / 2) {
            capacity *= 2;
        }
        uint8_t *grown = len > capacity - body->len ? NULL : realloc(body->data, capacity);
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

/* Requests */

/** Gets the `url` of the `call` of the `service` at the `base` URL, in the `arena`. */
static pp_error pp_curl_url(
    const char *base,
    const char *service,
    const char *call,
    pp_arena *arena,
    char **url
) {
    size_t base_len = strlen(base);
    while (base_len != 0 && base[base_len - 1] == '/') {
        base_len--;
    }
    size_t len = base_len + strlen(service) + strlen(call) + 2;
    *url = pp_arena_alloc(arena, len + 1, 1);
    if (*url == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    (void)snprintf(*url, len + 1, "%.*s/%s/%s", (int)base_len, base, service, call);
    return PP_OK;
}

/** Appends the header with the `name` & the `value` to the `list`, with its line in the `arena`. */
static pp_error pp_curl_header(
    struct curl_slist **list,
    const char *name,
    const char *value,
    pp_arena *arena
) {
    size_t len = strlen(name) + strlen(value) + 2;
    char *line = pp_arena_alloc(arena, len + 1, 1);
    if (line == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    (void)snprintf(line, len + 1, "%s: %s", name, value);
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
    struct curl_slist **list
) {
    *list = NULL;
    const char *media_type = pp_format_media_type(transport->format);
    pp_error result = pp_curl_header(list, "Content-Type", media_type, arena);
    for (size_t i = 0; result == PP_OK && i < transport->header_count; i++) {
        const pp_http_header *header = &transport->headers[i];
        result = pp_curl_header(list, header->name, header->value, arena);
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
    const char *url,
    const struct curl_slist *headers,
    const uint8_t *request,
    size_t len,
    pp_curl_body *body
) {
    static const char empty[] = "";
    CURLcode code = curl_easy_setopt(handle, CURLOPT_URL, url);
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
    (void)curl_easy_setopt(handle, CURLOPT_WRITEDATA, NULL);
    return code;
}

/* Responses */

/** Fails the call as a transport error with the `message`. */
static pp_error pp_curl_fail(pp_client_error *error, const char *message) {
    error->message = message;
    return pp_client_fail(error, PP_CLIENT_TRANSPORT, PP_OK);
}

/**
 * Gets the `response` of a call from its `status` & its `body`, in the `arena`.
 *
 * A status that is a reason is a service error, & its message follows the reason phrase & `: `.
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
    size_t phrase_len = strlen(phrase);
    if (body->len > phrase_len + 2 && memcmp(body->data, phrase, phrase_len) == 0 &&
        memcmp(body->data + phrase_len, ": ", 2) == 0) {
        char *message = NULL;
        pp_error result =
            pp_curl_copy(body->data + phrase_len + 2, body->len - phrase_len - 2, arena, &message);
        if (result != PP_OK) {
            return result;
        }
        error->service.message = message;
    }
    return pp_client_fail(error, PP_CLIENT_SERVICE, PP_ERROR_SERVICE);
}

/* Calls */

/** Makes the call with the `handle` & the `headers`, & gets its response from its status. */
static pp_error pp_curl_send(
    CURL *handle,
    const char *url,
    const struct curl_slist *headers,
    const uint8_t *request,
    size_t len,
    pp_arena *arena,
    pp_bytes *response,
    pp_client_error *error
) {
    pp_curl_body body = {NULL, 0, 0, false};
    CURLcode code = pp_curl_post(handle, url, headers, request, len, &body);
    long status = 0;
    if (code == CURLE_OK) {
        code = curl_easy_getinfo(handle, CURLINFO_RESPONSE_CODE, &status);
    }
    pp_error result = PP_OK;
    if (body.out_of_memory) {
        result = PP_ERROR_OUT_OF_MEMORY;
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
    pp_error result = pp_curl_url(transport->url, service, call, arena, &url);
    struct curl_slist *headers = NULL;
    if (result == PP_OK) {
        result = pp_curl_headers(transport, arena, &headers);
    }
    if (result != PP_OK) {
        return result;
    }
    CURL *handle = transport->handle != NULL ? transport->handle : curl_easy_init();
    if (handle == NULL) {
        result = pp_curl_fail(error, "libcurl can't make a handle");
    } else {
        result = pp_curl_send(handle, url, headers, request, len, arena, response, error);
    }
    if (handle != transport->handle) {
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
