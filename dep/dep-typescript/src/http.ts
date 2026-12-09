/**
 * The HTTP of a service, as a fetch handler: a function of a `Request` to a `Response`.
 *
 * - Deno, Bun & workers serve a fetch handler as it is.
 *
 * @module
 */

import {
  type Format,
  formatFromMediaType,
  formatFromName,
  formatMediaType,
  reasonPhrase,
  type Service,
  ServiceError,
  statusCode,
} from './service.ts';

/** The query parameter with the name of the format of a call. */
const FORMAT_PARAM: string = 'fmt';

/**
 * Creates the fetch handler of the `service`, which serves its calls over HTTP.
 *
 * - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
 * - The request is the body, & so is the response.
 * - The `Content-Type` of the request is the format of the request & the response.
 * - The `fmt` query parameter is the format when it is given. (ex: `?fmt=json`)
 * - The format is binary without either, & a format that isn't supported is `UnsupportedMediaType`.
 * - An error is its HTTP status, with its reason phrase & its message as the body.
 * - An error that isn't a {@link ServiceError} is `InternalServerError`, without its message.
 * - A path that isn't a call is `NotFound`, & a method other than `POST` is `MethodNotAllowed`.
 */
export function fetchHandler(service: Service): (request: Request) => Promise<Response> {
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
      const format: Format = callFormat(url.search, request.headers.get('content-type'));
      const body: Uint8Array = new Uint8Array(await request.arrayBuffer());
      const response: Uint8Array = await service.handle(call, format, body);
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
function errorResponse(error: ServiceError): Response {
  const phrase: string = reasonPhrase(error.reason);
  const body: string = error.message === '' ? phrase : phrase + ': ' + error.message;
  return new Response(body, { status: statusCode(error.reason) });
}
