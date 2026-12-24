package io.github.protopacket.service;

import io.github.protopacket.codec.AsyncCalls;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.Collections;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.SortedMap;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;

/**
 * A transport that calls a service over HTTP, like its {@link HttpRouter} serves it.
 *
 * <ul>
 *   <li>Each call is a {@code POST} of its request to {@code {url}/{name}/{call}}.
 *   <li>The content type of a call is the media type of the format.
 *   <li>Redirects are not followed on the default client, and timeouts and response size limits are
 *       enforced.
 *   <li>An error is the reason of its status, with the body after its reason phrase as its message.
 *   <li>A status that isn't a reason is a {@code TRANSPORT} error.
 *   <li>A transport is immutable, so a header, format, timeout, or size limit is set on a copy.
 * </ul>
 */
public final class HttpTransport implements Transport {

    /** The default maximum response size in bytes. */
    public static final int DEFAULT_MAX_RESPONSE_BYTES = 64 * 1024 * 1024;

    /** The default connection timeout for a new client. */
    private static final Duration DEFAULT_CONNECT_TIMEOUT = Duration.ofSeconds(10);

    /** The default request timeout. */
    private static final Duration DEFAULT_TIMEOUT = Duration.ofSeconds(30);

    /** The client of the calls. */
    private final HttpClient client;

    /** The base URI of the services. */
    private final URI baseUri;

    /** The headers of every call, by their names in any case. */
    private final SortedMap<String, String> headers;

    /** The format of the requests and the responses. */
    private final Format format;

    /** The maximum response size in bytes. */
    private final int maxResponseBytes;

    /** The timeout of each request. */
    private final Duration timeout;

    /**
     * Creates a new transport of the services at a URL, which calls with a new client.
     *
     * @param url the URL (ex: {@code https://example.com/api})
     * @throws IllegalArgumentException if the URL isn't a URI
     */
    public HttpTransport(String url) {
        this(
                HttpClient.newBuilder()
                        .followRedirects(HttpClient.Redirect.NEVER)
                        .connectTimeout(DEFAULT_CONNECT_TIMEOUT)
                        .build(),
                url);
    }

    /**
     * Creates a new transport of the services at a URL, which calls with a client.
     *
     * @param client the client
     * @param url the URL (ex: {@code https://example.com/api})
     * @throws IllegalArgumentException if the URL isn't a URI
     */
    public HttpTransport(HttpClient client, String url) {
        this(
                client,
                URI.create(Objects.requireNonNull(url)),
                Collections.emptySortedMap(),
                Format.BINARY,
                DEFAULT_MAX_RESPONSE_BYTES,
                DEFAULT_TIMEOUT);
    }

    /**
     * Creates a new transport.
     *
     * @param client the client
     * @param baseUri the base URI
     * @param headers the immutable headers
     * @param format the format
     * @param maxResponseBytes the maximum response size in bytes
     * @param timeout the request timeout
     */
    private HttpTransport(
            HttpClient client,
            URI baseUri,
            SortedMap<String, String> headers,
            Format format,
            int maxResponseBytes,
            Duration timeout) {
        this.client = Objects.requireNonNull(client);
        this.baseUri = Objects.requireNonNull(baseUri);
        this.headers = headers;
        this.format = Objects.requireNonNull(format);
        this.maxResponseBytes = maxResponseBytes;
        this.timeout = Objects.requireNonNull(timeout);
    }

    /**
     * Gets a copy of the transport that sets a header for every call. (ex: {@code Authorization})
     *
     * @param name the name of the header, which replaces a header with the name in any case
     * @param value the value
     * @return the copy
     */
    public HttpTransport withHeader(String name, String value) {
        TreeMap<String, String> headers = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        headers.putAll(this.headers);
        headers.remove(Objects.requireNonNull(name));
        headers.put(name, Objects.requireNonNull(value));
        return new HttpTransport(
                this.client,
                this.baseUri,
                Collections.unmodifiableSortedMap(headers),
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
    public HttpTransport withFormat(Format format) {
        return new HttpTransport(
                this.client,
                this.baseUri,
                this.headers,
                format,
                this.maxResponseBytes,
                this.timeout);
    }

    /**
     * Gets a copy of the transport with a maximum response size in bytes.
     *
     * @param maxBytes the maximum response size in bytes
     * @return the copy
     * @throws IllegalArgumentException if {@code maxBytes} is negative
     */
    public HttpTransport withMaxResponseBytes(int maxBytes) {
        if (maxBytes < 0) {
            throw new IllegalArgumentException("max response bytes must not be negative");
        }
        return new HttpTransport(
                this.client, this.baseUri, this.headers, this.format, maxBytes, this.timeout);
    }

    /**
     * Gets a copy of the transport with a request timeout.
     *
     * @param timeout the positive request timeout
     * @return the copy
     * @throws IllegalArgumentException if {@code timeout} is not positive
     */
    public HttpTransport withTimeout(Duration timeout) {
        Objects.requireNonNull(timeout);
        if (timeout.isZero() || timeout.isNegative()) {
            throw new IllegalArgumentException("timeout must be positive");
        }
        return new HttpTransport(
                this.client,
                this.baseUri,
                this.headers,
                this.format,
                this.maxResponseBytes,
                timeout);
    }

    @Override
    public Format format() {
        return this.format;
    }

    @Override
    public byte[] call(String service, String call, byte[] request) throws ClientException {
        HttpRequest httpRequest = this.buildRequest(service, call, request);
        try {
            return this.responseBody(this.client.send(httpRequest, this::limitedBody));
        } catch (IOException error) {
            throw transportError(error);
        } catch (InterruptedException error) {
            Thread.currentThread().interrupt();
            throw new ClientException(ClientException.Kind.TRANSPORT, "interrupted", error);
        }
    }

    @Override
    public CompletableFuture<byte[]> callAsync(String service, String call, byte[] request) {
        HttpRequest httpRequest;
        try {
            httpRequest = this.buildRequest(service, call, request);
        } catch (ClientException error) {
            return CompletableFuture.failedFuture(error);
        }
        return AsyncCalls.then(
                this.client.sendAsync(httpRequest, this::limitedBody),
                this::responseBody,
                (Throwable error) -> {
                    throw transportError(error);
                });
    }

    /**
     * Builds the HTTP request of a call.
     *
     * @param service the service name
     * @param call the call name
     * @param request the encoded request
     * @return the HTTP request
     * @throws ClientException if the URI or a header is invalid
     */
    private HttpRequest buildRequest(String service, String call, byte[] request)
            throws ClientException {
        try {
            URI uri = buildUri(service, call);
            HttpRequest.Builder builder = HttpRequest.newBuilder(uri).timeout(this.timeout);
            for (Map.Entry<String, String> header : this.headers.entrySet()) {
                builder.header(header.getKey(), header.getValue());
            }
            builder.setHeader("Content-Type", this.format.mediaType());
            if (!this.headers.containsKey("Accept")) {
                builder.setHeader("Accept", this.format.mediaType());
            }
            builder.POST(HttpRequest.BodyPublishers.ofByteArray(request));
            return builder.build();
        } catch (IllegalArgumentException error) {
            throw new ClientException(ClientException.Kind.TRANSPORT, error.getMessage(), error);
        }
    }

    /**
     * Builds the target URI for a service call.
     *
     * @param service the service name
     * @param call the call name
     * @return the target URI
     * @throws ClientException if the base URI or path segment is invalid
     */
    private URI buildUri(String service, String call) throws ClientException {
        if (!isValidSegment(service)) {
            throw new ClientException(
                    ClientException.Kind.TRANSPORT, "invalid service name: " + service, null);
        }
        if (!isValidSegment(call)) {
            throw new ClientException(
                    ClientException.Kind.TRANSPORT, "invalid call name: " + call, null);
        }
        if (this.baseUri.isOpaque()
                || this.baseUri.getScheme() == null
                || this.baseUri.getRawAuthority() == null) {
            throw new ClientException(
                    ClientException.Kind.TRANSPORT, "base URL cannot have path segments", null);
        }
        String rawPath = this.baseUri.getRawPath();
        String basePath = rawPath == null ? "" : trimSlashes(rawPath);
        StringBuilder uri = new StringBuilder();
        uri.append(this.baseUri.getScheme())
                .append("://")
                .append(this.baseUri.getRawAuthority())
                .append(basePath)
                .append('/')
                .append(service)
                .append('/')
                .append(call);
        if (this.baseUri.getRawQuery() != null) {
            uri.append('?').append(this.baseUri.getRawQuery());
        }
        if (this.baseUri.getRawFragment() != null) {
            uri.append('#').append(this.baseUri.getRawFragment());
        }
        return URI.create(uri.toString());
    }

    /**
     * Creates the subscriber of the body of a response, which is empty past the size limit.
     *
     * @param info the status and the headers of the response
     * @return the subscriber
     */
    private HttpResponse.BodySubscriber<Optional<byte[]>> limitedBody(
            HttpResponse.ResponseInfo info) {
        long contentLength = info.headers().firstValueAsLong("Content-Length").orElse(0);
        return new LimitedBodySubscriber(contentLength, this.maxResponseBytes);
    }

    /**
     * Gets the body of a response.
     *
     * @param response the HTTP response
     * @return the body bytes
     * @throws ClientException if the body exceeds the size limit or the status isn't a success
     */
    private byte[] responseBody(HttpResponse<Optional<byte[]>> response) throws ClientException {
        byte[] body =
                response.body()
                        .orElseThrow(
                                () ->
                                        new ClientException(
                                                ClientException.Kind.TRANSPORT,
                                                "response exceeds limit of "
                                                        + this.maxResponseBytes
                                                        + " bytes",
                                                null));
        if (response.statusCode() != 200) {
            throw statusError(response.statusCode(), body);
        }
        return body;
    }

    /**
     * Gets the error of a request that failed.
     *
     * @param error the exception
     * @return the error
     */
    private static ClientException transportError(Throwable error) {
        return new ClientException(ClientException.Kind.TRANSPORT, error.toString(), error);
    }

    /**
     * Checks if a service or call name is a single safe URL path segment.
     *
     * @param segment the segment
     * @return whether it is valid
     */
    private static boolean isValidSegment(String segment) {
        if (segment == null || segment.isEmpty() || segment.equals(".") || segment.equals("..")) {
            return false;
        }
        for (int index = 0; index < segment.length(); index++) {
            char c = segment.charAt(index);
            if (c == '/' || c == '\\' || c == '?' || c == '#' || c == '%' || c <= 0x1F
                    || c == 0x7F) {
                return false;
            }
        }
        return true;
    }

    /**
     * Gets the error of a response that isn't a success.
     *
     * @param status the status code
     * @param body the body
     * @return the error
     */
    private static ClientException statusError(int status, byte[] body) {
        Optional<ServiceErrorReason> reason = ServiceErrorReason.fromStatusCode(status);
        if (reason.isEmpty()) {
            return new ClientException(
                    ClientException.Kind.TRANSPORT, "unexpected status: " + status, null);
        }
        String phrase = reason.get().reasonPhrase();
        String text = utf8(body);
        String message;
        if (text == null || text.isEmpty() || text.equals(phrase)) {
            message = null;
        } else if (text.startsWith(phrase + ": ")) {
            message = text.substring(phrase.length() + 2);
        } else {
            message = text;
        }
        return new ClientException(new ServiceException(reason.get(), message));
    }

    /**
     * Decodes the text of the body of an error.
     *
     * @param bytes the bytes
     * @return the text, or {@code null} if the bytes are not UTF-8
     */
    private static String utf8(byte[] bytes) {
        try {
            return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
        } catch (CharacterCodingException error) {
            return null;
        }
    }

    /**
     * Gets the URL without its trailing {@code /}s.
     *
     * @param url the URL
     * @return the trimmed URL
     */
    private static String trimSlashes(String url) {
        int end = url.length();
        while (end > 0 && url.charAt(end - 1) == '/') {
            end--;
        }
        return url.substring(0, end);
    }
}
