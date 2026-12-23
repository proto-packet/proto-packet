/**
 * The Node `http` server of a fetch handler, at `proto-packet/node`.
 *
 * - It is apart from the rest of the runtime, which works in browsers and other runtimes too.
 *
 * @module
 */

import type { IncomingMessage, ServerResponse } from 'node:http';
import { errorResponse } from './http.ts';
import { ServiceError } from './service.ts';

/**
 * Creates the listener of a Node `http` or `https` server that serves the fetch `handler`.
 *
 * - The URL of a request is its path on the host of its `Host` header.
 * - The body of a request is streamed, so a call that isn't authorized isn't read.
 * - The body of a response is read before it is sent, with its `Content-Length`.
 * - A request whose URL isn't valid is `BadRequest`.
 * - An error of the handler or of the body of its response is `InternalServerError`.
 */
export function nodeListener(
  handler: (request: Request) => Promise<Response>,
): (request: IncomingMessage, response: ServerResponse) => void {
  return (request: IncomingMessage, response: ServerResponse): void => {
    serve(handler, request, response).catch((): void => {
      response.destroy();
    });
  };
}

/** Serves the Node `request` with the fetch `handler`, and writes its answer to the Node `response`. */
async function serve(
  handler: (request: Request) => Promise<Response>,
  request: IncomingMessage,
  response: ServerResponse,
): Promise<void> {
  let answer: Response;
  let body: Uint8Array;
  try {
    answer = await handle(handler, request);
    body = new Uint8Array(await answer.arrayBuffer());
  } catch {
    answer = errorResponse(new ServiceError('InternalServerError'));
    body = new Uint8Array(await answer.arrayBuffer());
  }
  response.statusCode = answer.status;
  for (const [name, value] of answer.headers) {
    response.appendHeader(name, value);
  }
  response.end(body);
}

/** Gets the answer of the fetch `handler` to the Node `request`, which is `BadRequest` when its URL isn't valid. */
async function handle(handler: (request: Request) => Promise<Response>, request: IncomingMessage): Promise<Response> {
  let fetchRequest: Request;
  try {
    fetchRequest = toFetchRequest(request);
  } catch {
    return errorResponse(new ServiceError('BadRequest'));
  }
  return handler(fetchRequest);
}

/**
 * Converts the Node `request` to a fetch request.
 *
 * - Its scheme is `https` on a TLS socket.
 * - A path isn't read as a URL, even when it starts with `//`, and an absolute URL is the URL.
 * - A request of a method other than `GET` or `HEAD` has its body as a stream.
 */
function toFetchRequest(request: IncomingMessage): Request {
  const target: string = request.url ?? '/';
  const scheme: string = 'encrypted' in request.socket ? 'https' : 'http';
  const url: URL = target.startsWith('/') ? buildOriginUrl(scheme, request.headers.host, target) : new URL(target);
  const headers: Headers = new Headers();
  for (let i: number = 0; i + 1 < request.rawHeaders.length; i += 2) {
    headers.append(request.rawHeaders[i]!, request.rawHeaders[i + 1]!);
  }
  const method: string = request.method ?? 'GET';
  if (method === 'GET' || method === 'HEAD') {
    return new Request(url, { method, headers });
  }
  return new Request(url, { method, headers, body: ReadableStream.from(request), duplex: 'half' });
}

/** Validates the `Host` header as an authority and combines it with the request `target`. */
function buildOriginUrl(scheme: string, hostHeader: string | undefined, target: string): URL {
  const host: string = hostHeader ?? 'localhost';
  if (host === '' || /[/?#\\@\s\x00-\x1f\x7f]/.test(host)) {
    throw new Error('invalid host header');
  }
  const origin: URL = new URL(scheme + '://' + host);
  if (
    origin.pathname !== '/' ||
    origin.search !== '' ||
    origin.hash !== '' ||
    origin.username !== '' ||
    origin.password !== ''
  ) {
    throw new Error('invalid host header');
  }
  return new URL(origin.origin + target);
}
