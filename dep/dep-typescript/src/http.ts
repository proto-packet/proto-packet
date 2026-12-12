/**
 * The HTTP of a service: a fetch handler that serves it, & a transport that calls it.
 *
 * - A fetch handler is a function of a `Request` to a `Response`.
 * - Deno, Bun & workers serve a fetch handler as it is, & Node serves one with `nodeListener` of `proto-packet/node`.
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

/**
 * An authorizer of the calls of a service, which gets the context of a call from its request.
 *
 * - It gets the name of the service & the name of the call. (ex: `services.Greeter` & `greet`)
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
export function fetchHandler(service: Service): (request: Request) => Promise<Response> {
  return authorizedFetchHandler(service, NO_AUTHORIZATION);
}

/**
 * Creates the fetch handler of the `service`, with the authorizer `authorize` of its calls.
 *
 * - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
 * - The request is the body, & so is the response.
 * - The `Content-Type` of the request is the format of the request & the response.
 * - The `fmt` query parameter is the format when it is given. (ex: `?fmt=json`)
 * - The format is binary without either.
 * - A call is authorized first, then a format that isn't supported is `UnsupportedMediaType`.
 * - An error is its HTTP status, with its reason phrase & its message as the body.
 * - An error that isn't a {@link ServiceError} is `InternalServerError`, without its message.
 * - A path that isn't a call is `NotFound`, & a method other than `POST` is `MethodNotAllowed`.
 */
export function authorizedFetchHandler<C>(
  service: Service<C>,
  authorize: Authorize<C>,
): (request: Request) => Promise<Response> {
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
      const body: Uint8Array = new Uint8Array(await request.arrayBuffer());
      const response: Uint8Array = await service.handle(context, call, format, body);
      return new Response(response, { headers: { 'content-type': formatMediaType(format) } });
    } catch (error: unknown) {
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

/** Creates the response of the `error`, which is its HTTP status with its reason phrase & its message. */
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

  /** The format of the requests & the responses, which is binary by default. */
  readonly format?: Format | undefined;
}

/**
 * Creates a transport that calls the services at the `url` over HTTP, like a fetch handler serves them.
 *
 * - The `url` is the base of the paths of the calls. (ex: `https://example.com/api`)
 * - Each call is a `POST` of its request to `{url}/{service}/{call}`, with the media type of its format.
 * - An error is the reason of its status, with the body after its reason phrase as its message.
 * - A status that isn't a reason is a `Transport` error.
 */
export function httpTransport(url: string, options: HttpTransportOptions = {}): Transport {
  const base: string = url.replace(/\/+$/, '');
  const fetch: (request: Request) => Promise<Response> =
    options.fetch ?? ((request: Request): Promise<Response> => globalThis.fetch(request));
  const format: Format = options.format ?? 'binary';
  return {
    format,
    async call(service: string, call: string, request: Uint8Array): Promise<Uint8Array> {
      const headers: Headers = new Headers(options.headers);
      headers.set('content-type', formatMediaType(format));
      let status: number;
      let body: Uint8Array;
      try {
        const init: RequestInit = { method: 'POST', headers, body: request };
        const response: Response = await fetch(new Request(base + '/' + service + '/' + call, init));
        status = response.status;
        body = new Uint8Array(await response.arrayBuffer());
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

/** Creates the error of a response with the `status` & the `body`, which isn't a success. */
function statusError(status: number, body: Uint8Array): ClientError {
  const reason: ServiceErrorReason | undefined = reasonFromStatusCode(status);
  if (reason === undefined) {
    return new ClientError('Transport', new Error(`unexpected status: ${status}`));
  }
  const prefix: string = reasonPhrase(reason) + ': ';
  const text: string | undefined = bodyText(body);
  const message: string = text !== undefined && text.startsWith(prefix) ? text.slice(prefix.length) : '';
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
