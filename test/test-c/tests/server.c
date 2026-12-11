#include "server.h"

#include <arpa/inet.h>
#include <netinet/in.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <unistd.h>

/* Requests */

/** A request that was read, whose text & body are in its buffer. */
typedef struct server_request {
    char head[SERVER_MAX_HEAD + 1];
    pp_http_header headers[SERVER_MAX_HEADERS];
    pp_http_request request;
    uint8_t *body;
} server_request;

/** Reads from the `connection` into the `buffer` until it has the `len` bytes, & gets whether it did. */
static bool server_read_all(int connection, uint8_t *buffer, size_t len) {
    size_t done = 0;
    while (done < len) {
        ssize_t count = recv(connection, buffer + done, len - done, 0);
        if (count <= 0) {
            return false;
        }
        done += (size_t)count;
    }
    return true;
}

/**
 * Reads the line & the headers of a request from the `connection` into the `head`.
 *
 * Gets the bytes of the head that are the start of the body, & sets their `len`.
 */
static char *server_read_head(int connection, char *head, size_t *len) {
    size_t done = 0;
    while (done < SERVER_MAX_HEAD) {
        ssize_t count = recv(connection, head + done, SERVER_MAX_HEAD - done, 0);
        if (count <= 0) {
            return NULL;
        }
        done += (size_t)count;
        head[done] = '\0';
        char *end = strstr(head, "\r\n\r\n");
        if (end != NULL) {
            *end = '\0';
            *len = done - (size_t)(end + 4 - head);
            return end + 4;
        }
    }
    return NULL;
}

/** Splits off the line that starts at the `text`, & gets the next line or `NULL`. */
static char *server_next_line(char *text) {
    char *end = strstr(text, "\r\n");
    if (end == NULL) {
        return NULL;
    }
    *end = '\0';
    return end + 2;
}

/** Reads the request line `line` into the `request`, & gets whether it is one. */
static bool server_parse_line(char *line, pp_http_request *request) {
    char *path = strchr(line, ' ');
    char *version = path == NULL ? NULL : strchr(path + 1, ' ');
    if (version == NULL) {
        return false;
    }
    *path++ = '\0';
    *version = '\0';
    char *query = strchr(path, '?');
    if (query != NULL) {
        *query++ = '\0';
    }
    request->method = line;
    request->path = path;
    request->query = query;
    return true;
}

/** Reads the header lines from the `lines` into the `read` request, & gets its body's length. */
static bool server_parse_headers(char *lines, server_request *read, size_t *body_len) {
    *body_len = 0;
    for (char *line = lines; line != NULL;) {
        char *next = server_next_line(line);
        char *colon = strchr(line, ':');
        if (colon == NULL || read->request.header_count == SERVER_MAX_HEADERS) {
            return false;
        }
        *colon = '\0';
        const char *value = colon + 1 + strspn(colon + 1, " ");
        read->headers[read->request.header_count++] = (pp_http_header){line, value};
        if (strcasecmp(line, "Content-Type") == 0) {
            read->request.content_type = value;
        } else if (strcasecmp(line, "Content-Length") == 0) {
            *body_len = (size_t)strtoull(value, NULL, 10);
        }
        line = next;
    }
    return true;
}

/** Reads a request from the `connection` into the `read` request, & gets whether it did. */
static bool server_read(int connection, server_request *read) {
    read->body = NULL;
    size_t start_len = 0;
    char *start = server_read_head(connection, read->head, &start_len);
    if (start == NULL) {
        return false;
    }
    char *lines = server_next_line(read->head);
    read->request = (pp_http_request){NULL, NULL, NULL, NULL, {NULL, 0}, 0, read->headers};
    size_t body_len = 0;
    if (!server_parse_line(read->head, &read->request) ||
        (lines != NULL && !server_parse_headers(lines, read, &body_len)) || start_len > body_len) {
        return false;
    }
    read->body = malloc(body_len + 1);
    if (read->body == NULL) {
        return false;
    }
    memcpy(read->body, start, start_len);
    read->request.body = (pp_bytes){read->body, body_len};
    return server_read_all(connection, read->body + start_len, body_len - start_len);
}

/* Responses */

/** Writes the `len` bytes of the `data` to the `connection`. */
static void server_write(int connection, const void *data, size_t len) {
    const uint8_t *bytes = data;
    while (len != 0) {
        ssize_t count = send(connection, bytes, len, 0);
        if (count <= 0) {
            return;
        }
        bytes += count;
        len -= (size_t)count;
    }
}

/** Writes the `response` to the `connection`. */
static void server_respond(int connection, const pp_http_response *response) {
    char head[256];
    int len = snprintf(
        head,
        sizeof head,
        "HTTP/1.1 %u Status\r\nContent-Type: %s\r\nContent-Length: %zu\r\n"
        "Connection: close\r\n\r\n",
        (unsigned)response->status,
        response->content_type == NULL ? "text/plain" : response->content_type,
        response->body.len
    );
    server_write(connection, head, (size_t)len);
    server_write(connection, response->body.data, response->body.len);
}

/** Answers the request of the `connection` with the handler of the `server`. */
static void server_serve(server *server, int connection) {
    server_request *read = malloc(sizeof *read);
    if (read != NULL && server_read(connection, read)) {
        pp_arena arena;
        pp_arena_init(&arena);
        pp_http_response response = {500, NULL, {NULL, 0}};
        server->handler(server->state, &read->request, &arena, &response);
        server_respond(connection, &response);
        pp_arena_free(&arena);
    }
    if (read != NULL) {
        free(read->body);
    }
    free(read);
}

/* Serving */

/** Serves each connection until the `server` that is the `state` is stopped. */
static void *server_run(void *state) {
    server *server = state;
    struct pollfd listening = {server->socket, POLLIN, 0};
    while (!atomic_load(&server->stopped)) {
        if (poll(&listening, 1, 20) <= 0) {
            continue;
        }
        int connection = accept(server->socket, NULL, NULL);
        if (connection >= 0) {
            server_serve(server, connection);
            close(connection);
        }
    }
    return NULL;
}

bool server_start(server *server, server_handler handler, void *state) {
    server->handler = handler;
    server->state = state;
    atomic_init(&server->stopped, false);
    server->socket = socket(AF_INET, SOCK_STREAM, 0);
    if (server->socket < 0) {
        return false;
    }
    struct sockaddr_in address;
    memset(&address, 0, sizeof address);
    address.sin_family = AF_INET;
    (void)inet_pton(AF_INET, "127.0.0.1", &address.sin_addr);
    socklen_t len = sizeof address;
    if (bind(server->socket, (struct sockaddr *)&address, len) != 0 ||
        listen(server->socket, 16) != 0 ||
        getsockname(server->socket, (struct sockaddr *)&address, &len) != 0) {
        close(server->socket);
        return false;
    }
    unsigned port = ntohs(address.sin_port);
    (void)snprintf(server->url, sizeof server->url, "http://127.0.0.1:%u", port);
    if (pthread_create(&server->thread, NULL, server_run, server) != 0) {
        close(server->socket);
        return false;
    }
    return true;
}

void server_stop(server *server) {
    atomic_store(&server->stopped, true);
    (void)pthread_join(server->thread, NULL);
    close(server->socket);
}
