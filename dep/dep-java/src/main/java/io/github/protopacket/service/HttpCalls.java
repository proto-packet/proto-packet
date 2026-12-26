package io.github.protopacket.service;

import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.Objects;
import java.util.Optional;
import java.util.SortedMap;
import java.util.TreeMap;

/** The parts of a call over HTTP that every transport shares. */
final class HttpCalls {

    private HttpCalls() {}

    /**
     * Gets a copy of the headers with a header set.
     *
     * @param headers the headers, by their names in any case
     * @param name the name of the header, which replaces a header with the name in any case
     * @param value the value
     * @return the immutable copy
     */
    static SortedMap<String, String> withHeader(
            SortedMap<String, String> headers, String name, String value) {
        TreeMap<String, String> copy = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        copy.putAll(headers);
        copy.remove(Objects.requireNonNull(name));
        copy.put(name, Objects.requireNonNull(value));
        return Collections.unmodifiableSortedMap(copy);
    }

    /**
     * Builds the target URI for a service call.
     *
     * @param baseUri the base URI of the services
     * @param service the service name
     * @param call the call name
     * @return the target URI
     * @throws ClientException if the base URI or path segment is invalid
     */
    static URI uri(URI baseUri, String service, String call) throws ClientException {
        if (!isValidSegment(service)) {
            throw new ClientException(
                    ClientException.Kind.TRANSPORT, "invalid service name: " + service, null);
        }
        if (!isValidSegment(call)) {
            throw new ClientException(
                    ClientException.Kind.TRANSPORT, "invalid call name: " + call, null);
        }
        if (baseUri.isOpaque()
                || baseUri.getScheme() == null
                || baseUri.getRawAuthority() == null) {
            throw new ClientException(
                    ClientException.Kind.TRANSPORT, "base URL cannot have path segments", null);
        }
        String rawPath = baseUri.getRawPath();
        String basePath = rawPath == null ? "" : trimSlashes(rawPath);
        StringBuilder uri = new StringBuilder();
        uri.append(baseUri.getScheme())
                .append("://")
                .append(baseUri.getRawAuthority())
                .append(basePath)
                .append('/')
                .append(service)
                .append('/')
                .append(call);
        if (baseUri.getRawQuery() != null) {
            uri.append('?').append(baseUri.getRawQuery());
        }
        if (baseUri.getRawFragment() != null) {
            uri.append('#').append(baseUri.getRawFragment());
        }
        return URI.create(uri.toString());
    }

    /**
     * Gets the error of a request that failed.
     *
     * @param error the exception
     * @return the error
     */
    static ClientException transportError(Throwable error) {
        return new ClientException(ClientException.Kind.TRANSPORT, error.toString(), error);
    }

    /**
     * Gets the error of a response that isn't a success.
     *
     * @param status the status code
     * @param body the body
     * @return the error
     */
    static ClientException statusError(int status, byte[] body) {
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
     * Gets the error of a response with a body that exceeds the size limit.
     *
     * @param maxBytes the size limit in bytes
     * @return the error
     */
    static ClientException tooLarge(int maxBytes) {
        return new ClientException(
                ClientException.Kind.TRANSPORT,
                "response exceeds limit of " + maxBytes + " bytes",
                null);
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
