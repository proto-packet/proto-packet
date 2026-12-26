import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  type ClientRequest,
  createServer,
  type IncomingMessage,
  request as httpRequest,
  type RequestOptions,
  type Server,
  STATUS_CODES,
} from 'node:http';
import type { AddressInfo } from 'node:net';
import { test } from 'node:test';
import {
  authorizedFetchHandler,
  ClientError,
  type ClientErrorKind,
  decodeRequest,
  encodeResponse,
  fetchHandler,
  type Format,
  formatFromMediaType,
  formatFromName,
  formatMediaType,
  f64,
  httpTransport,
  LocalTransport,
  PacketError,
  reasonFromStatusCode,
  reasonPhrase,
  type Service,
  ServiceError,
  type ServiceErrorReason,
  statusCode,
  type Transport,
  transportFormat,
} from 'proto-packet';
import { nodeListener } from 'proto-packet/node';
import {
  C,
  type Contexts,
  ContextsClient,
  ContextsService,
  type Finder,
  FinderClient,
  FinderService,
} from '../renames/renames.ts';
import { Color } from '../src/enums/colors.ts';
import {
  type Greeter,
  GreeterClient,
  GreeterService,
  GreetRequest,
  GreetResponse,
  type Names,
  NamesClient,
  NamesService,
  type Silent,
  SilentService,
} from '../src/services.ts';
import { Point } from '../src/structs/nested.ts';
import {
  type Carts,
  CartsService,
  type Items,
  ItemsClient,
  ItemsService,
  ShopClient,
  SubNamesClient,
} from '../src/sub_services.ts';
import { bytes, checkOneEncoding, hex } from './support.ts';

/** The greeter of the tests. */
const greeter: Greeter = {
  async greet(_context: void, request: GreetRequest): Promise<GreetResponse> {
    if (request.name === undefined) {
      throw new ServiceError('BadRequest');
    }
    return { greeting: `Hello, ${request.name}!` };
  },
  async step(_context: void, request: Point): Promise<Point> {
    return { x: request.x + 1, y: request.y + 1 };
  },
  async color(_context: void, request: number): Promise<Color | null> {
    return request === 0 ? null : Color.fromTag(request);
  },
  async sum(_context: void, request: number[]): Promise<bigint> {
    return request.reduce((sum: bigint, value: number): bigint => sum + BigInt(value), 0n);
  },
};

/** The service with calls named like keywords and like the members of its class of the tests. */
class TestNames implements Names {
  async type(_context: void, request: number): Promise<number> {
    return request + 1;
  }

  async self(_context: void, request: number): Promise<number> {
    return request + 2;
  }

  async handle(_context: void, request: number): Promise<number> {
    return request + 3;
  }

  async new_(_context: void, request: number): Promise<number> {
    return request + 4;
  }
}

/** The items of the tests, whose prices are 100 times their numbers. */
const testItems: Items = {
  async price(_context: void, request: number): Promise<bigint> {
    return BigInt(request) * 100n;
  },
};

/** The carts of the tests, which have one more item than their numbers. */
const testCarts: Carts = {
  async count(_context: void, request: number): Promise<number> {
    return request + 1;
  },
};

/** The service without calls of the tests. */
const silent: Silent = {};

/** The renamed service with calls named like the members of every object of the tests. */
class TestFinder implements Finder {
  async find(_context: void, request: number): Promise<number> {
    return request + 1;
  }

  async toString_(_context: void, request: number): Promise<number> {
    return request + 2;
  }

  async constructor_(_context: void, request: number): Promise<number> {
    return request + 3;
  }
}

/** The service of the tests with a context, which is the number its calls add to a request. */
class AddingNames implements Names<number> {
  async type(context: number, request: number): Promise<number> {
    return request + context;
  }

  async self(context: number, request: number): Promise<number> {
    return request + context;
  }

  async handle(context: number, request: number): Promise<number> {
    return request + context;
  }

  async new_(context: number, request: number): Promise<number> {
    return request + context;
  }
}

/**
 * The authorizer of the tests, whose key is the number that is the context.
 *
 * - The `new` call needs a key of at least 100.
 */
async function numberKeys(service: string, call: string, request: Request): Promise<number> {
  assert.equal(service, 'services.Names');
  const key: string | null = request.headers.get('authorization');
  if (key === null || !/^[0-9]+$/.test(key)) {
    throw new ServiceError('Unauthorized');
  }
  if (call === 'new' && Number(key) < 100) {
    throw new ServiceError('Forbidden');
  }
  return Number(key);
}

/** The service of the tests whose context is named like a type of its call, which adds the context. */
class TestContexts implements Contexts<number> {
  async context(context: number, request: C): Promise<C> {
    return { value: request.value + context };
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
 * - A binary request or response is hex, and a JSON one is its text.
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

/** Checks that the `action` fails with a {@link ServiceError} of the `reason`, and the `message` when given. */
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

/** Posts the `body` to the `path` of the fetch `handler`, with the authorization `key` when given. */
async function postWithKey(
  handler: (request: Request) => Promise<Response>,
  path: string,
  key: string | undefined,
  body: Uint8Array,
): Promise<Response> {
  const headers: Headers = new Headers();
  if (key !== undefined) {
    headers.set('authorization', key);
  }
  return handler(new Request('http://localhost' + path, { method: 'POST', headers, body }));
}

/** Creates the transport of the tests that answers every call with the `response`, in the `format`. */
function fixedTransport(format: Format, response: Uint8Array): Transport {
  return { format, call: (): Promise<Uint8Array> => Promise.resolve(response) };
}

/** Checks that the `action` fails with a {@link ClientError} of the `kind`. */
async function rejectsKind(action: Promise<unknown>, kind: ClientErrorKind): Promise<void> {
  await assert.rejects(action, (error: unknown): boolean => {
    assert.ok(error instanceof ClientError, String(error));
    assert.equal(error.kind, kind, error.message);
    return true;
  });
}

/** Checks that the `action` fails with a {@link ClientError} of a service error of the `reason`, and its `message`. */
async function rejectsClientReason(
  action: Promise<unknown>,
  reason: ServiceErrorReason,
  message: string = '',
): Promise<void> {
  await assert.rejects(action, (error: unknown): boolean => {
    assert.ok(error instanceof ClientError, String(error));
    const serviceError: ServiceError | undefined = error.serviceError;
    assert.ok(serviceError !== undefined, error.message);
    assert.equal(serviceError.reason, reason, error.message);
    assert.equal(serviceError.message, message);
    return true;
  });
}

/**
 * Creates the fetch function of the tests, which serves the test services over HTTP in this process.
 *
 * - The names are authorized by {@link numberKeys}.
 * - The `teapot` call of the greeter answers `418`, which isn't the status of a reason.
 */
function serve(): (request: Request) => Promise<Response> {
  const names: (request: Request) => Promise<Response> = authorizedFetchHandler(
    new NamesService(new AddingNames()),
    numberKeys,
  );
  const greeters: (request: Request) => Promise<Response> = fetchHandler(new GreeterService(greeter));
  return async (request: Request): Promise<Response> => {
    const path: string = new URL(request.url).pathname;
    if (path === '/services.Greeter/teapot') {
      return new Response(null, { status: 418 });
    }
    return path.startsWith('/services.Names/') ? names(request) : greeters(request);
  };
}

/** Serves the fetch `handler` with a Node server on a free port while the `action` runs, which gets its URL. */
async function withNodeServer(
  handler: (request: Request) => Promise<Response>,
  action: (url: string) => Promise<void>,
): Promise<void> {
  const server: Server = createServer(nodeListener(handler));
  await new Promise<void>((resolve: () => void): void => {
    server.listen(0, '127.0.0.1', resolve);
  });
  try {
    await action(`http://127.0.0.1:${(server.address() as AddressInfo).port}`);
  } finally {
    server.closeAllConnections();
    await new Promise<void>((resolve: () => void): void => {
      server.close((): void => resolve());
    });
  }
}

/**
 * Posts nothing to the `path` of the server at the `url` with the `host` header, and gets the status of the response.
 */
function postWithHost(url: string, path: string, host: string): Promise<number> {
  return new Promise<number>((resolve: (status: number) => void, reject: (error: Error) => void): void => {
    const options: RequestOptions = { method: 'POST', headers: { host } };
    const outgoing: ClientRequest = httpRequest(url + path, options, (response: IncomingMessage): void => {
      response.resume();
      resolve(response.statusCode ?? 0);
    });
    outgoing.on('error', reject);
    outgoing.end();
  });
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
  const response: Uint8Array = await service.handle(undefined, 'greet', 'binary', GreetRequest.encode({ name: 'Ada' }));
  assert.deepEqual(GreetResponse.decode(response), { greeting: 'Hello, Ada!' });
  const stepped: Uint8Array = await service.handle(undefined, 'step', 'binary', Uint8Array.of(1, 0, 0, 0, 2, 0, 0, 0));
  assert.deepEqual(Point.decode(stepped), { x: 2, y: 3 });

  // a response is any type, like a request: an optional enum is its tag number, or zero
  assert.equal(hex(await service.handle(undefined, 'color', 'binary', Uint8Array.of(2, 0))), '0200');
  assert.equal(hex(await service.handle(undefined, 'color', 'binary', Uint8Array.of(0, 0))), '0000');

  // a list is its elements
  const sum: Uint8Array = await service.handle(
    undefined,
    'sum',
    'binary',
    Uint8Array.of(1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0),
  );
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
    assert.equal(reasonFromStatusCode(code), reason);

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
  assert.equal(reasonFromStatusCode(418), undefined);
});

test('a call fails with a service error', async (): Promise<void> => {
  const service: GreeterService = new GreeterService(greeter);

  // a call the service doesn't have
  await rejectsReason(service.handle(undefined, 'missing', 'binary', new Uint8Array()), 'NotFound');

  // a request that isn't valid for the call, with the reason it isn't as the message
  const step: Promise<Uint8Array> = service.handle(undefined, 'step', 'binary', Uint8Array.of(1, 2, 3));
  await rejectsReason(step, 'BadRequest', 'expected at least 8 bytes, got 3');
  const invalidUtf8: Uint8Array = Uint8Array.of(0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xff);
  await rejectsReason(service.handle(undefined, 'greet', 'binary', invalidUtf8), 'BadRequest');

  // an error of the call itself
  await rejectsReason(service.handle(undefined, 'greet', 'binary', GreetRequest.encode({})), 'BadRequest');

  // a service without calls
  const silentService: Service = new SilentService(silent);
  await rejectsReason(silentService.handle(undefined, 'anything', 'binary', new Uint8Array()), 'NotFound');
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
    const found: Uint8Array = await service.handle(undefined, call, 'json', UTF8.encode(request));
    assert.equal(callText('json', found), response, `call: ${call}, request: ${request}`);
  }

  // a request that isn't a value of the type
  await rejectsReason(service.handle(undefined, 'step', 'json', UTF8.encode('{"x":1}')), 'BadRequest');
  await rejectsReason(service.handle(undefined, 'sum', 'json', UTF8.encode('{')), 'BadRequest');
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
  await rejectsReason(service.handle(undefined, 'sum', 'yml' as Format, new Uint8Array()), 'UnsupportedMediaType');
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
    assert.equal(
      hex(await names.handle(undefined, call, 'binary', Uint8Array.of(1, 0, 0, 0))),
      response,
      `call: ${call}`,
    );
  }

  // a renamed service and its renamed call keep their names in the schema
  const finder: FinderService = new FinderService(new TestFinder());
  assert.equal(finder.name, 'renames.Lookup');
  assert.deepEqual(finder.calls, ['get', 'to_string', 'constructor']);
  const finderCalls: [string, string][] = [
    ['get', '02000000'],
    ['to_string', '03000000'],
    ['constructor', '04000000'],
  ];
  for (const [call, response] of finderCalls) {
    assert.equal(
      hex(await finder.handle(undefined, call, 'binary', Uint8Array.of(1, 0, 0, 0))),
      response,
      `call: ${call}`,
    );
  }
  await rejectsReason(finder.handle(undefined, 'find', 'binary', Uint8Array.of(1, 0, 0, 0)), 'NotFound');

  // a call named like the context, of a type named like the type of the context
  const contexts: ContextsService<number> = new ContextsService(new TestContexts());
  assert.deepEqual(C.decode(await contexts.handle(10, 'context', 'binary', C.encode({ value: 1 }))), { value: 11 });
});

test('every call of the test services that every language shares', async (): Promise<void> => {
  const vectors: CallVector[] = readCallVectors();
  assert.equal(vectors.length, 42);
  for (const vector of vectors) {
    const message: string = JSON.stringify(vector);
    const service: Service | undefined = SERVICES.get(vector.service);
    const format: Format | undefined = formatFromName(vector.format);
    assert.ok(service !== undefined && format !== undefined, message);
    let found: string | number;
    try {
      found = callText(format, await service.handle(undefined, vector.call, format, callBytes(format, vector.request)));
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

  // an error is its status, with its reason phrase and its message as the body
  response = await post(service, '/services.Greeter/step', Uint8Array.of(1));
  assert.equal(response.status, 400);
  assert.equal(await response.text(), 'Bad Request: expected at least 8 bytes, got 1');

  // a path that isn't a call, and a method other than `POST`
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

test('a call over HTTP is authorized, & gets its context from its authorizer', async (): Promise<void> => {
  const handler: (request: Request) => Promise<Response> = authorizedFetchHandler(
    new NamesService(new AddingNames()),
    numberKeys,
  );
  const one: Uint8Array = Uint8Array.of(1, 0, 0, 0);

  // the context of a call is from its authorizer, which gets the call
  const testCases: [string, string | undefined, number, string][] = [
    ['type', '10', 200, '0b000000'],
    ['new', '100', 200, '65000000'],
    ['type', undefined, 401, 'Unauthorized'],
    ['type', 'ten', 401, 'Unauthorized'],
    ['new', '10', 403, 'Forbidden'],
    ['missing', '10', 404, 'Not Found'],
  ];
  for (const [call, key, status, body] of testCases) {
    const response: Response = await postWithKey(handler, '/services.Names/' + call, key, one);
    const found: string = status === 200 ? hex(new Uint8Array(await response.arrayBuffer())) : await response.text();
    assert.deepEqual([response.status, found], [status, body], `call: ${call}, key: ${key}`);
  }

  // a call is authorized before its format is checked and its request is read
  for (const path of ['/services.Names/type', '/services.Names/type?fmt=yml']) {
    assert.equal((await postWithKey(handler, path, undefined, Uint8Array.of(1))).status, 401, path);
  }
  assert.equal((await postWithKey(handler, '/services.Names/type', '10', Uint8Array.of(1))).status, 400);
});

test('a client makes its calls through a transport', async (): Promise<void> => {
  const client: GreeterClient = new GreeterClient(new LocalTransport(new GreeterService(greeter), undefined));
  assert.deepEqual(await client.greet({ name: 'Ada' }), { greeting: 'Hello, Ada!' });
  assert.deepEqual(await client.step({ x: 1, y: 2 }), { x: 2, y: 3 });
  assert.equal(await client.color(2), 'Green');
  assert.equal(await client.color(0), null);
  assert.equal(await client.sum([1, 2, 3]), 6n);

  // an error of the call
  await rejectsClientReason(client.greet({}), 'BadRequest');

  // the calls of a client are named like the methods of the interface
  const names: NamesClient = new NamesClient(new LocalTransport(new NamesService(new TestNames()), undefined));
  assert.deepEqual(
    [await names.type(1), await names.self(1), await names.handle(1), await names.new_(1)],
    [2, 3, 4, 5],
  );
  const finder: FinderClient = new FinderClient(new LocalTransport(new FinderService(new TestFinder()), undefined));
  assert.deepEqual([await finder.find(1), await finder.toString_(1), await finder.constructor_(1)], [2, 3, 4]);
  const contexts: ContextsClient = new ContextsClient(new LocalTransport(new ContextsService(new TestContexts()), 10));
  assert.deepEqual(await contexts.context({ value: 1 }), { value: 11 });

  // a service without calls has no client
  assert.equal('SilentClient' in (await import('../src/services.ts')), false);
});

test('a client has the clients of its sub-services', async (): Promise<void> => {
  const items: LocalTransport = new LocalTransport(new ItemsService(testItems), undefined);
  const shop: ShopClient = new ShopClient(items);
  const names: SubNamesClient = new SubNamesClient(items);
  const clients: ItemsClient[] = [
    shop.items,
    shop.carts.items,
    names.transport,
    names.new_,
    names.type,
    names.self,
    names.property,
    names.goods,
  ];
  for (const client of clients) {
    assert.ok(client instanceof ItemsClient);
    assert.equal(await client.price(3), 300n);
  }
  await rejectsClientReason(shop.carts.count(5), 'NotFound');

  // a service with calls and a sub-service
  const carts: ShopClient = new ShopClient(new LocalTransport(new CartsService(testCarts), undefined));
  assert.equal(await carts.carts.count(5), 6);

  // a sub-service of another schema file
  const greeters: ShopClient = new ShopClient(new LocalTransport(new GreeterService(greeter), undefined));
  assert.equal(await greeters.greeter.sum([1, 2, 3]), 6n);

  // a sub-service without calls has no client
  assert.equal('silent' in shop, false);
});

test('a client makes its calls in the format of its transport', async (): Promise<void> => {
  const transport: LocalTransport = new LocalTransport(new GreeterService(greeter), undefined, 'json');
  assert.equal(transport.format, 'json');
  const client: GreeterClient = new GreeterClient(transport);

  // a call is in the format of the transport
  assert.deepEqual(await client.greet({ name: 'Ada' }), { greeting: 'Hello, Ada!' });
  assert.deepEqual(await client.step({ x: 1, y: 2 }), { x: 2, y: 3 });
  assert.equal(await client.color(2), 'Green');
  assert.equal(await client.sum([1, 2, 3]), 6n);
  await rejectsClientReason(client.greet({}), 'BadRequest');

  // a transport without a format is binary
  const binary: Transport = { call: (): Promise<Uint8Array> => Promise.resolve(Point.encode({ x: 2, y: 3 })) };
  assert.equal(transportFormat(binary), 'binary');
  assert.deepEqual(await new GreeterClient(binary).step({ x: 1, y: 2 }), { x: 2, y: 3 });

  // a response that isn't JSON of the type
  const fixed: GreeterClient = new GreeterClient(fixedTransport('json', UTF8.encode('{"x":1}')));
  await rejectsKind(fixed.step({ x: 1, y: 2 }), 'InvalidResponse');
});

test('a client fails with a client error', async (): Promise<void> => {
  // a local transport gives every call the same context
  const transport: LocalTransport<number> = new LocalTransport(new NamesService(new AddingNames()), 10);
  assert.equal(await new NamesClient(transport).type(1), 11);

  // a local transport only has its own service
  await rejectsClientReason(transport.call('services.Greeter', 'type', Uint8Array.of(1, 0, 0, 0)), 'NotFound');
  await rejectsClientReason(transport.call('services.Names', 'missing', new Uint8Array()), 'NotFound');

  // a request that can't be encoded, and a response that isn't a value of the type
  const client: GreeterClient = new GreeterClient(fixedTransport('binary', Uint8Array.of(1, 2, 3)));
  await rejectsKind(client.color(0x10000), 'InvalidRequest');
  await rejectsKind(client.step({ x: 1, y: 2 }), 'InvalidResponse');

  // a kind that isn't a kind, which only JavaScript can give
  assert.throws((): unknown => new ClientError('Teapot' as ClientErrorKind, new Error()), PacketError);
});

test('a client calls a service over HTTP', async (): Promise<void> => {
  const fetch: (request: Request) => Promise<Response> = serve();

  // a call goes to the fetch handler, and its headers go with it
  const transport: Transport = httpTransport('http://localhost/', { fetch });
  const client: GreeterClient = new GreeterClient(transport);
  assert.deepEqual(await client.step({ x: 1, y: 2 }), { x: 2, y: 3 });
  assert.equal(await client.sum([1, 2, 3]), 6n);
  const names: NamesClient = new NamesClient(
    httpTransport('http://localhost', { headers: { authorization: '10' }, fetch }),
  );
  assert.equal(await names.type(1), 11);

  // an error is the reason of its status, with its message from the body
  await rejectsClientReason(names.new_(1), 'Forbidden');
  await rejectsClientReason(new NamesClient(transport).type(1), 'Unauthorized');
  const step: Promise<Uint8Array> = transport.call('services.Greeter', 'step', Uint8Array.of(1));
  await rejectsClientReason(step, 'BadRequest', 'expected at least 8 bytes, got 1');
  await rejectsClientReason(transport.call('services.Greeter', 'missing', new Uint8Array()), 'NotFound');

  // a call in JSON, and its error
  const json: Transport = httpTransport('http://localhost', { fetch, format: 'json' });
  assert.equal(json.format, 'json');
  const jsonClient: GreeterClient = new GreeterClient(json);
  assert.deepEqual(await jsonClient.step({ x: 1, y: 2 }), { x: 2, y: 3 });
  assert.equal(await jsonClient.sum([1, 2, 3]), 6n);
  await rejectsClientReason(jsonClient.greet({}), 'BadRequest');
  const jsonStep: Promise<Uint8Array> = json.call('services.Greeter', 'step', UTF8.encode('[1]'));
  await rejectsClientReason(jsonStep, 'BadRequest', 'expected an array of 2 fields, got 1');

  // a status that isn't a reason, and a call that doesn't reach the service
  await rejectsKind(transport.call('services.Greeter', 'teapot', new Uint8Array()), 'Transport');
  const unreachable: Transport = httpTransport('http://localhost', {
    fetch: (): Promise<Response> => Promise.reject(new TypeError('fetch failed')),
  });
  await rejectsKind(unreachable.call('services.Greeter', 'step', Point.encode({ x: 1, y: 2 })), 'Transport');
});

test('a Node server serves a fetch handler', async (): Promise<void> => {
  await withNodeServer(serve(), async (url: string): Promise<void> => {
    // a call in binary, with the headers of its transport
    const transport: Transport = httpTransport(url);
    const client: GreeterClient = new GreeterClient(transport);
    assert.deepEqual(await client.greet({ name: 'Ada' }), { greeting: 'Hello, Ada!' });
    assert.deepEqual(await client.step({ x: 1, y: 2 }), { x: 2, y: 3 });
    assert.equal(await client.color(0), null);
    const names: NamesClient = new NamesClient(httpTransport(url, { headers: { authorization: '10' } }));
    assert.equal(await names.type(1), 11);

    // a request of many chunks
    const many: number[] = Array.from({ length: 100_000 }, (_: unknown, i: number): number => i);
    assert.equal(await client.sum(many), 4_999_950_000n);

    // a call in JSON
    const jsonClient: GreeterClient = new GreeterClient(httpTransport(url, { format: 'json' }));
    assert.deepEqual(await jsonClient.step({ x: 1, y: 2 }), { x: 2, y: 3 });
    assert.equal(await jsonClient.sum([1, 2, 3]), 6n);
    await rejectsClientReason(jsonClient.greet({}), 'BadRequest');

    // an error is the reason of its status, and a request that isn't read doesn't stop the next calls
    await rejectsClientReason(names.new_(1), 'Forbidden');
    await rejectsClientReason(new NamesClient(transport).type(1), 'Unauthorized');
    const step: Promise<Uint8Array> = transport.call('services.Greeter', 'step', Uint8Array.of(1));
    await rejectsClientReason(step, 'BadRequest', 'expected at least 8 bytes, got 1');
    await rejectsClientReason(transport.call('services.Greeter', 'missing', new Uint8Array()), 'NotFound');
    await rejectsKind(transport.call('services.Greeter', 'teapot', new Uint8Array()), 'Transport');
    assert.equal(await names.type(2), 12);

    // the headers of a response, and a method other than `POST`
    const response: Response = await fetch(url + '/services.Greeter/step');
    assert.equal(response.status, 405);
    assert.equal(response.headers.get('allow'), 'POST');

    // a host that isn't valid in a URL
    assert.equal(await postWithHost(url, '/services.Greeter/step', 'a b'), 400);
  });

  // an error of the handler is a 500 without its message
  const failing = (): Promise<Response> => Promise.reject(new Error('secret'));
  await withNodeServer(failing, async (url: string): Promise<void> => {
    const response: Response = await fetch(url + '/services.Greeter/step', { method: 'POST' });
    assert.equal(response.status, 500);
    assert.equal(await response.text(), 'Internal Server Error');
  });
});

test('HTTP hardening enforces limits, host validation, timeouts, redirects, and error scrubbing', async (): Promise<void> => {
  // encodeResponse strips internal codec error messages from 500 responses
  assert.throws(
    (): Uint8Array => encodeResponse(f64, 'binary', 'bad' as unknown as number),
    (error: unknown): boolean =>
      error instanceof ServiceError && error.reason === 'InternalServerError' && error.message === '',
  );

  // fetchHandler enforces maxRequestBytes (both Content-Length pre-check and streaming)
  const limited = fetchHandler(new GreeterService(greeter), { maxRequestBytes: 8 });
  const okRes: Response = await limited(
    new Request('http://localhost/services.Greeter/step', {
      method: 'POST',
      headers: { 'content-type': 'application/octet-stream' },
      body: Point.encode({ x: 1, y: 2 }),
    }),
  );
  assert.equal(okRes.status, 200);
  const tooLargeRes: Response = await limited(
    new Request('http://localhost/services.Greeter/greet', {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'content-length': '64' },
      body: JSON.stringify({ name: 'a'.repeat(50) }),
    }),
  );
  assert.equal(tooLargeRes.status, 413);
  assert.equal(await tooLargeRes.text(), 'Payload Too Large');

  // Node adapter rejects Host header path and query injection
  await withNodeServer(limited, async (url: string): Promise<void> => {
    assert.equal(await postWithHost(url, '/other', 'evil.com/services.Greeter/greet?fmt=json#'), 400);
    assert.equal(await postWithHost(url, '/other', 'user@evil.com'), 400);
  });

  // HTTP client validates path segments, preserves base query, enforces response limit, and rejects redirects
  const transport: Transport = httpTransport('http://localhost/api?token=1', {
    fetch: async (request: Request): Promise<Response> => {
      assert.equal(request.redirect, 'error');
      const url: URL = new URL(request.url);
      if (url.pathname === '/api/services.Greeter/query') {
        assert.equal(url.search, '?token=1');
        return new Response(Uint8Array.of(42));
      }
      if (url.pathname === '/api/services.Greeter/big') {
        return new Response(new Uint8Array(64));
      }
      if (url.pathname === '/api/services.Greeter/proxy') {
        return new Response('upstream gateway failed', { status: 502 });
      }
      return new Response('Not Found', { status: 404 });
    },
    maxResponseBytes: 32,
  });
  assert.deepEqual(await transport.call('services.Greeter', 'query', new Uint8Array()), Uint8Array.of(42));
  await rejectsKind(transport.call('services.Greeter', '../evil', new Uint8Array()), 'Transport');
  await rejectsKind(transport.call('a/b', 'step', new Uint8Array()), 'Transport');
  await rejectsKind(transport.call('services.Greeter', 'big', new Uint8Array()), 'Transport');
  await rejectsClientReason(
    transport.call('services.Greeter', 'proxy', new Uint8Array()),
    'BadGateway',
    'upstream gateway failed',
  );

  // invalid header throws ClientError('Transport'), and mutating options.headers after creation has no effect
  const mutableHeaders: Record<string, string> = { authorization: '10' };
  const snapshotted: Transport = httpTransport('http://localhost', {
    headers: mutableHeaders,
    fetch: async (request: Request): Promise<Response> => {
      assert.equal(request.headers.get('authorization'), '10');
      return new Response(new Uint8Array());
    },
  });
  mutableHeaders['authorization'] = '999';
  await snapshotted.call('services.Greeter', 'step', new Uint8Array());
  const badHeader: Transport = httpTransport('http://localhost', {
    headers: { 'bad\r\nheader': 'x' },
    fetch: async (): Promise<Response> => new Response(new Uint8Array()),
  });
  await rejectsKind(badHeader.call('services.Greeter', 'step', new Uint8Array()), 'Transport');
});
