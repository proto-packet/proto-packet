package protopacket

import (
	"fmt"
	"reflect"
	"slices"
)

// Fields are the fields of a value of any struct or message.
//
// They refer to the value, so setting one of them sets it in the value.
type Fields struct {
	// Known are the fields of the schema, in its order.
	Known []Field

	// Unknown are the fields of a message that the schema doesn't have, or nil for a struct.
	Unknown *UnknownFields
}

// Field is a field of a value of any struct or message.
type Field struct {
	// Name is the name in the schema. (ex: drawing_id)
	Name string

	// Tag is the tag number, or 0 for a field of a struct.
	Tag uint16

	// Pointer is a pointer to the field in the value. (ex: a *Option[string])
	Pointer any
}

// ByName gets the field with the name in the schema, and whether there is one.
func (f Fields) ByName(name string) (Field, bool) {
	for _, field := range f.Known {
		if field.Name == name {
			return field, true
		}
	}
	return Field{}, false
}

// ByTag gets the field of the schema with the tag number, and whether there is one.
func (f Fields) ByTag(tag uint16) (Field, bool) {
	for _, field := range f.Known {
		if tag != 0 && field.Tag == tag {
			return field, true
		}
	}
	return Field{}, false
}

// Clear removes the field of a message with the tag number, known or not.
//
// It gets whether the field was present.
func (f Fields) Clear(tag uint16) bool {
	if field, ok := f.ByTag(tag); ok {
		present := !reflect.ValueOf(field.Pointer).Elem().IsZero()
		field.Clear()
		return present
	}
	return f.Unknown != nil && f.Unknown.Remove(tag)
}

// Get gets the value of the field. (ex: an Option[string])
func (f Field) Get() any {
	return reflect.ValueOf(f.Pointer).Elem().Interface()
}

// Set sets the field to a value of exactly its type, and fails for any other type.
func (f Field) Set(value any) error {
	field := reflect.ValueOf(f.Pointer).Elem()
	set := reflect.ValueOf(value)
	if !set.IsValid() || !set.Type().AssignableTo(field.Type()) {
		return fmt.Errorf("the field %s is a %s, not a %T", f.Name, field.Type(), value)
	}
	field.Set(set)
	return nil
}

// Clear sets the field to its zero value, which is absent for an optional field.
func (f Field) Clear() {
	reflect.ValueOf(f.Pointer).Elem().SetZero()
}

// Get gets the encoded value of the unknown field with the tag number, and whether there is one.
func (u UnknownFields) Get(tag uint16) ([]byte, bool) {
	index, ok := u.index(tag)
	if !ok {
		return nil, false
	}
	return u[index].Value, true
}

// Set sets the encoded value of the unknown field with the tag number, in tag order.
func (u *UnknownFields) Set(tag uint16, value []byte) {
	field := UnknownField{Tag: tag, Value: value}
	index, ok := u.index(tag)
	if ok {
		(*u)[index] = field
	} else {
		*u = slices.Insert(*u, index, field)
	}
}

// Remove removes the unknown field with the tag number, and gets whether there was one.
func (u *UnknownFields) Remove(tag uint16) bool {
	index, ok := u.index(tag)
	if !ok {
		return false
	}
	if len(*u) == 1 {
		*u = nil
	} else {
		*u = slices.Delete(*u, index, index+1)
	}
	return true
}

// index gets the index of the field with the tag number, or where it goes when there is none.
func (u UnknownFields) index(tag uint16) (int, bool) {
	return slices.BinarySearchFunc(u, tag, func(field UnknownField, tag uint16) int {
		return int(field.Tag) - int(tag)
	})
}
