#include "pp_internal.h"

/** The media type of the body of an error, which is its text. */
static const char pp_text_media_type[] = "text/plain; charset=utf-8";

/** The start of the query parameter with the name of the format of a call. */
static const char pp_format_param[] = "fmt=";

/**
 * Finds the call of the `path` of the service of the `info`, or gets `NULL`.
 *
 * The path of a call is a `/`, the name of the service, a `/` and the name of the call.
 */
static const char *pp_path_call(const pp_service_info *info, const char *path) {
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
static bool pp_find_format_param(const char *query, const char **value, size_t *len) {
    const size_t start_len = sizeof pp_format_param - 1;
    const char *param = query;
    while (param != NULL) {
        size_t param_len = strcspn(param, "&");
        if (param_len >= start_len && strncmp(param, pp_format_param, start_len) == 0) {
            *value = param + start_len;
            *len = param_len - start_len;
            return true;
        }
        param = param[param_len] == '\0' ? NULL : param + param_len + 1;
    }
    return false;
}

/**
 * Finds the `format` of the call of the `request`.
 *
 * - The format is the `fmt` parameter of the query, else the content type, else binary.
 * - The media type of the content type is before its parameters, which can have any bytes.
 * - A media type with a byte that isn't ASCII isn't a format.
 */
static bool pp_find_format(const pp_http_request *request, pp_format *format) {
    const char *name;
    size_t len;
    if (pp_find_format_param(request->query, &name, &len)) {
        return pp_format_from_name(name, len, format);
    }
    const char *content_type = request->content_type;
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

/** Checks if the `a` and the `b` are the same text, ignoring the case of ASCII letters. */
static bool pp_is_same_name(const char *a, const char *b) {
    for (; *a != '\0' && *b != '\0'; a++, b++) {
        if (pp_ascii_lower(*a) != pp_ascii_lower(*b)) {
            return false;
        }
    }
    return *a == *b;
}

const char *pp_http_find_header(const pp_http_request *request, const char *name) {
    if (request == NULL || name == NULL || request->headers == NULL) {
        return NULL;
    }
    for (size_t i = 0; i < request->header_count; i++) {
        const pp_http_header *header = &request->headers[i];
        if (header->name != NULL && pp_is_same_name(header->name, name)) {
            return header->value;
        }
    }
    return NULL;
}

/**
 * Authorizes the `call` of the `service` with the `authorizer`, and gets its `context`.
 *
 * Without an authorizer, or its function, the context is `NULL`.
 */
static pp_error pp_http_authorize(
    const pp_http_authorizer *authorizer,
    const char *service,
    const char *call,
    const pp_http_request *request,
    pp_arena *arena,
    void **context,
    pp_service_error *error
) {
    *context = NULL;
    if (authorizer == NULL || authorizer->authorize == NULL) {
        return PP_OK;
    }
    if (arena == NULL) {
        return PP_ERROR_NULL;
    }
    return authorizer->authorize(authorizer->state, service, call, request, arena, context, error);
}

/** Handles the call of the `request`, and sets the body of the `response` when it succeeds. */
static pp_error pp_http_call(
    const pp_service *service,
    const pp_http_authorizer *authorizer,
    const pp_http_request *request,
    pp_arena *arena,
    pp_http_response *response,
    pp_service_error *error
) {
    if (service == NULL || service->info == NULL || request == NULL || request->method == NULL ||
        request->path == NULL) {
        return PP_ERROR_NULL;
    }
    const char *call = pp_path_call(service->info, request->path);
    if (call == NULL) {
        return pp_service_fail(error, PP_REASON_NOT_FOUND, NULL);
    }
    if (strcmp(request->method, "POST") != 0) {
        return pp_service_fail(error, PP_REASON_METHOD_NOT_ALLOWED, NULL);
    }
    const char *name = service->info->name;
    void *context;
    pp_error result = pp_http_authorize(authorizer, name, call, request, arena, &context, error);
    if (result != PP_OK) {
        return result;
    }
    pp_format format;
    if (!pp_find_format(request, &format)) {
        return pp_service_fail(error, PP_REASON_UNSUPPORTED_MEDIA_TYPE, NULL);
    }
    const pp_bytes *body = &request->body;
    result = pp_service_handle(
        service,
        context,
        call,
        format,
        body->data,
        body->len,
        arena,
        &response->body,
        error
    );
    if (result == PP_OK) {
        response->content_type = pp_format_media_type(format);
    }
    return result;
}

/** Sets the `response` to the static `text` of an error with the `status`. */
static void pp_http_text(pp_http_response *response, uint16_t status, const char *text) {
    response->status = status;
    response->content_type = pp_text_media_type;
    response->body.data = (const uint8_t *)text;
    response->body.len = strlen(text);
}

/**
 * Sets the `response` of a call that failed with the `result`, and gets the error of the response.
 *
 * - A service error is its status, with its reason phrase and its message as the body.
 * - Another error is an internal server error, without its text.
 * - The body of a message is in the `arena`, and with no memory left it is an internal server
 *   error.
 */
static pp_error pp_http_error(
    pp_error result,
    const pp_service_error *error,
    pp_arena *arena,
    pp_http_response *response
) {
    if (result != PP_ERROR_SERVICE) {
        pp_http_text(response, PP_REASON_INTERNAL_SERVER_ERROR, "Internal Server Error");
        return result;
    }
    pp_service_error_reason reason = pp_known_reason(error->reason);
    const char *phrase = pp_reason_phrase(reason);
    pp_http_text(response, (uint16_t)reason, phrase);
    if (error->message == NULL) {
        return result;
    }
    size_t len = pp_service_error_text(phrase, error->message, NULL, 0);
    char *text = arena == NULL ? NULL : pp_arena_alloc(arena, len + 1, 1);
    if (text == NULL) {
        pp_http_text(response, PP_REASON_INTERNAL_SERVER_ERROR, "Internal Server Error");
        return PP_ERROR_OUT_OF_MEMORY;
    }
    (void)pp_service_error_text(phrase, error->message, text, len + 1);
    response->body.data = (const uint8_t *)text;
    response->body.len = len;
    return result;
}

pp_error pp_http_handle(
    const pp_service *service,
    const pp_http_request *request,
    pp_arena *arena,
    pp_http_response *response
) {
    return pp_http_handle_authorized(service, NULL, request, arena, response);
}

pp_error pp_http_handle_authorized(
    const pp_service *service,
    const pp_http_authorizer *authorizer,
    const pp_http_request *request,
    pp_arena *arena,
    pp_http_response *response
) {
    if (response == NULL) {
        return PP_ERROR_NULL;
    }
    response->status = 200;
    response->body.data = NULL;
    response->body.len = 0;
    pp_service_error error = {PP_REASON_INTERNAL_SERVER_ERROR, NULL};
    pp_error result = pp_http_call(service, authorizer, request, arena, response, &error);
    return result == PP_OK ? PP_OK : pp_http_error(result, &error, arena, response);
}
