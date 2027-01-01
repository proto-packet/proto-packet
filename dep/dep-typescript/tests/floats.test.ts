import assert from 'node:assert/strict';
import { test } from 'node:test';
import { f32Text, f64Text } from '../src/floats.ts';

/**
 * The JSON text of floats as Rust's `serde_json` writes them, by their bits.
 *
 * - The `f32` ties round to even, where `toPrecision` rounds them up. (ex: `23668.312`)
 */
const FLOATS: [string, string][] = [
  ['3f800000', '1.0'],
  ['3dcccccd', '0.1'],
  ['501502f9', '10000000000.0'],
  ['551184e7', '1e+13'],
  ['56b5e621', '1e+14'],
  ['3727c5ac', '0.00001'],
  ['358637bd', '0.000001'],
  ['33d6bf95', '1e-7'],
  ['7f7fffff', '3.4028235e+38'],
  ['00000001', '1e-45'],
  ['4a000001', '2097152.2'],
  ['47f1205a', '123456.7'],
  ['0bf34dad', '9.371707e-32'],
  ['4b659060', '15044704.0'],
  ['b0d6e28b', '-1.5634937e-9'],
  ['46b8e8a0', '23668.312'],
  ['45f53340', '7846.4062'],
  ['48afd124', '360073.12'],
  ['44d07d00', '1667.9062'],
  ['389a24dc', '0.00007350158'],
  ['3a83126e', '0.0009999999'],
  ['3a83126f', '0.001'],
  ['4b18967f', '9999999.0'],
  ['4b189680', '10000000.0'],
  ['3ff0000000000000', '1.0'],
  ['3fb999999999999a', '0.1'],
  ['430c6bf526340000', '1000000000000000.0'],
  ['4341c37937e08000', '1e+16'],
  ['444b1ae4d6e2ef50', '1e+21'],
  ['3f1a36e2eb1c432d', '0.0001'],
  ['3ee4f8b588e368f1', '0.00001'],
  ['3eb0c6f7a0b5ed8d', '1e-6'],
  ['0000000000000001', '5e-324'],
  ['7fefffffffffffff', '1.7976931348623157e+308'],
  ['4310000000000001', '1125899906842624.2'],
  ['405edd2f1a9fbe77', '123.456'],
  ['64f0eeb9026e6076', '1.715373926431966e+178'],
  ['4161188de4000000', '8963183.125'],
  ['3ef6e55d1cf26e00', '0.00002183528141284745'],
];

test('floats are written like Rust writes them', (): void => {
  const view: DataView = new DataView(new ArrayBuffer(8));
  for (const [bits, text] of FLOATS) {
    if (bits.length === 8) {
      view.setUint32(0, parseInt(bits, 16));
      assert.equal(f32Text(view.getFloat32(0)), text, bits);
    } else {
      view.setBigUint64(0, BigInt('0x' + bits));
      assert.equal(f64Text(view.getFloat64(0)), text, bits);
    }
  }
  assert.equal(f64Text(-0), '0.0');
  assert.equal(f32Text(-1.5), '-1.5');
});
