package io.github.protopacket.test;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import static java.nio.charset.StandardCharsets.UTF_8;

import io.github.protopacket.jetty.Authorizer;
import io.github.protopacket.jetty.ServiceHandler;
import io.github.protopacket.service.ClientException;
import io.github.protopacket.service.Format;
import io.github.protopacket.service.HttpTransport;
import io.github.protopacket.service.ServiceErrorReason;
import io.github.protopacket.service.ServiceException;
import io.github.protopacket.types.IntList;

import org.eclipse.jetty.server.Handler;
import org.eclipse.jetty.server.Request;
import org.eclipse.jetty.server.Server;
import org.eclipse.jetty.server.ServerConnector;
import org.eclipse.jetty.server.handler.ContextHandler;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

import services.GreetRequest;
import services.GreeterClient;
import services.GreeterService;
import services.NamesClient;
import services.NamesService;

import structs.nested.Point;

import java.io.IOException;
import java.net.Socket;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.List;
import java.util.Optional;

/** Tests the Jetty handler of a service, called by the HTTP transport. */
class JettyTest {

    /**
     * The authorizer of the tests, whose key is the number that is the context.
     *
     * <p>The {@code new} call needs a key of at least 100.
     */
    static final class NumberKeys implements Authorizer<Integer> {

        @Override
        public Integer authorize(String service, String call, Request request)
                throws ServiceException {
            assertEquals("services.Names", service);
            int key;
            try {
                key = Integer.parseInt(request.getHeaders().get("Authorization"));
            } catch (NumberFormatException error) {
                throw new ServiceException(ServiceErrorReason.UNAUTHORIZED);
            }
            if (call.equals("new") && key < 100) {
                throw new ServiceException(ServiceErrorReason.FORBIDDEN);
            }
            return key;
        }
    }

    /** The server of the tests. */
    private Server server;

    /** The URL of the server. */
    private String url;

    /** The client of the server. */
    private HttpClient client;

    /**
     * Starts a server on a free port.
     *
     * <ul>
     *   <li>The names service has its authorizer, and the greeter has none.
     *   <li>The failing greeter is in the {@code /failing} context.
     * </ul>
     */
    @BeforeEach
    void start() throws Exception {
        this.server = new Server();
        ServerConnector connector = new ServerConnector(this.server);
        connector.setHost("127.0.0.1");
        connector.setPort(0);
        this.server.addConnector(connector);
        this.server.setHandler(
                new Handler.Sequence(
                        new ServiceHandler(
                                new NamesService<>(new ServiceTest.AddingNames()),
                                new NumberKeys()),
                        new ServiceHandler(new GreeterService<>(new ServiceTest.TestGreeter())),
                        new ContextHandler(
                                new ServiceHandler(
                                        new GreeterService<>(new ServiceTest.FailingGreeter())),
                                "/failing")));
        this.server.start();
        this.url = "http://127.0.0.1:" + connector.getLocalPort();
        this.client = HttpClient.newHttpClient();
    }

    /** Stops the server. */
    @AfterEach
    void stop() throws Exception {
        this.client.close();
        this.server.stop();
    }

    /**
     * Gets the reason of the service error of a call the {@code executable} makes.
     *
     * @return the reason
     */
    private static ServiceErrorReason reason(Executable executable) {
        ClientException error = assertThrows(ClientException.class, executable);
        assertEquals(ClientException.Kind.SERVICE, error.kind(), error.toString());
        return error.serviceException().orElseThrow().reason();
    }

    @Test
    void calls() throws Exception {
        HttpTransport transport = new HttpTransport(this.client, this.url);
        GreeterClient client = new GreeterClient(transport);
        assertEquals(
                Optional.of("Hello, Ada!"),
                client.greet(new GreetRequest().withName("Ada")).greeting());
        assertEquals(new Point(2, 3), client.step(new Point(1, 2)));
        assertEquals(6, client.sum(IntList.of(1, 2, 3)));

        // a call in JSON
        GreeterClient json = new GreeterClient(transport.withFormat(Format.JSON));
        assertEquals(new Point(2, 3), json.step(new Point(1, 2)));
        assertEquals(6, json.sum(IntList.of(1, 2, 3)));
        assertEquals(ServiceErrorReason.BAD_REQUEST, reason(() -> json.greet(new GreetRequest())));
    }

    @Test
    void authorization() throws Exception {
        HttpTransport transport = new HttpTransport(this.client, this.url);

        // the context of a call is from its authorizer, which gets the call
        assertEquals(11, new NamesClient(transport.withHeader("Authorization", "10")).type(1));
        assertEquals(101, new NamesClient(transport.withHeader("Authorization", "100")).new_(1));
        NamesClient keyed = new NamesClient(transport.withHeader("Authorization", "10"));
        assertEquals(ServiceErrorReason.FORBIDDEN, reason(() -> keyed.new_(1)));
        NamesClient unkeyed = new NamesClient(transport);
        assertEquals(ServiceErrorReason.UNAUTHORIZED, reason(() -> unkeyed.type(1)));

        // a call is authorized before its request is read
        assertEquals(
                ServiceErrorReason.UNAUTHORIZED,
                reason(() -> transport.call("services.Names", "type", new byte[] {1})));
    }

    /**
     * Sends a request without its body, and reads until the server closes the connection.
     *
     * @param path the path of the call
     * @param length the {@code Content-Length} of the request
     * @return the response
     */
    private String sendWithoutBody(String path, int length) throws IOException {
        URI uri = URI.create(this.url);
        try (Socket socket = new Socket(uri.getHost(), uri.getPort())) {
            List<String> lines =
                    List.of(
                            "POST " + path + " HTTP/1.1",
                            "Host: " + uri.getAuthority(),
                            "Content-Length: " + length,
                            "",
                            "");
            socket.getOutputStream().write(String.join("\r\n", lines).getBytes(UTF_8));
            return new String(socket.getInputStream().readAllBytes(), UTF_8);
        }
    }

    @Test
    void unreadBodies() throws Exception {
        // the response says that the connection closes, so the client doesn't use it again
        String unauthorized = this.sendWithoutBody("/services.Names/type", 4);
        assertTrue(unauthorized.startsWith("HTTP/1.1 401 "), unauthorized);
        assertTrue(unauthorized.contains("\r\nConnection: close\r\n"), unauthorized);
        String tooLarge = this.sendWithoutBody("/services.Greeter/greet", Integer.MAX_VALUE);
        assertTrue(tooLarge.startsWith("HTTP/1.1 413 "), tooLarge);
        assertTrue(tooLarge.contains("\r\nConnection: close\r\n"), tooLarge);
    }

    @Test
    void errors() throws Exception {
        HttpTransport transport = new HttpTransport(this.client, this.url);

        // an error is the reason of its status, with its message from the body
        ClientException error =
                assertThrows(
                        ClientException.class,
                        () -> transport.call("services.Greeter", "step", new byte[] {1}));
        ServiceException serviceError = error.serviceException().orElseThrow();
        assertEquals(ServiceErrorReason.BAD_REQUEST, serviceError.reason());
        assertEquals("not enough bytes", serviceError.getMessage());

        // a call the service doesn't have, and a service the server doesn't have
        assertEquals(
                ServiceErrorReason.NOT_FOUND,
                reason(() -> transport.call("services.Greeter", "missing", new byte[0])));
        assertEquals(
                ServiceErrorReason.NOT_FOUND,
                reason(() -> transport.call("services.Silent", "missing", new byte[0])));

        // another method on the path of a call includes Allow: POST
        HttpRequest request =
                HttpRequest.newBuilder(URI.create(this.url + "/services.Greeter/step"))
                        .GET()
                        .build();
        HttpResponse<byte[]> response =
                this.client.send(request, HttpResponse.BodyHandlers.ofByteArray());
        assertEquals(405, response.statusCode());
        assertEquals(Optional.of("POST"), response.headers().firstValue("Allow"));
        assertArrayEquals("Method Not Allowed".getBytes(UTF_8), response.body());

        // percent-encoded call paths do not match raw routes
        HttpRequest encoded =
                HttpRequest.newBuilder(URI.create(this.url + "/services.Greeter/st%65p"))
                        .POST(HttpRequest.BodyPublishers.ofByteArray(new Point(1, 2).encode()))
                        .build();
        HttpResponse<byte[]> encodedResponse =
                this.client.send(encoded, HttpResponse.BodyHandlers.ofByteArray());
        assertEquals(404, encodedResponse.statusCode());

        // an exception that isn't a service exception, without its message
        GreeterClient failing =
                new GreeterClient(new HttpTransport(this.client, this.url + "/failing"));
        error = assertThrows(ClientException.class, () -> failing.step(new Point(1, 2)));
        serviceError = error.serviceException().orElseThrow();
        assertEquals(ServiceErrorReason.INTERNAL_SERVER_ERROR, serviceError.reason());
        assertNull(serviceError.getMessage());
    }

    @Test
    void contexts() throws Exception {
        // a handler in a context serves the paths in its context
        GreeterClient failing =
                new GreeterClient(new HttpTransport(this.client, this.url + "/failing"));
        GreetRequest request = new GreetRequest().withName("Ada");
        assertEquals(Optional.of("Hello, Ada!"), failing.greet(request).greeting());
        GreeterClient other =
                new GreeterClient(new HttpTransport(this.client, this.url + "/other"));
        assertEquals(ServiceErrorReason.NOT_FOUND, reason(() -> other.greet(request)));
    }

    @Test
    void payloadTooLarge() throws Exception {
        Server limited = new Server();
        ServerConnector connector = new ServerConnector(limited);
        connector.setHost("127.0.0.1");
        connector.setPort(0);
        limited.addConnector(connector);
        limited.setHandler(
                new ServiceHandler(
                        new GreeterService<>(new ServiceTest.TestGreeter()),
                        (String name, String call, Request request) -> null,
                        8));
        limited.start();
        try {
            String base = "http://127.0.0.1:" + connector.getLocalPort();
            HttpRequest request =
                    HttpRequest.newBuilder(URI.create(base + "/services.Greeter/greet"))
                            .POST(
                                    HttpRequest.BodyPublishers.ofString(
                                            "{\"name\":\"" + "a".repeat(32) + "\"}"))
                            .header("Content-Type", "application/json")
                            .build();
            HttpResponse<byte[]> response =
                    this.client.send(request, HttpResponse.BodyHandlers.ofByteArray());
            assertEquals(413, response.statusCode());
            assertArrayEquals("Payload Too Large".getBytes(UTF_8), response.body());
        } finally {
            limited.stop();
        }
    }
}
