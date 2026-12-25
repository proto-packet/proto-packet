package io.github.protopacket.test;

import io.github.protopacket.DecodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.PacketEnum;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;

import java.io.IOException;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** The test vectors every language shares, and the generated types they are of. */
final class Vectors {

    private Vectors() {}

    /** The hex text of bytes. */
    static final HexFormat HEX = HexFormat.of();

    /** The Java names of the types the schema renames, by their schema names. */
    private static final Map<String, String> RENAMES =
            Map.of("renames.NodeRef", "renames.NodeLink");

    /**
     * Gets the generated class of the type with the schema {@code name}.
     *
     * @param name the full name of the type in the schema
     * @return the class
     */
    static Class<?> type(String name) throws ClassNotFoundException {
        return Class.forName(RENAMES.getOrDefault(name, name));
    }

    /**
     * Checks if the type of the {@code vector} is ordered by its bytes: a message or a variant.
     *
     * <p>An enum is ordered by its tag number, and a struct by its fields, which has a mut.
     *
     * @param vector the vector
     * @return whether it is ordered by its bytes
     */
    static boolean isByteOrdered(Vector vector) {
        try {
            Class<?> type = type(vector.type());
            if (PacketEnum.class.isAssignableFrom(type)) {
                return false;
            }
            Class.forName(type.getName() + "Mut");
            return false;
        } catch (ClassNotFoundException error) {
            return true;
        }
    }

    /**
     * A test vector: a value of a type, as its JSON text and the hex text of its encoding.
     *
     * @param type the full name of the type, which is its schema name
     * @param json the JSON text
     * @param hex the hex text of the encoding
     */
    record Vector(String type, String json, String hex) {

        /**
         * Gets the encoding.
         *
         * @return the bytes
         */
        byte[] bytes() {
            return HEX.parseHex(this.hex);
        }

        @Override
        public String toString() {
            return this.type + " " + this.hex;
        }
    }

    /**
     * Reads every vector, in the order of the file.
     *
     * @return the vectors
     */
    static List<Vector> all() throws IOException, JsonException {
        List<Vector> vectors = new ArrayList<>();
        for (String line : Files.readAllLines(Path.of(System.getProperty("vectors")))) {
            vectors.add(vector(line));
        }
        return vectors;
    }

    /**
     * Reads the vector of a line.
     *
     * @param line the line of the file
     * @return the vector, whose text is {@code null} where the line has none
     */
    private static Vector vector(String line) throws JsonException {
        JsonReader reader = new JsonReader(line);
        reader.beginObject();
        String type = null;
        String json = null;
        String hex = null;
        while (reader.hasNext()) {
            switch (reader.nextName()) {
                case "type" -> type = reader.nextString();
                case "json" -> json = reader.nextString();
                case "hex" -> hex = reader.nextString();
                default -> reader.skipValue();
            }
        }
        reader.endObject();
        reader.end();
        return new Vector(type, json, hex);
    }

    /**
     * An invalid test vector: bytes that a type rejects, with the reason.
     *
     * @param type the full name of the type, which is its schema name
     * @param hex the hex text of the bytes
     * @param error the name of the error, in the Rust style (ex: {@code InvalidFloat})
     */
    record InvalidVector(String type, String hex, String error) {

        /**
         * Gets the bytes.
         *
         * @return the bytes
         */
        byte[] bytes() {
            return HEX.parseHex(this.hex);
        }

        /**
         * Gets the reason of the error.
         *
         * @return the reason
         */
        DecodeException.Reason reason() {
            String name = this.error.replaceAll("([a-z])([A-Z])", "$1_$2");
            return DecodeException.Reason.valueOf(name.toUpperCase(Locale.ROOT));
        }

        @Override
        public String toString() {
            return this.type + " " + this.hex;
        }
    }

    /**
     * Reads every invalid vector, in the order of the file.
     *
     * @return the vectors
     */
    static List<InvalidVector> invalid() throws IOException, JsonException {
        List<InvalidVector> vectors = new ArrayList<>();
        for (String line : Files.readAllLines(Path.of(System.getProperty("invalidVectors")))) {
            JsonReader reader = new JsonReader(line);
            reader.beginObject();
            String type = null;
            String hex = null;
            String error = null;
            while (reader.hasNext()) {
                switch (reader.nextName()) {
                    case "type" -> type = reader.nextString();
                    case "hex" -> hex = reader.nextString();
                    case "error" -> error = reader.nextString();
                    default -> reader.skipValue();
                }
            }
            reader.endObject();
            reader.end();
            vectors.add(new InvalidVector(type, hex, error));
        }
        return vectors;
    }

    /**
     * A JSON test vector: a text of a type, and what it reads to.
     *
     * @param type the full name of the type, which is its schema name
     * @param json the JSON text, or {@code null} if the value has none
     * @param hex the hex text of the encoding, or {@code null} if the text is not read
     */
    record JsonVector(String type, String json, String hex) {

        @Override
        public String toString() {
            return this.type + " " + (this.json == null ? this.hex : this.json);
        }
    }

    /**
     * Reads every JSON vector, in the order of the file.
     *
     * @return the vectors
     */
    static List<JsonVector> json() throws IOException, JsonException {
        List<JsonVector> vectors = new ArrayList<>();
        for (String line : Files.readAllLines(Path.of(System.getProperty("jsonVectors")))) {
            Vector vector = vector(line);
            vectors.add(new JsonVector(vector.type(), vector.json(), vector.hex()));
        }
        return vectors;
    }

    /** The static functions of a generated type. */
    static final class Functions {

        /** The static {@code decode(byte[])}. */
        private final MethodHandle decode;

        /** The static {@code fromJson(String)}. */
        private final MethodHandle fromJson;

        /**
         * Finds the functions of the generated type with the {@code name}.
         *
         * @param name the full name of the type
         */
        Functions(String name) throws ReflectiveOperationException {
            Class<?> type = type(name);
            MethodHandles.Lookup lookup = MethodHandles.publicLookup();
            this.decode =
                    lookup.findStatic(type, "decode", MethodType.methodType(type, byte[].class));
            this.fromJson =
                    lookup.findStatic(type, "fromJson", MethodType.methodType(type, String.class));
        }

        /**
         * Decodes a value.
         *
         * @param bytes the encoded value
         * @return the value
         * @throws DecodeException if the bytes are not an encoding of a value
         */
        Packet decode(byte[] bytes) throws DecodeException {
            try {
                return (Packet) this.decode.invoke(bytes);
            } catch (DecodeException | RuntimeException | Error error) {
                throw error;
            } catch (Throwable error) {
                throw new AssertionError(error);
            }
        }

        /**
         * Reads a value from its JSON.
         *
         * @param json the JSON text
         * @return the value
         * @throws JsonException if the text is not the JSON of a value
         */
        Packet fromJson(String json) throws JsonException {
            try {
                return (Packet) this.fromJson.invoke(json);
            } catch (JsonException | RuntimeException | Error error) {
                throw error;
            } catch (Throwable error) {
                throw new AssertionError(error);
            }
        }
    }
}
