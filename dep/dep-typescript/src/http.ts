/**
 * The HTTP of a service: a fetch handler that serves it, and a transport that calls it.
 *
 * - A fetch handler is a function of a `Request` to a `Response`.
 * - Deno, Bun and workers serve a fetch handler as it is, and Node serves one with `nodeListener` of
 *   `proto-packet/node`.
 *
 * @module
 */

import { ClientError, type Transport } from './client.ts';
import {
  type Format,
  formatFromMediaType,
  formatFromName,
  formatMediaType,
  reasonFromStatusCode,
  reasonPhrase,
  type Service,
  ServiceError,
  type ServiceErrorReason,
  statusCode,
} from './service.ts';
import { decodeUtf8 } from './text.ts';

/** The query parameter with the name of the format of a call. */
const FORMAT_PARAM: string = 'fmt';

/** The default maximum request body size in bytes. */
export const DEFAULT_MAX_REQUEST_BYTES: number = 2 * 1024 * 1024;

/** The default maximum response body size in bytes. */
export const DEFAULT_MAX_RESPONSE_BYTES: number = 64 * 1024 * 1024;

/** The default HTTP client request timeout in milliseconds. */
export const DEFAULT_TIMEOUT_MS: number = 30_000;

/** The options of a fetch handler. */
export interface FetchHandlerOptions {
  /** The maximum request body size in bytes, which is 2 MiB by default. */
  readonly maxRequestBytes?: number | undefined;
}

/** An internal error raised when a request body exceeds the configured byte limit. */
class PayloadTooLargeError extends Error {
  constructor(maxBytes: number) {
    super(`request exceeds limit of ${maxBytes} bytes`);
  }
}

/**
 * An authorizer of the calls of a service, which gets the context of a call from its request.
 *
 * - It gets the name of the service and the name of the call. (ex: `services.Greeter` and `greet`)
 * - It fails with a {@link ServiceError}, like `Unauthorized` or `Forbidden`, when the call isn't authorized.
 * - It runs before the request is read, so a call that isn't authorized isn't decoded.
 */
export type Authorize<C> = (service: string, call: string, request: Request) => Promise<C>;

/** The authorizer of a service without a context, which authorizes every call. */
const NO_AUTHORIZATION: Authorize<void> = (): Promise<void> => Promise.resolve();

/**
 * Creates the fetch handler of the `service`, which authorizes every call.
 *
 * - It is the {@link authorizedFetchHandler} of an authorizer with no context.
 */
export function fetchHandler(
  service: Service,
  options: FetchHandlerOptions = {},
): (request: Request) => Promise<Response> {
  return authorizedFetchHandler(service, NO_AUTHORIZATION, options);
}

/**
 * Creates the fetch handler of the `service`, with the authorizer `authorize` of its calls.
 *
 * - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
 * - The request is the body, and so is the response.
 * - The `Content-Type` of the request is the format of the request and the response.
 * - The `fmt` query parameter is the format when it is given. (ex: `?fmt=json`)
 * - The format is binary without either.
 * - A call is authorized first, then a format that isn't supported is `UnsupportedMediaType`.
 * - Request bodies larger than `maxRequestBytes` (default 2 MiB) return `413 Payload Too Large`.
 * - An error is its HTTP status, with its reason phrase and its message as the body.
 * - An error that isn't a {@link ServiceError} is `InternalServerError`, without its message.
 * - A path that isn't a call is `NotFound`, and a method other than `POST` is `MethodNotAllowed`.
 */
export function authorizedFetchHandler<C>(
  service: Service<C>,
  authorize: Authorize<C>,
  options: FetchHandlerOptions = {},
): (request: Request) => Promise<Response> {
  const maxRequestBytes: number = checkLimit(options.maxRequestBytes ?? DEFAULT_MAX_REQUEST_BYTES, 'maxRequestBytes');
  const prefix: string = '/' + service.name + '/';
  const calls: ReadonlySet<string> = new Set(service.calls);
  return async (request: Request): Promise<Response> => {
    const url: URL = new URL(request.url);
    const call: string = url.pathname.slice(prefix.length);
    if (!url.pathname.startsWith(prefix) || !calls.has(call)) {
      return errorResponse(new ServiceError('NotFound'));
    }
    if (request.method !== 'POST') {
      const response: Response = errorResponse(new ServiceError('MethodNotAllowed'));
      response.headers.set('allow', 'POST');
      return response;
    }
    try {
      const context: C = await authorize(service.name, call, request);
      const format: Format = callFormat(url.search, request.headers.get('content-type'));
      const body: Uint8Array = await readLimitedBody(request, maxRequestBytes, true);
      const response: Uint8Array = await service.handle(context, call, format, body);
      return new Response(response, { headers: { 'content-type': formatMediaType(format) } });
    } catch (error: unknown) {
      if (error instanceof PayloadTooLargeError) {
        return new Response('Payload Too Large', { status: 413 });
      }
      return errorResponse(error instanceof ServiceError ? error : new ServiceError('InternalServerError'));
    }
  };
}

/**
 * Gets the format of a call from the `fmt` parameter of the `search` of its URL, or from its `contentType`.
 *
 * - The format is binary without either.
 * - A format that isn't supported is `UnsupportedMediaType`.
 */
function callFormat(search: string, contentType: string | null): Format {
  const name: string | undefined = formatParam(search);
  let format: Format | undefined = 'binary';
  if (name !== undefined) {
    format = formatFromName(name);
  } else if (contentType !== null) {
    format = mediaTypeFormat(contentType);
  }
  if (format === undefined) {
    throw new ServiceError('UnsupportedMediaType');
  }
  return format;
}

/** Gets the value of the `fmt` parameter of the `search` of a URL. (ex: `json` of `?a=b&fmt=json`) */
function formatParam(search: string): string | undefined {
  for (const param of search.slice(1).split('&')) {
    if (param.startsWith(FORMAT_PARAM + '=')) {
      return param.slice(FORMAT_PARAM.length + 1);
    }
  }
  return undefined;
}

/**
 * Gets the format of the `contentType` of a request.
 *
 * - A parameter can have characters that aren't ASCII, so the parameters are cut off first.
 * - A media type with a character that isn't ASCII has no format.
 */
function mediaTypeFormat(contentType: string): Format | undefined {
  const mediaType: string = contentType.split(';')[0]!;
  return /[^\x00-\x7f]/.test(mediaType) ? undefined : formatFromMediaType(mediaType);
}

/** Creates the response of the `error`, which is its HTTP status with its reason phrase and its message. */
export function errorResponse(error: ServiceError): Response {
  const phrase: string = reasonPhrase(error.reason);
  const body: string = error.message === '' ? phrase : phrase + ': ' + error.message;
  return new Response(body, { status: statusCode(error.reason) });
}

/** The options of an HTTP transport. */
export interface HttpTransportOptions {
  /** The headers of every call. (ex: `Authorization`) */
  readonly headers?: Readonly<Record<string, string>> | undefined;

  /** The function that fetches the response of a request, which is the global `fetch` by default. */
  readonly fetch?: ((request: Request) => Promise<Response>) | undefined;

  /** The format of the requests and the responses, which is binary by default. */
  readonly format?: Format | undefined;

  /** The maximum response body size in bytes, which is 64 MiB by default. */
  readonly maxResponseBytes?: number | undefined;

  /** The timeout of each request in milliseconds, which is 30 seconds by default. */
  readonly timeoutMs?: number | undefined;
}

/**
 * Creates a transport that calls the services at the `url` over HTTP, like a fetch handler serves them.
 *
 * - The `url` is the base of the paths of the calls. (ex: `https://example.com/api`)
 * - Each call is a `POST` of its request to `{url}/{service}/{call}`, with the media type of its format.
 * - Redirects are rejected, and timeouts and response size limits are enforced.
 * - An error is the reason of its status, with the body after its reason phrase as its message.
 * - A status that isn't a reason is a `Transport` error.
 */
export function httpTransport(url: string, options: HttpTransportOptions = {}): Transport {
  const fetch: (request: Request) => Promise<Response> =
    options.fetch ?? ((request: Request): Promise<Response> => globalThis.fetch(request));
  const format: Format = options.format ?? 'binary';
  const maxResponseBytes: number = checkLimit(
    options.maxResponseBytes ?? DEFAULT_MAX_RESPONSE_BYTES,
    'maxResponseBytes',
  );
  const timeoutMs: number = checkTimeout(options.timeoutMs ?? DEFAULT_TIMEOUT_MS);
  const baseHeaders: readonly [string, string][] = options.headers === undefined ? [] : Object.entries(options.headers);
  return {
    format,
    async call(service: string, call: string, request: Uint8Array): Promise<Uint8Array> {
      let status: number;
      let body: Uint8Array;
      try {
        const target: URL = buildTargetUrl(url, service, call);
        const headers: Headers = new Headers();
        for (const [name, value] of baseHeaders) {
          headers.append(name, value);
        }
        const mediaType: string = formatMediaType(format);
        headers.set('content-type', mediaType);
        if (!headers.has('accept')) {
          headers.set('accept', mediaType);
        }
        const init: RequestInit = {
          method: 'POST',
          headers,
          body: request,
          redirect: 'error',
          signal: AbortSignal.timeout(timeoutMs),
        };
        const response: Response = await fetch(new Request(target, init));
        status = response.status;
        body = await readLimitedBody(response, maxResponseBytes, false);
      } catch (error: unknown) {
        throw new ClientError('Transport', error);
      }
      if (status === 200) {
        return body;
      }
      throw statusError(status, body);
    },
  };
}

/** Checks that a byte limit is a non-negative integer. */
function checkLimit(value: number, name: string): number {
  if (!Number.isSafeInteger(value) || value < 0) {
    throw new RangeError(`${name} must be a non-negative integer`);
  }
  return value;
}

/** Checks that a timeout is a positive finite number. */
function checkTimeout(value: number): number {
  if (!Number.isFinite(value) || value <= 0) {
    throw new RangeError('timeoutMs must be positive');
  }
  return value;
}

/** Checks if a service or call name is a single safe URL path segment. */
function isValidSegment(segment: string): boolean {
  if (segment === '' || segment === '.' || segment === '..') {
    return false;
  }
  for (let index: number = 0; index < segment.length; index++) {
    const code: number = segment.charCodeAt(index);
    if (
      code === 0x2f ||
      code === 0x5c ||
      code === 0x3f ||
      code === 0x23 ||
      code === 0x25 ||
      code <= 0x1f ||
      code === 0x7f
    ) {
      return false;
    }
  }
  return true;
}

/** Builds the target URL for a service call, preserving any base query or fragment. */
function buildTargetUrl(baseUrl: string, service: string, call: string): URL {
  if (!isValidSegment(service)) {
    throw new Error(`invalid service name: ${service}`);
  }
  if (!isValidSegment(call)) {
    throw new Error(`invalid call name: ${call}`);
  }
  const target: URL = new URL(baseUrl);
  if (target.host === '') {
    throw new Error('base URL cannot have path segments');
  }
  const basePath: string = target.pathname.replace(/\/+$/, '');
  target.pathname = basePath + '/' + service + '/' + call;
  return target;
}

/** Reads a request or response body up to `maxBytes`, aborting early if exceeded. */
async function readLimitedBody(message: Request | Response, maxBytes: number, isRequest: boolean): Promise<Uint8Array> {
  const lengthHeader: string | null = message.headers.get('content-length');
  if (lengthHeader !== null) {
    const trimmed: string = lengthHeader.trim();
    if (/^[0-9]+$/.test(trimmed)) {
      const declared: number = Number(trimmed);
      if (declared > maxBytes) {
        if (message.body !== null) {
          await message.body.cancel();
        }
        if (isRequest) {
          throw new PayloadTooLargeError(maxBytes);
        }
        throw new Error(`response exceeds limit of ${maxBytes} bytes`);
      }
    }
  }
  if (message.body === null) {
    return new Uint8Array(0);
  }
  const reader: ReadableStreamDefaultReader<Uint8Array> = message.body.getReader();
  const chunks: Uint8Array[] = [];
  let total: number = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) {
        break;
      }
      if (value.byteLength > maxBytes - total) {
        await reader.cancel();
        if (isRequest) {
          throw new PayloadTooLargeError(maxBytes);
        }
        throw new Error(`response exceeds limit of ${maxBytes} bytes`);
      }
      chunks.push(value);
      total += value.byteLength;
    }
  } finally {
    reader.releaseLock();
  }
  if (chunks.length === 0) {
    return new Uint8Array(0);
  }
  if (chunks.length === 1) {
    return chunks[0]!;
  }
  const body: Uint8Array = new Uint8Array(total);
  let offset: number = 0;
  for (const chunk of chunks) {
    body.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return body;
}

/** Creates the error of a response with the `status` and the `body`, which isn't a success. */
function statusError(status: number, body: Uint8Array): ClientError {
  const reason: ServiceErrorReason | undefined = reasonFromStatusCode(status);
  if (reason === undefined) {
    return new ClientError('Transport', new Error(`unexpected status: ${status}`));
  }
  const phrase: string = reasonPhrase(reason);
  const text: string | undefined = bodyText(body);
  let message: string;
  if (text === undefined || text === '' || text === phrase) {
    message = '';
  } else if (text.startsWith(phrase + ': ')) {
    message = text.slice(phrase.length + 2);
  } else {
    message = text;
  }
  return new ClientError('Service', new ServiceError(reason, message));
}

/** Gets the text of the UTF-8 `body` of a response, or `undefined` when it isn't UTF-8. */
function bodyText(body: Uint8Array): string | undefined {
  try {
    return decodeUtf8(body, 0, body.length);
  } catch {
    return undefined;
  }
}
