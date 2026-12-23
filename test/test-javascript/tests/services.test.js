import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createServer, request as httpRequest, STATUS_CODES } from 'node:http';
import { test } from 'node:test';
import {
  authorizedFetchHandler,
  ClientError,
  decodeRequest,
  encodeResponse,
  fetchHandler,
  formatFromMediaType,
  formatFromName,
  formatMediaType,
  f64,
  httpTransport,
  LocalTransport,
  PacketError,
  reasonFromStatusCode,
  reasonPhrase,
  ServiceError,
  statusCode,
  transportFormat,
} from 'proto-packet';
import { nodeListener } from 'proto-packet/node';
import { C, ContextsClient, ContextsService, FinderClient, FinderService } from '../renames/renames.js';
import { Color } from '../src/enums/colors.js';
import {
  GreeterClient,
  GreeterService,
  GreetRequest,
  GreetResponse,
  NamesClient,
  NamesService,
  SilentService,
} from '../src/services.js';
import { Point } from '../src/structs/nested.js';
import { CartsService, ItemsClient, ItemsService, ShopClient, SubNamesClient } from '../src/sub_services.js';
import { bytes, checkOneEncoding, hex } from './support.js';

/** @typedef {import('proto-packet').ClientErrorKind} ClientErrorKind */
/** @typedef {import('proto-packet').Format} Format */
/** @typedef {import('proto-packet').Service} Service */
/** @typedef {import('proto-packet').ServiceErrorReason} ServiceErrorReason */
/** @typedef {import('proto-packet').Transport} Transport */
/**
 * @template [T=void]
 * @typedef {import('../src/services.js').Names<T>} Names
 */
/** @typedef {import('../renames/renames.js').Finder} Finder */
/** @typedef {import('../renames/renames.js').Contexts<number>} NumberContexts */

/**
 * The greeter of the tests.
 *
 * @type {import('../src/services.js').Greeter}
 */
const greeter = {
  async greet(_context, request) {
    if (request.name === undefined) {
      throw new ServiceError('BadRequest');
    }
    return { greeting: `Hello, ${request.name}!` };
  },
  async step(_context, request) {
    return { x: request.x + 1, y: request.y + 1 };
  },
  async color(_context, request) {
    return request === 0 ? null : Color.fromTag(request);
  },
  async sum(_context, request) {
    return request.reduce((sum, value) => sum + BigInt(value), 0n);
  },
};

/**
 * The service with calls named like keywords and like the members of its class of the tests.
 *
 * @implements {Names}
 */
class TestNames {
  /**
   * @param {void} _context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async type(_context, request) {
    return request + 1;
  }

  /**
   * @param {void} _context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async self(_context, request) {
    return request + 2;
  }

  /**
   * @param {void} _context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async handle(_context, request) {
    return request + 3;
  }

  /**
   * @param {void} _context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async new_(_context, request) {
    return request + 4;
  }
}

/**
 * The service without calls of the tests.
 *
 * @type {import('../src/services.js').Silent}
 */
const silent = {};

/**
 * The renamed service with calls named like the members of every object of the tests.
 *
 * @implements {Finder}
 */
class TestFinder {
  /**
   * @param {void} _context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async find(_context, request) {
    return request + 1;
  }

  /**
   * @param {void} _context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async toString_(_context, request) {
    return request + 2;
  }

  /**
   * @param {void} _context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async constructor_(_context, request) {
    return request + 3;
  }
}

/**
 * The service of the tests with a context, which is the number its calls add to a request.
 *
 * @implements {Names<number>}
 */
class AddingNames {
  /**
   * @param {number} context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async type(context, request) {
    return request + context;
  }

  /**
   * @param {number} context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async self(context, request) {
    return request + context;
  }

  /**
   * @param {number} context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async handle(context, request) {
    return request + context;
  }

  /**
   * @param {number} context
   * @param {number} request
   * @returns {Promise<number>}
   */
  async new_(context, request) {
    return request + context;
  }
}

/**
 * The authorizer of the tests, whose key is the number that is the context.
 *
 * - The `new` call needs a key of at least 100.
 *
 * @type {import('proto-packet').Authorize<number>}
 */
const numberKeys = async (service, call, request) => {
  assert.equal(service, 'services.Names');
  const key = request.headers.get('authorization');
  if (key === null || !/^[0-9]+$/.test(key)) {
    throw new ServiceError('Unauthorized');
  }
  if (call === 'new' && Number(key) < 100) {
    throw new ServiceError('Forbidden');
  }
  return Number(key);
};

/**
 * The service of the tests whose context is named like a type of its call, which adds the context.
 *
 * @implements {NumberContexts}
 */
class TestContexts {
  /**
   * @param {number} context
   * @param {C} request
   * @returns {Promise<C>}
   */
  async context(context, request) {
    return { value: request.value + context };
  }
}

/**
 * The test services, by name.
 *
 * @type {ReadonlyMap<string, Service>}
 */
const SERVICES = new Map([
  ['services.Greeter', new GreeterService(greeter)],
  ['services.Names', new NamesService(new TestNames())],
  ['services.Silent', new SilentService(silent)],
]);

/**
 * The reasons of the service errors.
 *
 * @type {readonly ServiceErrorReason[]}
 */
const REASONS = [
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
const UTF8 = new TextEncoder();

/**
 * A call of a test service that every language checks.
 *
 * - A binary request or response is hex, and a JSON one is its text.
 * - A call that fails has the HTTP `status` of its error, and no `response`.
 *
 * @typedef {{ service: string, call: string, format: string, request: string, response?: string, status?: number }} CallVector
 */

/**
 * Reads the calls of the test services that every language shares.
 *
 * @returns {CallVector[]}
 */
function readCallVectors() {
  const path = new URL('../../vectors/services.jsonl', import.meta.url);
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line) => line.length > 0)
    .map((line) => /** @type {CallVector} */ (JSON.parse(line)));
}

/**
 * Gets the bytes of the `text` of a call in the `format`, which is hex when binary.
 *
 * @param {Format} format
 * @param {string} text
 * @returns {Uint8Array}
 */
function callBytes(format, text) {
  return format === 'binary' ? bytes(text) : UTF8.encode(text);
}

/**
 * Gets the text of the `bytes` of a call in the `format`, which is hex when binary.
 *
 * @param {Format} format
 * @param {Uint8Array} bytes
 * @returns {string}
 */
function callText(format, bytes) {
  return format === 'binary' ? hex(bytes) : new TextDecoder().decode(bytes);
}

/**
 * Checks that the `action` fails with a [ServiceError] of the `reason`, and the `message` when given.
 *
 * @param {Promise<unknown>} action
 * @param {ServiceErrorReason} reason
 * @param {string} [message]
 */
async function rejectsReason(action, reason, message) {
  await assert.rejects(action, (error) => {
    assert.ok(error instanceof ServiceError, String(error));
    assert.equal(error.reason, reason, error.message);
    if (message !== undefined) {
      assert.equal(error.message, message);
    }
    return true;
  });
}

/**
 * Posts the `body` to the `path` of the `service` over HTTP, with the `contentType` when given.
 *
 * @param {Service} service
 * @param {string} path
 * @param {Uint8Array} body
 * @param {string} [contentType]
 * @returns {Promise<Response>}
 */
async function post(service, path, body, contentType) {
  const headers = new Headers();
  if (contentType !== undefined) {
    headers.set('content-type', contentType);
  }
  return fetchHandler(service)(new Request('http://localhost' + path, { method: 'POST', headers, body }));
}

/**
 * Posts the `body` to the `path` of the fetch `handler`, with the authorization `key` when given.
 *
 * @param {(request: Request) => Promise<Response>} handler
 * @param {string} path
 * @param {string | undefined} key
 * @param {Uint8Array} body
 * @returns {Promise<Response>}
 */
async function postWithKey(handler, path, key, body) {
  const headers = new Headers();
  if (key !== undefined) {
    headers.set('authorization', key);
  }
  return handler(new Request('http://localhost' + path, { method: 'POST', headers, body }));
}

/**
 * Creates the transport of the tests that answers every call with the `response`, in the `format`.
 *
 * @param {Format} format
 * @param {Uint8Array} response
 * @returns {Transport}
 */
function fixedTransport(format, response) {
  return { format, call: () => Promise.resolve(response) };
}

/**
 * Checks that the `action` fails with a [ClientError] of the `kind`.
 *
 * @param {Promise<unknown>} action
 * @param {ClientErrorKind} kind
 */
async function rejectsKind(action, kind) {
  await assert.rejects(action, (error) => {
    assert.ok(error instanceof ClientError, String(error));
    assert.equal(error.kind, kind, error.message);
    return true;
  });
}

/**
 * Checks that the `action` fails with a [ClientError] of a service error of the `reason`, and its `message`.
 *
 * @param {Promise<unknown>} action
 * @param {ServiceErrorReason} reason
 * @param {string} [message]
 */
async function rejectsClientReason(action, reason, message = '') {
  await assert.rejects(action, (error) => {
    assert.ok(error instanceof ClientError, String(error));
    const serviceError = error.serviceError;
    assert.ok(serviceError !== undefined, error.message);
    assert.equal(serviceError.reason, reason, error.message);
    assert.equal(serviceError.message, message);
    return true;
  });
}

/**
 * Creates the fetch function of the tests, which serves the test services over HTTP in this process.
 *
 * - The names are authorized by [numberKeys].
 * - The `teapot` call of the greeter answers `418`, which isn't the status of a reason.
 *
 * @returns {(request: Request) => Promise<Response>}
 */
function serve() {
  const names = authorizedFetchHandler(new NamesService(new AddingNames()), numberKeys);
  const greeters = fetchHandler(new GreeterService(greeter));
  return async (request) => {
    const path = new URL(request.url).pathname;
    if (path === '/services.Greeter/teapot') {
      return new Response(null, { status: 418 });
    }
    return path.startsWith('/services.Names/') ? names(request) : greeters(request);
  };
}

/**
 * Serves the fetch `handler` with a Node server on a free port while the `action` runs, which gets its URL.
 *
 * @param {(request: Request) => Promise<Response>} handler
 * @param {(url: string) => Promise<void>} action
 */
async function withNodeServer(handler, action) {
  const server = createServer(nodeListener(handler));
  await new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => resolve(undefined));
  });
  try {
    const address = /** @type {import('node:net').AddressInfo} */ (server.address());
    await action(`http://127.0.0.1:${address.port}`);
  } finally {
    server.closeAllConnections();
    await new Promise((resolve) => {
      server.close(() => resolve(undefined));
    });
  }
}

/**
 * Posts nothing to the `path` of the server at the `url` with the `host` header, and gets the status of the response.
 *
 * @param {string} url
 * @param {string} path
 * @param {string} host
 * @returns {Promise<number>}
 */
function postWithHost(url, path, host) {
  return new Promise((resolve, reject) => {
    const outgoing = httpRequest(url + path, { method: 'POST', headers: { host } }, (response) => {
      response.resume();
      resolve(response.statusCode ?? 0);
    });
    outgoing.on('error', reject);
    outgoing.end();
  });
}

test('a service has its schema name & the schema names of its calls', () => {
  const service = new GreeterService(greeter);
  assert.equal(service.name, 'services.Greeter');
  assert.deepEqual(service.calls, ['greet', 'step', 'color', 'sum']);
  assert.equal(service.service, greeter);
  assert.deepEqual(new NamesService(new TestNames()).calls, ['type', 'self', 'handle', 'new']);
  assert.deepEqual(new SilentService(silent).calls, []);
});

test('a call decodes its request & encodes its response', async () => {
  const service = new GreeterService(greeter);
  const response = await service.handle(undefined, 'greet', 'binary', GreetRequest.encode({ name: 'Ada' }));
  assert.deepEqual(GreetResponse.decode(response), { greeting: 'Hello, Ada!' });
  const stepped = await service.handle(undefined, 'step', 'binary', Uint8Array.of(1, 0, 0, 0, 2, 0, 0, 0));
  assert.deepEqual(Point.decode(stepped), { x: 2, y: 3 });

  // a response is any type, like a request: an optional enum is its tag number, or zero
  assert.equal(hex(await service.handle(undefined, 'color', 'binary', Uint8Array.of(2, 0))), '0200');
  assert.equal(hex(await service.handle(undefined, 'color', 'binary', Uint8Array.of(0, 0))), '0000');

  // a list is its elements
  const sum = await service.handle(undefined, 'sum', 'binary', Uint8Array.of(1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0));
  assert.equal(hex(sum), '0600000000000000');
});

test('the request & the response of a call have one encoding', () => {
  /** @type {import('../src/services.js').GreetRequest[]} */
  const requests = [{}, { name: 'Ada' }];
  for (const value of requests) {
    assert.deepEqual(GreetRequest.decode(GreetRequest.encode(value)), value);
    checkOneEncoding(GreetRequest, GreetRequest.encode(value));
  }
  /** @type {import('../src/services.js').GreetResponse[]} */
  const responses = [{}, { greeting: 'Hello, Ada!' }];
  for (const value of responses) {
    assert.deepEqual(GreetResponse.decode(GreetResponse.encode(value)), value);
    checkOneEncoding(GreetResponse, GreetResponse.encode(value));
  }
});

test('each error reason is an HTTP status, which it is shown as & answered with', async () => {
  for (const reason of REASONS) {
    const code = statusCode(reason);
    const phrase = reasonPhrase(reason);
    assert.equal(phrase, STATUS_CODES[code], reason);
    assert.equal(reasonFromStatusCode(code), reason);

    // a message says more than the reason
    assert.equal(String(new ServiceError(reason)), `${code} ${phrase}`);
    const error = new ServiceError(reason, 'why');
    assert.equal(String(error), `${code} ${phrase}: why`);
    /** @type {Service} */
    const failing = { name: 'test.Failing', calls: ['fail'], handle: () => Promise.reject(error) };
    const response = await post(failing, '/test.Failing/fail', new Uint8Array());
    assert.equal(response.status, code, reason);
    assert.equal(await response.text(), `${phrase}: why`, reason);
  }
  assert.throws(() => new ServiceError(/** @type {ServiceErrorReason} */ ('Teapot')), PacketError);
  assert.equal(reasonFromStatusCode(418), undefined);
});

test('a call fails with a service error', async () => {
  const service = new GreeterService(greeter);

  // a call the service doesn't have
  await rejectsReason(service.handle(undefined, 'missing', 'binary', new Uint8Array()), 'NotFound');

  // a request that isn't valid for the call, with the reason it isn't as the message
  const step = service.handle(undefined, 'step', 'binary', Uint8Array.of(1, 2, 3));
  await rejectsReason(step, 'BadRequest', 'expected at least 8 bytes, got 3');
  const invalidUtf8 = Uint8Array.of(0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xff);
  await rejectsReason(service.handle(undefined, 'greet', 'binary', invalidUtf8), 'BadRequest');

  // an error of the call itself
  await rejectsReason(service.handle(undefined, 'greet', 'binary', GreetRequest.encode({})), 'BadRequest');

  await rejectsReason(new SilentService(silent).handle(undefined, 'anything', 'binary', new Uint8Array()), 'NotFound');
});

test('a call can be JSON', async () => {
  const service = new GreeterService(greeter);
  /** @type {[string, string, string][]} */
  const testCases = [
    ['greet', '{"name":"Ada"}', '{"greeting":"Hello, Ada!"}'],
    ['step', '{"x":1,"y":2}', '{"x":2,"y":3}'],
    ['color', '2', '"Green"'],
    ['color', '0', 'null'],
    // a `u64` is text
    ['sum', '[1,2,3]', '"6"'],
  ];
  for (const [call, request, response] of testCases) {
    const found = await service.handle(undefined, call, 'json', UTF8.encode(request));
    assert.equal(callText('json', found), response, `call: ${call}, request: ${request}`);
  }

  // a request that isn't a value of the type
  await rejectsReason(service.handle(undefined, 'step', 'json', UTF8.encode('{"x":1}')), 'BadRequest');
  await rejectsReason(service.handle(undefined, 'sum', 'json', UTF8.encode('{')), 'BadRequest');
});

test('a float is read as the nearest one, so it reads back from its JSON', () => {
  const json = encodeResponse(f64, 'json', 6.55e78);
  assert.equal(decodeRequest(f64, 'json', json), 6.55e78);
});

test('a format has a name & a media type', async () => {
  /** @type {Format[]} */
  const formats = ['binary', 'json'];
  for (const format of formats) {
    assert.equal(formatFromName(format), format);
    assert.equal(formatFromMediaType(formatMediaType(format)), format);
  }
  assert.equal(formatFromName('yml'), undefined);
  assert.equal(formatMediaType('binary'), 'application/octet-stream');
  assert.equal(formatMediaType('json'), 'application/json');
  assert.equal(formatFromMediaType('Application/JSON; charset=utf-8'), 'json');
  assert.equal(formatFromMediaType('text/plain'), undefined);

  // a value that isn't a format
  const service = new GreeterService(greeter);
  const yml = /** @type {Format} */ ('yml');
  await rejectsReason(service.handle(undefined, 'sum', yml, new Uint8Array()), 'UnsupportedMediaType');
});

test('a call named like a keyword or a member is a method with its name in the schema', async () => {
  const names = new NamesService(new TestNames());
  /** @type {[string, string][]} */
  const nameCalls = [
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
  const finder = new FinderService(new TestFinder());
  assert.equal(finder.name, 'renames.Lookup');
  assert.deepEqual(finder.calls, ['get', 'to_string', 'constructor']);
  /** @type {[string, string][]} */
  const finderCalls = [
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
  const contexts = new ContextsService(new TestContexts());
  assert.deepEqual(C.decode(await contexts.handle(10, 'context', 'binary', C.encode({ value: 1 }))), { value: 11 });
});

test('every call of the test services that every language shares', async () => {
  const vectors = readCallVectors();
  assert.equal(vectors.length, 42);
  for (const vector of vectors) {
    const message = JSON.stringify(vector);
    const service = SERVICES.get(vector.service);
    const format = formatFromName(vector.format);
    assert.ok(service !== undefined && format !== undefined, message);
    /** @type {string | number} */
    let found;
    try {
      found = callText(format, await service.handle(undefined, vector.call, format, callBytes(format, vector.request)));
    } catch (error) {
      assert.ok(error instanceof ServiceError, String(error));
      found = statusCode(error.reason);
    }
    assert.equal(found, vector.response ?? vector.status, message);
  }
});

test('a call is a POST to the path of the call', async () => {
  const service = new GreeterService(greeter);

  let response = await post(service, '/services.Greeter/step', Point.encode({ x: 5, y: 6 }));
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
  const failing = { ...greeter, step: () => Promise.reject(new Error('secret')) };
  response = await post(new GreeterService(failing), '/services.Greeter/step', Point.encode({ x: 5, y: 6 }));
  assert.equal(response.status, 500);
  assert.equal(await response.text(), 'Internal Server Error');
});

test('the format of a call over HTTP', async () => {
  const service = new GreeterService(greeter);
  const point = Point.encode({ x: 5, y: 6 });
  const json = UTF8.encode('{"x":5,"y":6}');

  // the `fmt` query parameter is the format, which is binary without it
  /** @type {[string, Uint8Array, Format, string][]} */
  const testCases = [
    ['', point, 'binary', '0600000007000000'],
    ['?fmt=binary', point, 'binary', '0600000007000000'],
    ['?fmt=json', json, 'json', '{"x":6,"y":7}'],
    ['?a=b&fmt=json', json, 'json', '{"x":6,"y":7}'],
  ];
  for (const [query, request, format, expected] of testCases) {
    const response = await post(service, '/services.Greeter/step' + query, request);
    assert.equal(response.status, 200, `query: ${query}`);
    assert.equal(response.headers.get('content-type'), formatMediaType(format), `query: ${query}`);
    assert.equal(callText(format, new Uint8Array(await response.arrayBuffer())), expected, `query: ${query}`);
  }

  // a format that isn't supported
  for (const query of ['?fmt=yml', '?fmt=']) {
    const response = await post(service, '/services.Greeter/step' + query, json);
    assert.equal(response.status, 415, `query: ${query}`);
    assert.equal(await response.text(), 'Unsupported Media Type', `query: ${query}`);
  }

  // the content type is the format without the `fmt` parameter, which is used first
  // its parameters are ignored, even with a character that isn't ASCII
  /** @type {[string, string, Uint8Array, number][]} */
  const contentTypes = [
    ['', 'application/json', json, 200],
    ['', 'application/octet-stream', point, 200],
    ['?fmt=binary', 'application/json', point, 200],
    ['', 'text/plain', json, 415],
    ['', 'Application/JSON ; charset=utf-8', json, 200],
    ['', 'application/json; title=\xff', json, 200],
    ['', 'application/json\xff', json, 415],
  ];
  for (const [query, contentType, request, status] of contentTypes) {
    const response = await post(service, '/services.Greeter/step' + query, request, contentType);
    assert.equal(response.status, status, `query: ${query}, content type: ${contentType}`);
  }

  // a JSON request that isn't valid
  assert.equal((await post(service, '/services.Greeter/step?fmt=json', point)).status, 400);
});

test('a call over HTTP is authorized, & gets its context from its authorizer', async () => {
  const handler = authorizedFetchHandler(new NamesService(new AddingNames()), numberKeys);
  const one = Uint8Array.of(1, 0, 0, 0);

  // the context of a call is from its authorizer, which gets the call
  /** @type {[string, string | undefined, number, string][]} */
  const testCases = [
    ['type', '10', 200, '0b000000'],
    ['new', '100', 200, '65000000'],
    ['type', undefined, 401, 'Unauthorized'],
    ['type', 'ten', 401, 'Unauthorized'],
    ['new', '10', 403, 'Forbidden'],
    ['missing', '10', 404, 'Not Found'],
  ];
  for (const [call, key, status, body] of testCases) {
    const response = await postWithKey(handler, '/services.Names/' + call, key, one);
    const found = status === 200 ? hex(new Uint8Array(await response.arrayBuffer())) : await response.text();
    assert.deepEqual([response.status, found], [status, body], `call: ${call}, key: ${key}`);
  }

  // a call is authorized before its format is checked and its request is read
  for (const path of ['/services.Names/type', '/services.Names/type?fmt=yml']) {
    assert.equal((await postWithKey(handler, path, undefined, Uint8Array.of(1))).status, 401, path);
  }
  assert.equal((await postWithKey(handler, '/services.Names/type', '10', Uint8Array.of(1))).status, 400);
});

/**
 * The items of the tests, whose prices are 100 times their numbers.
 *
 * @type {import('../src/sub_services.js').Items}
 */
const testItems = {
  async price(_context, request) {
    return BigInt(request) * 100n;
  },
};

/**
 * The carts of the tests, which have one more item than their numbers.
 *
 * @type {import('../src/sub_services.js').Carts}
 */
const testCarts = {
  async count(_context, request) {
    return request + 1;
  },
};

test('a client has the clients of its sub-services', async () => {
  const items = new LocalTransport(new ItemsService(testItems), undefined);
  const shop = new ShopClient(items);
  const names = new SubNamesClient(items);
  const clients = [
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
  const carts = new ShopClient(new LocalTransport(new CartsService(testCarts), undefined));
  assert.equal(await carts.carts.count(5), 6);

  // a sub-service of another schema file
  const greeters = new ShopClient(new LocalTransport(new GreeterService(greeter), undefined));
  assert.equal(await greeters.greeter.sum([1, 2, 3]), 6n);

  // a sub-service without calls has no client
  assert.equal('silent' in shop, false);
});

test('a client makes its calls through a transport', async () => {
  const client = new GreeterClient(new LocalTransport(new GreeterService(greeter), undefined));
  assert.deepEqual(await client.greet({ name: 'Ada' }), { greeting: 'Hello, Ada!' });
  assert.deepEqual(await client.step({ x: 1, y: 2 }), { x: 2, y: 3 });
  assert.equal(await client.color(2), 'Green');
  assert.equal(await client.color(0), null);
  assert.equal(await client.sum([1, 2, 3]), 6n);

  // an error of the call
  await rejectsClientReason(client.greet({}), 'BadRequest');

  // the calls of a client are named like the methods of the interface
  const names = new NamesClient(new LocalTransport(new NamesService(new TestNames()), undefined));
  assert.deepEqual(
    [await names.type(1), await names.self(1), await names.handle(1), await names.new_(1)],
    [2, 3, 4, 5],
  );
  const finder = new FinderClient(new LocalTransport(new FinderService(new TestFinder()), undefined));
  assert.deepEqual([await finder.find(1), await finder.toString_(1), await finder.constructor_(1)], [2, 3, 4]);
  const contexts = new ContextsClient(new LocalTransport(new ContextsService(new TestContexts()), 10));
  assert.deepEqual(await contexts.context({ value: 1 }), { value: 11 });

  // a service without calls has no client
  assert.equal('SilentClient' in (await import('../src/services.js')), false);
});

test('a client makes its calls in the format of its transport', async () => {
  const transport = new LocalTransport(new GreeterService(greeter), undefined, 'json');
  assert.equal(transport.format, 'json');
  const client = new GreeterClient(transport);

  // a call is in the format of the transport
  assert.deepEqual(await client.greet({ name: 'Ada' }), { greeting: 'Hello, Ada!' });
  assert.deepEqual(await client.step({ x: 1, y: 2 }), { x: 2, y: 3 });
  assert.equal(await client.color(2), 'Green');
  assert.equal(await client.sum([1, 2, 3]), 6n);
  await rejectsClientReason(client.greet({}), 'BadRequest');

  // a transport without a format is binary
  /** @type {Transport} */
  const binary = { call: () => Promise.resolve(Point.encode({ x: 2, y: 3 })) };
  assert.equal(transportFormat(binary), 'binary');
  assert.deepEqual(await new GreeterClient(binary).step({ x: 1, y: 2 }), { x: 2, y: 3 });

  // a response that isn't JSON of the type
  const fixed = new GreeterClient(fixedTransport('json', UTF8.encode('{"x":1}')));
  await rejectsKind(fixed.step({ x: 1, y: 2 }), 'InvalidResponse');
});

test('a client fails with a client error', async () => {
  // a local transport gives every call the same context
  const transport = new LocalTransport(new NamesService(new AddingNames()), 10);
  assert.equal(await new NamesClient(transport).type(1), 11);

  // a local transport only has its own service
  await rejectsClientReason(transport.call('services.Greeter', 'type', Uint8Array.of(1, 0, 0, 0)), 'NotFound');
  await rejectsClientReason(transport.call('services.Names', 'missing', new Uint8Array()), 'NotFound');

  // a request that can't be encoded, and a response that isn't a value of the type
  const client = new GreeterClient(fixedTransport('binary', Uint8Array.of(1, 2, 3)));
  await rejectsKind(client.color(0x10000), 'InvalidRequest');
  await rejectsKind(client.step({ x: 1, y: 2 }), 'InvalidResponse');

  // a kind that isn't a kind
  assert.throws(() => new ClientError(/** @type {ClientErrorKind} */ ('Teapot'), new Error()), PacketError);
});

test('a client calls a service over HTTP', async () => {
  const fetch = serve();

  // a call goes to the fetch handler, and its headers go with it
  const transport = httpTransport('http://localhost/', { fetch });
  const client = new GreeterClient(transport);
  assert.deepEqual(await client.step({ x: 1, y: 2 }), { x: 2, y: 3 });
  assert.equal(await client.sum([1, 2, 3]), 6n);
  const names = new NamesClient(httpTransport('http://localhost', { headers: { authorization: '10' }, fetch }));
  assert.equal(await names.type(1), 11);

  // an error is the reason of its status, with its message from the body
  await rejectsClientReason(names.new_(1), 'Forbidden');
  await rejectsClientReason(new NamesClient(transport).type(1), 'Unauthorized');
  const step = transport.call('services.Greeter', 'step', Uint8Array.of(1));
  await rejectsClientReason(step, 'BadRequest', 'expected at least 8 bytes, got 1');
  await rejectsClientReason(transport.call('services.Greeter', 'missing', new Uint8Array()), 'NotFound');

  // a call in JSON, and its error
  const json = httpTransport('http://localhost', { fetch, format: 'json' });
  assert.equal(json.format, 'json');
  const jsonClient = new GreeterClient(json);
  assert.deepEqual(await jsonClient.step({ x: 1, y: 2 }), { x: 2, y: 3 });
  assert.equal(await jsonClient.sum([1, 2, 3]), 6n);
  await rejectsClientReason(jsonClient.greet({}), 'BadRequest');
  const jsonStep = json.call('services.Greeter', 'step', UTF8.encode('[1]'));
  await rejectsClientReason(jsonStep, 'BadRequest', 'expected an array of 2 fields, got 1');

  // a status that isn't a reason, and a call that doesn't reach the service
  await rejectsKind(transport.call('services.Greeter', 'teapot', new Uint8Array()), 'Transport');
  const unreachable = httpTransport('http://localhost', { fetch: () => Promise.reject(new TypeError('fetch failed')) });
  await rejectsKind(unreachable.call('services.Greeter', 'step', Point.encode({ x: 1, y: 2 })), 'Transport');
});

test('a Node server serves a fetch handler', async () => {
  await withNodeServer(serve(), async (url) => {
    // a call in binary, with the headers of its transport
    const transport = httpTransport(url);
    const client = new GreeterClient(transport);
    assert.deepEqual(await client.greet({ name: 'Ada' }), { greeting: 'Hello, Ada!' });
    assert.deepEqual(await client.step({ x: 1, y: 2 }), { x: 2, y: 3 });
    assert.equal(await client.color(0), null);
    const names = new NamesClient(httpTransport(url, { headers: { authorization: '10' } }));
    assert.equal(await names.type(1), 11);

    // a request of many chunks
    const many = Array.from({ length: 100_000 }, (_, i) => i);
    assert.equal(await client.sum(many), 4_999_950_000n);

    // a call in JSON
    const jsonClient = new GreeterClient(httpTransport(url, { format: 'json' }));
    assert.deepEqual(await jsonClient.step({ x: 1, y: 2 }), { x: 2, y: 3 });
    assert.equal(await jsonClient.sum([1, 2, 3]), 6n);
    await rejectsClientReason(jsonClient.greet({}), 'BadRequest');

    // an error is the reason of its status, and a request that isn't read doesn't stop the next calls
    await rejectsClientReason(names.new_(1), 'Forbidden');
    await rejectsClientReason(new NamesClient(transport).type(1), 'Unauthorized');
    const step = transport.call('services.Greeter', 'step', Uint8Array.of(1));
    await rejectsClientReason(step, 'BadRequest', 'expected at least 8 bytes, got 1');
    await rejectsClientReason(transport.call('services.Greeter', 'missing', new Uint8Array()), 'NotFound');
    await rejectsKind(transport.call('services.Greeter', 'teapot', new Uint8Array()), 'Transport');
    assert.equal(await names.type(2), 12);

    // the headers of a response, and a method other than `POST`
    const response = await fetch(url + '/services.Greeter/step');
    assert.equal(response.status, 405);
    assert.equal(response.headers.get('allow'), 'POST');

    // a host that isn't valid in a URL
    assert.equal(await postWithHost(url, '/services.Greeter/step', 'a b'), 400);
  });

  // an error of the handler is a 500 without its message
  await withNodeServer(
    () => Promise.reject(new Error('secret')),
    async (url) => {
      const response = await fetch(url + '/services.Greeter/step', { method: 'POST' });
      assert.equal(response.status, 500);
      assert.equal(await response.text(), 'Internal Server Error');
    },
  );
});
