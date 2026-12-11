/**
 * An HTTP server of the tests, which serves on this machine in a thread.
 *
 * - It reads one request of each connection, & closes the connection after its response.
 * - A request has a `Content-Length`, & its line & headers fit in `SERVER_MAX_HEAD` bytes.
 */

#ifndef SERVER_H
#define SERVER_H

#include <proto_packet.h>

#include <pthread.h>
#include <stdatomic.h>

/** The most bytes of the line & the headers of a request. */
#define SERVER_MAX_HEAD 8192

/** The most headers of a request. */
#define SERVER_MAX_HEADERS 32

/** Answers the `request` with the `response`, which can be in the `arena`. */
typedef void (*server_handler)(
    void *state,
    const pp_http_request *request,
    pp_arena *arena,
    pp_http_response *response
);

/** A server. */
typedef struct server {
    /** The handler of each request, & its state. */
    server_handler handler;
    void *state;

    /** The URL of the server. (ex: `http://127.0.0.1:52000`) */
    char url[32];

    int socket;
    pthread_t thread;
    atomic_bool stopped;
} server;

/** Starts the `server` of the `handler`, & gets whether it started. */
bool server_start(server *server, server_handler handler, void *state);

/** Stops the `server`, & waits for its thread. */
void server_stop(server *server);

#endif
