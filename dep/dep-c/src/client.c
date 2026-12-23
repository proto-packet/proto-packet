#include "pp_internal.h"

/* Errors */

pp_error pp_client_fail(pp_client_error *error, pp_client_error_kind kind, pp_error cause) {
    if (error == NULL) {
        return PP_ERROR_NULL;
    }
    error->kind = kind;
    error->cause = cause;
    return PP_ERROR_CLIENT;
}

/**
 * Gets the `error` of encoding a request or decoding a response as a failed call of the `kind`.
 *
 * The arena being out of memory is not, since the request and the response can be fine.
 */
static pp_error pp_client_value_error(
    pp_error error,
    pp_client_error_kind kind,
    pp_client_error *out
) {
    if (error == PP_OK || error == PP_ERROR_OUT_OF_MEMORY) {
        return error;
    }
    return pp_client_fail(out, kind, error);
}

/* Calls */

pp_error pp_client_call(
    const pp_transport *transport,
    const pp_service_info *info,
    size_t index,
    const void *request,
    pp_arena *arena,
    void *response,
    pp_client_error *error
) {
    if (transport == NULL || transport->call == NULL || info == NULL || index >= info->count ||
        request == NULL || arena == NULL || response == NULL || error == NULL) {
        return PP_ERROR_NULL;
    }
    const pp_service_call *call = &info->calls[index];
    memset(response, 0, call->response->size);
    error->kind = PP_CLIENT_TRANSPORT;
    error->cause = PP_OK;
    error->service.reason = PP_REASON_INTERNAL_SERVER_ERROR;
    error->service.message = NULL;
    error->message = NULL;
    pp_bytes encoded = {NULL, 0};
    pp_error result = pp_format_encode(call->request, transport->format, request, arena, &encoded);
    result = pp_client_value_error(result, PP_CLIENT_INVALID_REQUEST, error);
    if (result != PP_OK) {
        return result;
    }
    pp_bytes found = {NULL, 0};
    result = transport->call(
        transport->state,
        info->name,
        call->name,
        encoded.data,
        encoded.len,
        arena,
        &found,
        error
    );
    if (result != PP_OK) {
        return result;
    }
    result =
        pp_format_decode(call->response, transport->format, found.data, found.len, arena, response);
    return pp_client_value_error(result, PP_CLIENT_INVALID_RESPONSE, error);
}

/* Local Transports */

/** Calls the service of the `pp_local_transport` that is the `state`. */
static pp_error pp_local_call(
    void *state,
    const char *service,
    const char *call,
    const uint8_t *request,
    size_t len,
    pp_arena *arena,
    pp_bytes *response,
    pp_client_error *error
) {
    const pp_local_transport *local = state;
    if (local == NULL || local->service.info == NULL || service == NULL || response == NULL ||
        error == NULL) {
        return PP_ERROR_NULL;
    }
    response->data = NULL;
    response->len = 0;
    if (strcmp(service, local->service.info->name) != 0) {
        error->service.reason = PP_REASON_NOT_FOUND;
        error->service.message = NULL;
        return pp_client_fail(error, PP_CLIENT_SERVICE, PP_ERROR_SERVICE);
    }
    pp_error result = pp_service_handle(
        &local->service,
        local->context,
        call,
        local->format,
        request,
        len,
        arena,
        response,
        &error->service
    );
    if (result == PP_ERROR_SERVICE) {
        return pp_client_fail(error, PP_CLIENT_SERVICE, result);
    }
    return result;
}

pp_transport pp_local_transport_get(pp_local_transport *local) {
    pp_format format = local == NULL ? PP_FORMAT_BINARY : local->format;
    pp_transport transport = {local, pp_local_call, format};
    return transport;
}
