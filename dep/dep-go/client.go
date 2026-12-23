package protopacket

import (
	"context"
	"errors"
)

// Transport sends the calls of a client to their service, and gets their responses.
//
// The request and the response are in the format of the transport.
// A transport that isn't a FormatTransport is binary.
// The generated client of a Greeter is a *GreeterClient, which NewGreeterClient creates with a transport.
type Transport interface {
	// Call calls the call of the service with the request. (ex: services.Greeter and greet)
	//
	// Gets the response, or fails with a *ClientError:
	//   - ClientTransport: the call didn't reach the service, or its response didn't come back.
	//   - ClientService: the service answered with an error.
	Call(ctx context.Context, service, call string, request []byte) ([]byte, error)
}

// FormatTransport is a transport that gives the format of its requests and its responses.
type FormatTransport interface {
	Transport

	// Format gets the format of the requests and the responses.
	Format() Format
}

// errUnsupportedFormat is the error of a request in a format the runtime doesn't have.
var errUnsupportedFormat = errors.New("unsupported format")

// LocalTransport is a transport that calls a service in this process, with the ctx of each call.
//
// A call of another service is NotFound.
type LocalTransport struct {
	service Service

	// format is the format of the requests and the responses.
	format Format
}

// NewLocalTransport creates a new [LocalTransport] of the service, in the binary format.
func NewLocalTransport(service Service) *LocalTransport {
	return &LocalTransport{service: service}
}

// WithFormat gets a copy of the transport that calls in the format.
func (t *LocalTransport) WithFormat(format Format) *LocalTransport {
	return &LocalTransport{service: t.service, format: format}
}

// Format gets the format of the requests and the responses.
func (t *LocalTransport) Format() Format {
	return t.format
}

// Call calls the call of the service with the request, in the format of the transport.
//
// An error of the service is a ClientService error, with the error of the call as it is.
func (t *LocalTransport) Call(
	ctx context.Context,
	service, call string,
	request []byte,
) ([]byte, error) {
	if service != t.service.Name() {
		notFound := &ServiceError{Reason: ReasonNotFound}
		return nil, &ClientError{Kind: ClientService, Err: notFound}
	}
	response, err := t.service.Handle(ctx, call, t.format, request)
	if err != nil {
		return nil, &ClientError{Kind: ClientService, Err: err}
	}
	return response, nil
}

// MakeCall makes the call of the service through the transport, with the fns of its values.
//
// It fails with a *ClientError:
//   - ClientInvalidRequest: the request can't be encoded.
//   - ClientTransport or ClientService: the error of the transport.
//   - ClientInvalidResponse: the response isn't a valid value of the type.
//
// The fns encode the request and decode the response, in binary and in JSON.
// The request and the response are in the format of the transport.
// An error of the transport that isn't a *ClientError is a ClientTransport error.
func MakeCall[T any](
	ctx context.Context,
	transport Transport,
	service, call string,
	encode func(e *Encoder),
	encodeJSON func(w *JSONWriter),
	decode func(b []byte, resp *T) error,
	decodeJSON func(r *JSONReader, resp *T),
) (T, error) {
	var zero T
	format := FormatBinary
	if t, ok := transport.(FormatTransport); ok {
		format = t.Format()
	}
	request, err := encodeRequest(format, encode, encodeJSON)
	if err != nil {
		return zero, &ClientError{Kind: ClientInvalidRequest, Err: err}
	}
	response, err := transport.Call(ctx, service, call, request)
	var clientErr *ClientError
	if errors.As(err, &clientErr) {
		return zero, err
	} else if err != nil {
		return zero, &ClientError{Kind: ClientTransport, Err: err}
	}
	var resp T
	if format == FormatJSON {
		r := NewJSONReader(response)
		decodeJSON(&r, &resp)
		err = r.Finish()
	} else {
		err = decode(response, &resp)
	}
	if err != nil {
		return zero, &ClientError{Kind: ClientInvalidResponse, Err: err}
	}
	return resp, nil
}

// encodeRequest encodes the request of a call in the format, with the fns that encode the type.
func encodeRequest(
	format Format,
	encode func(e *Encoder),
	encodeJSON func(w *JSONWriter),
) ([]byte, error) {
	switch format {
	case FormatBinary:
		e := NewEncoder(nil)
		encode(&e)
		return e.Finish(nil)
	case FormatJSON:
		w := NewJSONWriter(nil)
		encodeJSON(&w)
		return w.Finish(nil)
	}
	return nil, errUnsupportedFormat
}
