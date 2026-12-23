package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import io.github.protopacket.types.Int128;
import io.github.protopacket.types.IntList;
import io.github.protopacket.types.ShortList;

import messages.collections.Collections;
import messages.collections.CollectionsBuf;
import messages.fields.IntegerFields;
import messages.fields.IntegerFieldsBuf;

import org.junit.jupiter.api.Test;

import java.util.ArrayList;
import java.util.List;

/** Tests the setters of the bufs of messages, which add, remove and resize fields. */
class BufTest {

    /**
     * A generator of pseudo-random numbers, so a test goes through many orders of changes, the same
     * ones each time.
     */
    private static final class Steps {

        /** The state. */
        private long state;

        /**
         * Creates the generator.
         *
         * @param state the first state
         */
        Steps(long state) {
            this.state = state;
        }

        /**
         * Gets the next number below the {@code limit}.
         *
         * @param limit the limit
         * @return the number
         */
        long next(long limit) {
            this.state = this.state * 6_364_136_223_846_793_005L + 1_442_695_040_888_963_407L;
            return Long.remainderUnsigned(this.state >>> 33, limit);
        }

        /**
         * Gets the next number of 64 bits, from three steps.
         *
         * @return the number
         */
        long nextBits() {
            return (next(1L << 31) << 33) | (next(1L << 31) << 2) | next(4);
        }
    }

    /**
     * Gets a number of 128 bits from the {@code value}, with the {@code value} as its high half.
     *
     * @param value the value
     * @return the number
     */
    private static Int128 wide(long value) {
        return new Int128(value, ~value);
    }

    @Test
    void integerFields() throws Exception {
        // a field that is added or removed moves the others in place, and the buf stays the
        // encoding of the native message
        Steps steps = new Steps(7);
        for (int run = 0; run < 20; run++) {
            IntegerFields value = new IntegerFields();
            IntegerFieldsBuf buf = IntegerFieldsBuf.from(value);
            for (int step = 0; step < 100; step++) {
                long field = steps.next(10);
                boolean isPresent = steps.next(3) != 0;
                long bits = isPresent ? steps.nextBits() : 0;
                switch ((int) field) {
                    case 0 -> {
                        if (isPresent) {
                            value.setOne((byte) bits);
                            buf.setOne((byte) bits);
                        } else {
                            value.clearOne();
                            buf.clearOne();
                        }
                    }
                    case 1 -> {
                        if (isPresent) {
                            value.setTwo((short) bits);
                            buf.setTwo((short) bits);
                        } else {
                            value.clearTwo();
                            buf.clearTwo();
                        }
                    }
                    case 2 -> {
                        if (isPresent) {
                            value.setThree((int) bits);
                            buf.setThree((int) bits);
                        } else {
                            value.clearThree();
                            buf.clearThree();
                        }
                    }
                    case 3 -> {
                        if (isPresent) {
                            value.setFour(bits);
                            buf.setFour(bits);
                        } else {
                            value.clearFour();
                            buf.clearFour();
                        }
                    }
                    case 4 -> {
                        if (isPresent) {
                            value.setFive(wide(bits));
                            buf.setFive(wide(bits));
                        } else {
                            value.clearFive();
                            buf.clearFive();
                        }
                    }
                    case 5 -> {
                        if (isPresent) {
                            value.setSix((byte) bits);
                            buf.setSix((byte) bits);
                        } else {
                            value.clearSix();
                            buf.clearSix();
                        }
                    }
                    case 6 -> {
                        if (isPresent) {
                            value.setSeven((short) bits);
                            buf.setSeven((short) bits);
                        } else {
                            value.clearSeven();
                            buf.clearSeven();
                        }
                    }
                    case 7 -> {
                        if (isPresent) {
                            value.setEight((int) bits);
                            buf.setEight((int) bits);
                        } else {
                            value.clearEight();
                            buf.clearEight();
                        }
                    }
                    case 8 -> {
                        if (isPresent) {
                            value.setNine(bits);
                            buf.setNine(bits);
                        } else {
                            value.clearNine();
                            buf.clearNine();
                        }
                    }
                    default -> {
                        if (isPresent) {
                            value.setTen(wide(bits));
                            buf.setTen(wide(bits));
                        } else {
                            value.clearTen();
                            buf.clearTen();
                        }
                    }
                }
                String message = "run: " + run + ", step: " + step;
                assertArrayEquals(value.encode(), buf.encode(), message);
                assertEquals(value, buf.decode(), message);
                Forms.assertSameValue(value, buf, message);
            }
            IntegerFieldsBuf.of(buf.encode());
        }
    }

    @Test
    void collectionFields() throws Exception {
        // the values of a field of a variable size move in place too
        Steps steps = new Steps(11);
        for (int run = 0; run < 20; run++) {
            Collections value = new Collections();
            CollectionsBuf buf = CollectionsBuf.from(value);
            for (int step = 0; step < 100; step++) {
                boolean isPresent = steps.next(3) != 0;
                int length = (int) steps.next(4);
                switch ((int) steps.next(3)) {
                    case 0 -> {
                        if (isPresent) {
                            int[] numbers = new int[length];
                            for (int index = 0; index < length; index++) {
                                numbers[index] = index;
                            }
                            value.setOne(IntList.wrap(numbers));
                            buf.setOne(IntList.wrap(numbers));
                        } else {
                            value.clearOne();
                            buf.clearOne();
                        }
                    }
                    case 1 -> {
                        if (isPresent) {
                            List<String> texts = new ArrayList<>();
                            for (int index = 0; index < length; index++) {
                                texts.add("x".repeat(index));
                            }
                            value.setTwo(texts);
                            buf.setTwo(texts);
                        } else {
                            value.clearTwo();
                            buf.clearTwo();
                        }
                    }
                    default -> {
                        if (isPresent) {
                            short number = (short) length;
                            value.setFour(ShortList.of(number, number, number));
                            buf.setFour(ShortList.of(number, number, number));
                        } else {
                            value.clearFour();
                            buf.clearFour();
                        }
                    }
                }
                String message = "run: " + run + ", step: " + step;
                assertArrayEquals(value.encode(), buf.encode(), message);
                Forms.assertSameValue(value, buf, message);
            }
            CollectionsBuf.of(buf.encode());
        }
    }
}
