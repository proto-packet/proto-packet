package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import static java.nio.charset.StandardCharsets.UTF_8;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;

import enums.colors.Color;

import io.github.protopacket.json.JsonReader;
import io.github.protopacket.service.Authorizer;
import io.github.protopacket.service.ClientException;
import io.github.protopacket.service.Format;
import io.github.protopacket.service.HttpRouter;
import io.github.protopacket.service.HttpTransport;
import io.github.protopacket.service.LocalTransport;
import io.github.protopacket.service.Service;
import io.github.protopacket.service.ServiceErrorReason;
import io.github.protopacket.service.ServiceException;
import io.github.protopacket.service.ServiceHttpHandler;
import io.github.protopacket.service.Transport;
import io.github.protopacket.service.UrlConnectionTransport;
import io.github.protopacket.types.IntList;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

import services.GreetRequest;
import services.GreetResponse;
import services.Greeter;
import services.GreeterClient;
import services.GreeterService;
import services.Names;
import services.NamesClient;
import services.NamesService;
import services.Silent;
import services.SilentService;

import structs.nested.Point;

import sub_services.Carts;
import sub_services.CartsService;
import sub_services.Items;
import sub_services.ItemsService;
import sub_services.ShopClient;
import sub_services.SubNamesClient;

import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.stream.IntStream;

/** Tests the generated services and clients, the shared service vectors and the HTTP routes. */
class ServiceTest {

    /** The greeter of the tests. */
    static class TestGreeter implements Greeter<Void> {

        @Override
        public GreetResponse greet(Void context, GreetRequest request) throws ServiceException {
            String name =
                    request.name()
                            .orElseThrow(
                                    () -> new ServiceException(ServiceErrorReason.BAD_REQUEST));
            return new GreetResponse().withGreeting("Hello, " + name + "!");
        }

        @Override
        public Point step(Void context, Point request) {
            return new Point(request.x() + 1, request.y() + 1);
        }

        @Override
        public Optional<Color> color(Void context, short request) {
            int tagNumber = Short.toUnsignedInt(request);
            return tagNumber == 0 ? Optional.empty() : Optional.of(Color.fromTagNumber(tagNumber));
        }

        @Override
        public long sum(Void context, IntList request) {
            long sum = 0;
            for (int index = 0; index < request.size(); index++) {
                sum += Integer.toUnsignedLong(request.getInt(index));
            }
            return sum;
        }
    }

    /** The service with calls named like keywords and like functions of the tests. */
    static final class TestNames implements Names<Void> {

        @Override
        public int type(Void context, int request) {
            return request + 1;
        }

        @Override
        public int self(Void context, int request) {
            return request + 2;
        }

        @Override
        public int handle(Void context, int request) {
            return request + 3;
        }

        @Override
        public int new_(Void context, int request) {
            return request + 4;
        }
    }

    /** The items of the tests, whose prices are 100 times their numbers. */
    static final class TestItems implements Items<Void> {

        @Override
        public long price(Void context, int request) {
            return Integer.toUnsignedLong(request) * 100;
        }
    }

    /** The carts of the tests, which have one more item than their numbers. */
    static final class TestCarts implements Carts<Void> {

        @Override
        public int count(Void context, int request) {
            return request + 1;
        }
    }

    /** The service without calls of the tests. */
    static final class TestSilent implements Silent<Void> {}

    /** The greeter of the tests whose {@code step} fails with an exception of its own. */
    static final class FailingGreeter extends TestGreeter {

        @Override
        public Point step(Void context, Point request) {
            throw new IllegalStateException("a secret");
        }
    }

    /** The service of the tests with a context, which is the number its calls add to a request. */
    static final class AddingNames implements Names<Integer> {

        @Override
        public int type(Integer context, int request) {
            return request + context;
        }

        @Override
        public int self(Integer context, int request) {
            return request + context;
        }

        @Override
        public int handle(Integer context, int request) {
            return request + context;
        }

        @Override
        public int new_(Integer context, int request) {
            return request + context;
        }
    }

    /**
     * The authorizer of the tests, whose key is the number that is the context.
     *
     * <p>The {@code new} call needs a key of at least 100.
     */
    static final class NumberKeys implements Authorizer<Integer> {

        @Override
        public Integer authorize(String service, String call, HttpExchange exchange)
                throws ServiceException {
            assertEquals("services.Names", service);
            int key;
            try {
                key = Integer.parseInt(exchange.getRequestHeaders().getFirst("Authorization"));
            } catch (NumberFormatException error) {
                throw new ServiceException(ServiceErrorReason.UNAUTHORIZED);
            }
            if (call.equals("new") && key < 100) {
                throw new ServiceException(ServiceErrorReason.FORBIDDEN);
            }
            return key;
        }
    }

    /** The router of the greeter of the tests. */
    private static final HttpRouter<Void> ROUTER =
            new HttpRouter<>(new GreeterService<>(new TestGreeter()));

    /**
     * Handles the binary {@code request} of the {@code call} with the {@code service}.
     *
     * @return the binary response
     */
    private static byte[] handle(Service<Void> service, String call, byte... request)
            throws ServiceException {
        return service.handle(null, call, Format.BINARY, request);
    }

    /**
     * Handles the JSON {@code request} of the {@code call} with the {@code service}.
     *
     * @return the JSON response
     */
    private static String handleJson(Service<Void> service, String call, String request)
            throws ServiceException {
        return new String(service.handle(null, call, Format.JSON, request.getBytes(UTF_8)), UTF_8);
    }

    /**
     * Gets the reason of the service exception the {@code executable} throws.
     *
     * @return the reason
     */
    private static ServiceErrorReason reason(Executable executable) {
        return assertThrows(ServiceException.class, executable).reason();
    }

    /**
     * Posts the {@code body} to the {@code path} of the greeter's router, with no content type.
     *
     * @return the response
     */
    private static HttpRouter.Response post(String path, byte[] body) {
        return post(path, null, body);
    }

    /**
     * Posts the {@code body} to the {@code path} of the greeter's router.
     *
     * @return the response
     */
    private static HttpRouter.Response post(String path, String contentType, byte[] body) {
        int start = path.indexOf('?');
        String query = start < 0 ? null : path.substring(start + 1);
        return ROUTER.route(
                "POST", start < 0 ? path : path.substring(0, start), query, contentType, body);
    }

    /**
     * Posts the {@code body} to the {@code uri} with the {@code client}, with the {@code key} if it
     * isn't {@code null}.
     *
     * @return the response
     */
    private static HttpResponse<byte[]> postWithKey(
            HttpClient client, URI uri, String key, byte[] body) throws Exception {
        HttpRequest.Builder request =
                HttpRequest.newBuilder(uri).POST(HttpRequest.BodyPublishers.ofByteArray(body));
        if (key != null) {
            request.header("Authorization", key);
        }
        return client.send(request.build(), HttpResponse.BodyHandlers.ofByteArray());
    }

    /**
     * Gets the text of the body of the {@code response}.
     *
     * @return the text
     */
    private static String text(HttpRouter.Response response) {
        return new String(response.body(), UTF_8);
    }

    /**
     * Gets the client exception of a call the {@code executable} makes, of the {@code kind}.
     *
     * @return the exception
     */
    private static ClientException clientError(ClientException.Kind kind, Executable executable) {
        ClientException error = assertThrows(ClientException.class, executable);
        assertEquals(kind, error.kind(), error.toString());
        return error;
    }

    /**
     * Gets the reason of the service error of a call the {@code executable} makes.
     *
     * @return the reason
     */
    private static ServiceErrorReason clientReason(Executable executable) {
        ClientException error = clientError(ClientException.Kind.SERVICE, executable);
        return error.serviceException().orElseThrow().reason();
    }

    @Test
    void names() {
        assertEquals("services.Greeter", GreeterService.NAME);
        assertEquals(List.of("greet", "step", "color", "sum"), GreeterService.CALLS);
        assertEquals(List.of("type", "self", "handle", "new"), NamesService.CALLS);
        assertTrue(SilentService.CALLS.isEmpty());

        GreeterService<Void> service = new GreeterService<>(new TestGreeter());
        assertEquals(GreeterService.NAME, service.name());
        assertEquals(GreeterService.CALLS, service.calls());
    }

    @Test
    void calls() throws Exception {
        GreeterService<Void> service = new GreeterService<>(new TestGreeter());

        GreetRequest request = new GreetRequest().withName("Ada");
        byte[] response = handle(service, "greet", request.encode());
        assertEquals(Optional.of("Hello, Ada!"), GreetResponse.decode(response).greeting());

        response = handle(service, "step", new byte[] {1, 0, 0, 0, 2, 0, 0, 0});
        assertEquals(new Point(2, 3), Point.decode(response));

        // a response is any type, like a request: an optional enum is its tag number, or zero
        assertArrayEquals(new byte[] {2, 0}, handle(service, "color", (byte) 2, (byte) 0));
        assertArrayEquals(new byte[] {0, 0}, handle(service, "color", (byte) 0, (byte) 0));

        // a list is its elements
        byte[] numbers = {1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0};
        assertArrayEquals(new byte[] {6, 0, 0, 0, 0, 0, 0, 0}, handle(service, "sum", numbers));
    }

    @Test
    void errorReasons() {
        // each reason is an HTTP status, which it is shown as and answered with
        Object[][] statuses = {
            {ServiceErrorReason.BAD_REQUEST, 400, "Bad Request"},
            {ServiceErrorReason.UNAUTHORIZED, 401, "Unauthorized"},
            {ServiceErrorReason.FORBIDDEN, 403, "Forbidden"},
            {ServiceErrorReason.NOT_FOUND, 404, "Not Found"},
            {ServiceErrorReason.METHOD_NOT_ALLOWED, 405, "Method Not Allowed"},
            {ServiceErrorReason.REQUEST_TIMEOUT, 408, "Request Timeout"},
            {ServiceErrorReason.CONFLICT, 409, "Conflict"},
            {ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE, 415, "Unsupported Media Type"},
            {ServiceErrorReason.TOO_MANY_REQUESTS, 429, "Too Many Requests"},
            {ServiceErrorReason.INTERNAL_SERVER_ERROR, 500, "Internal Server Error"},
            {ServiceErrorReason.NOT_IMPLEMENTED, 501, "Not Implemented"},
            {ServiceErrorReason.BAD_GATEWAY, 502, "Bad Gateway"},
            {ServiceErrorReason.SERVICE_UNAVAILABLE, 503, "Service Unavailable"},
            {ServiceErrorReason.GATEWAY_TIMEOUT, 504, "Gateway Timeout"},
        };
        assertEquals(ServiceErrorReason.values().length, statuses.length);
        for (Object[] status : statuses) {
            ServiceErrorReason reason = (ServiceErrorReason) status[0];
            int code = (Integer) status[1];
            String phrase = (String) status[2];
            assertEquals(code, reason.statusCode(), reason.name());
            assertEquals(phrase, reason.reasonPhrase(), reason.name());
            assertEquals(code + " " + phrase, reason.toString(), reason.name());

            // a message says more than the reason
            ServiceException error = new ServiceException(reason);
            assertNull(error.getMessage(), reason.name());
            assertEquals(code + " " + phrase, error.toString(), reason.name());
            error = new ServiceException(reason, "why");
            assertEquals("why", error.getMessage(), reason.name());
            assertEquals(code + " " + phrase + ": why", error.toString(), reason.name());
        }

        // the body of an error is its reason phrase and its message
        HttpRouter<Void> router = new HttpRouter<>(new NamesService<>(new TestNames()));
        HttpRouter.Response response =
                router.route("POST", "/services.Names/type", null, null, new byte[] {1});
        assertEquals(400, response.status());
        assertEquals("text/plain; charset=utf-8", response.contentType());
        assertEquals("Bad Request: not enough bytes", text(response));
    }

    @Test
    void errors() throws Exception {
        GreeterService<Void> service = new GreeterService<>(new TestGreeter());

        // a call the service doesn't have
        assertEquals(ServiceErrorReason.NOT_FOUND, reason(() -> handle(service, "missing")));

        // a request that isn't valid for the call, with the reason it isn't as the message
        ServiceException error =
                assertThrows(
                        ServiceException.class,
                        () -> handle(service, "step", new byte[] {1, 2, 3}));
        assertEquals(ServiceErrorReason.BAD_REQUEST, error.reason());
        assertEquals("not enough bytes", error.getMessage());
        byte[] invalid = {0, 0, 1, 0, 0, 0, 0, 0, 0, 0, (byte) 0xFF};
        assertEquals(
                ServiceErrorReason.BAD_REQUEST, reason(() -> handle(service, "greet", invalid)));

        // an error of the call itself
        error =
                assertThrows(
                        ServiceException.class,
                        () -> handle(service, "greet", new GreetRequest().encode()));
        assertEquals(ServiceErrorReason.BAD_REQUEST, error.reason());
        assertNull(error.getMessage());

        SilentService<Void> silent = new SilentService<>(new TestSilent());
        assertEquals(ServiceErrorReason.NOT_FOUND, reason(() -> handle(silent, "anything")));
    }

    @Test
    void jsonCalls() throws Exception {
        GreeterService<Void> service = new GreeterService<>(new TestGreeter());

        // the request and the response are their JSON
        String[][] testCases = {
            {"greet", "{\"name\":\"Ada\"}", "{\"greeting\":\"Hello, Ada!\"}"},
            {"step", "{\"x\":1,\"y\":2}", "{\"x\":2,\"y\":3}"},
            {"color", "2", "\"Green\""},
            {"color", "0", "null"},
            // a `u64` is text
            {"sum", "[1,2,3]", "\"6\""},
        };
        for (String[] testCase : testCases) {
            assertEquals(
                    testCase[2],
                    handleJson(service, testCase[0], testCase[1]),
                    "call: " + testCase[0] + ", request: " + testCase[1]);
        }

        // a request that isn't a value of the type
        ServiceErrorReason badRequest = ServiceErrorReason.BAD_REQUEST;
        assertEquals(badRequest, reason(() -> handleJson(service, "step", "{\"x\":1}")));
        assertEquals(badRequest, reason(() -> handleJson(service, "sum", "{")));
        assertEquals(badRequest, reason(() -> handleJson(service, "sum", "[1] 2")));
        byte[] notUtf8 = {'"', (byte) 0xFF, '"'};
        assertEquals(badRequest, reason(() -> service.handle(null, "greet", Format.JSON, notUtf8)));
    }

    @Test
    void formats() {
        for (Format format : Format.values()) {
            assertEquals(Optional.of(format), Format.fromName(format.formatName()));
            assertEquals(Optional.of(format), Format.fromMediaType(format.mediaType()));
        }
        assertEquals("binary", Format.BINARY.formatName());
        assertEquals("application/json", Format.JSON.mediaType());
        assertEquals(Optional.empty(), Format.fromName("yml"));
        assertEquals(Optional.empty(), Format.fromName("JSON"));
        assertEquals(
                Optional.of(Format.JSON), Format.fromMediaType("Application/JSON; charset=utf-8"));
        assertEquals(Optional.of(Format.JSON), Format.fromMediaType(" application/json\t"));
        assertEquals(Optional.empty(), Format.fromMediaType("text/plain"));
    }

    @Test
    void callsNamedLikeKeywords() throws Exception {
        NamesService<Void> service = new NamesService<>(new TestNames());
        String[] calls = {"type", "self", "handle", "new"};
        for (int index = 0; index < calls.length; index++) {
            byte[] response = handle(service, calls[index], (byte) 1, (byte) 0, (byte) 0, (byte) 0);
            assertArrayEquals(new byte[] {(byte) (index + 2), 0, 0, 0}, response, calls[index]);
        }
    }

    @Test
    void vectors() throws Exception {
        List<String> lines = Files.readAllLines(Path.of(System.getProperty("serviceVectors")));
        assertEquals(42, lines.size());
        for (String line : lines) {
            JsonReader reader = new JsonReader(line);
            reader.beginObject();
            String serviceName = null;
            String call = null;
            Format format = null;
            String request = null;
            String response = null;
            int status = 0;
            while (reader.hasNext()) {
                switch (reader.nextName()) {
                    case "service" -> serviceName = reader.nextString();
                    case "call" -> call = reader.nextString();
                    case "format" -> format = Format.fromName(reader.nextString()).orElseThrow();
                    case "request" -> request = reader.nextString();
                    case "response" -> response = reader.nextString();
                    case "status" -> status = Integer.parseInt(reader.nextNumber());
                    default -> reader.skipValue();
                }
            }
            reader.endObject();
            reader.end();

            Service<Void> service =
                    switch (serviceName) {
                        case "services.Greeter" -> new GreeterService<>(new TestGreeter());
                        case "services.Names" -> new NamesService<>(new TestNames());
                        case "services.Silent" -> new SilentService<>(new TestSilent());
                        default -> throw new AssertionError("expected a test service: " + line);
                    };
            assertEquals(serviceName, service.name(), line);
            byte[] requestBytes = vectorBytes(format, request);
            if (response != null) {
                assertArrayEquals(
                        vectorBytes(format, response),
                        service.handle(null, call, format, requestBytes),
                        line);
            } else {
                Service<Void> failing = service;
                String failingCall = call;
                Format failingFormat = format;
                ServiceException error =
                        assertThrows(
                                ServiceException.class,
                                () ->
                                        failing.handle(
                                                null, failingCall, failingFormat, requestBytes),
                                line);
                assertEquals(status, error.reason().statusCode(), line);
            }
        }
    }

    /**
     * Gets the bytes of the {@code text} of a vector in the {@code format}: hex, or the text.
     *
     * @return the bytes
     */
    private static byte[] vectorBytes(Format format, String text) {
        return format == Format.BINARY ? Vectors.HEX.parseHex(text) : text.getBytes(UTF_8);
    }

    @Test
    void routes() throws Exception {
        HttpRouter.Response response = post("/services.Greeter/step", new Point(5, 6).encode());
        assertEquals(200, response.status());
        assertEquals("application/octet-stream", response.contentType());
        assertEquals(new Point(6, 7), Point.decode(response.body()));

        // an error is its status, with its reason phrase and its message as the body
        response = post("/services.Greeter/step", new byte[] {1});
        assertEquals(400, response.status());
        assertEquals("Bad Request: not enough bytes", text(response));

        // a path that isn't a call
        for (String path :
                List.of(
                        "/services.Greeter/missing",
                        "/services.Greeter/Step",
                        "/services.Greeter/farewell",
                        "/services.Greeter/step/",
                        "/services.Greeter",
                        "/step",
                        "/services.Names/type")) {
            response = post(path, new byte[0]);
            assertEquals(404, response.status(), path);
            assertEquals("Not Found", text(response), path);
        }

        // another method on the path of a call
        response = ROUTER.route("GET", "/services.Greeter/step", null, null, new byte[0]);
        assertEquals(405, response.status());
        assertEquals("Method Not Allowed", text(response));
        response = ROUTER.route("GET", "/services.Greeter/missing", null, null, new byte[0]);
        assertEquals(404, response.status());

        // an exception that isn't a service exception, without its message
        HttpRouter<Void> failing = new HttpRouter<>(new GreeterService<>(new FailingGreeter()));
        response =
                failing.route(
                        "POST", "/services.Greeter/step", null, null, new Point(5, 6).encode());
        assertEquals(500, response.status());
        assertEquals("Internal Server Error", text(response));
    }

    @Test
    void routeFormats() throws Exception {
        byte[] point = new Point(5, 6).encode();
        byte[] stepped = {6, 0, 0, 0, 7, 0, 0, 0};
        byte[] json = "{\"x\":5,\"y\":6}".getBytes(UTF_8);
        byte[] jsonStepped = "{\"x\":6,\"y\":7}".getBytes(UTF_8);

        // the `fmt` query parameter is the format, which is binary without it
        Object[][] testCases = {
            {"", point, "application/octet-stream", stepped},
            {"?fmt=binary", point, "application/octet-stream", stepped},
            {"?fmt=json", json, "application/json", jsonStepped},
            {"?a=b&fmt=json", json, "application/json", jsonStepped},
        };
        for (Object[] testCase : testCases) {
            String query = (String) testCase[0];
            HttpRouter.Response response =
                    post("/services.Greeter/step" + query, (byte[]) testCase[1]);
            assertEquals(200, response.status(), query);
            assertEquals(testCase[2], response.contentType(), query);
            assertArrayEquals((byte[]) testCase[3], response.body(), query);
        }

        // a format that isn't supported
        for (String query : List.of("?fmt=yml", "?fmt=")) {
            HttpRouter.Response response = post("/services.Greeter/step" + query, json);
            assertEquals(415, response.status(), query);
            assertEquals("Unsupported Media Type", text(response), query);
        }

        // the content type is the format without the `fmt` parameter, which is used first
        // its parameters are ignored, even with a byte that isn't ASCII
        char notAscii = (char) 0xFF;
        Object[][] contentTypes = {
            {"", "application/json", json, 200},
            {"", "application/octet-stream", point, 200},
            {"?fmt=binary", "application/json", point, 200},
            {"", "text/plain", json, 415},
            {"", "Application/JSON ; charset=utf-8", json, 200},
            {"", "application/json; title=" + notAscii, json, 200},
            {"", "application/json" + notAscii, json, 415},
        };
        for (Object[] testCase : contentTypes) {
            String query = (String) testCase[0];
            String contentType = (String) testCase[1];
            HttpRouter.Response response =
                    post("/services.Greeter/step" + query, contentType, (byte[]) testCase[2]);
            assertEquals(
                    testCase[3],
                    response.status(),
                    "query: " + query + ", content type: " + contentType);
        }

        // a JSON request that isn't valid
        HttpRouter.Response response = post("/services.Greeter/step?fmt=json", point);
        assertEquals(400, response.status());
    }

    @Test
    void httpServer() throws Exception {
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.createContext("/", new ServiceHttpHandler(new GreeterService<>(new TestGreeter())));
        server.start();
        try (HttpClient client = HttpClient.newHttpClient()) {
            URI base = URI.create("http://127.0.0.1:" + server.getAddress().getPort());

            HttpRequest request =
                    HttpRequest.newBuilder(base.resolve("/services.Greeter/step?fmt=json"))
                            .POST(HttpRequest.BodyPublishers.ofString("{\"x\":5,\"y\":6}"))
                            .build();
            HttpResponse<String> response =
                    client.send(request, HttpResponse.BodyHandlers.ofString());
            assertEquals(200, response.statusCode());
            assertEquals(
                    Optional.of("application/json"), response.headers().firstValue("Content-Type"));
            assertEquals("{\"x\":6,\"y\":7}", response.body());

            request =
                    HttpRequest.newBuilder(base.resolve("/services.Greeter/step"))
                            .header("Content-Type", "application/octet-stream")
                            .POST(HttpRequest.BodyPublishers.ofByteArray(new byte[] {1}))
                            .build();
            response = client.send(request, HttpResponse.BodyHandlers.ofString());
            assertEquals(400, response.statusCode());
            assertEquals("Bad Request: not enough bytes", response.body());

            request = HttpRequest.newBuilder(base.resolve("/services.Greeter/step")).GET().build();
            response = client.send(request, HttpResponse.BodyHandlers.ofString());
            assertEquals(405, response.statusCode());
            assertEquals("Method Not Allowed", response.body());

            request =
                    HttpRequest.newBuilder(base.resolve("/services.Greeter/missing"))
                            .POST(HttpRequest.BodyPublishers.noBody())
                            .build();
            response = client.send(request, HttpResponse.BodyHandlers.ofString());
            assertEquals(404, response.statusCode());
        } finally {
            server.stop(0);
        }
    }

    @Test
    void refusedBodies() throws Exception {
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.createContext(
                "/",
                new ServiceHttpHandler(new NamesService<>(new AddingNames()), new NumberKeys()));
        server.start();
        String url = "http://127.0.0.1:" + server.getAddress().getPort();
        try {
            String path = "/services.Names/type";
            byte[] half = new byte[300_000];
            try (RawConnection connection = new RawConnection(url)) {
                // the connection is kept for the next call, so the whole body is read
                for (int i = 0; i < 2; i++) {
                    String response =
                            connection.refused(path, "Content-Length: 600000", half, half);
                    assertTrue(response.startsWith("HTTP/1.1 401 "), response);
                }
            }
        } finally {
            server.stop(0);
        }
    }

    @Test
    void routeAuthorization() throws Exception {
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.createContext(
                "/",
                new ServiceHttpHandler(new NamesService<>(new AddingNames()), new NumberKeys()));
        server.start();
        try (HttpClient client = HttpClient.newHttpClient()) {
            URI base = URI.create("http://127.0.0.1:" + server.getAddress().getPort());
            byte[] one = {1, 0, 0, 0};

            // the context of a call is from its authorizer, which gets the call
            Object[][] testCases = {
                {"type", "10", 200, new byte[] {11, 0, 0, 0}},
                {"new", "100", 200, new byte[] {101, 0, 0, 0}},
                {"type", null, 401, "Unauthorized".getBytes(UTF_8)},
                {"type", "ten", 401, "Unauthorized".getBytes(UTF_8)},
                {"new", "10", 403, "Forbidden".getBytes(UTF_8)},
                {"missing", "10", 404, "Not Found".getBytes(UTF_8)},
            };
            for (Object[] testCase : testCases) {
                String call = (String) testCase[0];
                String key = (String) testCase[1];
                HttpResponse<byte[]> response =
                        postWithKey(client, base.resolve("/services.Names/" + call), key, one);
                String message = "call: " + call + ", key: " + key;
                assertEquals(testCase[2], response.statusCode(), message);
                assertArrayEquals((byte[]) testCase[3], response.body(), message);
            }

            // a call is authorized before its format is checked and its request is read
            for (String path : List.of("/services.Names/type", "/services.Names/type?fmt=yml")) {
                HttpResponse<byte[]> response =
                        postWithKey(client, base.resolve(path), null, new byte[] {1});
                assertEquals(401, response.statusCode(), path);
            }
            HttpResponse<byte[]> response =
                    postWithKey(client, base.resolve("/services.Names/type"), "10", new byte[] {1});
            assertEquals(400, response.statusCode());
        } finally {
            server.stop(0);
        }

        // the router reads the body of a call once it is authorized
        HttpRouter<Integer> router = new HttpRouter<>(new NamesService<>(new AddingNames()));
        HttpRouter.Response response =
                router.route(
                        "POST",
                        "/services.Names/type",
                        null,
                        null,
                        (String call) -> {
                            throw new ServiceException(ServiceErrorReason.UNAUTHORIZED);
                        },
                        () -> {
                            throw new AssertionError("the body is read");
                        });
        assertEquals(401, response.status());
        response =
                router.route(
                        "POST",
                        "/services.Names/type",
                        null,
                        null,
                        (String call) -> 10,
                        () -> new byte[] {1, 0, 0, 0});
        assertArrayEquals(new byte[] {11, 0, 0, 0}, response.body());
    }

    @Test
    void clients() throws Exception {
        GreeterService<Void> greeter = new GreeterService<>(new TestGreeter());
        GreeterClient client = new GreeterClient(new LocalTransport<>(greeter, null));

        GreetResponse response = client.greet(new GreetRequest().withName("Ada"));
        assertEquals(Optional.of("Hello, Ada!"), response.greeting());
        assertEquals(new Point(2, 3), client.step(new Point(1, 2)));
        assertEquals(Optional.of(Color.GREEN), client.color((short) 2));
        assertEquals(Optional.empty(), client.color((short) 0));
        assertEquals(6, client.sum(IntList.of(1, 2, 3)));

        // an error of the call
        assertEquals(
                ServiceErrorReason.BAD_REQUEST,
                clientReason(() -> client.greet(new GreetRequest())));

        // the calls of a client are named like the functions of the interface
        NamesClient names =
                new NamesClient(new LocalTransport<>(new NamesService<>(new TestNames()), null));
        assertEquals(2, names.type(1));
        assertEquals(3, names.self(1));
        assertEquals(4, names.handle(1));
        assertEquals(5, names.new_(1));
    }

    @Test
    void subServiceClients() throws Exception {
        LocalTransport<Void> items =
                new LocalTransport<>(new ItemsService<>(new TestItems()), null);
        ShopClient shop = new ShopClient(items);
        assertEquals(300, shop.items().price(3));
        assertEquals(400, shop.carts().items().price(4));
        assertEquals(ServiceErrorReason.NOT_FOUND, clientReason(() -> shop.carts().count(5)));

        // a service with calls and a sub-service
        CartsService<Void> carts = new CartsService<>(new TestCarts());
        assertEquals(6, new ShopClient(new LocalTransport<>(carts, null)).carts().count(5));

        // a sub-service of another schema file
        GreeterService<Void> greeter = new GreeterService<>(new TestGreeter());
        ShopClient greeters = new ShopClient(new LocalTransport<>(greeter, null));
        assertEquals(6, greeters.greeter().sum(IntList.of(1, 2, 3)));

        // sub-services named like the members of a client and like keywords
        SubNamesClient names = new SubNamesClient(items);
        assertEquals(100, names.transport().price(1));
        assertEquals(200, names.new_().price(2));
        assertEquals(300, names.type().price(3));
        assertEquals(400, names.self().price(4));
        assertEquals(500, names.property().price(5));
        assertEquals(600, names.goods().price(6));
    }

    @Test
    void jsonClients() throws Exception {
        LocalTransport<Void> transport =
                new LocalTransport<>(new GreeterService<>(new TestGreeter()), null)
                        .withFormat(Format.JSON);
        assertEquals(Format.JSON, transport.format());
        GreeterClient client = new GreeterClient(transport);

        // a call is in the format of the transport
        GreetResponse response = client.greet(new GreetRequest().withName("Ada"));
        assertEquals(Optional.of("Hello, Ada!"), response.greeting());
        assertEquals(new Point(2, 3), client.step(new Point(1, 2)));
        assertEquals(Optional.of(Color.GREEN), client.color((short) 2));
        assertEquals(6, client.sum(IntList.of(1, 2, 3)));
        assertEquals(
                ServiceErrorReason.BAD_REQUEST,
                clientReason(() -> client.greet(new GreetRequest())));

        // a response that isn't JSON of the type
        GreeterClient fixed =
                new GreeterClient(
                        new Transport() {
                            @Override
                            public Format format() {
                                return Format.JSON;
                            }

                            @Override
                            public byte[] call(String service, String call, byte[] request) {
                                return "{\"x\":1}".getBytes(UTF_8);
                            }
                        });
        clientError(ClientException.Kind.INVALID_RESPONSE, () -> fixed.step(new Point(1, 2)));
    }

    @Test
    void clientErrors() throws Exception {
        // a local transport gives every call the same context
        LocalTransport<Integer> transport =
                new LocalTransport<>(new NamesService<>(new AddingNames()), 10);
        assertEquals(11, new NamesClient(transport).type(1));

        // a local transport only has its own service
        ServiceErrorReason notFound = ServiceErrorReason.NOT_FOUND;
        byte[] one = {1, 0, 0, 0};
        assertEquals(notFound, clientReason(() -> transport.call("services.Greeter", "type", one)));
        assertEquals(
                notFound, clientReason(() -> transport.call("services.Names", "missing", one)));

        // a response that isn't a value of the type
        GreeterClient client = new GreeterClient((service, call, request) -> new byte[] {1, 2, 3});
        ClientException error =
                clientError(
                        ClientException.Kind.INVALID_RESPONSE, () -> client.step(new Point(1, 2)));
        assertEquals("invalid response: not enough bytes", error.toString());
    }

    @Test
    void httpClients() throws Exception {
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.createContext(
                "/services.Names/",
                new ServiceHttpHandler(new NamesService<>(new AddingNames()), new NumberKeys()));
        server.createContext(
                "/services.Greeter/",
                new ServiceHttpHandler(new GreeterService<>(new TestGreeter())));
        server.createContext(
                "/services.Greeter/teapot",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        exchange.sendResponseHeaders(418, -1);
                    }
                });
        server.start();
        try (HttpClient httpClient = HttpClient.newHttpClient()) {
            String url = "http://127.0.0.1:" + server.getAddress().getPort() + "/";

            // a call goes to the router, and its headers go with it
            HttpTransport transport = new HttpTransport(httpClient, url);
            GreeterClient client = new GreeterClient(transport);
            assertEquals(new Point(2, 3), client.step(new Point(1, 2)));
            assertEquals(6, client.sum(IntList.of(1, 2, 3)));
            NamesClient names = new NamesClient(transport.withHeader("Authorization", "10"));
            assertEquals(11, names.type(1));

            // an error is the reason of its status, with its message from the body
            assertEquals(ServiceErrorReason.FORBIDDEN, clientReason(() -> names.new_(1)));
            NamesClient unkeyed = new NamesClient(transport);
            assertEquals(ServiceErrorReason.UNAUTHORIZED, clientReason(() -> unkeyed.type(1)));
            ServiceException error =
                    clientError(
                                    ClientException.Kind.SERVICE,
                                    () ->
                                            transport.call(
                                                    "services.Greeter", "step", new byte[] {1}))
                            .serviceException()
                            .orElseThrow();
            assertEquals(ServiceErrorReason.BAD_REQUEST, error.reason());
            assertEquals("not enough bytes", error.getMessage());
            assertEquals(
                    ServiceErrorReason.NOT_FOUND,
                    clientReason(() -> transport.call("services.Greeter", "missing", new byte[0])));

            // a call in JSON, and its error
            HttpTransport json = transport.withFormat(Format.JSON);
            GreeterClient jsonClient = new GreeterClient(json);
            assertEquals(new Point(2, 3), jsonClient.step(new Point(1, 2)));
            assertEquals(6, jsonClient.sum(IntList.of(1, 2, 3)));
            assertEquals(
                    ServiceErrorReason.BAD_REQUEST,
                    clientReason(() -> jsonClient.greet(new GreetRequest())));
            assertEquals(
                    ServiceErrorReason.BAD_REQUEST,
                    clientReason(
                            () -> json.call("services.Greeter", "step", "[1]".getBytes(UTF_8))));

            // a status that isn't a reason
            clientError(
                    ClientException.Kind.TRANSPORT,
                    () -> transport.call("services.Greeter", "teapot", new byte[0]));
        } finally {
            server.stop(0);
        }
    }

    /** Gets the client exception a future fails with. */
    private static ClientException futureError(
            ClientException.Kind kind, CompletableFuture<?> future) {
        ExecutionException error = assertThrows(ExecutionException.class, future::get);
        ClientException cause = assertInstanceOf(ClientException.class, error.getCause());
        assertEquals(kind, cause.kind(), cause.toString());
        return cause;
    }

    @Test
    void asyncClients() throws Exception {
        LocalTransport<Void> transport =
                new LocalTransport<>(new GreeterService<>(new TestGreeter()), null);
        for (Format format : Format.values()) {
            GreeterClient client = new GreeterClient(transport.withFormat(format));
            assertEquals(new Point(2, 3), client.stepAsync(new Point(1, 2)).get());
            assertEquals(Optional.of(Color.GREEN), client.colorAsync((short) 2).get());
            assertEquals(6L, client.sumAsync(IntList.of(1, 2, 3)).get());

            // an error of the service
            ClientException error =
                    futureError(
                            ClientException.Kind.SERVICE, client.greetAsync(new GreetRequest()));
            assertEquals(
                    ServiceErrorReason.BAD_REQUEST,
                    error.serviceException().orElseThrow().reason());
        }

        // a keyword gets no `_` before the `Async`
        NamesClient names =
                new NamesClient(new LocalTransport<>(new NamesService<>(new TestNames()), null));
        assertEquals(5, names.newAsync(1).get());

        // a request that can't be encoded fails its future, and its call isn't made
        GreeterClient unused =
                new GreeterClient(
                        (service, call, request) -> {
                            throw new AssertionError("a call");
                        });
        futureError(
                ClientException.Kind.INVALID_REQUEST,
                unused.greetAsync(new GreetRequest().withName("\ud800")));

        // a response that isn't a value of the type
        GreeterClient invalid = new GreeterClient((service, call, request) -> new byte[] {1, 2, 3});
        futureError(ClientException.Kind.INVALID_RESPONSE, invalid.stepAsync(new Point(1, 2)));

        // an exception of a transport that isn't a client exception is thrown as it is
        ExecutionException thrown =
                assertThrows(ExecutionException.class, unused.stepAsync(new Point(1, 2))::get);
        assertInstanceOf(AssertionError.class, thrown.getCause());
    }

    @Test
    void asyncCancellation() throws Exception {
        // the default call is on a virtual thread, which is interrupted once its future is
        // cancelled
        CountDownLatch started = new CountDownLatch(1);
        CountDownLatch interrupted = new CountDownLatch(1);
        GreeterClient client =
                new GreeterClient(
                        (service, call, request) -> {
                            assertTrue(Thread.currentThread().isVirtual());
                            started.countDown();
                            try {
                                new CountDownLatch(1).await();
                            } catch (InterruptedException error) {
                                interrupted.countDown();
                            }
                            return new byte[0];
                        });
        CompletableFuture<Point> cancelled = client.stepAsync(new Point(1, 2));
        assertTrue(started.await(10, TimeUnit.SECONDS));
        assertTrue(cancelled.cancel(true));
        assertTrue(interrupted.await(10, TimeUnit.SECONDS));

        // a timeout of the future stops the call too
        CountDownLatch timedOut = new CountDownLatch(1);
        GreeterClient slow =
                new GreeterClient(
                        (service, call, request) -> {
                            try {
                                new CountDownLatch(1).await();
                            } catch (InterruptedException error) {
                                timedOut.countDown();
                            }
                            return new byte[0];
                        });
        CompletableFuture<Point> late =
                slow.stepAsync(new Point(1, 2)).orTimeout(10, TimeUnit.MILLISECONDS);
        ExecutionException error = assertThrows(ExecutionException.class, late::get);
        assertInstanceOf(TimeoutException.class, error.getCause());
        assertTrue(timedOut.await(10, TimeUnit.SECONDS));
    }

    @Test
    void asyncHttpClients() throws Exception {
        CountDownLatch arrived = new CountDownLatch(1);
        CountDownLatch closed = new CountDownLatch(1);
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.setExecutor(Executors.newVirtualThreadPerTaskExecutor());
        server.createContext(
                "/services.Greeter/",
                new ServiceHttpHandler(new GreeterService<>(new TestGreeter())));
        server.createContext(
                "/big/services.Greeter/step",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        // no `Content-Length`, so the client counts the bytes
                        exchange.sendResponseHeaders(200, 0);
                        exchange.getResponseBody().write(new byte[64]);
                    }
                });
        server.createContext(
                "/slow/services.Greeter/step",
                (HttpExchange exchange) -> {
                    arrived.countDown();
                    try (exchange) {
                        exchange.sendResponseHeaders(200, 0);
                        while (true) {
                            exchange.getResponseBody().write(new byte[1024]);
                            exchange.getResponseBody().flush();
                            Thread.sleep(5);
                        }
                    } catch (IOException error) {
                        closed.countDown();
                    } catch (InterruptedException error) {
                        throw new IllegalStateException(error);
                    }
                });
        server.start();
        try (HttpClient httpClient = HttpClient.newHttpClient()) {
            String base = "http://127.0.0.1:" + server.getAddress().getPort();
            HttpTransport transport = new HttpTransport(httpClient, base);
            GreeterClient client = new GreeterClient(transport);

            // many calls at once
            List<CompletableFuture<Point>> steps =
                    IntStream.range(0, 32)
                            .mapToObj((int x) -> client.stepAsync(new Point(x, 0)))
                            .toList();
            for (int x = 0; x < steps.size(); x++) {
                assertEquals(new Point(x + 1, 1), steps.get(x).get());
            }

            // an error of the service, of the size limit, of the address and of the server
            ClientException error =
                    futureError(
                            ClientException.Kind.SERVICE, client.greetAsync(new GreetRequest()));
            assertEquals(
                    ServiceErrorReason.BAD_REQUEST,
                    error.serviceException().orElseThrow().reason());
            HttpTransport big = new HttpTransport(httpClient, base + "/big");
            error =
                    futureError(
                            ClientException.Kind.TRANSPORT,
                            big.withMaxResponseBytes(32)
                                    .callAsync("services.Greeter", "step", new byte[0]));
            assertEquals("transport error: response exceeds limit of 32 bytes", error.toString());
            assertEquals(64, big.callAsync("services.Greeter", "step", new byte[0]).get().length);
            futureError(
                    ClientException.Kind.TRANSPORT,
                    transport.callAsync("a/b", "step", new byte[0]));
            futureError(
                    ClientException.Kind.TRANSPORT,
                    new HttpTransport(httpClient, "http://127.0.0.1:1")
                            .callAsync("services.Greeter", "step", new byte[0]));

            // a cancelled call closes its request, so the server stops
            CompletableFuture<Point> slow =
                    new GreeterClient(new HttpTransport(httpClient, base + "/slow"))
                            .stepAsync(new Point(1, 2));
            assertTrue(arrived.await(10, TimeUnit.SECONDS));
            assertTrue(slow.cancel(true));
            assertTrue(closed.await(10, TimeUnit.SECONDS));
        } finally {
            server.stop(0);
        }
    }

    @Test
    void urlConnectionClients() throws Exception {
        CountDownLatch arrived = new CountDownLatch(1);
        CountDownLatch closed = new CountDownLatch(1);
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.setExecutor(Executors.newVirtualThreadPerTaskExecutor());
        server.createContext(
                "/services.Names/",
                new ServiceHttpHandler(new NamesService<>(new AddingNames()), new NumberKeys()));
        server.createContext(
                "/services.Greeter/",
                new ServiceHttpHandler(new GreeterService<>(new TestGreeter())));
        server.createContext(
                "/services.Greeter/teapot",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        exchange.sendResponseHeaders(418, -1);
                    }
                });
        server.createContext(
                "/services.Greeter/moved",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        exchange.getResponseHeaders().set("Location", "/services.Greeter/step");
                        exchange.sendResponseHeaders(302, -1);
                    }
                });
        server.createContext(
                "/big/services.Greeter/step",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        // no `Content-Length`, so the client counts the bytes
                        exchange.sendResponseHeaders(200, 0);
                        exchange.getResponseBody().write(new byte[64]);
                    }
                });
        server.createContext(
                "/silent/services.Greeter/step",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        Thread.sleep(2_000);
                    } catch (InterruptedException error) {
                        throw new IllegalStateException(error);
                    }
                });
        server.createContext(
                "/slow/services.Greeter/step",
                (HttpExchange exchange) -> {
                    arrived.countDown();
                    try (exchange) {
                        exchange.sendResponseHeaders(200, 0);
                        while (true) {
                            exchange.getResponseBody().write(new byte[1024]);
                            exchange.getResponseBody().flush();
                            Thread.sleep(5);
                        }
                    } catch (IOException error) {
                        closed.countDown();
                    } catch (InterruptedException error) {
                        throw new IllegalStateException(error);
                    }
                });
        server.start();
        try {
            String url = "http://127.0.0.1:" + server.getAddress().getPort();

            // a call goes to the router, and its headers go with it
            UrlConnectionTransport transport = new UrlConnectionTransport(url + "/");
            NamesClient names = new NamesClient(transport.withHeader("authorization", "10"));
            assertEquals(11, names.type(1));
            for (Format format : Format.values()) {
                GreeterClient client = new GreeterClient(transport.withFormat(format));
                assertEquals(new Point(2, 3), client.step(new Point(1, 2)));
                assertEquals(6, client.sum(IntList.of(1, 2, 3)));
                assertEquals(new Point(2, 3), client.stepAsync(new Point(1, 2)).get());
                assertEquals(
                        ServiceErrorReason.BAD_REQUEST,
                        clientReason(() -> client.greet(new GreetRequest())));
            }

            // an error is the reason of its status, with its message from the body
            assertEquals(ServiceErrorReason.FORBIDDEN, clientReason(() -> names.new_(1)));
            NamesClient unkeyed = new NamesClient(transport);
            assertEquals(ServiceErrorReason.UNAUTHORIZED, clientReason(() -> unkeyed.type(1)));
            Executable invalid = () -> transport.call("services.Greeter", "step", new byte[] {1});
            assertEquals(
                    "not enough bytes",
                    clientError(ClientException.Kind.SERVICE, invalid)
                            .serviceException()
                            .orElseThrow()
                            .getMessage());

            // a status that isn't a reason, and a redirect, which isn't followed
            for (String call : List.of("teapot", "moved")) {
                clientError(
                        ClientException.Kind.TRANSPORT,
                        () -> transport.call("services.Greeter", call, new byte[0]));
            }

            // a name, a header, an address and a URL that can't be called
            clientError(
                    ClientException.Kind.TRANSPORT,
                    () -> transport.call("a/b", "step", new byte[0]));
            clientError(
                    ClientException.Kind.TRANSPORT,
                    () ->
                            transport
                                    .withHeader("bad\r\nheader", "x")
                                    .call("services.Greeter", "step", new byte[8]));
            for (String other : List.of("http://127.0.0.1:1", "ftp://127.0.0.1", "other://a")) {
                futureError(
                        ClientException.Kind.TRANSPORT,
                        new UrlConnectionTransport(other)
                                .callAsync("services.Greeter", "step", new byte[0]));
            }

            // the size limit and the timeout
            UrlConnectionTransport big = new UrlConnectionTransport(url + "/big");
            assertEquals(64, big.call("services.Greeter", "step", new byte[0]).length);
            for (UrlConnectionTransport limited :
                    List.of(
                            big.withMaxResponseBytes(32),
                            new UrlConnectionTransport(url + "/silent").withTimeout(50))) {
                clientError(
                        ClientException.Kind.TRANSPORT,
                        () -> limited.call("services.Greeter", "step", new byte[0]));
            }

            // a cancelled call closes its request, so the server stops
            CompletableFuture<Point> slow =
                    new GreeterClient(new UrlConnectionTransport(url + "/slow"))
                            .stepAsync(new Point(1, 2));
            assertTrue(arrived.await(10, TimeUnit.SECONDS));
            assertTrue(slow.cancel(true));
            assertTrue(closed.await(10, TimeUnit.SECONDS));
        } finally {
            server.stop(0);
        }
    }

    @Test
    void httpHardening() throws Exception {
        // null path on HttpRouter returns 404 without NPE, and 405 sets Allow: POST
        HttpRouter<Void> router = new HttpRouter<>(new GreeterService<>(new TestGreeter()));
        assertEquals(404, router.route("POST", null, null, null, new byte[0]).status());
        HttpRouter.Response methodNotAllowed =
                router.route("GET", "/services.Greeter/step", null, null, new byte[0]);
        assertEquals(405, methodNotAllowed.status());
        assertEquals("POST", methodNotAllowed.allow());

        // Payloads.encodeResponse scrubs internal encoding error messages on 500
        ServiceException encodeFailure =
                assertThrows(
                        ServiceException.class,
                        () ->
                                io.github.protopacket.codec.Payloads.encodeResponse(
                                        io.github.protopacket.codec.Scalars.CHAR,
                                        Format.BINARY,
                                        0xD800));
        assertEquals(ServiceErrorReason.INTERNAL_SERVER_ERROR, encodeFailure.reason());
        assertNull(encodeFailure.getMessage());

        // server enforces maxRequestBytes (413) and sends Allow: POST on 405;
        // client enforces maxResponseBytes, validates segments, preserves query, and keeps proxy
        // errors
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.createContext(
                "/services.Greeter/",
                new ServiceHttpHandler(
                        new GreeterService<>(new TestGreeter()),
                        (String service, String call, HttpExchange exchange) -> null,
                        8));
        server.createContext(
                "/api/services.Greeter/big",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        byte[] big = new byte[64];
                        exchange.sendResponseHeaders(200, big.length);
                        exchange.getResponseBody().write(big);
                    }
                });
        server.createContext(
                "/api/services.Greeter/proxy",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        byte[] msg = "upstream gateway failed".getBytes(UTF_8);
                        exchange.sendResponseHeaders(502, msg.length);
                        exchange.getResponseBody().write(msg);
                    }
                });
        server.createContext(
                "/api/services.Greeter/query",
                (HttpExchange exchange) -> {
                    try (exchange) {
                        String query = exchange.getRequestURI().getRawQuery();
                        byte[] ok = "token=1".equals(query) ? new byte[] {42} : new byte[] {0};
                        exchange.sendResponseHeaders(200, ok.length);
                        exchange.getResponseBody().write(ok);
                    }
                });
        server.start();
        try (HttpClient httpClient = HttpClient.newHttpClient()) {
            String base = "http://127.0.0.1:" + server.getAddress().getPort();

            // 405 includes Allow: POST
            HttpResponse<byte[]> getRes =
                    httpClient.send(
                            HttpRequest.newBuilder(URI.create(base + "/services.Greeter/step"))
                                    .GET()
                                    .build(),
                            HttpResponse.BodyHandlers.ofByteArray());
            assertEquals(405, getRes.statusCode());
            assertEquals(Optional.of("POST"), getRes.headers().firstValue("Allow"));

            // 413 when body exceeds maxRequestBytes
            HttpResponse<byte[]> tooLarge =
                    httpClient.send(
                            HttpRequest.newBuilder(URI.create(base + "/services.Greeter/greet"))
                                    .POST(
                                            HttpRequest.BodyPublishers.ofString(
                                                    "{\"name\":\"" + "a".repeat(32) + "\"}"))
                                    .header("Content-Type", "application/json")
                                    .build(),
                            HttpResponse.BodyHandlers.ofByteArray());
            assertEquals(413, tooLarge.statusCode());
            assertArrayEquals("Payload Too Large".getBytes(UTF_8), tooLarge.body());

            // client path-segment validation, base query preservation, response cap, and proxy body
            HttpTransport transport =
                    new HttpTransport(httpClient, base + "/api?token=1").withMaxResponseBytes(32);
            assertArrayEquals(
                    new byte[] {42}, transport.call("services.Greeter", "query", new byte[0]));
            clientError(
                    ClientException.Kind.TRANSPORT,
                    () -> transport.call("services.Greeter", "../evil", new byte[0]));
            clientError(
                    ClientException.Kind.TRANSPORT,
                    () -> transport.call("a/b", "step", new byte[0]));
            clientError(
                    ClientException.Kind.TRANSPORT,
                    () -> transport.call("services.Greeter", "big", new byte[0]));
            clientError(
                    ClientException.Kind.TRANSPORT,
                    () ->
                            transport
                                    .withHeader("bad\r\nheader", "x")
                                    .call("services.Greeter", "query", new byte[0]));
            ServiceException proxyErr =
                    clientError(
                                    ClientException.Kind.SERVICE,
                                    () -> transport.call("services.Greeter", "proxy", new byte[0]))
                            .serviceException()
                            .orElseThrow();
            assertEquals(ServiceErrorReason.BAD_GATEWAY, proxyErr.reason());
            assertEquals("upstream gateway failed", proxyErr.getMessage());
        } finally {
            server.stop(0);
        }
    }
}
