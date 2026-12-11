/**
 * The clients of services: the transports of their calls & their errors.
 *
 * - The generated client of a service encodes the request of each call, & decodes its response.
 * - A transport sends the encoded request to the service, & gets the encoded response back.
 * - A request & a response are binary.
 *
 * @module
 */

import type { Codec } from './codec.ts';
import { invalidValue, PacketError } from './error.ts';
import { type Service, ServiceError } from './service.ts';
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
 * An error of a call of a client, with its kind & the error it comes from as its cause.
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
 * A transport of the calls of a client, which sends a call to its service & gets its response.
 *
 * - The request & the response are binary.
 */
export interface Transport {
  /**
   * Calls the `call` of the `service` with the `request`, & gets the response. (ex: `services.Greeter` & `greet`)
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

  /** Creates a new transport of the `service` with the `context` of its calls. */
  constructor(service: Service<C>, context: C) {
    this.service = service;
    this.context = context;
  }

  async call(service: string, call: string, request: Uint8Array): Promise<Uint8Array> {
    if (service !== this.service.name) {
      throw new ClientError('Service', new ServiceError('NotFound'));
    }
    try {
      return await this.service.handle(this.context, call, 'binary', request);
    } catch (error: unknown) {
      throw error instanceof ServiceError ? new ClientError('Service', error) : error;
    }
  }
}

/**
 * Encodes the `request` of a call of a client with the `codec`.
 *
 * - `InvalidRequest`: the `request` can't be encoded.
 */
export function encodeClientRequest<T>(codec: Codec<T>, request: T): Uint8Array {
  try {
    return encode(codec, request);
  } catch (error: unknown) {
    throw error instanceof PacketError ? new ClientError('InvalidRequest', error) : error;
  }
}

/**
 * Decodes the `response` of a call of a client with the `codec`.
 *
 * - `InvalidResponse`: the `response` isn't a valid value of the type.
 */
export function decodeClientResponse<T>(codec: Codec<T>, response: Uint8Array): T {
  try {
    return decode(codec, response);
  } catch (error: unknown) {
    throw error instanceof PacketError ? new ClientError('InvalidResponse', error) : error;
  }
}
