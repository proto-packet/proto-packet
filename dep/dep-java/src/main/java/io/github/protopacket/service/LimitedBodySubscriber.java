package io.github.protopacket.service;

import java.io.ByteArrayOutputStream;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.Flow;

/**
 * The subscriber of the body of a response, which stops the response once it exceeds a size limit.
 */
final class LimitedBodySubscriber implements HttpResponse.BodySubscriber<Optional<byte[]>> {

    /** The body, which is empty when it exceeds the limit. */
    private final CompletableFuture<Optional<byte[]>> body = new CompletableFuture<>();

    /** The bytes that arrived. */
    private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();

    /** The {@code Content-Length} of the response, or 0 without one. */
    private final long contentLength;

    /** The maximum size of the body in bytes. */
    private final int maxBytes;

    /** The subscription of the body. */
    private Flow.Subscription subscription;

    /**
     * Creates a new subscriber.
     *
     * @param contentLength the {@code Content-Length} of the response, or 0 without one
     * @param maxBytes the maximum size of the body in bytes
     */
    LimitedBodySubscriber(long contentLength, int maxBytes) {
        this.contentLength = contentLength;
        this.maxBytes = maxBytes;
    }

    @Override
    public CompletionStage<Optional<byte[]>> getBody() {
        return this.body;
    }

    @Override
    public void onSubscribe(Flow.Subscription subscription) {
        this.subscription = subscription;
        if (this.contentLength > this.maxBytes) {
            this.exceed();
        } else {
            subscription.request(Long.MAX_VALUE);
        }
    }

    @Override
    public void onNext(List<ByteBuffer> buffers) {
        for (ByteBuffer buffer : buffers) {
            if (this.body.isDone()) {
                return;
            }
            if (buffer.remaining() > this.maxBytes - this.bytes.size()) {
                this.exceed();
                return;
            }
            byte[] chunk = new byte[buffer.remaining()];
            buffer.get(chunk);
            this.bytes.write(chunk, 0, chunk.length);
        }
    }

    @Override
    public void onError(Throwable error) {
        this.body.completeExceptionally(error);
    }

    @Override
    public void onComplete() {
        this.body.complete(Optional.of(this.bytes.toByteArray()));
    }

    /** Stops the response, whose body exceeds the limit. */
    private void exceed() {
        this.subscription.cancel();
        this.body.complete(Optional.empty());
    }
}
