package protopacket

import (
	"context"
	"strings"
)

// Service is a service that a transport can serve, which handles a call with its encoded request.
//
// The generated code implements it for a wrapper of the interface of a service.
// The wrapper of a Greeter is a *GreeterService, which NewGreeterService creates.
// The request & the response are encoded like any other value, with no length.
// They can also be in another format.
type Service interface {
	// Name gets the name of the service, which is its mod path & its type name. (ex: services.Greeter)
	Name() string

	// Calls gets the names of the calls.
	Calls() []string

	// Handle handles the call with the request in the format. Gets the response in that format.
	//
	// It fails with a *ServiceError, or with an error of the call itself as it is:
	//   - NotFound: there is no such call.
	//   - UnsupportedMediaType: the format isn't supported.
	//   - BadRequest: the request is invalid.
	//   - InternalServerError: the response can't be encoded.
	Handle(ctx context.Context, call string, format Format, request []byte) ([]byte, error)
}

// Format is the format of the request & the response of a call.
type Format uint8

const (
	// FormatBinary is the binary encoding, which is the default.
	FormatBinary Format = iota

	// FormatJSON is JSON, as the JSONReader reads it & the JSONWriter writes it.
	FormatJSON
)

// formats are the formats the runtime has.
var formats = [...]Format{FormatBinary, FormatJSON}

// FormatFromName gets the format with the name. (ex: json)
func FormatFromName(name string) (Format, bool) {
	for _, format := range formats {
		if format.Name() == name {
			return format, true
		}
	}
	return FormatBinary, false
}

// FormatFromMediaType gets the format with the media type. (ex: application/json; charset=utf-8)
//
// The parameters of the media type are ignored, & so is its ASCII case.
func FormatFromMediaType(mediaType string) (Format, bool) {
	essence, _, _ := strings.Cut(mediaType, ";")
	essence = strings.TrimSpace(essence)
	for _, format := range formats {
		if equalFoldASCII(format.MediaType(), essence) {
			return format, true
		}
	}
	return FormatBinary, false
}

// Name gets the name. (ex: json)
//
// A format the runtime doesn't have has no name.
func (f Format) Name() string {
	switch f {
	case FormatBinary:
		return "binary"
	case FormatJSON:
		return "json"
	}
	return ""
}

// MediaType gets the media type. (ex: application/json)
//
// A format the runtime doesn't have has no media type.
func (f Format) MediaType() string {
	switch f {
	case FormatBinary:
		return "application/octet-stream"
	case FormatJSON:
		return "application/json"
	}
	return ""
}

// equalFoldASCII checks if the texts are equal when the case of their ASCII letters is ignored.
func equalFoldASCII(a, b string) bool {
	if len(a) != len(b) {
		return false
	}
	for i := 0; i < len(a); i++ {
		if lowerASCII(a[i]) != lowerASCII(b[i]) {
			return false
		}
	}
	return true
}

// lowerASCII gets the lowercase of an ASCII letter, or the byte itself.
func lowerASCII(c byte) byte {
	if c >= 'A' && c <= 'Z' {
		return c + 'a' - 'A'
	}
	return c
}

// DecodeRequest decodes the request of a call in the format, with the fns that decode the type.
//
// A request that isn't a valid value is a BadRequest, with the reason as the message.
// A format the runtime doesn't have is an UnsupportedMediaType.
func DecodeRequest(
	format Format,
	request []byte,
	decode func(b []byte) error,
	decodeJSON func(r *JSONReader),
) error {
	var err error
	switch format {
	case FormatBinary:
		err = decode(request)
	case FormatJSON:
		r := NewJSONReader(request)
		decodeJSON(&r)
		err = r.Finish()
	default:
		return &ServiceError{Reason: ReasonUnsupportedMediaType}
	}
	if err != nil {
		return &ServiceError{Reason: ReasonBadRequest, Message: Some(err.Error())}
	}
	return nil
}

// EncodeResponse encodes the response of a call in the format, with the fns that encode the type.
//
// A response that can't be encoded is an InternalServerError, with the reason as the message.
// A format the runtime doesn't have is an UnsupportedMediaType.
func EncodeResponse(
	format Format,
	encode func(e *Encoder),
	encodeJSON func(w *JSONWriter),
) ([]byte, error) {
	var response []byte
	var err error
	switch format {
	case FormatBinary:
		e := NewEncoder(nil)
		encode(&e)
		response, err = e.Finish(nil)
	case FormatJSON:
		w := NewJSONWriter(nil)
		encodeJSON(&w)
		response, err = w.Finish(nil)
	default:
		return nil, &ServiceError{Reason: ReasonUnsupportedMediaType}
	}
	if err != nil {
		return nil, &ServiceError{Reason: ReasonInternalServerError, Message: Some(err.Error())}
	}
	return response, nil
}
