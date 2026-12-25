/**
 * The HTTP server of the services of the C runtime, with libmicrohttpd.
 *
 * - It is the library `proto_packet_microhttpd`, which links libmicrohttpd and the runtime.
 * - A daemon serves one service, and answers each request like `pp_http_handle_authorized`.
 */

#ifndef PROTO_PACKET_MICROHTTPD_H
#define PROTO_PACKET_MICROHTTPD_H

#include <microhttpd.h>

#include "proto_packet.h"

#ifdef __cplusplus
extern "C" {
#endif

/** The most bytes of the body of a request, when the server doesn't set its own limit. */
#define PP_MICROHTTPD_BODY_LIMIT ((size_t)2 << 20)

/** A server of a service over HTTP. */
typedef struct pp_microhttpd_server {
    /** The service. */
    pp_service service;

    /** The authorizer of each call, or `NULL` to give each call a `NULL` context. */
    const pp_http_authorizer *authorizer;

    /** The most bytes of the body of a request, or 0 for `PP_MICROHTTPD_BODY_LIMIT`. */
    size_t body_limit;
} pp_microhttpd_server;

/**
 * Starts a daemon of libmicrohttpd that serves the `server`, which must outlive it.
 *
 * - The `flags`, the `port` and the `options` are those of `MHD_start_daemon`.
 * - The `options` end with `MHD_OPTION_END`, and can be `NULL`. (ex: a timeout or TLS)
 * - The daemon uses `MHD_OPTION_URI_LOG_CALLBACK` and `MHD_OPTION_NOTIFY_COMPLETED` of its own.
 * - The request of a call is its path and its query as they were sent, its headers and its body.
 * - A body of more than the limit is `413 Content Too Large`, and a 405 has `Allow: POST`.
 * - The body of a refused call is read up to the limit and dropped, before the response.
 * - The service and the authorizer are called from the threads of the daemon.
 *
 * Gets the daemon, which `MHD_stop_daemon` stops, or `NULL` when it can't start.
 */
struct MHD_Daemon *pp_microhttpd_start(
    pp_microhttpd_server *server,
    unsigned int flags,
    uint16_t port,
    const struct MHD_OptionItem *options
);

#ifdef __cplusplus
}
#endif

#endif
