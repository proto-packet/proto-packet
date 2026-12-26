package io.github.protopacket.service;

import io.github.protopacket.codec.AsyncCalls;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpRetryException;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URLConnection;
import java.util.Collections;
import java.util.Map;
import java.util.Objects;
import java.util.SortedMap;
import java.util.concurrent.CompletableFuture;

/**
 * A transport that calls a service over HTTP with an {@link HttpURLConnection}, which Android has.
 *
 * <ul>
 *   <li>It makes the same requests and gives the same errors as an {@link HttpTransport}, which is
 *       the one to use on a JVM.
 *   <li>A call blocks its thread, and Android allows no call on its main thread. A client's
 *       asynchronous calls each have a thread of their own.
 *   <li>The JDK drops the body of a 401, so an {@code UNAUTHORIZED} error has no message there.
 *   <li>A transport is immutable, so a header, format, timeout, or size limit is set on a copy.
 * </ul>
 */
public final class UrlConnectionTransport implements Transport {

    /** The default maximum response size in bytes. */
    public static final int DEFAULT_MAX_RESPONSE_BYTES = 64 * 1024 * 1024;

    /** The default connection timeout in milliseconds. */
    private static final int DEFAULT_CONNECT_TIMEOUT = 10_000;

    /** The default timeout of a response in milliseconds. */
    private static final int DEFAULT_TIMEOUT = 30_000;

    /** The base URI of the services. */
    private final URI baseUri;

    /** The headers of every call, by their names in any case. */
    private final SortedMap<String, String> headers;

    /** The format of the requests and the responses. */
    private final Format format;

    /** The maximum response size in bytes. */
    private final int maxResponseBytes;

    /** The most milliseconds to wait for the next bytes of a response. */
    private final int timeout;

    /**
     * Creates a new transport of the services at a URL.
     *
     * @param url the URL (ex: {@code https://example.com/api})
     * @throws IllegalArgumentException if the URL isn't a URI
     */
    public UrlConnectionTransport(String url) {
        this(
                URI.create(Objects.requireNonNull(url)),
                Collections.emptySortedMap(),
                Format.BINARY,
                DEFAULT_MAX_RESPONSE_BYTES,
                DEFAULT_TIMEOUT);
    }

    /**
     * Creates a new transport.
     *
     * @param baseUri the base URI
     * @param headers the immutable headers
     * @param format the format
     * @param maxResponseBytes the maximum response size in bytes
     * @param timeout the most milliseconds to wait for the next bytes of a response
     */
    private UrlConnectionTransport(
            URI baseUri,
            SortedMap<String, String> headers,
            Format format,
            int maxResponseBytes,
            int timeout) {
        this.baseUri = baseUri;
        this.headers = headers;
        this.format = Objects.requireNonNull(format);
        this.maxResponseBytes = maxResponseBytes;
        this.timeout = timeout;
    }

    /**
     * Gets a copy of the transport that sets a header for every call. (ex: {@code Authorization})
     *
     * @param name the name of the header, which replaces a header with the name in any case
     * @param value the value
     * @return the copy
     */
    public UrlConnectionTransport withHeader(String name, String value) {
        return new UrlConnectionTransport(
                this.baseUri,
                HttpCalls.withHeader(this.headers, name, value),
                this.format,
                this.maxResponseBytes,
                this.timeout);
    }

    /**
     * Gets a copy of the transport in a format.
     *
     * @param format the format of the requests and the responses
     * @return the copy
     */
    public UrlConnectionTransport withFormat(Format format) {
        return new UrlConnectionTransport(
                this.baseUri, this.headers, format, this.maxResponseBytes, this.timeout);
    }

    /**
     * Gets a copy of the transport with a maximum response size in bytes.
     *
     * @param maxBytes the maximum response size in bytes
     * @return the copy
     * @throws IllegalArgumentException if {@code maxBytes} is negative
     */
    public UrlConnectionTransport withMaxResponseBytes(int maxBytes) {
        if (maxBytes < 0) {
            throw new IllegalArgumentException("max response bytes must not be negative");
        }
        return new UrlConnectionTransport(
                this.baseUri, this.headers, this.format, maxBytes, this.timeout);
    }

    /**
     * Gets a copy of the transport with a timeout, which each wait for the next bytes of a response
     * has.
     *
     * @param milliseconds the positive timeout in milliseconds
     * @return the copy
     * @throws IllegalArgumentException if the timeout is not positive
     */
    public UrlConnectionTransport withTimeout(int milliseconds) {
        if (milliseconds <= 0) {
            throw new IllegalArgumentException("timeout must be positive");
        }
        return new UrlConnectionTransport(
                this.baseUri, this.headers, this.format, this.maxResponseBytes, milliseconds);
    }

    @Override
    public Format format() {
        return this.format;
    }

    @Override
    public byte[] call(String service, String call, byte[] request) throws ClientException {
        return this.send(this.open(service, call, request.length), request);
    }

    @Override
    public CompletableFuture<byte[]> callAsync(String service, String call, byte[] request) {
        HttpURLConnection connection;
        try {
            connection = this.open(service, call, request.length);
        } catch (ClientException error) {
            return AsyncCalls.failed(error);
        }
        CompletableFuture<byte[]> response = AsyncCalls.run(() -> this.send(connection, request));
        response.whenComplete(
                (byte[] body, Throwable error) -> {
                    if (response.isCancelled()) {
                        connection.disconnect();
                    }
                });
        return response;
    }

    /**
     * Opens the connection of a call, which connects once the request is sent.
     *
     * @param service the service name
     * @param call the call name
     * @param length the length of the request
     * @return the connection
     * @throws ClientException if the URI or a header is invalid
     */
    private HttpURLConnection open(String service, String call, int length) throws ClientException {
        try {
            URI uri = HttpCalls.uri(this.baseUri, service, call);
            URLConnection opened = uri.toURL().openConnection();
            if (!(opened instanceof HttpURLConnection connection)) {
                throw new ClientException(
                        ClientException.Kind.TRANSPORT, "not an HTTP URL: " + uri, null);
            }
            connection.setRequestMethod("POST");
            connection.setInstanceFollowRedirects(false);
            connection.setUseCaches(false);
            connection.setConnectTimeout(DEFAULT_CONNECT_TIMEOUT);
            connection.setReadTimeout(this.timeout);
            connection.setDoOutput(true);
            // a request of a known length is never sent again by the connection
            connection.setFixedLengthStreamingMode(length);
            for (Map.Entry<String, String> header : this.headers.entrySet()) {
                connection.setRequestProperty(header.getKey(), header.getValue());
            }
            connection.setRequestProperty("Content-Type", this.format.mediaType());
            if (!this.headers.containsKey("Accept")) {
                connection.setRequestProperty("Accept", this.format.mediaType());
            }
            return connection;
        } catch (IOException | IllegalArgumentException error) {
            throw HttpCalls.transportError(error);
        }
    }

    /**
     * Sends a request and gets the body of its response.
     *
     * @param connection the connection
     * @param request the encoded request
     * @return the body bytes
     * @throws ClientException if the call fails, the body exceeds the size limit or the status isn't
     *     a success
     */
    private byte[] send(HttpURLConnection connection, byte[] request) throws ClientException {
        try {
            int status = this.sendRequest(connection, request);
            byte[] body = this.readBody(connection, status);
            if (status != 200) {
                throw HttpCalls.statusError(status, body);
            }
            return body;
        } catch (HttpRetryException error) {
            // the JDK gives no response of a 401 to a request that it can't send again
            connection.disconnect();
            throw HttpCalls.statusError(error.responseCode(), new byte[0]);
        } catch (IOException error) {
            connection.disconnect();
            throw HttpCalls.transportError(error);
        }
    }

    /**
     * Sends a request and gets the status of its response.
     *
     * <p>A service can refuse a large request before it is sent, so a response is looked for after a
     * failed write too.
     *
     * @param connection the connection
     * @param request the encoded request
     * @return the status code
     * @throws IOException if there is no response
     */
    private int sendRequest(HttpURLConnection connection, byte[] request) throws IOException {
        try (OutputStream output = connection.getOutputStream()) {
            output.write(request);
        } catch (IOException error) {
            try {
                return this.status(connection);
            } catch (HttpRetryException refused) {
                throw refused;
            } catch (IOException missing) {
                throw error;
            }
        }
        return this.status(connection);
    }

    /**
     * Gets the status of the response.
     *
     * @param connection the connection
     * @return the status code
     * @throws IOException if there is no response or it isn't HTTP
     */
    private int status(HttpURLConnection connection) throws IOException {
        int status = connection.getResponseCode();
        if (status < 0) {
            throw new IOException("the response isn't HTTP");
        }
        return status;
    }

    /**
     * Reads the body of the response.
     *
     * @param connection the connection
     * @param status the status code
     * @return the body bytes, which are empty for an error without a body
     * @throws IOException if the body can't be read
     * @throws ClientException if the body exceeds the size limit
     */
    private byte[] readBody(HttpURLConnection connection, int status)
            throws IOException, ClientException {
        if (connection.getContentLengthLong() > this.maxResponseBytes) {
            connection.disconnect();
            throw HttpCalls.tooLarge(this.maxResponseBytes);
        }
        InputStream input =
                status < 400 ? connection.getInputStream() : connection.getErrorStream();
        if (input == null) {
            return new byte[0];
        }
        try (input) {
            ByteArrayOutputStream body = new ByteArrayOutputStream();
            byte[] chunk = new byte[8 * 1024];
            for (int read = input.read(chunk); read >= 0; read = input.read(chunk)) {
                if (read > this.maxResponseBytes - body.size()) {
                    connection.disconnect();
                    throw HttpCalls.tooLarge(this.maxResponseBytes);
                }
                body.write(chunk, 0, read);
            }
            return body.toByteArray();
        }
    }
}
