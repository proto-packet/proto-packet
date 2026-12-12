#include "server.hpp"

#include <stdexcept>
#include <string>

namespace test {

Server::Server(const Setup& setup) {
    setup(server_);
    const int port = server_.bind_to_any_port("127.0.0.1");
    if (port < 0) {
        throw std::runtime_error("the server can't start");
    }
    url_ = "http://127.0.0.1:" + std::to_string(port);
    thread_ = std::thread([this] {
        static_cast<void>(server_.listen_after_bind());
    });
    server_.wait_until_ready();
}

Server::~Server() {
    server_.stop();
    thread_.join();
}

} // namespace test
