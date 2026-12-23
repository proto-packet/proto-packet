"""The time types: dates, times of day, instants and durations."""

from __future__ import annotations

import datetime
import unittest
from typing import cast

import proto_packet as pp

from proto_packet_test import time_of_day
from proto_packet_test.structs import fields
from tests.support import check_codec, check_decode_error

DAY: int = 86_400_000_000_000
"""The nanoseconds of a day."""


class TestTimes(unittest.TestCase):
    """The time types."""

    def test_time_of_day(self) -> None:
        """A time of day is the nanoseconds since midnight, and its JSON is `HH:MM:SS` and a fraction."""
        hours = time_of_day.Hours(
            pp.TimeOfDay.from_parts(9, 0, 0), pp.TimeOfDay.from_parts(17, 30, 0, 500)
        )
        self.assertEqual(
            hours.to_json(), '{"opens":"09:00:00","closes":"17:30:00.0000005"}'
        )
        self.assertEqual(time_of_day.Hours.from_json(hours.to_json()), hours)
        self.assertEqual(hours.closes.to_time(), datetime.time(17, 30))
        self.assertEqual(pp.TimeOfDay.from_isoformat("23:59:59.999999999"), DAY - 1)

    def test_time_of_day_range(self) -> None:
        """A time of day is less than a day, and a day or more is neither made, written nor read."""
        with self.assertRaises(ValueError):
            pp.TimeOfDay(DAY)
        data: bytes = DAY.to_bytes(8, "little") + bytes(8)
        check_decode_error(self, time_of_day.Hours, data, pp.Reason.INVALID_TIME_OF_DAY)
        with self.assertRaises(pp.EncodeError):
            time_of_day.Hours(cast(pp.TimeOfDay, DAY), pp.TimeOfDay(0)).encode()
        for text in [
            "24:00:00",
            "9:00:00",
            "09:00",
            "09:00:00.",
            "09:00:00.0000000001",
        ]:
            with self.subTest(text), self.assertRaises(pp.JsonError):
                time_of_day.Hours.from_json(f'{{"opens":"{text}","closes":"00:00:00"}}')

    def test_dates(self) -> None:
        """A date is the days since 1970-01-01, and its JSON is its ISO 8601 text."""
        value = fields.TimeFields(
            pp.Nanotime(-1),
            pp.Microtime.from_datetime(
                datetime.datetime(2000, 1, 2, 3, 4, 5, 6, tzinfo=datetime.UTC)
            ),
            pp.Millitime(1),
            pp.Date.from_date(datetime.date(2024, 2, 29)),
            pp.Duration.from_timedelta(datetime.timedelta(seconds=-1)),
        )
        data: bytes = value.encode()
        check_codec(self, value, data, value.to_json())
        self.assertIn('"four":"2024-02-29"', value.to_json())
        self.assertEqual(value.four.to_date(), datetime.date(2024, 2, 29))
        self.assertEqual(value.two.to_datetime().year, 2000)
        self.assertEqual(pp.Date(-719_528).isoformat(), "0000-01-01")
        self.assertEqual(pp.Date(-719_529).isoformat(), "-0001-12-31")
        self.assertEqual(
            pp.Date.from_isoformat("+10000-01-01").isoformat(), "+10000-01-01"
        )
        for text in ["2024-02-30", "10000-01-01", "-001-01-01", "2024-2-01"]:
            with self.subTest(text), self.assertRaises(ValueError):
                pp.Date.from_isoformat(text)
