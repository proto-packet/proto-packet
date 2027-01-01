import io.github.protopacket.DecodeException;
import io.github.protopacket.Packet;
import io.github.protopacket.json.JsonException;
import io.github.protopacket.json.JsonReader;
import io.github.protopacket.service.ClientException;
import io.github.protopacket.service.Transport;
import io.github.protopacket.service.UrlConnectionTransport;

import services.GreeterClient;

import structs.nested.Point;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Tests the runtime and the generated Java code on Android, whose old versions can't run JUnit.
 *
 * <p>The argument is the folder of the test vectors. The program names each check that fails, and
 * exits with 1 if one does.
 */
public final class AndroidTest {

    /** The number of checks that failed. */
    private static final AtomicInteger FAILED = new AtomicInteger();

    private AndroidTest() {}

    /**
     * Runs every test.
     *
     * @param args the folder of the test vectors
     */
    public static void main(String[] args) {
        try {
            Path folder = Paths.get(args[0]);
            System.out.println("encodings: " + testEncodings(folder.resolve("encodings.jsonl")));
            System.out.println(
                    "invalid encodings: " + testInvalid(folder.resolve("invalid.jsonl")));
            System.out.println("JSON texts: " + testJson(folder.resolve("json.jsonl")));
            testThreads();
            testHttp();
            System.out.println("failed checks: " + FAILED.get());
            System.exit(FAILED.get() == 0 ? 0 : 1);
        } catch (Throwable error) {
            error.printStackTrace(System.out);
            System.exit(1);
        }
    }

    //
    // Vectors
    //

    /** Decodes and encodes each vector, and reads and writes its JSON. */
    private static int testEncodings(Path file) throws Exception {
        List<String> lines = Files.readAllLines(file);
        for (String line : lines) {
            Map<String, String> vector = vector(line);
            String type = vector.get("type");
            String json = vector.get("json");
            String hex = vector.get("hex");
            Packet value = decode(type, hex);
            Packet read = fromJson(type, json);
            check(json, value.toJson(), line);
            check(json, read.toJson(), line);
            check(hex, hex(value.encode()), line);
            check(hex, hex(read.encode()), line);
            check(value, read, line);
            check(value.hashCode(), read.hashCode(), line);
            check(value.toString(), read.toString(), line);
        }
        return lines.size();
    }

    /** Checks that each invalid vector is rejected. */
    private static int testInvalid(Path file) throws Exception {
        List<String> lines = Files.readAllLines(file);
        for (String line : lines) {
            Map<String, String> vector = vector(line);
            try {
                decode(vector.get("type"), vector.get("hex"));
            } catch (DecodeException error) {
                String reason = error.reason().name().replace("_", "");
                check(true, reason.equalsIgnoreCase(vector.get("error")), line);
                continue;
            }
            check("an error", "none", line);
        }
        return lines.size();
    }

    /** Reads the text of each JSON vector to its bytes, or checks that it is rejected. */
    private static int testJson(Path file) throws Exception {
        List<String> lines = Files.readAllLines(file);
        for (String line : lines) {
            Map<String, String> vector = vector(line);
            if (vector.get("json") == null) {
                continue;
            }
            String hex;
            try {
                hex = hex(fromJson(vector.get("type"), vector.get("json")).encode());
            } catch (JsonException error) {
                hex = null;
            }
            check(vector.get("hex"), hex, line);
        }
        return lines.size();
    }

    /** Reads the texts of a vector by their names. */
    private static Map<String, String> vector(String line) throws JsonException {
        Map<String, String> vector = new HashMap<>();
        JsonReader reader = new JsonReader(line);
        reader.beginObject();
        while (reader.hasNext()) {
            String name = reader.nextName();
            if (name.equals("type")
                    || name.equals("json")
                    || name.equals("hex")
                    || name.equals("error")) {
                vector.put(name, reader.nextString());
            } else {
                reader.skipValue();
            }
        }
        reader.endObject();
        reader.end();
        return vector;
    }

    /** Decodes a value of the type from its hex text. */
    private static Packet decode(String type, String hex) throws Exception {
        byte[] bytes = new byte[hex.length() / 2];
        for (int index = 0; index < bytes.length; index++) {
            bytes[index] = (byte) Integer.parseInt(hex.substring(2 * index, 2 * index + 2), 16);
        }
        return invoke(type, "decode", byte[].class, bytes);
    }

    /** Reads a value of the type from its JSON. */
    private static Packet fromJson(String type, String json) throws Exception {
        return invoke(type, "fromJson", String.class, json);
    }

    /** Calls a static function of a generated type, which gets a value. */
    private static Packet invoke(String type, String name, Class<?> parameter, Object argument)
            throws Exception {
        // the one type of the vectors that the schema renames in Java
        String className = type.equals("renames.NodeRef") ? "renames.NodeLink" : type;
        Method method = Class.forName(className).getMethod(name, parameter);
        try {
            return (Packet) method.invoke(null, argument);
        } catch (InvocationTargetException error) {
            if (error.getCause() instanceof Exception cause) {
                throw cause;
            }
            throw error;
        }
    }

    /** Gets the hex text of the bytes. */
    private static String hex(byte[] bytes) {
        StringBuilder text = new StringBuilder(2 * bytes.length);
        for (byte value : bytes) {
            text.append(Character.forDigit(value >> 4 & 0xF, 16));
            text.append(Character.forDigit(value & 0xF, 16));
        }
        return text.toString();
    }

    //
    // Clients
    //

    /** Makes a call on a thread of its own, which stops once the call is cancelled. */
    private static void testThreads() throws Exception {
        byte[] response = new Point(3, 4).encode();
        Transport transport = (String service, String call, byte[] request) -> response;
        Point point = new GreeterClient(transport).stepAsync(new Point(1, 2)).get();
        check(new Point(3, 4), point, "a call on a thread");

        CountDownLatch started = new CountDownLatch(1);
        CountDownLatch stopped = new CountDownLatch(1);
        Transport slow =
                (String service, String call, byte[] request) -> {
                    started.countDown();
                    try {
                        Thread.sleep(60_000);
                    } catch (InterruptedException error) {
                        stopped.countDown();
                    }
                    return response;
                };
        var cancelled = new GreeterClient(slow).stepAsync(new Point(1, 2));
        check(true, started.await(10, TimeUnit.SECONDS), "a call starts");
        cancelled.cancel(true);
        check(true, stopped.await(10, TimeUnit.SECONDS), "a cancelled call stops");
    }

    /** Makes calls over HTTP to a server that answers each in turn. */
    private static void testHttp() throws Exception {
        byte[] response = new Point(3, 4).encode();
        byte[] refusal = "Forbidden: no key".getBytes(StandardCharsets.UTF_8);
        try (ServerSocket server = new ServerSocket(0, 8, InetAddress.getByName("127.0.0.1"))) {
            Thread thread =
                    new Thread(
                            () -> {
                                try {
                                    answer(server, "200 OK", response);
                                    answer(server, "200 OK", response);
                                    answer(server, "403 Forbidden", refusal);
                                    answer(server, "401 Unauthorized", new byte[0]);
                                    answer(server, "200 OK", new byte[64]);
                                    try (Socket silent = server.accept()) {
                                        check(-1, readToEnd(silent), "a closed request");
                                    }
                                } catch (IOException error) {
                                    error.printStackTrace(System.out);
                                }
                            });
            thread.setDaemon(true);
            thread.start();
            UrlConnectionTransport transport =
                    new UrlConnectionTransport("http://127.0.0.1:" + server.getLocalPort());
            GreeterClient client = new GreeterClient(transport);
            Point point = new Point(1, 2);
            check(new Point(3, 4), client.step(point), "a call over HTTP");
            check(new Point(3, 4), client.stepAsync(point).get(), "an asynchronous call");
            check("403 Forbidden: no key", failure(client, point), "an error");
            check("401 Unauthorized", failure(client, point), "an error without a message");
            check(
                    "transport error: response exceeds limit of 32 bytes",
                    failure(new GreeterClient(transport.withMaxResponseBytes(32)), point),
                    "a response over the limit");
            var cancelled = client.stepAsync(point);
            Thread.sleep(500);
            cancelled.cancel(true);
            thread.join(10_000);
            check(false, thread.isAlive(), "a cancelled call closes its request");
        }
    }

    /** Gets the text of the error that a call fails with. */
    private static String failure(GreeterClient client, Point point) throws Exception {
        try {
            client.stepAsync(point).get();
        } catch (ExecutionException error) {
            if (error.getCause() instanceof ClientException cause) {
                return cause.toString();
            }
            throw error;
        }
        throw new AssertionError("expected an error");
    }

    /** Reads the next request, whose body is a point, and answers it. */
    private static void answer(ServerSocket server, String status, byte[] body) throws IOException {
        try (Socket socket = server.accept()) {
            DataInputStream input = new DataInputStream(socket.getInputStream());
            // the head ends with an empty line
            int last = 0;
            while (last != 0x0D0A0D0A) {
                last = last << 8 | input.readUnsignedByte();
            }
            byte[] request = new byte[8];
            input.readFully(request);
            check(true, Arrays.equals(request, new Point(1, 2).encode()), "the request");
            String head =
                    "HTTP/1.1 "
                            + status
                            + "\r\nContent-Length: "
                            + body.length
                            + "\r\nConnection: close\r\n\r\n";
            OutputStream output = socket.getOutputStream();
            output.write(head.getBytes(StandardCharsets.UTF_8));
            output.write(body);
            output.flush();
        }
    }

    /** Reads a request until the client closes it, which gives -1. */
    private static int readToEnd(Socket socket) throws IOException {
        try {
            while (socket.getInputStream().read() >= 0) {
                continue;
            }
        } catch (SocketException error) {
            // the client closed it with a reset
            return -1;
        }
        return -1;
    }

    /** Checks that two values are equal. */
    private static void check(Object expected, Object actual, String what) {
        if (expected == null ? actual != null : !expected.equals(actual)) {
            FAILED.incrementAndGet();
            System.out.println(what + "\nexpected: " + expected + "\nactual: " + actual);
        }
    }
}
