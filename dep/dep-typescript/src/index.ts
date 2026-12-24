/**
 * The runtime of the TypeScript and JavaScript code that the ProtoPacket compiler generates.
 *
 * - The generated code imports it as `pp`.
 * - Each generated type is a type and a codec of the same name.
 * - Each generated struct, message and variant has its view, its ref and its buf, and each struct its mut too.
 * - Each generated struct has a mutable view, whose fixed-size fields its native value, its mut and its buf set.
 * - A buf sets an element of a list, an array, a set or a map with an edit, like `listWithElement`.
 * - Each generated service is an interface and a class that dispatches its calls, which `fetchHandler` serves.
 * - `authorizedFetchHandler` serves one with an authorizer, which gets the context of each call.
 * - Each generated service with calls has a client, which makes its calls through a `Transport`.
 *
 * @module
 */

export { type Build, type Elements, MappedList, MappedMap, MappedSet, mapList, mapMap, mapSet } from './build.ts';
export {
  ClientError,
  type ClientErrorKind,
  decodeClientResponse,
  encodeClientRequest,
  LocalTransport,
  type Transport,
  transportFormat,
} from './client.ts';
export type { Codec, Elem, KeyText } from './codec.ts';
export { array, list, map, nestedOption, option, set } from './collections.ts';
export {
  type Edit,
  listWithElement,
  mapWithEntry,
  mapWithoutEntry,
  setWithElement,
  setWithoutElement,
} from './edit.ts';
export { PacketError, type Reason } from './error.ts';
export type { FieldInfo, MessageAccess, StructAccess } from './fields.ts';
export { f16Round } from './float16.ts';
export { Float128 } from './float128.ts';
export {
  type Authorize,
  authorizedFetchHandler,
  DEFAULT_MAX_REQUEST_BYTES,
  DEFAULT_MAX_RESPONSE_BYTES,
  DEFAULT_TIMEOUT_MS,
  fetchHandler,
  type FetchHandlerOptions,
  type HttpTransportOptions,
  httpTransport,
} from './http.ts';
export { type Json, JsonNumber, JsonObject, parseJson } from './json.ts';
export { bigint, f128, f16, type Fixed, fixed, p16, p32, p8, type Probability } from './numbers.ts';
export { MAX_LEVELS, Reader } from './reader.ts';
export {
  type CaseView,
  copy,
  MessageRef,
  type PacketClass,
  PacketRef,
  unknownCaseView,
  VariantBuf,
  VariantRef,
} from './refs.ts';
export {
  bitset,
  bool,
  byteArray,
  bytes,
  char,
  compareBigints,
  compareBools,
  compareBytes,
  compareNumbers,
  date,
  duration,
  f32,
  f64,
  i128,
  i16,
  i32,
  i64,
  i8,
  microtime,
  millitime,
  nanotime,
  string,
  timeOfDay,
  u128,
  u16,
  u32,
  u64,
  u8,
  uuid,
} from './scalars.ts';
export {
  decodeRequest,
  encodeResponse,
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
export { compareStrings } from './text.ts';
export {
  caseValue,
  checkDependency,
  checkLevels,
  checkValue,
  compareOptional,
  decode,
  emptyCase,
  encode,
  type Enum,
  enumeration,
  type Field,
  field,
  type Message,
  type MessageDef,
  message,
  MessageReader,
  messageJson,
  MessageWriter,
  required,
  type Struct,
  type StructDef,
  struct,
  type Type,
  type UnknownCase,
  type UnknownField,
  unknownCase,
  unknownCaseJson,
  type Variant,
  type VariantDef,
  variant,
  variantTag,
} from './types.ts';
export type { ListView, MapView, SetView } from './views.ts';
export { bit, Writer } from './writer.ts';
