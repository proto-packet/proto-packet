"""The names: keywords and names the generated code has are escaped, and `python.name` renames."""

from __future__ import annotations

import inspect
import unittest

import proto_packet as pp

from proto_packet_names import class_, keywords, renames
from proto_packet_test import deprecated, generic_names
from proto_packet_test import renames as rust_renames
from proto_packet_test.generic_names import structs
from proto_packet_test.messages import names as message_names
from proto_packet_test.structs import names
from proto_packet_test.variants import names as variant_names


class TestNames(unittest.TestCase):
    """The names."""

    def test_keywords(self) -> None:
        """A name that is a Python keyword gets a trailing `_`, but its JSON has its schema name."""
        value = class_.None_(1)
        self.assertEqual(value.from_, 1)
        self.assertEqual(value.to_json(), '{"from":1}')
        self.assertEqual(class_.None_.from_json('{"from":1}'), value)

    def test_reserved_fields(self) -> None:
        """A field named like a method or a type the generated code uses gets a trailing `_`."""
        value = keywords.Keywords(lambda_=1, encode_=2, int_=-3, pp_=True, global_=5)
        self.assertEqual(keywords.Keywords.decode(value.encode()), value)
        self.assertEqual(
            value.to_json(),
            '{"lambda":1,"encode":2,"int":-3,"pp":true,"global_value":5}',
        )
        message = keywords.KeywordMessage(
            import_=value, unknown_fields_=1, from_json_="x"
        )
        self.assertEqual(keywords.KeywordMessage.from_json(message.to_json()), message)
        self.assertEqual(message.unknown_fields, ())

    def test_method_names(self) -> None:
        """A field of a message named like a method that only a message has gets a trailing `_`.

        - A field of a struct keeps the name.
        """
        value = keywords.MethodMessage(
            get_field_=1,
            remove_field_=2,
            remove_unknown_fields_=3,
            without_field_=4,
            without_unknown_fields_=5,
        )
        self.assertEqual(
            value.to_json(),
            '{"get_field":1,"remove_field":2,"remove_unknown_fields":3,"without_field":4,'
            '"withoutUnknownFields":5}',
        )
        buf = keywords.MethodMessageBuf(value)
        for tag in range(1, 6):
            self.assertEqual(value.get_field(tag), tag)
            self.assertIsNone(value.without_field(tag).get_field(tag))
            self.assertEqual(buf.get_field(tag), tag)
            self.assertTrue(buf.remove_field(tag))
        self.assertIs(value.without_unknown_fields(), value)
        buf.remove_unknown_fields()
        self.assertEqual(buf.encode(), b"")
        self.assertEqual(keywords.MethodStruct(get_field=6).get_field, 6)

    def test_case_names(self) -> None:
        """An enum case is in upper snake case, and a variant case named like its unrecognized case
        gets a trailing `_`."""
        self.assertEqual(keywords.Weekday.HTTP_DAY, 2)
        self.assertEqual(
            pp.to_json(keywords.Weekday, keywords.Weekday.HTTP_DAY), '"HTTPDay"'
        )
        signal = keywords.SignalUnrecognized_(3)
        self.assertEqual(keywords.Signal.decode(signal.encode()), signal)
        self.assertEqual(signal.to_json(), '{"Unrecognized":3}')
        self.assertEqual(
            keywords.Signal.decode(b"\x09\x00"), keywords.SignalUnrecognized(9, b"")
        )

    def test_renames(self) -> None:
        """A `python.name` renames a type, a field or a case, but not its JSON."""
        point = renames.Point(first=1, y=2)
        self.assertEqual(point.to_json(), '{"x":1,"y":2}')
        labeled = renames.Labeled(title="a", point=point)
        self.assertEqual(renames.Labeled.from_json(labeled.to_json()), labeled)
        self.assertEqual(renames.Tone.DEEP, 2)
        self.assertEqual(renames.Tone.LIGHT_GRAY, 1)
        self.assertEqual(pp.to_json(renames.Tone, renames.Tone.DEEP), '"Dark"')
        amount = renames.AmountShade(renames.Tone.DEEP)
        self.assertEqual(amount.to_json(), '{"Shade":"Dark"}')
        self.assertEqual(renames.Amount.from_json('{"Number":3}'), renames.AmountInt(3))

    def test_rust_renames(self) -> None:
        """A `rust.name` doesn't rename in Python, and a mixed-case field is in snake case."""
        self.assertEqual(rust_renames.Coords(1, 2, 3).set_y, 3)
        self.assertEqual(rust_renames.Camel(7).foo_bar, 7)
        self.assertEqual(rust_renames.Camel(7).to_json(), '{"fooBar":7}')
        self.assertEqual(
            rust_renames.ValueUnrecognized_(1).to_json(), '{"Unrecognized":1}'
        )

    def test_form_names(self) -> None:
        """A case named like a form of its variant gets a trailing `_`, and a struct named like a
        form of another is renamed in Python, and its setters are properties, so `set_y` is a field."""
        self.assertEqual(variant_names.FunctionNamesRef_(2).to_json(), '{"Ref":2}')
        self.assertEqual(variant_names.EmptyFormNamesView_().to_json(), '"View"')
        buf = variant_names.FunctionNamesBuf(variant_names.FunctionNamesRef_(2))
        self.assertEqual(buf.as_ref(), 2)
        buf.set_view(4)
        self.assertEqual(buf.decode(), variant_names.FunctionNamesView_(4))
        link = rust_renames.NodeLink(rust_renames.Node(1))
        self.assertEqual(rust_renames.NodeLinkRef(link.encode()).node.value, 1)
        coords = rust_renames.CoordsBuf(rust_renames.Coords(1, 2, 3))
        coords.set_y = 4
        coords.y = 5
        self.assertEqual(coords.decode(), rust_renames.Coords(1, 5, 4))

    def test_generic_names(self) -> None:
        """Types and fields named like the generated code's names work as any other."""
        value = names.FunctionNames(1, 2, 3, 4, 5)
        self.assertEqual(value.decode_, 2)
        self.assertEqual(names.FunctionNames.decode(value.encode()), value)
        message = message_names.FunctionNames(unknown_fields_=5, encode_to_vec=6)
        self.assertEqual(message_names.FunctionNames.decode(message.encode()), message)
        self.assertEqual(variant_names.FunctionNamesBytes(1).to_json(), '{"Bytes":1}')
        self.assertEqual(structs.A(1).one, 1)
        self.assertIsNotNone(generic_names)

    def test_docs(self) -> None:
        """A type has its comment and its schema as its docstring, and a deprecated one says so."""
        doc: str = inspect.getdoc(renames.Point) or ""
        self.assertTrue(
            doc.startswith(
                "A struct renamed in Python, with renamed fields.\n\n```pps\nstruct Coords {\n"
            )
        )
        self.assertIn("\n\nDeprecated.\n", inspect.getdoc(deprecated.OldPoint) or "")
