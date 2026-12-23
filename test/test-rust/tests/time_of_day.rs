#[macro_use]
mod support;

use proto_packet::Error;
use proto_packet::io::ListRef;
use proto_packet::types::TimeOfDay;
use proto_packet_test::time_of_day::{
    Hours, HoursBuf, HoursRef, HoursView, TimeOfDayCase, TimeOfDayCaseBuf, TimeOfDayCaseRef,
    TimeOfDayCaseView, TimeOfDayFields, TimeOfDayFieldsBuf, TimeOfDayFieldsRef,
    TimeOfDayFieldsView, TimeOfDayMessage, TimeOfDayMessageBuf, TimeOfDayMessageRef,
    TimeOfDayMessageView,
};
use support::{check_serde, from_json, join};

/// Creates the time of day of the `hour`, the `minute` and the `second`.
fn time(hour: u8, minute: u8, second: u8) -> TimeOfDay {
    TimeOfDay::from_parts(hour, minute, second, 0).unwrap()
}

/// The last time of day, `23:59:59.999999999`.
fn last() -> TimeOfDay {
    TimeOfDay::new(TimeOfDay::DAY - 1).unwrap()
}

/// The bytes of a day, which no time of day is.
fn day() -> [u8; 8] {
    TimeOfDay::DAY.to_le_bytes()
}

#[test]
fn parts() {
    let time: TimeOfDay = last();
    assert_eq!(
        (time.hour(), time.minute(), time.second(), time.nanosecond()),
        (23, 59, 59, 999_999_999)
    );
    assert_eq!(TimeOfDay::from_parts(23, 59, 59, 999_999_999), Some(time));
    assert_eq!(TimeOfDay::new(TimeOfDay::DAY), None);
    assert_eq!(
        TimeOfDay::try_from(TimeOfDay::DAY),
        Err(Error::InvalidTimeOfDay)
    );
    for (hour, minute, second, nanosecond) in [
        (24, 0, 0, 0),
        (0, 60, 0, 0),
        (0, 0, 60, 0),
        (0, 0, 0, 1_000_000_000),
    ] {
        assert_eq!(
            TimeOfDay::from_parts(hour, minute, second, nanosecond),
            None,
            "{hour}:{minute}:{second}.{nanosecond}"
        );
    }
}

#[test]
fn forms() {
    let hours: Hours = Hours::new(time(9, 0, 0), time(17, 30, 0));
    check_forms!(&hours, Hours, HoursRef, HoursBuf, HoursView);
    for value in [
        TimeOfDayFields::new(
            TimeOfDay::default(),
            None,
            Vec::default(),
            [TimeOfDay::default(); 2],
            Vec::default(),
        ),
        TimeOfDayFields::new(
            time(9, 30, 0),
            Some(last()),
            vec![time(0, 0, 1), last()],
            [time(12, 0, 0), last()],
            vec![hours, Hours::new(time(10, 0, 0), last())],
        ),
    ] {
        check_forms!(
            &value,
            TimeOfDayFields,
            TimeOfDayFieldsRef,
            TimeOfDayFieldsBuf,
            TimeOfDayFieldsView
        );
    }
    check_forms!(
        &TimeOfDayMessage::default().with_one(Some(last())),
        TimeOfDayMessage,
        TimeOfDayMessageRef,
        TimeOfDayMessageBuf,
        TimeOfDayMessageView
    );
    check_forms!(
        &TimeOfDayCase::One(last()),
        TimeOfDayCase,
        TimeOfDayCaseRef,
        TimeOfDayCaseBuf,
        TimeOfDayCaseView
    );

    // nanoseconds since midnight, as a little-endian `u64`
    assert_eq!(
        encode!(&TimeOfDayCase::One(time(0, 0, 1))),
        join(&[&[1, 0], &1_000_000_000u64.to_le_bytes()])
    );
}

#[test]
fn validation() {
    // a time of day is less than a day, wherever it is
    let zero: [u8; 8] = [0; 8];
    let is_invalid = |result: Result<(), Error>| result == Err(Error::InvalidTimeOfDay);
    assert!(is_invalid(HoursRef::validate(&join(&[&zero, &day()]))));
    assert!(is_invalid(ListRef::<TimeOfDay>::validate(&day())));
    assert!(is_invalid(ListRef::<Hours>::validate(&join(&[
        &zero,
        &zero,
        &zero,
        &day()
    ]))));
    assert!(is_invalid(TimeOfDayCaseRef::validate(&join(&[
        &[1, 0],
        &day()
    ]))));

    // the field of a struct, its optional field and an element of its array
    let value: TimeOfDayFields = TimeOfDayFields::new(
        time(1, 0, 0),
        Some(time(2, 0, 0)),
        Vec::default(),
        [time(3, 0, 0); 2],
        Vec::default(),
    );
    let bytes: Vec<u8> = encode!(&value);
    for offset in [0, 8, 24] {
        let mut invalid: Vec<u8> = bytes.clone();
        invalid[offset..offset + 8].copy_from_slice(&day());
        assert!(
            is_invalid(TimeOfDayFieldsRef::validate(&invalid)),
            "offset: {offset}"
        );
    }

    // the field of a message, which is its last bytes
    let mut message: Vec<u8> = encode!(&TimeOfDayMessage::default().with_one(Some(last())));
    let start: usize = message.len() - 8;
    message[start..].copy_from_slice(&day());
    assert!(is_invalid(TimeOfDayMessageRef::validate(&message)));
}

#[test]
fn serde() {
    // a time of day is its ISO 8601 text, with a fraction only when it has one
    let test_cases: &[(TimeOfDay, &str)] = &[
        (time(9, 30, 0), r#""09:30:00""#),
        (
            TimeOfDay::from_parts(9, 30, 0, 250_000_000).unwrap(),
            r#""09:30:00.25""#,
        ),
        (last(), r#""23:59:59.999999999""#),
    ];
    for (value, json) in test_cases {
        assert_eq!(check_serde(value), *json, "{value:?}");
    }
    assert_eq!(
        from_json::<TimeOfDay>(r#""09:30:00.250""#).unwrap(),
        TimeOfDay::from_parts(9, 30, 0, 250_000_000).unwrap()
    );

    let test_cases: &[&str] = &[
        r#""24:00:00""#,
        r#""9:30:00""#,
        r#""09:30""#,
        r#""09:60:00""#,
        r#""09:30:00.""#,
        r#""09:30:00.1234567890""#,
        r#""09:30:00Z""#,
        "1",
    ];
    for json in test_cases {
        assert!(from_json::<TimeOfDay>(json).is_err(), "json: {json}");
    }

    // in a binary format a time of day is its nanoseconds, which are less than a day
    let bytes: Vec<u8> = postcard::to_stdvec(&(TimeOfDay::DAY - 1)).unwrap();
    assert_eq!(postcard::from_bytes::<TimeOfDay>(&bytes), Ok(last()));
    assert_eq!(postcard::to_stdvec(&last()).unwrap(), bytes);
    let bytes: Vec<u8> = postcard::to_stdvec(&TimeOfDay::DAY).unwrap();
    assert!(postcard::from_bytes::<TimeOfDay>(&bytes).is_err());
}
