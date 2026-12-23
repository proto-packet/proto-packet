#include "proto_packet_microhttpd.h"

#include <stdlib.h>
#include <string.h>

/** The media type of the body of an error, which is its text. */
static const char pp_microhttpd_text[] = "text/plain; charset=utf-8";

/** The status of a body of more than the limit. */
static const unsigned int pp_microhttpd_too_large = 413;

/** The start of the query parameter with the name of the format of a call. */
static const char pp_microhttpd_format_param[] = "fmt=";

/* Requests */

/** A request that is being read, with its path, its query, and its body so far. */
typedef struct pp_microhttpd_request {
    const char *path;
    const char *query;
    uint8_t *body;
    size_t len;
    size_t capacity;
    pp_arena arena;
    const char *call;
    void *context;
    pp_format format;

    /** Whether the first call of the access handler, which has only the headers, was made. */
    bool started;

    /** Whether the arena has been initialized. */
    bool has_arena;

    /** Whether the body is more than the limit, after which the rest of it isn't kept. */
    bool too_large;

    bool out_of_memory;

    /** The URI as it was sent, with a `0` in place of its `?`. */
    char uri[];
} pp_microhttpd_request;

/** Gets a new request with the `uri` as it was sent, or `NULL` with no memory left. */
static void *pp_microhttpd_uri(void *state, const char *uri, struct MHD_Connection *connection) {
    (void)state;
    (void)connection;
    const char *text = uri == NULL ? "" : uri;
    size_t len = strlen(text);
    pp_microhttpd_request *request = malloc(sizeof *request + len + 1);
    if (request == NULL) {
        return NULL;
    }
    memcpy(request->uri, text, len + 1);
    char *query = strchr(request->uri, '?');
    if (query != NULL) {
        *query++ = '\0';
    }
    request->path = request->uri;
    request->query = query;
    request->body = NULL;
    request->len = 0;
    request->capacity = 0;
    request->call = NULL;
    request->context = NULL;
    request->format = PP_FORMAT_BINARY;
    request->started = false;
    request->has_arena = false;
    request->too_large = false;
    request->out_of_memory = false;
    return request;
}

/** Frees the request that is the `request_state`, when its connection is done with it. */
static void pp_microhttpd_completed(
    void *state,
    struct MHD_Connection *connection,
    void **request_state,
    enum MHD_RequestTerminationCode code
) {
    (void)state;
    (void)connection;
    (void)code;
    pp_microhttpd_request *request = *request_state;
    if (request != NULL) {
        if (request->has_arena) {
            pp_arena_free(&request->arena);
        }
        free(request->body);
        free(request);
        *request_state = NULL;
    }
}

/** Releases the buffered body of the `request`. */
static void pp_microhttpd_drop_body(pp_microhttpd_request *request) {
    free(request->body);
    request->body = NULL;
    request->len = 0;
    request->capacity = 0;
}

/** Appends the `len` bytes of the `data` to the body of the `request`, up to the `limit`. */
static void pp_microhttpd_append(
    pp_microhttpd_request *request,
    size_t limit,
    const char *data,
    size_t len
) {
    if (request->too_large || request->out_of_memory) {
        return;
    }
    if (len > limit - request->len) {
        pp_microhttpd_drop_body(request);
        request->too_large = true;
        return;
    }
    size_t needed = request->len + len;
    if (needed > request->capacity) {
        size_t capacity = request->capacity == 0 ? 256 : request->capacity;
        if (capacity > limit) {
            capacity = limit;
        }
        while (capacity < needed) {
            capacity = capacity <= limit / 2 ? capacity * 2 : limit;
        }
        uint8_t *grown = realloc(request->body, capacity);
        if (grown == NULL) {
            pp_microhttpd_drop_body(request);
            request->out_of_memory = true;
            return;
        }
        request->body = grown;
        request->capacity = capacity;
    }
    memcpy(request->body + request->len, data, len);
    request->len = needed;
}

/** Finds the call of the `path` of the service of the `info`, or gets `NULL`. */
static const char *pp_microhttpd_path_call(const pp_service_info *info, const char *path) {
    size_t name_len = strlen(info->name);
    if (path[0] != '/' || strncmp(path + 1, info->name, name_len) != 0 ||
        path[name_len + 1] != '/') {
        return NULL;
    }
    const char *call = path + name_len + 2;
    for (size_t i = 0; i < info->count; i++) {
        if (strcmp(info->calls[i].name, call) == 0) {
            return info->calls[i].name;
        }
    }
    return NULL;
}

/** Finds the value of the `fmt` parameter of the `query`, and its `len`. */
static bool pp_microhttpd_find_format_param(const char *query, const char **value, size_t *len) {
    const size_t start_len = sizeof pp_microhttpd_format_param - 1;
    const char *param = query;
    while (param != NULL) {
        size_t param_len = strcspn(param, "&");
        if (param_len >= start_len && strncmp(param, pp_microhttpd_format_param, start_len) == 0) {
            *value = param + start_len;
            *len = param_len - start_len;
            return true;
        }
        param = param[param_len] == '\0' ? NULL : param + param_len + 1;
    }
    return false;
}

/** Finds the `format` of a call from its `query` and `content_type`. */
static bool pp_microhttpd_find_format(
    const char *query,
    const char *content_type,
    pp_format *format
) {
    const char *name;
    size_t len;
    if (pp_microhttpd_find_format_param(query, &name, &len)) {
        return pp_format_from_name(name, len, format);
    }
    if (content_type == NULL) {
        *format = PP_FORMAT_BINARY;
        return true;
    }
    size_t media_type_len = strcspn(content_type, ";");
    for (size_t i = 0; i < media_type_len; i++) {
        if ((unsigned char)content_type[i] >= 0x80) {
            return false;
        }
    }
    return pp_format_from_media_type(content_type, media_type_len, format);
}

/** Checks if the `Content-Length` header exceeds `limit`. */
static bool pp_microhttpd_content_length_too_large(
    struct MHD_Connection *connection,
    size_t limit
) {
    const char *header =
        MHD_lookup_connection_value(connection, MHD_HEADER_KIND, MHD_HTTP_HEADER_CONTENT_LENGTH);
    if (header == NULL) {
        return false;
    }
    while (*header == ' ' || *header == '\t') {
        header++;
    }
    if (*header < '0' || *header > '9') {
        return false;
    }
    size_t value = 0;
    while (*header >= '0' && *header <= '9') {
        size_t digit = (size_t)(*header - '0');
        if (value > (limit - digit) / 10) {
            return true;
        }
        value = value * 10 + digit;
        header++;
    }
    return value > limit;
}

/* Headers */

/** The headers of a request, as they are read. */
typedef struct pp_microhttpd_headers {
    pp_http_header *data;
    size_t len;
    size_t capacity;
} pp_microhttpd_headers;

/** Appends the header with the `name` and the `value` to the `pp_microhttpd_headers` of the `state`. */
static enum MHD_Result pp_microhttpd_header(
    void *state,
    enum MHD_ValueKind kind,
    const char *name,
    const char *value
) {
    (void)kind;
    pp_microhttpd_headers *headers = state;
    if (headers->len == headers->capacity) {
        return MHD_NO;
    }
    headers->data[headers->len++] = (pp_http_header){name, value == NULL ? "" : value};
    return MHD_YES;
}

/** Sets the headers of the `request` to those of the `connection`, in the `arena`. */
static pp_error pp_microhttpd_headers_of(
    struct MHD_Connection *connection,
    pp_arena *arena,
    pp_http_request *request
) {
    int count = MHD_get_connection_values(connection, MHD_HEADER_KIND, NULL, NULL);
    if (count <= 0) {
        return PP_OK;
    }
    size_t capacity = (size_t)count;
    pp_http_header *data = pp_arena_alloc(arena, capacity * sizeof *data, _Alignof(pp_http_header));
    if (data == NULL) {
        return PP_ERROR_OUT_OF_MEMORY;
    }
    pp_microhttpd_headers headers = {data, 0, capacity};
    (void)MHD_get_connection_values(connection, MHD_HEADER_KIND, pp_microhttpd_header, &headers);
    request->header_count = headers.len;
    request->headers = data;
    return PP_OK;
}

/* Responses */

/**
 * Answers the request of the `connection` with the `status` and the `len` bytes of the `body`.
 *
 * The body is copied, so it can be in the arena of the call.
 */
static enum MHD_Result pp_microhttpd_respond(
    struct MHD_Connection *connection,
    unsigned int status,
    const char *content_type,
    const uint8_t *body,
    size_t len,
    bool close_connection
) {
    uint8_t *copy = malloc(len == 0 ? 1 : len);
    if (copy == NULL) {
        return MHD_NO;
    }
    if (len != 0) {
        memcpy(copy, body, len);
    }
    struct MHD_Response *response =
        MHD_create_response_from_buffer_with_free_callback(len, copy, free);
    if (response == NULL) {
        free(copy);
        return MHD_NO;
    }
    enum MHD_Result result =
        MHD_add_response_header(response, MHD_HTTP_HEADER_CONTENT_TYPE, content_type);
    if (result == MHD_YES && status == (unsigned int)PP_REASON_METHOD_NOT_ALLOWED) {
        result = MHD_add_response_header(response, MHD_HTTP_HEADER_ALLOW, MHD_HTTP_METHOD_POST);
    }
    if (result == MHD_YES && close_connection) {
        result = MHD_add_response_header(response, MHD_HTTP_HEADER_CONNECTION, "close");
    }
    if (result == MHD_YES) {
        result = MHD_queue_response(connection, status, response);
    }
    MHD_destroy_response(response);
    return result;
}

/** Answers the request of the `connection` with the error `text` and the `status`. */
static enum MHD_Result pp_microhttpd_respond_text(
    struct MHD_Connection *connection,
    unsigned int status,
    const char *text,
    bool close_connection
) {
    const uint8_t *body = (const uint8_t *)text;
    return pp_microhttpd_respond(
        connection,
        status,
        pp_microhttpd_text,
        body,
        strlen(text),
        close_connection
    );
}

/** Answers the request of the `connection` with a failed call or authorization error. */
static enum MHD_Result pp_microhttpd_respond_error(
    struct MHD_Connection *connection,
    pp_error result,
    const pp_service_error *error,
    pp_arena *arena,
    bool close_connection
) {
    if (result != PP_ERROR_SERVICE) {
        return pp_microhttpd_respond_text(
            connection,
            PP_REASON_INTERNAL_SERVER_ERROR,
            "Internal Server Error",
            close_connection
        );
    }
    const char *phrase = pp_reason_phrase(error->reason);
    unsigned int status = (unsigned int)error->reason;
    if (phrase == NULL) {
        status = PP_REASON_INTERNAL_SERVER_ERROR;
        phrase = "Internal Server Error";
    }
    if (error->message == NULL) {
        return pp_microhttpd_respond_text(connection, status, phrase, close_connection);
    }
    size_t phrase_len = strlen(phrase);
    size_t message_len = strlen(error->message);
    if (phrase_len > SIZE_MAX - message_len - 3) {
        return pp_microhttpd_respond_text(
            connection,
            PP_REASON_INTERNAL_SERVER_ERROR,
            "Internal Server Error",
            close_connection
        );
    }
    size_t len = phrase_len + 2 + message_len;
    char *text = pp_arena_alloc(arena, len + 1, 1);
    if (text == NULL) {
        return pp_microhttpd_respond_text(
            connection,
            PP_REASON_INTERNAL_SERVER_ERROR,
            "Internal Server Error",
            close_connection
        );
    }
    memcpy(text, phrase, phrase_len);
    text[phrase_len] = ':';
    text[phrase_len + 1] = ' ';
    memcpy(text + phrase_len + 2, error->message, message_len);
    text[len] = '\0';
    return pp_microhttpd_respond(
        connection,
        status,
        pp_microhttpd_text,
        (const uint8_t *)text,
        len,
        close_connection
    );
}

/** Checks route, method, authorization, format, and `Content-Length` before buffering the body. */
static enum MHD_Result pp_microhttpd_start_request(
    const pp_microhttpd_server *server,
    struct MHD_Connection *connection,
    const char *method,
    pp_microhttpd_request *request
) {
    request->started = true;
    pp_arena_init(&request->arena);
    request->has_arena = true;
    request->call = pp_microhttpd_path_call(server->service.info, request->path);
    if (request->call == NULL) {
        return pp_microhttpd_respond_text(connection, PP_REASON_NOT_FOUND, "Not Found", true);
    }
    if (strcmp(method, "POST") != 0) {
        return pp_microhttpd_respond_text(
            connection,
            PP_REASON_METHOD_NOT_ALLOWED,
            "Method Not Allowed",
            true
        );
    }
    const char *content_type =
        MHD_lookup_connection_value(connection, MHD_HEADER_KIND, MHD_HTTP_HEADER_CONTENT_TYPE);
    pp_http_request head = {
        method,
        request->path,
        request->query,
        content_type,
        {NULL, 0},
        0,
        NULL,
    };
    if (pp_microhttpd_headers_of(connection, &request->arena, &head) != PP_OK) {
        return pp_microhttpd_respond_text(
            connection,
            PP_REASON_INTERNAL_SERVER_ERROR,
            "Internal Server Error",
            true
        );
    }
    const pp_http_authorizer *authorizer = server->authorizer;
    if (authorizer != NULL && authorizer->authorize != NULL) {
        pp_service_error error = {PP_REASON_INTERNAL_SERVER_ERROR, NULL};
        pp_error result = authorizer->authorize(
            authorizer->state,
            server->service.info->name,
            request->call,
            &head,
            &request->arena,
            &request->context,
            &error
        );
        if (result != PP_OK) {
            return pp_microhttpd_respond_error(connection, result, &error, &request->arena, true);
        }
    }
    if (!pp_microhttpd_find_format(request->query, content_type, &request->format)) {
        return pp_microhttpd_respond_text(
            connection,
            PP_REASON_UNSUPPORTED_MEDIA_TYPE,
            "Unsupported Media Type",
            true
        );
    }
    size_t limit = server->body_limit == 0 ? PP_MICROHTTPD_BODY_LIMIT : server->body_limit;
    if (pp_microhttpd_content_length_too_large(connection, limit)) {
        return pp_microhttpd_respond_text(
            connection,
            pp_microhttpd_too_large,
            "Content Too Large",
            true
        );
    }
    return MHD_YES;
}

/** Handles the call of the `read` request, and answers it. */
static enum MHD_Result pp_microhttpd_handle(
    const pp_microhttpd_server *server,
    struct MHD_Connection *connection,
    pp_microhttpd_request *read
) {
    pp_bytes body = {NULL, 0};
    pp_service_error error = {PP_REASON_INTERNAL_SERVER_ERROR, NULL};
    pp_error result = pp_service_handle(
        &server->service,
        read->context,
        read->call,
        read->format,
        read->body,
        read->len,
        &read->arena,
        &body,
        &error
    );
    if (result != PP_OK) {
        return pp_microhttpd_respond_error(connection, result, &error, &read->arena, false);
    }
    const char *media_type = pp_format_media_type(read->format);
    if (media_type == NULL) {
        return pp_microhttpd_respond_text(
            connection,
            PP_REASON_INTERNAL_SERVER_ERROR,
            "Internal Server Error",
            false
        );
    }
    return pp_microhttpd_respond(connection, 200, media_type, body.data, body.len, false);
}

/* Serving */

/**
 * Reads the request of the `connection` into its `request_state`, and answers it when it is read.
 *
 * - The first call validates headers before buffering any body bytes.
 * - Each next call buffers a part of the body up to the limit, and the last one handles the call.
 */
static enum MHD_Result pp_microhttpd_access(
    void *state,
    struct MHD_Connection *connection,
    const char *url,
    const char *method,
    const char *version,
    const char *upload_data,
    size_t *upload_data_size,
    void **request_state
) {
    (void)url;
    (void)version;
    const pp_microhttpd_server *server = state;
    pp_microhttpd_request *request = *request_state;
    if (request == NULL) {
        return MHD_NO;
    }
    if (!request->started) {
        return pp_microhttpd_start_request(server, connection, method, request);
    }
    if (*upload_data_size != 0) {
        size_t limit = server->body_limit == 0 ? PP_MICROHTTPD_BODY_LIMIT : server->body_limit;
        pp_microhttpd_append(request, limit, upload_data, *upload_data_size);
        *upload_data_size = 0;
        return MHD_YES;
    }
    if (request->too_large) {
        return pp_microhttpd_respond_text(
            connection,
            pp_microhttpd_too_large,
            "Content Too Large",
            true
        );
    }
    if (request->out_of_memory) {
        unsigned int status = PP_REASON_INTERNAL_SERVER_ERROR;
        return pp_microhttpd_respond_text(connection, status, "Internal Server Error", true);
    }
    return pp_microhttpd_handle(server, connection, request);
}

struct MHD_Daemon *pp_microhttpd_start(
    pp_microhttpd_server *server,
    unsigned int flags,
    uint16_t port,
    const struct MHD_OptionItem *options
) {
    static const struct MHD_OptionItem none[] = {{MHD_OPTION_END, 0, NULL}};
    if (server == NULL || server->service.info == NULL) {
        return NULL;
    }
    return MHD_start_daemon(
        flags,
        port,
        NULL,
        NULL,
        pp_microhttpd_access,
        server,
        MHD_OPTION_ARRAY,
        options == NULL ? none : options,
        MHD_OPTION_URI_LOG_CALLBACK,
        pp_microhttpd_uri,
        NULL,
        MHD_OPTION_NOTIFY_COMPLETED,
        pp_microhttpd_completed,
        NULL,
        MHD_OPTION_END
    );
}
