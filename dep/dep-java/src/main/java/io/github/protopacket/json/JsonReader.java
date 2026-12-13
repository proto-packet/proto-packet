package io.github.protopacket.json;

import io.github.protopacket.Packet;

/**
 * A reader of JSON text, one token at a time.
 *
 * <p>The reader takes the JSON that the Rust runtime takes. Objects and arrays nest at most 127
 * deep, and structs, messages and variants at most {@link Packet#MAX_NESTED_LEVELS} levels.
 */
public final class JsonReader {

    /** The most objects and arrays that nest. */
    private static final int MAX_DEPTH = 127;

    /** The text. */
    private final String text;

    /** The index of the next character. */
    private int index;

    /** The number of objects and arrays the reader is in. */
    private int depth;

    /** The number of structs, messages and variants the reader is in. */
    private int levels;

    /** Whether a value was read in the object or the array the reader is in. */
    private boolean hasValue;

    /**
     * Creates a new JSON reader of the {@code text}.
     *
     * @param text the text
     */
    public JsonReader(String text) {
        this.text = text;
    }

    /** The kind of the next token. */
    public enum Token {

        /** The start of an object. */
        BEGIN_OBJECT,

        /** The end of an object. */
        END_OBJECT,

        /** The start of an array. */
        BEGIN_ARRAY,

        /** The end of an array. */
        END_ARRAY,

        /** A string. */
        STRING,

        /** A number. */
        NUMBER,

        /** A {@code true} or a {@code false}. */
        BOOLEAN,

        /** A {@code null}. */
        NULL,

        /** The end of the text. */
        END
    }

    //
    // Levels
    //

    /**
     * Enters a struct, a message or a variant, which is a level.
     *
     * @throws JsonException if the value nests more than {@link Packet#MAX_NESTED_LEVELS} levels
     */
    public void enter() throws JsonException {
        if (this.levels == Packet.MAX_NESTED_LEVELS) {
            throw new JsonException("too many nested levels");
        }
        this.levels++;
    }

    /** Exits the struct, the message or the variant that was entered last. */
    public void exit() {
        this.levels--;
    }

    /**
     * Gets the number of levels left for a value in the one the reader is in.
     *
     * @return the levels
     */
    public int levelsLeft() {
        return Packet.MAX_NESTED_LEVELS - this.levels;
    }

    //
    // Tokens
    //

    /**
     * Gets the kind of the next token, without reading it.
     *
     * @return the kind
     * @throws JsonException if the next token is not valid
     */
    public Token peek() throws JsonException {
        skipSpace();
        if (this.index == this.text.length()) {
            return Token.END;
        }
        return switch (this.text.charAt(this.index)) {
            case '{' -> Token.BEGIN_OBJECT;
            case '}' -> Token.END_OBJECT;
            case '[' -> Token.BEGIN_ARRAY;
            case ']' -> Token.END_ARRAY;
            case '"' -> Token.STRING;
            case 't', 'f' -> Token.BOOLEAN;
            case 'n' -> Token.NULL;
            case '-', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9' -> Token.NUMBER;
            default -> throw error("an unexpected character");
        };
    }

    /**
     * Starts reading an object.
     *
     * @throws JsonException if the next value is not an object
     */
    public void beginObject() throws JsonException {
        expect('{', "an object");
        enterContainer();
    }

    /**
     * Ends reading an object, after its last entry.
     *
     * @throws JsonException if the object has another entry
     */
    public void endObject() throws JsonException {
        expect('}', "the end of an object");
        exitContainer();
    }

    /**
     * Starts reading an array.
     *
     * @throws JsonException if the next value is not an array
     */
    public void beginArray() throws JsonException {
        expect('[', "an array");
        enterContainer();
    }

    /**
     * Ends reading an array, after its last element.
     *
     * @throws JsonException if the array has another element
     */
    public void endArray() throws JsonException {
        expect(']', "the end of an array");
        exitContainer();
    }

    /**
     * Checks if the object or the array has another entry or element, and reads the comma before
     * it.
     *
     * @return whether there is another one
     * @throws JsonException if the text is not valid
     */
    public boolean hasNext() throws JsonException {
        skipSpace();
        if (this.index == this.text.length()) {
            throw error("an unexpected end");
        }
        char c = this.text.charAt(this.index);
        if (c == '}' || c == ']') {
            return false;
        }
        if (this.hasValue) {
            if (c != ',') {
                throw error("a missing comma");
            }
            this.index++;
            skipSpace();
            if (this.index < this.text.length()) {
                char next = this.text.charAt(this.index);
                if (next == '}' || next == ']') {
                    throw error("a trailing comma");
                }
            }
        }
        this.hasValue = true;
        return true;
    }

    /**
     * Reads the name of the next object entry.
     *
     * @return the name
     * @throws JsonException if the next token is not a name
     */
    public String nextName() throws JsonException {
        String name = nextString();
        skipSpace();
        if (this.index == this.text.length() || this.text.charAt(this.index) != ':') {
            throw error("a missing colon");
        }
        this.index++;
        return name;
    }

    /**
     * Reads a string.
     *
     * @return the string
     * @throws JsonException if the next value is not a string
     */
    public String nextString() throws JsonException {
        expect('"', "a string");
        String text = this.text;
        int start = this.index;
        for (int index = start; index < text.length(); index++) {
            char c = text.charAt(index);
            if (c == '"') {
                this.index = index + 1;
                return text.substring(start, index);
            }
            if (c == '\\') {
                return nextEscapedString(start, index);
            }
            if (c < 0x20) {
                this.index = index;
                throw error("a control character in a string");
            }
            if (Character.isSurrogate(c)) {
                if (Character.isHighSurrogate(c)
                        && index + 1 < text.length()
                        && Character.isLowSurrogate(text.charAt(index + 1))) {
                    index++;
                } else {
                    this.index = index;
                    throw error("a lone surrogate in a string");
                }
            }
        }
        this.index = text.length();
        throw error("an unexpected end in a string");
    }

    /**
     * Reads the rest of a string with an escape.
     *
     * @param start the index of the first character of the string
     * @param escape the index of the first escape
     * @return the string
     * @throws JsonException if the string is not valid
     */
    private String nextEscapedString(int start, int escape) throws JsonException {
        String text = this.text;
        StringBuilder value = new StringBuilder(escape - start + 16);
        value.append(text, start, escape);
        int index = escape;
        while (index < text.length()) {
            char c = text.charAt(index++);
            if (c == '"') {
                this.index = index;
                return value.toString();
            }
            if (c < 0x20) {
                this.index = index - 1;
                throw error("a control character in a string");
            }
            if (c != '\\') {
                if (Character.isSurrogate(c)) {
                    if (Character.isHighSurrogate(c)
                            && index < text.length()
                            && Character.isLowSurrogate(text.charAt(index))) {
                        value.append(c);
                        value.append(text.charAt(index++));
                        continue;
                    }
                    this.index = index - 1;
                    throw error("a lone surrogate in a string");
                }
                value.append(c);
                continue;
            }
            if (index == text.length()) {
                break;
            }
            char escaped = text.charAt(index++);
            switch (escaped) {
                case '"', '\\', '/' -> value.append(escaped);
                case 'b' -> value.append('\b');
                case 'f' -> value.append('\f');
                case 'n' -> value.append('\n');
                case 'r' -> value.append('\r');
                case 't' -> value.append('\t');
                case 'u' -> {
                    this.index = index;
                    char unit = hexEscape();
                    if (Character.isLowSurrogate(unit)) {
                        throw error("a lone low surrogate in an escape");
                    }
                    if (Character.isHighSurrogate(unit)) {
                        if (!this.text.startsWith("\\u", this.index)) {
                            throw error("a lone high surrogate in an escape");
                        }
                        this.index += 2;
                        char low = hexEscape();
                        if (!Character.isLowSurrogate(low)) {
                            throw error("a lone high surrogate in an escape");
                        }
                        value.append(unit);
                        unit = low;
                    }
                    value.append(unit);
                    index = this.index;
                }
                default -> {
                    this.index = index - 1;
                    throw error("an invalid escape");
                }
            }
        }
        this.index = text.length();
        throw error("an unexpected end in a string");
    }

    /**
     * Reads the 4 hex digits of an escaped UTF-16 unit.
     *
     * @return the UTF-16 unit
     * @throws JsonException if the digits are not valid
     */
    private char hexEscape() throws JsonException {
        if (this.index + 4 > this.text.length()) {
            this.index = this.text.length();
            throw error("an unexpected end in an escape");
        }
        int unit = 0;
        for (int end = this.index + 4; this.index < end; this.index++) {
            int digit = Character.digit(this.text.charAt(this.index), 16);
            if (digit < 0 || this.text.charAt(this.index) > 'f') {
                throw error("an invalid escape");
            }
            unit = (unit << 4) | digit;
        }
        return (char) unit;
    }

    /**
     * Reads a {@code true} or a {@code false}.
     *
     * @return the value
     * @throws JsonException if the next value is not a {@code bool}
     */
    public boolean nextBoolean() throws JsonException {
        skipSpace();
        if (this.text.startsWith("true", this.index)) {
            this.index += 4;
            return true;
        }
        if (this.text.startsWith("false", this.index)) {
            this.index += 5;
            return false;
        }
        throw error("expected a bool");
    }

    /**
     * Reads a {@code null}.
     *
     * @throws JsonException if the next value is not a {@code null}
     */
    public void nextNull() throws JsonException {
        skipSpace();
        if (!this.text.startsWith("null", this.index)) {
            throw error("expected a null");
        }
        this.index += 4;
    }

    /**
     * Reads a number, as its text.
     *
     * @return the text
     * @throws JsonException if the next value is not a number
     */
    public String nextNumber() throws JsonException {
        skipSpace();
        String text = this.text;
        int start = this.index;
        int index = start;
        if (index < text.length() && text.charAt(index) == '-') {
            index++;
        }
        if (index < text.length() && text.charAt(index) == '0') {
            index++;
            if (index < text.length() && isDigit(text.charAt(index))) {
                this.index = index;
                throw error("a number with a leading zero");
            }
        } else {
            index = digits(index, start);
        }
        if (index < text.length() && text.charAt(index) == '.') {
            index = digits(index + 1, start);
        }
        if (index < text.length() && (text.charAt(index) == 'e' || text.charAt(index) == 'E')) {
            index++;
            if (index < text.length() && (text.charAt(index) == '+' || text.charAt(index) == '-')) {
                index++;
            }
            index = digits(index, start);
        }
        this.index = index;
        return text.substring(start, index);
    }

    /**
     * Skips the digits from the {@code index}, of which there must be at least one.
     *
     * @param index the index
     * @param start the index of the number
     * @return the index after the digits
     * @throws JsonException if there is no digit
     */
    private int digits(int index, int start) throws JsonException {
        int first = index;
        while (index < this.text.length() && isDigit(this.text.charAt(index))) {
            index++;
        }
        if (index == first) {
            this.index = Math.max(index, start);
            throw error("an invalid number");
        }
        return index;
    }

    /**
     * Checks if the character is a decimal digit.
     *
     * @param c the character
     * @return whether it is a digit
     */
    private static boolean isDigit(char c) {
        return c >= '0' && c <= '9';
    }

    /**
     * Skips the next value, with every value in it.
     *
     * @throws JsonException if the value is not valid
     */
    public void skipValue() throws JsonException {
        switch (peek()) {
            case BEGIN_OBJECT -> {
                beginObject();
                while (hasNext()) {
                    nextName();
                    skipValue();
                }
                endObject();
            }
            case BEGIN_ARRAY -> {
                beginArray();
                while (hasNext()) {
                    skipValue();
                }
                endArray();
            }
            case STRING -> nextString();
            case NUMBER -> nextNumber();
            case BOOLEAN -> nextBoolean();
            case NULL -> nextNull();
            default -> throw error("expected a value");
        }
    }

    /**
     * Checks that only whitespace is left.
     *
     * @throws JsonException if there is more than whitespace
     */
    public void end() throws JsonException {
        skipSpace();
        if (this.index != this.text.length()) {
            throw error("trailing characters");
        }
    }

    /**
     * Creates an error at the index of the next character.
     *
     * @param message the message
     * @return the error
     */
    public JsonException error(String message) {
        return new JsonException(message + " at index " + this.index);
    }

    /** Skips the whitespace. */
    private void skipSpace() {
        String text = this.text;
        int index = this.index;
        while (index < text.length()) {
            char c = text.charAt(index);
            if (c != ' ' && c != '\n' && c != '\r' && c != '\t') {
                break;
            }
            index++;
        }
        this.index = index;
    }

    /**
     * Reads the character {@code c}.
     *
     * @param c the character
     * @param expected what is expected, for the error
     * @throws JsonException if the next character is not {@code c}
     */
    private void expect(char c, String expected) throws JsonException {
        skipSpace();
        if (this.index == this.text.length() || this.text.charAt(this.index) != c) {
            throw error("expected " + expected);
        }
        this.index++;
    }

    /**
     * Enters an object or an array.
     *
     * @throws JsonException if they nest too deep
     */
    private void enterContainer() throws JsonException {
        if (this.depth == MAX_DEPTH) {
            throw error("objects and arrays nested too deep");
        }
        this.depth++;
        this.hasValue = false;
    }

    /** Exits an object or an array, which is a value of the one it is in. */
    private void exitContainer() {
        this.depth--;
        this.hasValue = true;
    }
}
