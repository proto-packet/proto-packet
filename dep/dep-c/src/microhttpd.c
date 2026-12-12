#include "proto_packet_microhttpd.h"

#include <stdlib.h>
#include <string.h>

/** The media type of the body of an error, which is its text. */
static const char pp_microhttpd_text[] = "text/plain; charset=utf-8";

/** The status of a body of more than the limit. */
static const unsigned int pp_microhttpd_too_large = 413;

/* Requests */

/** A request that is being read, with its path, its query & its body so far. */
typedef struct pp_microhttpd_request {
    const char *path;
    const char *query;
    uint8_t *body;
    size_t len;
    size_t capacity;

    /** Whether the first call of the access handler, which has only the headers, was made. */
    bool started;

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
    request->started = false;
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
        free(request->body);
        free(request);
        *request_state = NULL;
    }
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
        request->too_large = true;
        return;
    }
    size_t needed = request->len + len;
    if (needed > request->capacity) {
        size_t capacity = request->capacity == 0 ? 256 : request->capacity;
        while (capacity < needed) {
            capacity = capacity <= limit / 2 ? capacity * 2 : limit;
        }
        uint8_t *grown = realloc(request->body, capacity);
        if (grown == NULL) {
            request->out_of_memory = true;
            return;
        }
        request->body = grown;
        request->capacity = capacity;
    }
    memcpy(request->body + request->len, data, len);
    request->len = needed;
}

/* Headers */

/** The headers of a request, as they are read. */
typedef struct pp_microhttpd_headers {
    pp_http_header *data;
    size_t len;
    size_t capacity;
} pp_microhttpd_headers;

/** Appends the header with the `name` & the `value` to the `pp_microhttpd_headers` of the `state`. */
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
 * Answers the request of the `connection` with the `status` & the `len` bytes of the `body`.
 *
 * The body is copied, so it can be in the arena of the call.
 */
static enum MHD_Result pp_microhttpd_respond(
    struct MHD_Connection *connection,
    unsigned int status,
    const char *content_type,
    const uint8_t *body,
    size_t len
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
    if (result == MHD_YES) {
        result = MHD_queue_response(connection, status, response);
    }
    MHD_destroy_response(response);
    return result;
}

/** Answers the request of the `connection` with the error `text` & the `status`. */
static enum MHD_Result pp_microhttpd_respond_text(
    struct MHD_Connection *connection,
    unsigned int status,
    const char *text
) {
    const uint8_t *body = (const uint8_t *)text;
    return pp_microhttpd_respond(connection, status, pp_microhttpd_text, body, strlen(text));
}

/** Handles the call of the `read` request with the `method`, & answers it. */
static enum MHD_Result pp_microhttpd_handle(
    const pp_microhttpd_server *server,
    struct MHD_Connection *connection,
    const char *method,
    const pp_microhttpd_request *read
) {
    pp_arena arena;
    pp_arena_init(&arena);
    const char *content_type =
        MHD_lookup_connection_value(connection, MHD_HEADER_KIND, MHD_HTTP_HEADER_CONTENT_TYPE);
    pp_http_request request = {
        method,
        read->path,
        read->query,
        content_type,
        {read->body, read->len},
        0,
        NULL,
    };
    pp_http_response response = {PP_REASON_INTERNAL_SERVER_ERROR, NULL, {NULL, 0}};
    enum MHD_Result result = MHD_NO;
    if (pp_microhttpd_headers_of(connection, &arena, &request) == PP_OK) {
        const pp_http_authorizer *authorizer = server->authorizer;
        (void)pp_http_handle_authorized(&server->service, authorizer, &request, &arena, &response);
    }
    if (response.content_type == NULL) {
        result = pp_microhttpd_respond_text(connection, response.status, "Internal Server Error");
    } else {
        const pp_bytes *body = &response.body;
        result = pp_microhttpd_respond(
            connection,
            response.status,
            response.content_type,
            body->data,
            body->len
        );
    }
    pp_arena_free(&arena);
    return result;
}

/* Serving */

/**
 * Reads the request of the `connection` into its `request_state`, & answers it when it is read.
 *
 * - The first call has the headers, each next one has a part of the body, & the last one has none.
 * - Each part of the body is taken, so a body of more than the limit is read to its end too.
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
        request->started = true;
        return MHD_YES;
    }
    if (*upload_data_size != 0) {
        size_t limit = server->body_limit == 0 ? PP_MICROHTTPD_BODY_LIMIT : server->body_limit;
        pp_microhttpd_append(request, limit, upload_data, *upload_data_size);
        *upload_data_size = 0;
        return MHD_YES;
    }
    if (request->too_large) {
        return pp_microhttpd_respond_text(connection, pp_microhttpd_too_large, "Content Too Large");
    }
    if (request->out_of_memory) {
        unsigned int status = PP_REASON_INTERNAL_SERVER_ERROR;
        return pp_microhttpd_respond_text(connection, status, "Internal Server Error");
    }
    return pp_microhttpd_handle(server, connection, method, request);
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
