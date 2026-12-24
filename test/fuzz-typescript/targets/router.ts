/**
 * Checks any query, content type and body as the HTTP request of each call of each service.
 *
 * - The input is a line with the query, a line with the content type, then the body.
 * - The format is the `fmt` parameter, then the content type, then binary.
 * - A format that isn't supported is an `UnsupportedMediaType`.
 * - The response is the one the service gives for the format.
 * - A call that isn't authorized fails before its format is checked.
 *
 * @module
 */

import assert from 'node:assert/strict';
import {
  authorizedFetchHandler,
  fetchHandler,
  type Format,
  formatMediaType,
  reasonPhrase,
  type Service,
  ServiceError,
  statusCode,
} from 'proto-packet';
import { hex } from '../../test-typescript/tests/support.ts';
import { handle, SERVICES } from './support.ts';

/** A handler of the requests of a service. */
type Handler = (request: Request) => Promise<Response>;

/** The parts of a response, with its body in hex. */
interface Reply {
  /** The status. */
  readonly status: number;

  /** The `Content-Type` header. */
  readonly contentType: string | null;

  /** The hex of the body. */
  readonly body: string;
}

/** The token that the authorizer accepts. */
const VALID_TOKEN: string = 'Bearer ok';

/** Each service, with its handler and the one that authorizes its calls. */
const HANDLERS: readonly [Service, Handler, Handler][] = SERVICES.map(
  (service: Service): [Service, Handler, Handler] => [
    service,
    fetchHandler(service),
    authorizedFetchHandler(service, authorize),
  ],
);

/** Authorizes a `request` with the valid token. */
async function authorize(_service: string, _call: string, request: Request): Promise<void> {
  const token: string | null = request.headers.get('authorization');
  if (token !== VALID_TOKEN) {
    throw new ServiceError(token === null ? 'Unauthorized' : 'Forbidden');
  }
}

/** Splits the `data` after its first line, whose bytes are each a character like in a header. */
function lineOf(data: Uint8Array): [string, Uint8Array] {
  const index: number = data.indexOf(0x0a);
  const end: number = index < 0 ? data.length : index;
  return [Buffer.from(data.subarray(0, end)).toString('latin1'), data.subarray(end + 1)];
}

/** Gets the format that a handler must pick, or `undefined` when it isn't supported. */
function expectedFormat(url: URL, contentType: string): Format | undefined {
  const param: string | undefined = url.search
    .slice(1)
    .split('&')
    .find((param: string): boolean => param.startsWith('fmt='));
  if (param !== undefined) {
    return param === 'fmt=binary' ? 'binary' : param === 'fmt=json' ? 'json' : undefined;
  }
  if (contentType === '') {
    return 'binary';
  }
  switch (
    contentType
      .split(';')[0]!
      .replace(/^[ \t]+|[ \t]+$/g, '')
      .toLowerCase()
  ) {
    case 'application/octet-stream':
      return 'binary';
    case 'application/json':
      return 'json';
    default:
      return undefined;
  }
}

/** Gets the reply of the `error`. */
function errorReply(error: ServiceError): Reply {
  const phrase: string = reasonPhrase(error.reason);
  const text: string = error.message === '' ? phrase : `${phrase}: ${error.message}`;
  return {
    status: statusCode(error.reason),
    contentType: 'text/plain;charset=UTF-8',
    body: hex(new TextEncoder().encode(text)),
  };
}

/** Gets the reply that a handler must give, which is the response or the error of the service. */
async function expectedReply(
  service: Service,
  call: string,
  format: Format | undefined,
  body: Uint8Array,
): Promise<Reply> {
  if (format === undefined) {
    return errorReply(new ServiceError('UnsupportedMediaType'));
  }
  const response: Uint8Array | ServiceError = await handle(service, call, format, body);
  return response instanceof ServiceError
    ? errorReply(response)
    : { status: 200, contentType: formatMediaType(format), body: hex(response) };
}

/**
 * Gets the reply of the `handler` to a request to the `url`.
 *
 * - A content type that is empty and a token that is absent aren't sent.
 */
async function send(
  handler: Handler,
  method: string,
  url: URL,
  contentType: string,
  token: string | undefined,
  body: Uint8Array,
): Promise<Reply> {
  const headers: Headers = new Headers();
  if (contentType !== '') {
    headers.set('content-type', contentType);
  }
  if (token !== undefined) {
    headers.set('authorization', token);
  }
  const response: Response = await handler(new Request(url, { method, headers, body }));
  assert.equal(response.headers.get('allow'), response.status === 405 ? 'POST' : null);
  return {
    status: response.status,
    contentType: response.headers.get('content-type'),
    body: hex(new Uint8Array(await response.arrayBuffer())),
  };
}

/** Checks the `data` as a request of each call. */
export async function fuzz(data: Uint8Array): Promise<void> {
  const [query, rest]: [string, Uint8Array] = lineOf(data);
  const [contentType, body]: [string, Uint8Array] = lineOf(rest);
  // HTTP can't send a header with a control character other than a tab
  if (/[\x00-\x08\x0a-\x1f\x7f]/.test(contentType)) {
    return;
  }
  for (const [service, handler, authorized] of HANDLERS) {
    const url: URL = new URL(`http://localhost/${service.name}/`);
    url.search = `?${query}`;
    const format: Format | undefined = expectedFormat(url, contentType);
    const prefix: string = url.pathname;
    for (const call of service.calls) {
      url.pathname = prefix + call;
      const expected: Reply = await expectedReply(service, call, format, body);
      assert.deepEqual(await send(handler, 'POST', url, contentType, undefined, body), expected);
      assert.deepEqual(await send(authorized, 'POST', url, contentType, VALID_TOKEN, body), expected);
      for (const [token, reason] of [
        [undefined, 'Unauthorized'],
        ['Bearer wrong', 'Forbidden'],
      ] as const) {
        const error: Reply = await send(authorized, 'POST', url, contentType, token, body);
        assert.deepEqual(error, errorReply(new ServiceError(reason)));
      }
      const error: Reply = await send(handler, 'PUT', url, contentType, undefined, body);
      assert.deepEqual(error, errorReply(new ServiceError('MethodNotAllowed')));
    }

    // the query is the name of a call too, unless its path is the one of a call
    url.pathname = prefix + query;
    if (!service.calls.some((call: string): boolean => url.pathname === prefix + call)) {
      const error: Reply = await send(handler, 'POST', url, contentType, undefined, body);
      assert.deepEqual(error, errorReply(new ServiceError('NotFound')));
    }
  }
}
