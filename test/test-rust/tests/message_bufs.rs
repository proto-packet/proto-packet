#[macro_use]
mod support;

use proto_packet_test::messages::collections::{Collections, CollectionsBuf};
use proto_packet_test::messages::fields::{IntegerFields, IntegerFieldsBuf};

/// A generator of pseudo-random numbers, so a test goes through many orders of changes, the same
/// ones each time.
struct Steps {
    state: u64,
}

impl Steps {
    /// Gets the next number below the `limit`.
    fn next(&mut self, limit: u64) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.state >> 33) % limit
    }

    /// Gets the next number of 64 bits, from three steps.
    fn next_bits(&mut self) -> u64 {
        (self.next(1 << 31) << 33) | (self.next(1 << 31) << 2) | self.next(4)
    }
}

/// Gets a number of 128 bits from the `value`, with the `value` as its high half.
const fn wide(value: u64) -> u128 {
    ((value as u128) << 64) | (!value as u128)
}

#[test]
fn integer_fields() {
    // a field that is added or removed moves the others in place, and the buf stays the encoding
    // of the native message
    let mut steps: Steps = Steps { state: 7 };
    for run in 0..20 {
        let mut native: IntegerFields = IntegerFields::default();
        let mut buf: IntegerFieldsBuf = IntegerFieldsBuf::try_from(&native).unwrap();
        for step in 0..100 {
            let field: u64 = steps.next(10);
            let value: Option<u64> = (steps.next(3) != 0).then(|| steps.next_bits());
            match field {
                0 => {
                    native.set_one(value.map(|value: u64| value as u8));
                    buf.set_one(value.map(|value: u64| value as u8)).unwrap();
                }
                1 => {
                    native.set_two(value.map(|value: u64| value as u16));
                    buf.set_two(value.map(|value: u64| value as u16)).unwrap();
                }
                2 => {
                    native.set_three(value.map(|value: u64| value as u32));
                    buf.set_three(value.map(|value: u64| value as u32)).unwrap();
                }
                3 => {
                    native.set_four(value);
                    buf.set_four(value).unwrap();
                }
                4 => {
                    native.set_five(value.map(wide));
                    buf.set_five(value.map(wide)).unwrap();
                }
                5 => {
                    native.set_six(value.map(|value: u64| value as i8));
                    buf.set_six(value.map(|value: u64| value as i8)).unwrap();
                }
                6 => {
                    native.set_seven(value.map(|value: u64| value as i16));
                    buf.set_seven(value.map(|value: u64| value as i16)).unwrap();
                }
                7 => {
                    native.set_eight(value.map(|value: u64| value as i32));
                    buf.set_eight(value.map(|value: u64| value as i32)).unwrap();
                }
                8 => {
                    native.set_nine(value.map(|value: u64| value as i64));
                    buf.set_nine(value.map(|value: u64| value as i64)).unwrap();
                }
                _ => {
                    native.set_ten(value.map(|value: u64| wide(value) as i128));
                    buf.set_ten(value.map(|value: u64| wide(value) as i128))
                        .unwrap();
                }
            }
            assert_eq!(
                buf.as_bytes(),
                encode!(&native).as_slice(),
                "run: {run}, step: {step}"
            );
            assert_eq!(native, buf, "run: {run}, step: {step}");
        }
        assert!(IntegerFieldsBuf::new(buf.into_bytes()).is_ok());
    }
}

#[test]
fn collection_fields() {
    // the values of a field of a variable size move in place too
    let mut steps: Steps = Steps { state: 11 };
    for run in 0..20 {
        let mut native: Collections = Collections::default();
        let mut buf: CollectionsBuf = CollectionsBuf::try_from(&native).unwrap();
        for step in 0..100 {
            let is_present: bool = steps.next(3) != 0;
            let len: usize = steps.next(4) as usize;
            match steps.next(3) {
                0 => {
                    let value: Option<Vec<u32>> =
                        is_present.then(|| (0..len as u32).collect::<Vec<u32>>());
                    match &value {
                        Some(value) => buf.set_one(value).unwrap(),
                        None => buf.clear_one(),
                    }
                    native.set_one(value);
                }
                1 => {
                    let value: Option<Vec<String>> = is_present.then(|| {
                        (0..len)
                            .map(|index: usize| "x".repeat(index))
                            .collect::<Vec<String>>()
                    });
                    match &value {
                        Some(value) => buf.set_two(value).unwrap(),
                        None => buf.clear_two(),
                    }
                    native.set_two(value);
                }
                _ => {
                    let value: Option<[u16; 3]> = is_present.then_some([len as u16; 3]);
                    buf.set_four(value.as_ref()).unwrap();
                    native.set_four(value);
                }
            }
            assert_eq!(buf, native, "run: {run}, step: {step}");
            assert_eq!(
                buf.as_bytes(),
                encode!(&native).as_slice(),
                "run: {run}, step: {step}"
            );
        }
        assert!(CollectionsBuf::new(buf.into_bytes()).is_ok());
    }
}
