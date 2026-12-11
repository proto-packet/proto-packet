package io.github.protopacket.service;

import java.util.Objects;

/**
 * A transport that calls a service in this process, with the same context for every call.
 *
 * <ul>
 *   <li>A call of another service is {@code NOT_FOUND}.
 *   <li>An exception of the service that isn't a {@link ServiceException} is thrown as it is.
 *   <li>A transport is immutable, so the format is set on a copy.
 * </ul>
 *
 * @param <C> the type of the context of a call
 */
public final class LocalTransport<C> implements Transport {

    /** The service. */
    private final Service<C> service;

    /** The context of every call. */
    private final C context;

    /** The format of the requests and the responses. */
    private final Format format;

    /**
     * Creates a new transport of a service, in the binary format.
     *
     * @param service the service
     * @param context the context of every call, or {@code null} for a service without a context
     */
    public LocalTransport(Service<C> service, C context) {
        this(service, context, Format.BINARY);
    }

    /**
     * Creates a new transport.
     *
     * @param service the service
     * @param context the context of every call
     * @param format the format
     */
    private LocalTransport(Service<C> service, C context, Format format) {
        this.service = Objects.requireNonNull(service);
        this.context = context;
        this.format = Objects.requireNonNull(format);
    }

    /**
     * Gets a copy of the transport in a format.
     *
     * @param format the format of the requests and the responses
     * @return the copy
     */
    public LocalTransport<C> withFormat(Format format) {
        return new LocalTransport<>(this.service, this.context, format);
    }

    @Override
    public Format format() {
        return this.format;
    }

    @Override
    public byte[] call(String service, String call, byte[] request) throws ClientException {
        if (!this.service.name().equals(service)) {
            throw new ClientException(new ServiceException(ServiceErrorReason.NOT_FOUND));
        }
        try {
            return this.service.handle(this.context, call, this.format, request);
        } catch (ServiceException error) {
            throw new ClientException(error);
        }
    }
}
