package io.github.protopacket.codec;

import io.github.protopacket.DecodeException;
import io.github.protopacket.EncodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.Writer;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.json.JsonWriter;
import io.github.protopacket.service.ClientException;
import io.github.protopacket.service.Format;
import io.github.protopacket.service.ServiceErrorReason;
import io.github.protopacket.service.ServiceException;
import io.github.protopacket.service.Transport;

import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.CompletableFuture;

/**
 * The requests and the responses of the calls of a service, which are values of any type.
 *
 * <p>A value is encoded with no length, or is its JSON text in UTF-8.
 */
public final class Payloads {

    private Payloads() {}

    /**
     * Decodes the request of a call in a format.
     *
     * @param codec the codec of the request
     * @param format the format
     * @param request the encoded request
     * @param <T> the type of the request
     * @return the request
     * @throws ServiceException a {@code BAD_REQUEST}, with the reason, if the request is not a
     *     value of the type
     */
    public static <T> T decodeRequest(Codec<T> codec, Format format, byte[] request)
            throws ServiceException {
        try {
            return decode(codec, format, request);
        } catch (DecodeException | JsonException error) {
            throw new ServiceException(ServiceErrorReason.BAD_REQUEST, error.getMessage());
        }
    }

    /**
     * Encodes the response of a call in a format.
     *
     * @param codec the codec of the response
     * @param format the format
     * @param response the response
     * @param <T> the type of the response
     * @return the encoded response
     * @throws ServiceException an {@code INTERNAL_SERVER_ERROR} without internal details if the
     *     response can't be encoded
     */
    public static <T> byte[] encodeResponse(Codec<T> codec, Format format, T response)
            throws ServiceException {
        try {
            return encode(codec, format, response);
        } catch (EncodeException error) {
            throw new ServiceException(ServiceErrorReason.INTERNAL_SERVER_ERROR);
        }
    }

    /**
     * Encodes the request of a call of a client in a format.
     *
     * @param codec the codec of the request
     * @param format the format
     * @param request the request
     * @param <T> the type of the request
     * @return the encoded request
     * @throws ClientException an {@code INVALID_REQUEST} error if the request can't be encoded
     */
    public static <T> byte[] encodeClientRequest(Codec<T> codec, Format format, T request)
            throws ClientException {
        try {
            return encode(codec, format, request);
        } catch (EncodeException error) {
            throw new ClientException(
                    ClientException.Kind.INVALID_REQUEST, error.getMessage(), error);
        }
    }

    /**
     * Decodes the response of a call of a client in a format.
     *
     * @param codec the codec of the response
     * @param format the format
     * @param response the encoded response
     * @param <T> the type of the response
     * @return the response
     * @throws ClientException an {@code INVALID_RESPONSE} error if the response is not a value of
     *     the type
     */
    public static <T> T decodeClientResponse(Codec<T> codec, Format format, byte[] response)
            throws ClientException {
        try {
            return decode(codec, format, response);
        } catch (DecodeException | JsonException error) {
            throw new ClientException(
                    ClientException.Kind.INVALID_RESPONSE, error.getMessage(), error);
        }
    }

    /**
     * Makes a call of a client without blocking the thread that makes it.
     *
     * @param transport the transport, whose format the request and the response are in
     * @param service the name of the service
     * @param call the name of the call
     * @param requestCodec the codec of the request
     * @param request the request
     * @param responseCodec the codec of the response
     * @param <Q> the type of the request
     * @param <R> the type of the response
     * @return the future of the response, which fails with a {@link ClientException}
     */
    public static <Q, R> CompletableFuture<R> callAsync(
            Transport transport,
            String service,
            String call,
            Codec<Q> requestCodec,
            Q request,
            Codec<R> responseCodec) {
        Format format = transport.format();
        byte[] encoded;
        try {
            encoded = encodeClientRequest(requestCodec, format, request);
        } catch (ClientException error) {
            return CompletableFuture.failedFuture(error);
        }
        return AsyncCalls.then(
                transport.callAsync(service, call, encoded),
                (byte[] response) -> decodeClientResponse(responseCodec, format, response));
    }

    /**
     * Encodes a value in a format.
     *
     * @param codec the codec of the value
     * @param format the format
     * @param value the value
     * @param <T> the type of the value
     * @return the encoded value
     */
    private static <T> byte[] encode(Codec<T> codec, Format format, T value) {
        return switch (format) {
            case BINARY -> {
                Writer writer = new Writer();
                codec.encode(value, writer);
                yield writer.toByteArray();
            }
            case JSON -> {
                JsonWriter writer = new JsonWriter();
                codec.writeJson(value, writer);
                yield writer.toString().getBytes(StandardCharsets.UTF_8);
            }
        };
    }

    /**
     * Decodes a value in a format.
     *
     * @param codec the codec of the value
     * @param format the format
     * @param bytes the encoded value
     * @param <T> the type of the value
     * @return the value
     * @throws DecodeException if the binary is not a value of the type
     * @throws JsonException if the JSON is not a value of the type
     */
    private static <T> T decode(Codec<T> codec, Format format, byte[] bytes)
            throws DecodeException, JsonException {
        return switch (format) {
            case BINARY -> codec.decode(bytes, 0, bytes.length, Packet.MAX_NESTED_LEVELS);
            case JSON -> {
                JsonReader reader = new JsonReader(utf8(bytes));
                T value = codec.readJson(reader);
                reader.end();
                yield value;
            }
        };
    }

    /**
     * Decodes the text of JSON bytes.
     *
     * @param bytes the bytes
     * @return the text
     * @throws JsonException if the bytes are not UTF-8
     */
    private static String utf8(byte[] bytes) throws JsonException {
        try {
            return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
        } catch (CharacterCodingException error) {
            throw new JsonException("invalid UTF-8");
        }
    }
}
