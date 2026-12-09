import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { STATUS_CODES } from 'node:http';
import { test } from 'node:test';
import {
  decodeRequest,
  encodeResponse,
  fetchHandler,
  type Format,
  formatFromMediaType,
  formatFromName,
  formatMediaType,
  f64,
  PacketError,
  reasonPhrase,
  type Service,
  ServiceError,
  type ServiceErrorReason,
  statusCode,
} from 'proto-packet';
import { type Finder, FinderService } from '../renames/renames.ts';
import { Color } from '../src/enums/colors.ts';
import {
  type Greeter,
  GreeterService,
  GreetRequest,
  GreetResponse,
  type Names,
  NamesService,
  type Silent,
  SilentService,
} from '../src/services.ts';
import { Point } from '../src/structs/nested.ts';
import { bytes, checkOneEncoding, hex } from './support.ts';

/** The greeter of the tests. */
const greeter: Greeter = {
  async greet(request: GreetRequest): Promise<GreetResponse> {
    if (request.name === undefined) {
      throw new ServiceError('BadRequest');
    }
    return { greeting: `Hello, ${request.name}!` };
  },
  async step(request: Point): Promise<Point> {
    return { x: request.x + 1, y: request.y + 1 };
  },
  async color(request: number): Promise<Color | null> {
    return request === 0 ? null : Color.fromTag(request);
  },
  async sum(request: number[]): Promise<bigint> {
    return request.reduce((sum: bigint, value: number): bigint => sum + BigInt(value), 0n);
  },
};

/** The service with calls named like keywords & like the members of its class of the tests. */
class TestNames implements Names {
  async type(request: number): Promise<number> {
    return request + 1;
  }

  async self(request: number): Promise<number> {
    return request + 2;
  }

  async handle(request: number): Promise<number> {
    return request + 3;
  }

  async new_(request: number): Promise<number> {
    return request + 4;
  }
}

/** The service without calls of the tests. */
const silent: Silent = {};

/** The renamed service with calls named like the members of every object of the tests. */
class TestFinder implements Finder {
  async find(request: number): Promise<number> {
    return request + 1;
  }

  async toString_(request: number): Promise<number> {
    return request + 2;
  }

  async constructor_(request: number): Promise<number> {
    return request + 3;
  }
}

/** The test services, by name. */
const SERVICES: ReadonlyMap<string, Service> = new Map<string, Service>([
  ['services.Greeter', new GreeterService(greeter)],
  ['services.Names', new NamesService(new TestNames())],
  ['services.Silent', new SilentService(silent)],
]);

/** The reasons of the service errors. */
const REASONS: readonly ServiceErrorReason[] = [
  'BadRequest',
  'Unauthorized',
  'Forbidden',
  'NotFound',
  'MethodNotAllowed',
  'RequestTimeout',
  'Conflict',
  'UnsupportedMediaType',
  'TooManyRequests',
  'InternalServerError',
  'NotImplemented',
  'BadGateway',
  'ServiceUnavailable',
  'GatewayTimeout',
];

/** The encoder of the text of a JSON call. */
const UTF8: TextEncoder = new TextEncoder();

/**
 * A call of a test service that every language checks.
 *
 * - A binary request or response is hex, & a JSON one is its text.
 */
interface CallVector {
  /** The name of the service. (ex: `services.Greeter`) */
  readonly service: string;

  /** The name of the call. */
  readonly call: string;

  /** The name of the format. */
  readonly format: string;

  /** The request. */
  readonly request: string;

  /** The response, or `undefined` when the call fails. */
  readonly response?: string;

  /** The HTTP status of the error of a call that fails. */
  readonly status?: number;
}

/** Reads the calls of the test services that every language shares. */
function readCallVectors(): CallVector[] {
  const path: URL = new URL('../../vectors/services.jsonl', import.meta.url);
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line: string): boolean => line.length > 0)
    .map((line: string): CallVector => JSON.parse(line) as CallVector);
}

/** Gets the bytes of the `text` of a call in the `format`, which is hex when binary. */
function callBytes(format: Format, text: string): Uint8Array {
  return format === 'binary' ? bytes(text) : UTF8.encode(text);
}

/** Gets the text of the `bytes` of a call in the `format`, which is hex when binary. */
function callText(format: Format, bytes: Uint8Array): string {
  return format === 'binary' ? hex(bytes) : new TextDecoder().decode(bytes);
}

/** Checks that the `action` fails with a {@link ServiceError} of the `reason`, & the `message` when given. */
async function rejectsReason(action: Promise<unknown>, reason: ServiceErrorReason, message?: string): Promise<void> {
  await assert.rejects(action, (error: unknown): boolean => {
    assert.ok(error instanceof ServiceError, String(error));
    assert.equal(error.reason, reason, error.message);
    if (message !== undefined) {
      assert.equal(error.message, message);
    }
    return true;
  });
}

/** Posts the `body` to the `path` of the `service` over HTTP, with the `contentType` when given. */
async function post(service: Service, path: string, body: Uint8Array, contentType?: string): Promise<Response> {
  const headers: Headers = new Headers();
  if (contentType !== undefined) {
    headers.set('content-type', contentType);
  }
  return fetchHandler(service)(new Request('http://localhost' + path, { method: 'POST', headers, body }));
}

test('a service has its schema name & the schema names of its calls', (): void => {
  const service: GreeterService = new GreeterService(greeter);
  assert.equal(service.name, 'services.Greeter');
  assert.deepEqual(service.calls, ['greet', 'step', 'color', 'sum']);
  assert.equal(service.service, greeter);
  assert.deepEqual(new NamesService(new TestNames()).calls, ['type', 'self', 'handle', 'new']);
  assert.deepEqual(new SilentService(silent).calls, []);
});

test('a call decodes its request & encodes its response', async (): Promise<void> => {
  const service: GreeterService = new GreeterService(greeter);
  const response: Uint8Array = await service.handle('greet', 'binary', GreetRequest.encode({ name: 'Ada' }));
  assert.deepEqual(GreetResponse.decode(response), { greeting: 'Hello, Ada!' });
  const stepped: Uint8Array = await service.handle('step', 'binary', Uint8Array.of(1, 0, 0, 0, 2, 0, 0, 0));
  assert.deepEqual(Point.decode(stepped), { x: 2, y: 3 });

  // a response is any type, like a request: an optional enum is its tag number, or zero
  assert.equal(hex(await service.handle('color', 'binary', Uint8Array.of(2, 0))), '0200');
  assert.equal(hex(await service.handle('color', 'binary', Uint8Array.of(0, 0))), '0000');

  // a list is its elements
  const sum: Uint8Array = await service.handle('sum', 'binary', Uint8Array.of(1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0));
  assert.equal(hex(sum), '0600000000000000');
});

test('the request & the response of a call have one encoding', (): void => {
  const requests: GreetRequest[] = [{}, { name: 'Ada' }];
  for (const value of requests) {
    assert.deepEqual(GreetRequest.decode(GreetRequest.encode(value)), value);
    checkOneEncoding(GreetRequest, GreetRequest.encode(value));
  }
  const responses: GreetResponse[] = [{}, { greeting: 'Hello, Ada!' }];
  for (const value of responses) {
    assert.deepEqual(GreetResponse.decode(GreetResponse.encode(value)), value);
    checkOneEncoding(GreetResponse, GreetResponse.encode(value));
  }
});

test('each error reason is an HTTP status, which it is shown as & answered with', async (): Promise<void> => {
  for (const reason of REASONS) {
    const code: number = statusCode(reason);
    const phrase: string = reasonPhrase(reason);
    assert.equal(phrase, STATUS_CODES[code], reason);

    // a message says more than the reason
    assert.equal(String(new ServiceError(reason)), `${code} ${phrase}`);
    const error: ServiceError = new ServiceError(reason, 'why');
    assert.equal(String(error), `${code} ${phrase}: why`);
    const failing: Service = { name: 'test.Failing', calls: ['fail'], handle: () => Promise.reject(error) };
    const response: Response = await post(failing, '/test.Failing/fail', new Uint8Array());
    assert.equal(response.status, code, reason);
    assert.equal(await response.text(), `${phrase}: why`, reason);
  }
  assert.throws((): unknown => new ServiceError('Teapot' as ServiceErrorReason), PacketError);
});

test('a call fails with a service error', async (): Promise<void> => {
  const service: GreeterService = new GreeterService(greeter);

  // a call the service doesn't have
  await rejectsReason(service.handle('missing', 'binary', new Uint8Array()), 'NotFound');

  // a request that isn't valid for the call, with the reason it isn't as the message
  const step: Promise<Uint8Array> = service.handle('step', 'binary', Uint8Array.of(1, 2, 3));
  await rejectsReason(step, 'BadRequest', 'expected at least 8 bytes, got 3');
  const invalidUtf8: Uint8Array = Uint8Array.of(0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xff);
  await rejectsReason(service.handle('greet', 'binary', invalidUtf8), 'BadRequest');

  // an error of the call itself
  await rejectsReason(service.handle('greet', 'binary', GreetRequest.encode({})), 'BadRequest');

  await rejectsReason(new SilentService(silent).handle('anything', 'binary', new Uint8Array()), 'NotFound');
});

test('a call can be JSON', async (): Promise<void> => {
  const service: GreeterService = new GreeterService(greeter);
  const testCases: [string, string, string][] = [
    ['greet', '{"name":"Ada"}', '{"greeting":"Hello, Ada!"}'],
    ['step', '{"x":1,"y":2}', '{"x":2,"y":3}'],
    ['color', '2', '"Green"'],
    ['color', '0', 'null'],
    // a `u64` is text
    ['sum', '[1,2,3]', '"6"'],
  ];
  for (const [call, request, response] of testCases) {
    const found: Uint8Array = await service.handle(call, 'json', UTF8.encode(request));
    assert.equal(callText('json', found), response, `call: ${call}, request: ${request}`);
  }

  // a request that isn't a value of the type
  await rejectsReason(service.handle('step', 'json', UTF8.encode('{"x":1}')), 'BadRequest');
  await rejectsReason(service.handle('sum', 'json', UTF8.encode('{')), 'BadRequest');
});

test('a float is read as the nearest one, so it reads back from its JSON', (): void => {
  const json: Uint8Array = encodeResponse(f64, 'json', 6.55e78);
  assert.equal(decodeRequest(f64, 'json', json), 6.55e78);
});

test('a format has a name & a media type', async (): Promise<void> => {
  const formats: Format[] = ['binary', 'json'];
  for (const format of formats) {
    assert.equal(formatFromName(format), format);
    assert.equal(formatFromMediaType(formatMediaType(format)), format);
  }
  assert.equal(formatFromName('yml'), undefined);
  assert.equal(formatMediaType('binary'), 'application/octet-stream');
  assert.equal(formatMediaType('json'), 'application/json');
  assert.equal(formatFromMediaType('Application/JSON; charset=utf-8'), 'json');
  assert.equal(formatFromMediaType('text/plain'), undefined);

  // a value that isn't a format, which only JavaScript can give
  const service: GreeterService = new GreeterService(greeter);
  await rejectsReason(service.handle('sum', 'yml' as Format, new Uint8Array()), 'UnsupportedMediaType');
});

test('a call named like a keyword or a member is a method with its name in the schema', async (): Promise<void> => {
  const names: NamesService = new NamesService(new TestNames());
  const nameCalls: [string, string][] = [
    ['type', '02000000'],
    ['self', '03000000'],
    ['handle', '04000000'],
    ['new', '05000000'],
  ];
  for (const [call, response] of nameCalls) {
    assert.equal(hex(await names.handle(call, 'binary', Uint8Array.of(1, 0, 0, 0))), response, `call: ${call}`);
  }

  // a renamed service & its renamed call keep their names in the schema
  const finder: FinderService = new FinderService(new TestFinder());
  assert.equal(finder.name, 'renames.Lookup');
  assert.deepEqual(finder.calls, ['get', 'to_string', 'constructor']);
  const finderCalls: [string, string][] = [
    ['get', '02000000'],
    ['to_string', '03000000'],
    ['constructor', '04000000'],
  ];
  for (const [call, response] of finderCalls) {
    assert.equal(hex(await finder.handle(call, 'binary', Uint8Array.of(1, 0, 0, 0))), response, `call: ${call}`);
  }
  await rejectsReason(finder.handle('find', 'binary', Uint8Array.of(1, 0, 0, 0)), 'NotFound');
});

test('every call of the test services that every language shares', async (): Promise<void> => {
  const vectors: CallVector[] = readCallVectors();
  assert.equal(vectors.length, 34);
  for (const vector of vectors) {
    const message: string = JSON.stringify(vector);
    const service: Service | undefined = SERVICES.get(vector.service);
    const format: Format | undefined = formatFromName(vector.format);
    assert.ok(service !== undefined && format !== undefined, message);
    let found: string | number;
    try {
      found = callText(format, await service.handle(vector.call, format, callBytes(format, vector.request)));
    } catch (error: unknown) {
      assert.ok(error instanceof ServiceError, String(error));
      found = statusCode(error.reason);
    }
    assert.equal(found, vector.response ?? vector.status, message);
  }
});

test('a call is a POST to the path of the call', async (): Promise<void> => {
  const service: GreeterService = new GreeterService(greeter);

  let response: Response = await post(service, '/services.Greeter/step', Point.encode({ x: 5, y: 6 }));
  assert.equal(response.status, 200);
  assert.deepEqual(Point.decode(new Uint8Array(await response.arrayBuffer())), { x: 6, y: 7 });

  // an error is its status, with its reason phrase & its message as the body
  response = await post(service, '/services.Greeter/step', Uint8Array.of(1));
  assert.equal(response.status, 400);
  assert.equal(await response.text(), 'Bad Request: expected at least 8 bytes, got 1');

  // a path that isn't a call, & a method other than `POST`
  for (const path of ['/services.Greeter/missing', '/services.Greeter/farewell', '/services.Names/type', '/']) {
    assert.equal((await post(service, path, new Uint8Array())).status, 404, path);
  }
  response = await fetchHandler(service)(new Request('http://localhost/services.Greeter/step'));
  assert.equal(response.status, 405);
  assert.equal(response.headers.get('allow'), 'POST');

  // an error that isn't a service error is a 500 without its message
  const failing: Greeter = { ...greeter, step: (): Promise<Point> => Promise.reject(new Error('secret')) };
  response = await post(new GreeterService(failing), '/services.Greeter/step', Point.encode({ x: 5, y: 6 }));
  assert.equal(response.status, 500);
  assert.equal(await response.text(), 'Internal Server Error');
});

test('the format of a call over HTTP', async (): Promise<void> => {
  const service: GreeterService = new GreeterService(greeter);
  const point: Uint8Array = Point.encode({ x: 5, y: 6 });
  const json: Uint8Array = UTF8.encode('{"x":5,"y":6}');

  // the `fmt` query parameter is the format, which is binary without it
  const testCases: [string, Uint8Array, Format, string][] = [
    ['', point, 'binary', '0600000007000000'],
    ['?fmt=binary', point, 'binary', '0600000007000000'],
    ['?fmt=json', json, 'json', '{"x":6,"y":7}'],
    ['?a=b&fmt=json', json, 'json', '{"x":6,"y":7}'],
  ];
  for (const [query, request, format, expected] of testCases) {
    const response: Response = await post(service, '/services.Greeter/step' + query, request);
    assert.equal(response.status, 200, `query: ${query}`);
    assert.equal(response.headers.get('content-type'), formatMediaType(format), `query: ${query}`);
    assert.equal(callText(format, new Uint8Array(await response.arrayBuffer())), expected, `query: ${query}`);
  }

  // a format that isn't supported
  for (const query of ['?fmt=yml', '?fmt=']) {
    const response: Response = await post(service, '/services.Greeter/step' + query, json);
    assert.equal(response.status, 415, `query: ${query}`);
    assert.equal(await response.text(), 'Unsupported Media Type', `query: ${query}`);
  }

  // the content type is the format without the `fmt` parameter, which is used first
  // its parameters are ignored, even with a character that isn't ASCII
  const contentTypes: [string, string, Uint8Array, number][] = [
    ['', 'application/json', json, 200],
    ['', 'application/octet-stream', point, 200],
    ['?fmt=binary', 'application/json', point, 200],
    ['', 'text/plain', json, 415],
    ['', 'Application/JSON ; charset=utf-8', json, 200],
    ['', 'application/json; title=\xff', json, 200],
    ['', 'application/json\xff', json, 415],
  ];
  for (const [query, contentType, request, status] of contentTypes) {
    const response: Response = await post(service, '/services.Greeter/step' + query, request, contentType);
    assert.equal(response.status, status, `query: ${query}, content type: ${contentType}`);
  }

  // a JSON request that isn't valid
  assert.equal((await post(service, '/services.Greeter/step?fmt=json', point)).status, 400);
});
