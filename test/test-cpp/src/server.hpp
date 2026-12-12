#pragma once

#include <atomic>
#include <functional>
#include <string>
#include <thread>

#include <proto_packet/service.hpp>

namespace test {

/// An HTTP server of the tests, which serves on this machine in a thread.
///
/// # Note
/// - It reads one request of each connection, & closes the connection after its response.
/// - A request has a `Content-Length`, & its line & headers fit in 8 KiB.
class Server {
public:
    /// Answers a request.
    using Handler = std::function<proto_packet::HttpResponse(const proto_packet::HttpRequest&)>;

    /// Starts the server of the `handler`.
    explicit Server(Handler handler);

    Server(const Server&) = delete;
    Server(Server&&) = delete;
    Server& operator=(const Server&) = delete;
    Server& operator=(Server&&) = delete;

    /// Stops the server, & waits for its thread.
    ~Server();

    /// Gets the URL. (ex: `http://127.0.0.1:52000`)
    const std::string& url() const noexcept {
        return url_;
    }

private:
    /// Serves each connection until the server is stopped.
    void run();

    /// Answers the request of the `connection`.
    void serve(int connection) const;

    Handler handler_;
    int socket_ = -1;
    std::string url_;
    std::atomic<bool> stopped_ = false;
    std::thread thread_;
};

} // namespace test
