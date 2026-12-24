package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.github.protopacket.EncodeException;
import io.github.protopacket.Mapped;
import io.github.protopacket.Packet;
import io.github.protopacket.Writer;
import io.github.protopacket.codec.Codec;
import io.github.protopacket.codec.Containers;

import messages.collections.Collections;
import messages.collections.CollectionsBuilder;
import messages.tags.UnorderedTags;
import messages.tags.UnorderedTagsBuilder;

import org.junit.jupiter.api.Test;

import structs.empty.Empty;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicReference;

/** Tests how strings are encoded, and the buffer that a thread keeps for its encodings. */
class EncodeTest {

    /** The most chars of the strings that are tested. The JDK encodes them from 16 chars on. */
    private static final int MAX_LENGTH = 40;

    /**
     * Encodes the {@code value} with a new writer, which doesn't use the buffer of the thread.
     *
     * @param value the value
     * @return the bytes
     */
    private static byte[] encodeNew(Packet value) {
        Writer writer = new Writer();
        value.encodeTo(writer);
        return writer.toByteArray();
    }

    /**
     * Creates a message with a string of the {@code length}.
     *
     * @param length the number of chars
     * @return the message
     */
    private static UnorderedTags message(int length) {
        return new UnorderedTags().withOne("x".repeat(length)).withTwo("two").withThree("");
    }

    @Test
    void strings() {
        for (String part : List.of("a", "?", "é", "a?é", "я", "日", "😀", "a😀", "?日é😀")) {
            for (int count = 0; count <= MAX_LENGTH; count++) {
                for (String start : List.of("", "a", "abcdefg", "abcdefghijklmnop")) {
                    String text = start + part.repeat(count);
                    Writer writer = new Writer(0);
                    writer.writeString(text);
                    assertArrayEquals(
                            text.getBytes(StandardCharsets.UTF_8), writer.toByteArray(), text);
                }
            }
        }
    }

    @Test
    void halfSurrogates() {
        for (String half : List.of("\uD800", "\uDBFF", "\uDC00", "\uDFFF", "\uDC00\uD800")) {
            for (String part : List.of("a", "?", "é", "日")) {
                for (int length = 0; length < MAX_LENGTH; length++) {
                    for (int index = 0; index <= length; index++) {
                        String text = part.repeat(index) + half + part.repeat(length - index);
                        Writer writer = new Writer();
                        EncodeException error =
                                assertThrows(EncodeException.class, () -> writer.writeString(text));
                        assertEquals(EncodeException.Reason.INVALID_STRING, error.reason());
                    }
                }
            }
        }
    }

    @Test
    void emptyElements() throws Exception {
        // the ends of the elements are set with no bytes written after them
        Codec<List<Empty>> codec = Containers.list(Empty.CODEC);
        for (int count = 0; count <= 100; count++) {
            List<Empty> values = java.util.Collections.nCopies(count, new Empty());
            Writer writer = new Writer(0);
            codec.encode(values, writer);
            byte[] bytes = writer.toByteArray();
            assertEquals(values, codec.decode(bytes, 0, bytes.length, Packet.MAX_NESTED_LEVELS));
        }
    }

    @Test
    void newArrays() throws Exception {
        // the buffer of a new thread is small, so some of the values fill it
        Thread thread =
                new Thread(
                        () -> {
                            byte[] last = message(0).encode();
                            for (int length = 1; length <= 1000; length++) {
                                byte[] bytes = message(length).encode();
                                assertArrayEquals(encodeNew(message(length - 1)), last);
                                Arrays.fill(last, (byte) 0xFF);
                                assertArrayEquals(encodeNew(message(length)), bytes);
                                last = bytes;
                            }
                        });
        AtomicReference<Throwable> error = new AtomicReference<>();
        thread.setUncaughtExceptionHandler((Thread failed, Throwable thrown) -> error.set(thrown));
        thread.start();
        thread.join();
        assertNull(error.get());
    }

    @Test
    void largeValues() {
        // a buffer that grows past 64 KiB isn't kept
        for (int length : List.of(1, 100, 65_000, 3, 66_000, 2, 200_000, 131_072, 0)) {
            assertArrayEquals(encodeNew(message(length)), message(length).encode());
        }
    }

    @Test
    void nestedValues() {
        // a function of the program encodes a value while the builder is encoded
        List<Integer> lengths = List.of(0, 5, 500, 70_000, 1);
        List<String> texts = new ArrayList<>();
        for (int length : lengths) {
            texts.add(String.valueOf(Arrays.hashCode(encodeNew(message(length)))));
        }
        byte[] bytes =
                new CollectionsBuilder()
                        .withTwo(
                                Mapped.list(
                                        lengths,
                                        (Integer length) ->
                                                String.valueOf(
                                                        Arrays.hashCode(message(length).encode()))))
                        .encode();
        assertArrayEquals(encodeNew(new Collections().withTwo(texts)), bytes);
    }

    @Test
    void failedValues() {
        // the next value is right after a value that can't be encoded
        assertThrows(EncodeException.class, new UnorderedTags().withOne("\uD800")::encode);
        assertArrayEquals(encodeNew(message(10)), message(10).encode());
        assertThrows(EncodeException.class, new UnorderedTagsBuilder().withTwo("\uDC00")::encode);
        assertArrayEquals(
                encodeNew(new UnorderedTags().withTwo("b")),
                new UnorderedTagsBuilder().withTwo("b").encode());
    }

    @Test
    void threads() throws Exception {
        try (ExecutorService platform = Executors.newFixedThreadPool(8);
                ExecutorService virtual = Executors.newVirtualThreadPerTaskExecutor()) {
            List<Future<?>> tasks = new ArrayList<>();
            for (int task = 0; task < 64; task++) {
                int length = 37 * task;
                Runnable check =
                        () -> {
                            byte[] expected = encodeNew(message(length));
                            for (int round = 0; round < 100; round++) {
                                assertArrayEquals(expected, message(length).encode());
                                Thread.yield();
                            }
                        };
                tasks.add(platform.submit(check));
                tasks.add(virtual.submit(check));
            }
            for (Future<?> task : tasks) {
                task.get();
            }
        }
    }
}
