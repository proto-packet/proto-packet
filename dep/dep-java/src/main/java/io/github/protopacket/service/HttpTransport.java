package io.github.protopacket.service;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.SortedMap;
import java.util.TreeMap;

/**
 * A transport that calls a service over HTTP, like its {@link HttpRouter} serves it.
 *
 * <ul>
 *   <li>Each call is a {@code POST} of its request to {@code {url}/{name}/{call}}.
 *   <li>The content type of a call is the media type of the format.
 *   <li>An error is the reason of its status, with the body after its reason phrase as its message.
 *   <li>A status that isn't a reason is a {@code TRANSPORT} error.
 *   <li>A transport is immutable, so a header or the format is set on a copy.
 * </ul>
 */
public final class HttpTransport implements Transport {

    /** The client of the calls. */
    private final HttpClient client;

    /** The URL of the services, without a trailing {@code /}. */
    private final String url;

    /** The headers of every call, by their names in any case. */
    private final SortedMap<String, String> headers;

    /** The format of the requests and the responses. */
    private final Format format;

    /**
     * Creates a new transport of the services at a URL, which calls with a new client.
     *
     * @param url the URL (ex: {@code https://example.com/api})
     * @throws IllegalArgumentException if the URL isn't a URI
     */
    public HttpTransport(String url) {
        this(HttpClient.newHttpClient(), url);
    }

    /**
     * Creates a new transport of the services at a URL, which calls with a client.
     *
     * @param client the client
     * @param url the URL (ex: {@code https://example.com/api})
     * @throws IllegalArgumentException if the URL isn't a URI
     */
    public HttpTransport(HttpClient client, String url) {
        this(client, trimSlashes(url), Collections.emptySortedMap(), Format.BINARY);
        URI.create(this.url);
    }

    /**
     * Creates a new transport.
     *
     * @param client the client
     * @param url the URL, without a trailing {@code /}
     * @param headers the immutable headers
     * @param format the format
     */
    private HttpTransport(
            HttpClient client, String url, SortedMap<String, String> headers, Format format) {
        this.client = Objects.requireNonNull(client);
        this.url = url;
        this.headers = headers;
        this.format = Objects.requireNonNull(format);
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
                this.client, this.url, Collections.unmodifiableSortedMap(headers), this.format);
    }

    /**
     * Gets a copy of the transport in a format.
     *
     * @param format the format of the requests and the responses
     * @return the copy
     */
    public HttpTransport withFormat(Format format) {
        return new HttpTransport(this.client, this.url, this.headers, format);
    }

    @Override
    public Format format() {
        return this.format;
    }

    @Override
    public byte[] call(String service, String call, byte[] request) throws ClientException {
        HttpRequest.Builder builder;
        try {
            builder = HttpRequest.newBuilder(URI.create(this.url + "/" + service + "/" + call));
        } catch (IllegalArgumentException error) {
            throw new ClientException(ClientException.Kind.TRANSPORT, error.getMessage(), error);
        }
        for (Map.Entry<String, String> header : this.headers.entrySet()) {
            builder.header(header.getKey(), header.getValue());
        }
        builder.setHeader("Content-Type", this.format.mediaType());
        builder.POST(HttpRequest.BodyPublishers.ofByteArray(request));
        HttpResponse<byte[]> response;
        try {
            response = this.client.send(builder.build(), HttpResponse.BodyHandlers.ofByteArray());
        } catch (IOException error) {
            throw new ClientException(ClientException.Kind.TRANSPORT, error.toString(), error);
        } catch (InterruptedException error) {
            Thread.currentThread().interrupt();
            throw new ClientException(ClientException.Kind.TRANSPORT, "interrupted", error);
        }
        if (response.statusCode() != 200) {
            throw statusError(response.statusCode(), response.body());
        }
        return response.body();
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
        String prefix = reason.get().reasonPhrase() + ": ";
        String text = utf8(body);
        String message =
                text != null && text.startsWith(prefix) ? text.substring(prefix.length()) : null;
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
