#pragma once

#include <functional>
#include <string>
#include <thread>

#include <httplib.h>

namespace test {

/// An HTTP server of the tests, which serves on this machine in a thread.
class Server {
public:
    /// Adds the routes of a server.
    using Setup = std::function<void(httplib::Server&)>;

    /// Starts the server, once the `setup` adds its routes.
    explicit Server(const Setup& setup);

    Server(const Server&) = delete;
    Server(Server&&) = delete;
    Server& operator=(const Server&) = delete;
    Server& operator=(Server&&) = delete;

    /// Stops the server, and waits for its thread.
    ~Server();

    /// Gets the URL. (ex: `http://127.0.0.1:52000`)
    const std::string& url() const noexcept {
        return url_;
    }

private:
    httplib::Server server_;
    std::string url_;
    std::thread thread_;
};

} // namespace test
