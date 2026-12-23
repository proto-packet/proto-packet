/**
 * The HTTP transport of the clients of the C runtime, with libcurl.
 *
 * - It is the library `proto_packet_curl`, which links libcurl and the runtime.
 * - The program calls `curl_global_init` before the first call, as libcurl needs.
 */

#ifndef PROTO_PACKET_CURL_H
#define PROTO_PACKET_CURL_H

#include <curl/curl.h>

#include "proto_packet.h"

#ifdef __cplusplus
extern "C" {
#endif

/** The most bytes of the body of a response, when the transport doesn't set its own limit. */
#define PP_CURL_RESPONSE_LIMIT ((size_t)64 << 20)

/** A transport that calls the services of a server over HTTP. */
typedef struct pp_curl_transport {
    /** The URL of the services. (ex: `https://example.com/api`) */
    const char *url;

    /** The number of headers. */
    size_t header_count;

    /** The headers of every call, which can be `NULL` when the `header_count` is 0. */
    const pp_http_header *headers;

    /**
     * The handle of every call, or `NULL` for a new handle for each call.
     *
     * - A handle keeps its connection for the next call, and has the options the program set.
     * - A handle makes one call at a time.
     */
    CURL *handle;

    /** The format of the requests and the responses, which is binary when it is left out. */
    pp_format format;

    /** The most bytes of the body of a response, or 0 for `PP_CURL_RESPONSE_LIMIT`. */
    size_t max_response_bytes;
} pp_curl_transport;

/**
 * Gets the transport of the `curl` transport, which must outlive it.
 *
 * - A call is a `POST` to `{url}/{service}/{call}` with the media type of the format.
 * - The format is set before the transport is gotten, which copies it.
 * - A status that is a reason fails as a service error, with the message after its reason phrase.
 * - Any other status, and a request that libcurl can't make, fail as a transport error.
 */
pp_transport pp_curl_transport_get(pp_curl_transport *curl);

#ifdef __cplusplus
}
#endif

#endif
