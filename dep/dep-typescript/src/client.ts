/**
 * The clients of services: the transports of their calls and their errors.
 *
 * - The generated client of a service encodes the request of each call, and decodes its response.
 * - A transport sends the encoded request to the service, and gets the encoded response back.
 * - A request and a response are in the format of the transport, which is binary by default.
 *
 * @module
 */

import type { Codec } from './codec.ts';
import { invalidValue, PacketError } from './error.ts';
import { parseJson } from './json.ts';
import { MAX_LEVELS } from './reader.ts';
import { type Format, type Service, ServiceError } from './service.ts';
import { decodeUtf8, encodeUtf8 } from './text.ts';
import { decode, encode } from './types.ts';

/**
 * The kind of a client error, by its name.
 *
 * - `InvalidRequest`: the request can't be encoded.
 * - `Transport`: the call didn't reach the service, or its response didn't come back.
 * - `Service`: the service answered with an error.
 * - `InvalidResponse`: the response can't be decoded.
 */
export type ClientErrorKind = 'InvalidRequest' | 'Transport' | 'Service' | 'InvalidResponse';

/**
 * An error of a call of a client, with its kind and the error it comes from as its cause.
 *
 * - The cause of a `Service` error is the {@link ServiceError} the service answered with.
 */
export class ClientError extends Error {
  /** The kind. */
  readonly kind: ClientErrorKind;

  /** Creates a new error of the `kind` from the `cause`, whose kind is checked to be a kind. */
  constructor(kind: ClientErrorKind, cause: unknown) {
    super(clientErrorMessage(kind, cause), { cause });
    this.name = 'ClientError';
    this.kind = kind;
  }

  /** Gets the error of the service, when the service answered with one. */
  get serviceError(): ServiceError | undefined {
    return this.kind === 'Service' && this.cause instanceof ServiceError ? this.cause : undefined;
  }
}

/** Gets the message of a client error of the `kind` from the `cause`. */
function clientErrorMessage(kind: ClientErrorKind, cause: unknown): string {
  const message: string = cause instanceof Error ? cause.message : String(cause);
  switch (kind) {
    case 'InvalidRequest':
      return 'invalid request: ' + message;
    case 'Transport':
      return 'transport error: ' + message;
    case 'Service':
      return String(cause);
    case 'InvalidResponse':
      return 'invalid response: ' + message;
    default:
      throw invalidValue('a client error kind');
  }
}

/**
 * A transport of the calls of a client, which sends a call to its service and gets its response.
 *
 * - The request and the response are in the format of the transport.
 */
export interface Transport {
  /** The format of the requests and the responses, which is binary when it isn't given. */
  readonly format?: Format | undefined;

  /**
   * Calls the `call` of the `service` with the `request`, and gets the response. (ex: `services.Greeter` and `greet`)
   *
   * - `Transport`: the call didn't reach the service, or its response didn't come back.
   * - `Service`: the service answered with an error.
   */
  call(service: string, call: string, request: Uint8Array): Promise<Uint8Array>;
}

/**
 * A transport that calls a service in this process, with the same context for every call.
 *
 * - A call of another service is `NotFound`.
 * - An error of the service that isn't a {@link ServiceError} is thrown as it is.
 *
 * @typeParam C - The context of a call. (ex: the user who made it)
 */
export class LocalTransport<C = void> implements Transport {
  /** The service. */
  private readonly service: Service<C>;

  /** The context of every call. */
  private readonly context: C;

  /** The format of the requests and the responses. */
  readonly format: Format;

  /** Creates a new transport of the `service` with the `context` of its calls, in the `format`. */
  constructor(service: Service<C>, context: C, format: Format = 'binary') {
    this.service = service;
    this.context = context;
    this.format = format;
  }

  async call(service: string, call: string, request: Uint8Array): Promise<Uint8Array> {
    if (service !== this.service.name) {
      throw new ClientError('Service', new ServiceError('NotFound'));
    }
    try {
      return await this.service.handle(this.context, call, this.format, request);
    } catch (error: unknown) {
      throw error instanceof ServiceError ? new ClientError('Service', error) : error;
    }
  }
}

/** Gets the format of the `transport`, which is binary when it doesn't give one. */
export function transportFormat(transport: Transport): Format {
  return transport.format ?? 'binary';
}

/**
 * Encodes the `request` of a call of a client in the `format` with the `codec`.
 *
 * - `InvalidRequest`: the `request` can't be encoded, or the `format` isn't a format.
 */
export function encodeClientRequest<T>(codec: Codec<T>, format: Format, request: T): Uint8Array {
  try {
    switch (format) {
      case 'binary':
        return encode(codec, request);
      case 'json':
        return encodeUtf8(codec.toJson(request));
      default:
        throw invalidValue('a format');
    }
  } catch (error: unknown) {
    throw error instanceof PacketError ? new ClientError('InvalidRequest', error) : error;
  }
}

/**
 * Decodes the `response` of a call of a client in the `format` with the `codec`.
 *
 * - `InvalidResponse`: the `response` isn't a valid value of the type, or the `format` isn't a format.
 */
export function decodeClientResponse<T>(codec: Codec<T>, format: Format, response: Uint8Array): T {
  try {
    switch (format) {
      case 'binary':
        return decode(codec, response);
      case 'json':
        return codec.readJson(parseJson(decodeUtf8(response, 0, response.length)), MAX_LEVELS);
      default:
        throw invalidValue('a format');
    }
  } catch (error: unknown) {
    throw error instanceof PacketError ? new ClientError('InvalidResponse', error) : error;
  }
}
