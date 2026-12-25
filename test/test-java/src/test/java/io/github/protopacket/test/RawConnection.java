package io.github.protopacket.test;

import static java.nio.charset.StandardCharsets.UTF_8;

import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.net.URI;

/** A connection of the tests to an HTTP server, which sends a request in parts. */
final class RawConnection implements Closeable {

    /** The socket of the connection. */
    private final Socket socket;

    /** The host and the port of the server. */
    private final String host;

    /**
     * Creates a new connection to the server.
     *
     * @param url the URL of the server
     */
    RawConnection(String url) throws IOException {
        URI uri = URI.create(url);
        this.host = uri.getAuthority();
        this.socket = new Socket(uri.getHost(), uri.getPort());
        this.socket.setSoTimeout(10_000);
    }

    /**
     * Sends a call that is refused as unauthorized, with the parts of its body one after another.
     *
     * @param path the path of the call
     * @param header a header of the request
     * @param body the parts of the body
     * @return the head of the response
     */
    String refused(String path, String header, byte[]... body)
            throws IOException, InterruptedException {
        String head = "POST " + path + " HTTP/1.1\r\nHost: " + this.host + "\r\n" + header;
        OutputStream out = this.socket.getOutputStream();
        out.write((head + "\r\n\r\n").getBytes(UTF_8));
        for (byte[] part : body) {
            // the server has the time to refuse the call before the next part
            Thread.sleep(50);
            out.write(part);
        }
        String end = "\r\n\r\nUnauthorized";
        InputStream in = this.socket.getInputStream();
        StringBuilder response = new StringBuilder();
        while (response.length() < end.length()
                || response.indexOf(end, response.length() - end.length()) < 0) {
            int next = in.read();
            if (next < 0) {
                throw new IOException("the connection closed: " + response);
            }
            response.append((char) next);
        }
        return response.substring(0, response.length() - end.length()) + "\r\n";
    }

    @Override
    public void close() throws IOException {
        this.socket.close();
    }
}
