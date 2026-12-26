package io.github.protopacket.codec;

import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;

/**
 * The futures of the calls of a client, which stop their work when they fail or are cancelled.
 *
 * <p>A future that depends on another doesn't cancel it, so these do.
 */
public final class AsyncCalls {

    private AsyncCalls() {}

    /**
     * A function of the value of a future, which can throw.
     *
     * @param <S> the type of the value
     * @param <T> the type of the result
     */
    @FunctionalInterface
    public interface Step<S, T> {

        /**
         * Applies the function.
         *
         * @param value the value
         * @return the result
         * @throws Throwable if there is no result
         */
        T apply(S value) throws Throwable;
    }

    /**
     * Runs a call on a thread of its own, which is interrupted once the future fails or is cancelled.
     *
     * @param call the call
     * @param <T> the type of the result
     * @return the future of the result, which fails with the exception of the call
     */
    public static <T> CompletableFuture<T> run(Callable<T> call) {
        CompletableFuture<T> result = new CompletableFuture<>();
        Thread thread = Threads.create(() -> complete(result, null, (Void none) -> call.call()));
        result.whenComplete(
                (T value, Throwable error) -> {
                    if (error != null) {
                        thread.interrupt();
                    }
                });
        thread.start();
        return result;
    }

    /**
     * Gets a future that failed.
     *
     * @param error the exception it failed with
     * @param <T> the type of the result
     * @return the future
     */
    public static <T> CompletableFuture<T> failed(Throwable error) {
        CompletableFuture<T> result = new CompletableFuture<>();
        result.completeExceptionally(error);
        return result;
    }

    /**
     * Applies a step to the value of a future.
     *
     * @param source the future, which is cancelled once the result fails or is cancelled
     * @param step the step of the value
     * @param <S> the type of the value
     * @param <T> the type of the result
     * @return the future of the result, which fails with the exception of the future or the step
     */
    public static <S, T> CompletableFuture<T> then(CompletableFuture<S> source, Step<S, T> step) {
        return then(
                source,
                step,
                (Throwable error) -> {
                    throw error;
                });
    }

    /**
     * Applies a step to the value of a future, or another step to its exception.
     *
     * @param source the future, which is cancelled once the result fails or is cancelled
     * @param step the step of the value
     * @param failed the step of the exception, without the {@link CompletionException} around it
     * @param <S> the type of the value
     * @param <T> the type of the result
     * @return the future of the result, which fails with the exception of the step
     */
    public static <S, T> CompletableFuture<T> then(
            CompletableFuture<S> source, Step<S, T> step, Step<Throwable, T> failed) {
        CompletableFuture<T> result = new CompletableFuture<>();
        source.whenComplete(
                (S value, Throwable error) -> {
                    if (error == null) {
                        complete(result, value, step);
                    } else {
                        complete(result, unwrap(error), failed);
                    }
                });
        result.whenComplete(
                (T value, Throwable error) -> {
                    if (error != null) {
                        source.cancel(true);
                    }
                });
        return result;
    }

    /**
     * Completes a future with the result of a step, or with its exception.
     *
     * @param result the future
     * @param value the value of the step
     * @param step the step
     * @param <S> the type of the value
     * @param <T> the type of the result
     */
    private static <S, T> void complete(CompletableFuture<T> result, S value, Step<S, T> step) {
        T applied;
        try {
            applied = step.apply(value);
        } catch (Throwable error) {
            result.completeExceptionally(error);
            return;
        }
        result.complete(applied);
    }

    /**
     * Gets the exception inside of each {@link CompletionException} around it.
     *
     * @param error the exception
     * @return the exception inside
     */
    private static Throwable unwrap(Throwable error) {
        Throwable inner = error;
        while (inner instanceof CompletionException && inner.getCause() != null) {
            inner = inner.getCause();
        }
        return inner;
    }
}
