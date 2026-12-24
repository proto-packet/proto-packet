#pragma once

#include <condition_variable>
#include <coroutine>
#include <exception>
#include <mutex>
#include <utility>
#include <variant>

// The functions of a promise and an awaiter aren't static, since a static one warns in each coroutine
// of a program.
// NOLINTBEGIN(readability-convert-member-functions-to-static)

namespace proto_packet::detail {

/// The value of a coroutine that ended, or its exception.
template <typename T>
class TaskResult {
public:
    void set_value(T value) {
        value_.template emplace<1>(std::move(value));
    }

    void set_exception(const std::exception_ptr& exception) noexcept {
        exception_ = exception;
    }

    /// Takes the value, or throws the exception.
    T take() {
        if (exception_) {
            std::rethrow_exception(exception_);
        }
        return std::get<1>(std::move(value_));
    }

private:
    std::variant<std::monostate, T> value_;
    std::exception_ptr exception_;
};

} // namespace proto_packet::detail

namespace proto_packet {

/// A coroutine that makes a value, which starts when it is awaited.
///
/// # Note
/// - A task can await any awaitable, such as the ones of the async library of the program.
/// - It is awaited once, and an exception of the coroutine goes to what awaits it.
/// - What awaits it goes on where the task ended. (ex: on a thread of an IO loop)
/// - A task that has started isn't destroyed until it ends.
template <typename T>
class [[nodiscard]] Task {
public:
    class promise_type;

    /// Creates a new `Task` of the coroutine of the `other`, which has none left.
    Task(Task&& other) noexcept
        : handle_(std::exchange(other.handle_, nullptr)) {}

    /// Destroys the coroutine, and takes the one of the `other`.
    Task& operator=(Task&& other) noexcept {
        if (this != &other) {
            destroy();
            handle_ = std::exchange(other.handle_, nullptr);
        }
        return *this;
    }

    Task(const Task&) = delete;
    Task& operator=(const Task&) = delete;

    ~Task() {
        destroy();
    }

    /// Starts the coroutine, and gets its value when it ends.
    auto operator co_await() && noexcept {
        return Awaiter{handle_};
    }

private:
    using Handle = std::coroutine_handle<promise_type>;

    /// Starts the coroutine at the `handle` for the coroutine that awaits it.
    struct Awaiter {
        Handle handle;

        bool await_ready() const noexcept {
            return false;
        }

        std::coroutine_handle<> await_suspend(std::coroutine_handle<> waiter) const noexcept {
            handle.promise().waiter_ = waiter;
            return handle;
        }

        T await_resume() const {
            return handle.promise().result_.take();
        }
    };

    /// Goes on with the coroutine that awaits the one that ended.
    struct FinalAwaiter {
        bool await_ready() const noexcept {
            return false;
        }

        std::coroutine_handle<> await_suspend(Handle handle) const noexcept {
            return handle.promise().waiter_;
        }

        void await_resume() const noexcept {}
    };

    explicit Task(Handle handle) noexcept
        : handle_(handle) {}

    /// Destroys the coroutine, if there is one.
    void destroy() noexcept {
        if (handle_) {
            handle_.destroy();
        }
    }

    Handle handle_;
};

/// The promise of the coroutine of a [Task], which the compiler uses.
template <typename T>
class Task<T>::promise_type {
public:
    Task get_return_object() noexcept {
        return Task(Handle::from_promise(*this));
    }

    std::suspend_always initial_suspend() noexcept {
        return {};
    }

    FinalAwaiter final_suspend() noexcept {
        return {};
    }

    void return_value(T value) {
        result_.set_value(std::move(value));
    }

    void unhandled_exception() noexcept {
        result_.set_exception(std::current_exception());
    }

private:
    friend class Task;

    std::coroutine_handle<> waiter_;
    detail::TaskResult<T> result_;
};

} // namespace proto_packet

namespace proto_packet::detail {

/// A coroutine that starts at once and that nothing awaits.
///
/// # Note
/// - An exception of the coroutine ends the program.
struct Detached {
    struct promise_type {
        Detached get_return_object() noexcept {
            return {};
        }

        std::suspend_never initial_suspend() noexcept {
            return {};
        }

        std::suspend_never final_suspend() noexcept {
            return {};
        }

        void return_void() noexcept {}

        [[noreturn]] void unhandled_exception() noexcept {
            std::terminate();
        }
    };
};

/// The end of a task that a thread waits for.
template <typename T>
class WaitState {
public:
    /// Sets the `result` of the task, and wakes the thread that waits.
    void finish(TaskResult<T> result) {
        const std::scoped_lock lock(mutex_);
        result_ = std::move(result);
        is_done_ = true;
        ended_.notify_one();
    }

    /// Waits for the end of the task. Gets its value, or throws its exception.
    T wait() {
        std::unique_lock lock(mutex_);
        ended_.wait(lock, [this] {
            return is_done_;
        });
        return result_.take();
    }

private:
    std::mutex mutex_;
    std::condition_variable ended_;
    TaskResult<T> result_;
    bool is_done_ = false;
};

/// Runs the `task` for the thread that waits for the `state`, which has both.
template <typename T>
Detached run_waited(Task<T>& task, WaitState<T>& state) {
    TaskResult<T> result;
    try {
        result.set_value(co_await std::move(task));
    } catch (...) {
        result.set_exception(std::current_exception());
    }
    state.finish(std::move(result));
}

/// Runs the `task`, then calls `done` with its value.
template <typename T, typename F>
Detached run_detached(Task<T> task, F done) {
    done(co_await std::move(task));
}

} // namespace proto_packet::detail

// NOLINTEND(readability-convert-member-functions-to-static)

namespace proto_packet {

/// Starts the `task` on this thread, and waits for it to end. Gets its value.
///
/// # Note
/// - An exception of the task goes through.
/// - It blocks the thread, so it isn't for a thread the task needs. (ex: the one of an IO loop)
template <typename T>
T sync_wait(Task<T> task) {
    detail::WaitState<T> state;
    detail::run_waited(task, state);
    return state.wait();
}

/// Starts the `task` on this thread, and calls `done` with its value where it ends.
///
/// # Note
/// - It bridges to a library of callbacks, and gets back when the task first waits.
/// - An exception of the task or of `done` ends the program.
template <typename T, typename F>
void start(Task<T> task, F done) {
    detail::run_detached(std::move(task), std::move(done));
}

} // namespace proto_packet
