#include "server.hpp"

#include <arpa/inet.h>
#include <netinet/in.h>
#include <poll.h>
#include <sys/socket.h>
#include <unistd.h>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

using proto_packet::HttpHeader;
using proto_packet::HttpRequest;
using proto_packet::HttpResponse;

namespace test {

namespace {

/// The most bytes of the line & the headers of a request.
constexpr std::size_t max_head = 8192;

/// A request that was read, whose text & body it holds.
struct ReadRequest {
    std::string head;
    std::vector<HttpHeader> headers;
    std::vector<std::uint8_t> body;
    HttpRequest request;
};

/// Reads from the `connection` until the `buffer` has the `len` bytes, & gets whether it does.
bool read_all(int connection, std::vector<std::uint8_t>& buffer, std::size_t len) {
    while (buffer.size() < len) {
        std::vector<std::uint8_t> chunk(len - buffer.size());
        const ssize_t count = recv(connection, chunk.data(), chunk.size(), 0);
        if (count <= 0) {
            return false;
        }
        buffer.insert(buffer.end(), chunk.begin(), chunk.begin() + count);
    }
    return true;
}

/// Reads the line & the headers of a request from the `connection` into the `head`.
///
/// Gets the bytes after them, which are the start of the body.
std::optional<std::string> read_head(int connection, std::string& head) {
    std::string buffer;
    while (buffer.size() < max_head) {
        std::string chunk(max_head - buffer.size(), '\0');
        const ssize_t count = recv(connection, chunk.data(), chunk.size(), 0);
        if (count <= 0) {
            return std::nullopt;
        }
        buffer.append(chunk, 0, static_cast<std::size_t>(count));
        const std::size_t end = buffer.find("\r\n\r\n");
        if (end != std::string::npos) {
            head = buffer.substr(0, end);
            return buffer.substr(end + 4);
        }
    }
    return std::nullopt;
}

/// Reads the request line `line` into the `request`, & gets whether it is one.
bool parse_line(std::string_view line, HttpRequest& request) {
    const std::size_t path = line.find(' ');
    const std::size_t version = path == std::string_view::npos ? path : line.find(' ', path + 1);
    if (version == std::string_view::npos) {
        return false;
    }
    std::string_view target = line.substr(path + 1, version - path - 1);
    const std::size_t query = target.find('?');
    if (query != std::string_view::npos) {
        request.query = target.substr(query + 1);
        target = target.substr(0, query);
    }
    request.method = line.substr(0, path);
    request.path = target;
    return true;
}

/// Reads the header `lines` into the `read` request, & gets the length of its body.
std::optional<std::size_t> parse_headers(std::string_view lines, ReadRequest& read) {
    std::size_t body_len = 0;
    while (!lines.empty()) {
        const std::size_t end = lines.find("\r\n");
        const std::string_view line = lines.substr(0, end);
        lines = end == std::string_view::npos ? std::string_view() : lines.substr(end + 2);
        const std::size_t colon = line.find(':');
        if (colon == std::string_view::npos) {
            return std::nullopt;
        }
        std::string_view value = line.substr(colon + 1);
        value.remove_prefix(std::min(value.find_first_not_of(' '), value.size()));
        const HttpHeader header{.name = line.substr(0, colon), .value = value};
        if (proto_packet::detail::equal_ignoring_ascii_case(header.name, "Content-Type")) {
            read.request.content_type = value;
        } else if (proto_packet::detail::equal_ignoring_ascii_case(header.name,
                                                                   "Content-Length")) {
            body_len = std::stoul(std::string(value));
        }
        read.headers.push_back(header);
    }
    return body_len;
}

/// Reads a request from the `connection` into the `read` request, & gets whether it did.
bool read_request(int connection, ReadRequest& read) {
    const std::optional<std::string> start = read_head(connection, read.head);
    if (!start) {
        return false;
    }
    const std::string_view head = read.head;
    const std::size_t line_end = head.find("\r\n");
    if (!parse_line(head.substr(0, line_end), read.request)) {
        return false;
    }
    const std::optional<std::size_t> body_len =
        line_end == std::string_view::npos ? 0 : parse_headers(head.substr(line_end + 2), read);
    if (!body_len || start->size() > *body_len) {
        return false;
    }
    read.body.assign(start->begin(), start->end());
    if (!read_all(connection, read.body, *body_len)) {
        return false;
    }
    read.request.headers = read.headers;
    read.request.body = read.body;
    return true;
}

/// Writes the `text` to the `connection`.
void write_all(int connection, std::string_view text) {
    while (!text.empty()) {
        const ssize_t count = send(connection, text.data(), text.size(), 0);
        if (count <= 0) {
            return;
        }
        text.remove_prefix(static_cast<std::size_t>(count));
    }
}

/// Writes the `response` to the `connection`.
void respond(int connection, const HttpResponse& response) {
    std::string text = "HTTP/1.1 " + std::to_string(response.status) + " Status\r\n";
    text += "Content-Type: " + std::string(response.content_type) + "\r\n";
    text += "Content-Length: " + std::to_string(response.body.size()) + "\r\n";
    text += "Connection: close\r\n\r\n";
    text.append(response.body.begin(), response.body.end());
    write_all(connection, text);
}

} // namespace

Server::Server(Handler handler)
    : handler_(std::move(handler)), socket_(::socket(AF_INET, SOCK_STREAM, 0)) {
    sockaddr_in address{};
    address.sin_family = AF_INET;
    (void)inet_pton(AF_INET, "127.0.0.1", &address.sin_addr);
    socklen_t len = sizeof address;
    auto* any = reinterpret_cast<sockaddr*>(&address);
    if (socket_ < 0 || bind(socket_, any, len) != 0 || listen(socket_, 16) != 0 ||
        getsockname(socket_, any, &len) != 0) {
        if (socket_ >= 0) {
            close(socket_);
        }
        throw std::runtime_error("the server can't start");
    }
    url_ = "http://127.0.0.1:" + std::to_string(ntohs(address.sin_port));
    thread_ = std::thread([this] {
        run();
    });
}

Server::~Server() {
    stopped_ = true;
    thread_.join();
    close(socket_);
}

void Server::run() {
    pollfd listening{.fd = socket_, .events = POLLIN, .revents = 0};
    while (!stopped_) {
        if (poll(&listening, 1, 20) <= 0) {
            continue;
        }
        const int connection = accept(socket_, nullptr, nullptr);
        if (connection >= 0) {
            serve(connection);
            close(connection);
        }
    }
}

void Server::serve(int connection) const {
    ReadRequest read;
    if (read_request(connection, read)) {
        respond(connection, handler_(read.request));
    }
}

} // namespace test
