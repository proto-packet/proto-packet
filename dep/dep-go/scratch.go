package protopacket

import "sync"

// maxKeptBuffer is the most bytes of a buffer that is kept between calls, which is the limit of fmt.
const maxKeptBuffer = 64 << 10

// scratches has the scratches that no call is using.
var scratches = sync.Pool{New: func() any { return new(scratch) }}

// scratch is an encoder and a JSON writer that are kept between calls, with the buffer they write to.
//
//   - A buffer that starts empty is copied each time it grows, which takes most of the time of a
//     small value.
//   - A scratch whose call panics isn't kept.
type scratch struct {
	buf     []byte
	encoder Encoder
	json    JSONWriter
}

// marshal gets the bytes that the function writes.
func marshal(encode func(e *Encoder)) ([]byte, error) {
	s := scratches.Get().(*scratch)
	b, err := s.encode(encode)
	return s.take(b), err
}

// marshalJSON gets the JSON that the function writes.
func marshalJSON(encode func(w *JSONWriter)) ([]byte, error) {
	s := scratches.Get().(*scratch)
	s.json = NewJSONWriter(s.buf[:0])
	encode(&s.json)
	b, err := s.json.Finish(nil)
	return s.take(b), err
}

// encode gets the bytes that the function writes, which are only valid until the scratch is released.
func (s *scratch) encode(encode func(e *Encoder)) ([]byte, error) {
	s.encoder = NewEncoder(s.buf[:0])
	encode(&s.encoder)
	return s.encoder.Finish(nil)
}

// take releases the scratch, and gets its written bytes for the caller to keep.
//
//   - Only a buffer that is kept is copied.
func (s *scratch) take(written []byte) []byte {
	taken := written
	if cap(written) <= maxKeptBuffer {
		taken = append([]byte(nil), written...)
	}
	s.release(written)
	return taken
}

// release keeps the scratch for another call, with the buffer of its written bytes when it grew.
//
//   - After a buffer that is too large to keep, the next call starts with one of the most bytes.
func (s *scratch) release(written []byte) {
	switch {
	case cap(written) <= cap(s.buf) || cap(s.buf) == maxKeptBuffer:
	case cap(written) <= maxKeptBuffer:
		s.buf = written
	default:
		s.buf = make([]byte, 0, maxKeptBuffer)
	}
	s.encoder = Encoder{}
	s.json = JSONWriter{}
	scratches.Put(s)
}
