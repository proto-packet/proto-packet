/**
 * The services declared in a schema: the formats of their calls, their errors and what a transport serves.
 *
 * - The generated code dispatches each call of a service to an implementation of its interface. * - A request and a
 *   response are encoded like any other value, with no length, or are JSON.
 *
 * @module
 */

import type { Codec } from './codec.ts';
import { invalidValue, PacketError } from './error.ts';
import { parseJson } from './json.ts';
import { MAX_LEVELS } from './reader.ts';
import { decodeUtf8, encodeUtf8 } from './text.ts';
import { decode, encode } from './types.ts';

/** The format of the request and the response of a call, by its name: binary, or JSON. */
export type Format = 'binary' | 'json';

/** The media type of each format. */
const MEDIA_TYPES: Readonly<Record<Format, string>> = {
  binary: 'application/octet-stream',
  json: 'application/json',
};

/** Gets the format with the `name`, or `undefined` when there is none. (ex: `json`) */
export function formatFromName(name: string): Format | undefined {
  return name === 'binary' || name === 'json' ? name : undefined;
}

/**
 * Gets the format with the `mediaType`, or `undefined` when there is none. (ex: `application/json; charset=utf-8`)
 *
 * - The parameters of the media type are ignored, and so is its case.
 */
export function formatFromMediaType(mediaType: string): Format | undefined {
  const essence: string = mediaType
    .split(';')[0]!
    .replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '')
    .replace(/[A-Z]/g, (letter: string): string => letter.toLowerCase());
  return essence === MEDIA_TYPES.binary ? 'binary' : essence === MEDIA_TYPES.json ? 'json' : undefined;
}

/** Gets the media type of the `format`. (ex: `application/json`) */
export function formatMediaType(format: Format): string {
  return MEDIA_TYPES[format];
}

/** The reason for a service error, which is an HTTP status. */
export type ServiceErrorReason =
  | 'BadRequest'
  | 'Unauthorized'
  | 'Forbidden'
  | 'NotFound'
  | 'MethodNotAllowed'
  | 'RequestTimeout'
  | 'Conflict'
  | 'UnsupportedMediaType'
  | 'TooManyRequests'
  | 'InternalServerError'
  | 'NotImplemented'
  | 'BadGateway'
  | 'ServiceUnavailable'
  | 'GatewayTimeout';

/** The HTTP status code and the reason phrase of each reason. */
const STATUSES: Readonly<Record<ServiceErrorReason, readonly [number, string]>> = {
  BadRequest: [400, 'Bad Request'],
  Unauthorized: [401, 'Unauthorized'],
  Forbidden: [403, 'Forbidden'],
  NotFound: [404, 'Not Found'],
  MethodNotAllowed: [405, 'Method Not Allowed'],
  RequestTimeout: [408, 'Request Timeout'],
  Conflict: [409, 'Conflict'],
  UnsupportedMediaType: [415, 'Unsupported Media Type'],
  TooManyRequests: [429, 'Too Many Requests'],
  InternalServerError: [500, 'Internal Server Error'],
  NotImplemented: [501, 'Not Implemented'],
  BadGateway: [502, 'Bad Gateway'],
  ServiceUnavailable: [503, 'Service Unavailable'],
  GatewayTimeout: [504, 'Gateway Timeout'],
};

/** The reason of each HTTP status code. */
const REASONS: ReadonlyMap<number, ServiceErrorReason> = new Map(
  (Object.keys(STATUSES) as ServiceErrorReason[]).map((reason: ServiceErrorReason): [number, ServiceErrorReason] => [
    STATUSES[reason][0],
    reason,
  ]),
);

/** Gets the reason with the HTTP status `code`, or `undefined` when there is none. (ex: `NotFound` of `404`) */
export function reasonFromStatusCode(code: number): ServiceErrorReason | undefined {
  return REASONS.get(code);
}

/** Gets the HTTP status code of the `reason`. (ex: `404`) */
export function statusCode(reason: ServiceErrorReason): number {
  return STATUSES[reason][0];
}

/** Gets the HTTP reason phrase of the `reason`. (ex: `Not Found`) */
export function reasonPhrase(reason: ServiceErrorReason): string {
  return STATUSES[reason][1];
}

/**
 * An error of a call of a service, with its reason and a message that says more. (ex: why a request is bad)
 *
 * - The message is empty when there is none.
 * - It is shown as its HTTP status and its message. (ex: `400 Bad Request` or `400 Bad Request: why`)
 */
export class ServiceError extends Error {
  /** The reason. */
  readonly reason: ServiceErrorReason;

  /** Creates a new error of the `reason` with the `message`, which is checked to be a reason. */
  constructor(reason: ServiceErrorReason, message: string = '') {
    super(message);
    if (!Object.hasOwn(STATUSES, reason)) {
      throw invalidValue('a service error reason');
    }
    this.name = 'ServiceError';
    this.reason = reason;
  }

  override toString(): string {
    const status: string = statusCode(this.reason) + ' ' + reasonPhrase(this.reason);
    return this.message === '' ? status : status + ': ' + this.message;
  }
}

/**
 * A service that a transport can serve, which handles a call with its encoded request.
 *
 * - The generated code implements it with a class that dispatches each call to an implementation.
 * - The class of a `Greeter` is a `GreeterService`.
 *
 * @typeParam C - The context of a call, which the transport gives it. (ex: the user who made it)
 */
export interface Service<C = void> {
  /** The name of the service, which is its mod path and its type name. (ex: `services.Greeter`) */
  readonly name: string;

  /** The names of the calls. */
  readonly calls: readonly string[];

  /**
   * Handles the `call` with its `context` and the `request` in the `format`. Gets the response in that format.
   *
   * - It fails with a {@link ServiceError} when there is no such call, or the format isn't supported.
   * - It fails with one when the request is invalid, or the call fails.
   */
  handle(context: C, call: string, format: Format, request: Uint8Array): Promise<Uint8Array>;
}

/**
 * Decodes the `request` of a call in the `format` with the `codec`.
 *
 * - `BadRequest`: the `request` isn't a valid value of the type.
 * - `UnsupportedMediaType`: the `format` isn't a format.
 */
export function decodeRequest<T>(codec: Codec<T>, format: Format, request: Uint8Array): T {
  try {
    switch (format) {
      case 'binary':
        return decode(codec, request);
      case 'json':
        return codec.readJson(parseJson(decodeUtf8(request, 0, request.length)), MAX_LEVELS);
      default:
        throw new ServiceError('UnsupportedMediaType');
    }
  } catch (error: unknown) {
    throw error instanceof PacketError ? new ServiceError('BadRequest', error.message) : error;
  }
}

/**
 * Encodes the `response` of a call in the `format` with the `codec`.
 *
 * - `InternalServerError`: the `response` can't be encoded.
 * - `UnsupportedMediaType`: the `format` isn't a format.
 */
export function encodeResponse<T>(codec: Codec<T>, format: Format, response: T): Uint8Array {
  try {
    switch (format) {
      case 'binary':
        return encode(codec, response);
      case 'json':
        return encodeUtf8(codec.toJson(response));
      default:
        throw new ServiceError('UnsupportedMediaType');
    }
  } catch (error: unknown) {
    throw error instanceof PacketError ? new ServiceError('InternalServerError') : error;
  }
}
