/**
 * The reasons a value can't be encoded, decoded or read from JSON.
 *
 * - The reasons of the bytes are the ones of the Rust runtime.
 * - `InvalidValue` is a native value that isn't of its type. (ex: `1.5` for a `u8`)
 * - `InvalidJson` is JSON text that isn't valid, or isn't a value of the type.
 * - `IndexOutOfRange` is an index past the last element of a list or an array, or of an absent array.
 */
export type Reason =
  | 'TooShort'
  | 'TooLong'
  | 'TooLarge'
  | 'InvalidBitPadding'
  | 'InvalidEnd'
  | 'InvalidUtf8'
  | 'InvalidChar'
  | 'InvalidFloat'
  | 'InvalidTimeOfDay'
  | 'InvalidFixed'
  | 'InvalidBigInt'
  | 'InvalidOptional'
  | 'InvalidBool'
  | 'InvalidList'
  | 'InvalidMap'
  | 'InvalidSet'
  | 'InvalidMessage'
  | 'InvalidEnum'
  | 'InvalidVariant'
  | 'NestedTooDeep'
  | 'InvalidValue'
  | 'InvalidJson'
  | 'IndexOutOfRange';

/** An error encoding, decoding or reading a value from JSON, with its reason. */
export class PacketError extends Error {
  /** The reason. */
  readonly reason: Reason;

  /** Creates a new error with the `reason` and the `message`. */
  constructor(reason: Reason, message: string) {
    super(message);
    this.name = 'PacketError';
    this.reason = reason;
  }
}

/** Creates the error of bytes shorter than the `expected` number of bytes. */
export function tooShort(expected: number, actual: number): PacketError {
  return new PacketError('TooShort', `expected at least ${expected} bytes, got ${actual}`);
}

/** Creates the error of bytes longer than the `expected` number of bytes. */
export function tooLong(expected: number, actual: number): PacketError {
  return new PacketError('TooLong', `expected ${expected} bytes, got ${actual}`);
}

/** Creates the error of a value nested deeper than the most levels. */
export function tooDeep(): PacketError {
  return new PacketError('NestedTooDeep', 'too many nested levels');
}

/** Creates the error of the `reason` with its message. */
export function invalid(reason: Reason): PacketError {
  return new PacketError(reason, MESSAGES[reason]);
}

/** Creates the error of a native value that isn't a value of the `expected` type. */
export function invalidValue(expected: string): PacketError {
  return new PacketError('InvalidValue', `expected ${expected}`);
}

/** Creates the error of JSON that isn't valid, or isn't a value of the type, with the `message`. */
export function invalidJson(message: string): PacketError {
  return new PacketError('InvalidJson', message);
}

/** The message of each reason, as the Rust runtime has it. */
const MESSAGES: Record<Reason, string> = {
  TooShort: 'too short',
  TooLong: 'too long',
  TooLarge: 'too large',
  InvalidBitPadding: 'invalid bit padding',
  InvalidEnd: 'invalid end',
  InvalidUtf8: 'invalid UTF-8',
  InvalidChar: 'invalid char',
  InvalidFloat: 'invalid float',
  InvalidTimeOfDay: 'invalid time of day',
  InvalidFixed: 'invalid fixed',
  InvalidBigInt: 'invalid bigint',
  InvalidOptional: 'invalid optional',
  InvalidBool: 'invalid bool',
  InvalidList: 'invalid list',
  InvalidMap: 'invalid map',
  InvalidSet: 'invalid set',
  InvalidMessage: 'invalid message',
  InvalidEnum: 'invalid enum',
  InvalidVariant: 'invalid variant',
  NestedTooDeep: 'too many nested levels',
  InvalidValue: 'invalid value',
  InvalidJson: 'invalid JSON',
  IndexOutOfRange: 'the index is past the last element',
};
