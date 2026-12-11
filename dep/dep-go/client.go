package protopacket

import (
	"context"
	"errors"
)

// Transport sends the calls of a client to their service, & gets their responses.
//
// The request & the response are binary.
// The generated client of a Greeter is a *GreeterClient, which NewGreeterClient creates with a transport.
type Transport interface {
	// Call calls the call of the service with the request. (ex: services.Greeter & greet)
	//
	// Gets the response, or fails with a *ClientError:
	//   - ClientTransport: the call didn't reach the service, or its response didn't come back.
	//   - ClientService: the service answered with an error.
	Call(ctx context.Context, service, call string, request []byte) ([]byte, error)
}

// LocalTransport is a transport that calls a service in this process, with the ctx of each call.
//
// A call of another service is NotFound.
type LocalTransport struct {
	service Service
}

// NewLocalTransport creates a new [LocalTransport] of the service.
func NewLocalTransport(service Service) *LocalTransport {
	return &LocalTransport{service: service}
}

// Call calls the call of the service with the request, in the binary format.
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
	response, err := t.service.Handle(ctx, call, FormatBinary, request)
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
// The fns encode the request & decode the response.
// An error of the transport that isn't a *ClientError is a ClientTransport error.
func MakeCall[T any](
	ctx context.Context,
	transport Transport,
	service, call string,
	encode func(e *Encoder),
	decode func(b []byte, resp *T) error,
) (T, error) {
	var zero T
	e := NewEncoder(nil)
	encode(&e)
	request, err := e.Finish(nil)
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
	if err := decode(response, &resp); err != nil {
		return zero, &ClientError{Kind: ClientInvalidResponse, Err: err}
	}
	return resp, nil
}
