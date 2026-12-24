/**
 * Checks any bytes as the request of each call of each service, and as the response its client gets.
 *
 * - A request that isn't valid is a `BadRequest`, in binary and in JSON.
 * - A binary request and the JSON of the request get the same response, or fail the same.
 * - A response reads the same through a client, or is an `InvalidResponse`.
 * - A name that isn't a call is `NotFound`.
 *
 * @module
 */

import assert from 'node:assert/strict';
import {
  ClientError,
  type ClientErrorKind,
  type Codec,
  decode,
  type Format,
  formatFromMediaType,
  formatFromName,
  httpTransport,
  list,
  MAX_LEVELS,
  option,
  PacketError,
  parseJson,
  reasonFromStatusCode,
  type Service,
  ServiceError,
  type Transport,
  u16,
  u32,
  u64,
} from 'proto-packet';
import { Color } from '../../test-typescript/src/enums/colors.ts';
import { GreeterClient, GreetRequest, GreetResponse, NamesClient } from '../../test-typescript/src/services.ts';
import { Point } from '../../test-typescript/src/structs/nested.ts';
import { GREETER, handle, NAMES, SERVICES } from './support.ts';

/** A call of a service. */
interface Call {
  /** The service. */
  readonly service: Service;

  /** The name of the call in the schema. */
  readonly name: string;

  /** The codec of the request. */
  readonly request: Codec<unknown>;

  /** The codec of the response. */
  readonly response: Codec<unknown>;

  /** Makes the call through the `transport`, with any valid request. */
  readonly send: (transport: Transport) => Promise<unknown>;
}

/** Each call of each service. */
const CALLS: readonly Call[] = [
  {
    service: GREETER,
    name: 'greet',
    request: GreetRequest,
    response: GreetResponse,
    send: (transport: Transport): Promise<unknown> => new GreeterClient(transport).greet({}),
  },
  {
    service: GREETER,
    name: 'step',
    request: Point,
    response: Point,
    send: (transport: Transport): Promise<unknown> => new GreeterClient(transport).step({ x: 1, y: 2 }),
  },
  {
    service: GREETER,
    name: 'color',
    request: u16,
    response: option(() => Color),
    send: (transport: Transport): Promise<unknown> => new GreeterClient(transport).color(1),
  },
  {
    service: GREETER,
    name: 'sum',
    request: list(u32),
    response: u64,
    send: (transport: Transport): Promise<unknown> => new GreeterClient(transport).sum([1]),
  },
  numberCall('type', (client: NamesClient): Promise<number> => client.type(1)),
  numberCall('self', (client: NamesClient): Promise<number> => client.self(1)),
  numberCall('handle', (client: NamesClient): Promise<number> => client.handle(1)),
  numberCall('new', (client: NamesClient): Promise<number> => client.new_(1)),
];

/** The formats. */
const FORMATS: readonly Format[] = ['binary', 'json'];

/** The HTTP statuses that aren't a success, each with the kind of its error. */
const FAILURES: readonly [number, ClientErrorKind][] = [
  [400, 'Service'],
  [302, 'Transport'],
];

/** The decoder of UTF-8, which fails on bytes that aren't UTF-8. */
const UTF8: TextDecoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

/** Gets the call of `services.Names` with the `name`, which are all of a number. */
function numberCall(name: string, send: (client: NamesClient) => Promise<number>): Call {
  return {
    service: NAMES,
    name,
    request: u32,
    response: u32,
    send: (transport: Transport): Promise<unknown> => send(new NamesClient(transport)),
  };
}

/** Decodes the `bytes` in the `format` with the `codec`, or gets `undefined` when they aren't valid. */
function decoded(codec: Codec<unknown>, format: Format, bytes: Uint8Array): [unknown] | undefined {
  try {
    return [format === 'binary' ? decode(codec, bytes) : codec.readJson(parseJson(UTF8.decode(bytes)), MAX_LEVELS)];
  } catch (error: unknown) {
    // the decoder of UTF-8 fails with a `TypeError`
    assert.ok(error instanceof PacketError || error instanceof TypeError, String(error));
    return undefined;
  }
}

/** Checks the `data` as the request of the `call`, in binary and in JSON. */
async function checkRequest(call: Call, data: Uint8Array): Promise<void> {
  const path: string = `${call.service.name}/${call.name}`;
  const json: Uint8Array | ServiceError = await handle(call.service, call.name, 'json', data);
  assert.ok(!(json instanceof ServiceError) || json.reason === 'BadRequest', `${path}: ${String(json)}`);

  const binary: Uint8Array | ServiceError = await handle(call.service, call.name, 'binary', data);
  const request: [unknown] | undefined = decoded(call.request, 'binary', data);
  if (request === undefined) {
    assert.ok(binary instanceof ServiceError && binary.reason === 'BadRequest', `${path}: ${String(binary)}`);
    return;
  }
  const text: Uint8Array = new TextEncoder().encode(call.request.toJson(request[0]));
  const same: Uint8Array | ServiceError = await handle(call.service, call.name, 'json', text);
  if (binary instanceof ServiceError || same instanceof ServiceError) {
    assert.equal(String(same), String(binary), path);
  } else {
    assert.equal(UTF8.decode(same), call.response.toJson(decode(call.response, binary)), path);
  }
}

/** Makes the `call` through the `transport`, and gets the response, or the error of the client. */
async function sent(call: Call, transport: Transport): Promise<[unknown] | ClientError> {
  try {
    return [await call.send(transport)];
  } catch (error: unknown) {
    assert.ok(error instanceof ClientError, `${call.name}: ${String(error)}`);
    return error;
  }
}

/** Creates an HTTP transport in the `format` that gets the `data` with the `status` as every response. */
function fixedHttp(format: Format, status: number, data: Uint8Array): Transport {
  // a call makes a timer of the timeout, so a short one keeps few of them
  return httpTransport('http://localhost', {
    fetch: async (): Promise<Response> => new Response(data, { status }),
    format,
    timeoutMs: 1000,
  });
}

/** Checks the `data` as the response of a client, in process and over HTTP. */
async function checkResponse(call: Call, data: Uint8Array): Promise<void> {
  for (const format of FORMATS) {
    const expected: [unknown] | undefined = decoded(call.response, format, data);
    const fixed: Transport = { format, call: async (): Promise<Uint8Array> => data };
    for (const transport of [fixed, fixedHttp(format, 200, data)]) {
      const response: [unknown] | ClientError = await sent(call, transport);
      if (expected === undefined) {
        assert.ok(response instanceof ClientError, call.name);
        assert.equal(response.kind, 'InvalidResponse', call.name);
      } else {
        assert.ok(!(response instanceof ClientError), `${call.name}: ${String(response)}`);
        assert.equal(call.response.toJson(response[0]), call.response.toJson(expected[0]), call.name);
      }
    }
  }
  for (const [status, kind] of FAILURES) {
    const error: [unknown] | ClientError = await sent(call, fixedHttp('binary', status, data));
    assert.ok(error instanceof ClientError, `${call.name}: ${status}`);
    assert.equal(error.kind, kind, call.name);
    assert.equal(error.serviceError?.reason, reasonFromStatusCode(status), call.name);
  }
}

/** Checks the `data` as the name of a call of the `service`, and as the name of a format. */
async function checkName(service: Service, data: Uint8Array): Promise<void> {
  let name: string;
  try {
    name = UTF8.decode(data);
  } catch {
    return;
  }
  formatFromName(name);
  formatFromMediaType(name);
  if (service.calls.includes(name)) {
    return;
  }
  for (const format of FORMATS) {
    const error: Uint8Array | ServiceError = await handle(service, name, format, data);
    assert.ok(error instanceof ServiceError && error.reason === 'NotFound', `${service.name}/${name}`);
  }
}

/** Checks the `data` as the request and the response of each call, and as the name of one. */
export async function fuzz(data: Uint8Array): Promise<void> {
  for (const call of CALLS) {
    await checkRequest(call, data);
    await checkResponse(call, data);
  }
  for (const service of SERVICES) {
    await checkName(service, data);
  }
}
