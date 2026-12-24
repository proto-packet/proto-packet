package protopacket

// Encodable is a value that encodes itself, such as a struct, a message or a case of a variant.
type Encodable interface {
	// EncodePacket writes the value.
	EncodePacket(e *Encoder)
}

// Packet is a struct or a message.
type Packet interface {
	Encodable

	// DecodePacket reads the value from its exact bytes, with the levels left for it.
	DecodePacket(b []byte, levels int) error

	// EncodeJSON writes the value as JSON.
	EncodeJSON(w *JSONWriter)

	// DecodeJSON reads the value from JSON.
	DecodeJSON(r *JSONReader)

	// PacketFields gets the fields of the value, by their names and tag numbers.
	PacketFields() Fields
}

// Variant is a case of a variant.
type Variant interface {
	Encodable

	// EncodeJSON writes the value as JSON.
	EncodeJSON(w *JSONWriter)
}

// Marshal encodes the value.
func Marshal(v Encodable) ([]byte, error) {
	return marshal(v.EncodePacket)
}

// AppendBinary appends the encoding of the value.
func AppendBinary(b []byte, v Encodable) ([]byte, error) {
	s := scratches.Get().(*scratch)
	s.encoder = NewEncoder(b)
	v.EncodePacket(&s.encoder)
	encoded, err := s.encoder.Finish(b)
	s.release(nil)
	return encoded, err
}

// Unmarshal decodes the struct or the message from its exact bytes.
func Unmarshal(data []byte, v Packet) error {
	return v.DecodePacket(data, MaxLevels)
}

// JSONEncoder is a value that writes itself as JSON.
type JSONEncoder interface {
	// EncodeJSON writes the value as JSON.
	EncodeJSON(w *JSONWriter)
}

// JSONDecoder is a value that reads itself from JSON.
type JSONDecoder interface {
	// DecodeJSON reads the value from JSON.
	DecodeJSON(r *JSONReader)
}

// MarshalJSON writes the value as JSON.
func MarshalJSON(v JSONEncoder) ([]byte, error) {
	return marshalJSON(v.EncodeJSON)
}

// UnmarshalJSON reads the value from JSON, which is all of the data.
func UnmarshalJSON(data []byte, v JSONDecoder) error {
	r := NewJSONReader(data)
	v.DecodeJSON(&r)
	return r.Finish()
}
