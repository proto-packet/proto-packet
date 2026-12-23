package protopacket

// ClientErrorKind is the reason a call of a client fails.
type ClientErrorKind uint8

const (
	// ClientInvalidRequest is a request that can't be encoded.
	ClientInvalidRequest ClientErrorKind = iota + 1

	// ClientTransport is a call that didn't reach the service, or whose response didn't come back.
	ClientTransport

	// ClientService is a call that the service answered with an error.
	ClientService

	// ClientInvalidResponse is a response that can't be decoded.
	ClientInvalidResponse
)

// ClientError is an error of a call of a client.
//
// It unwraps to its cause, so errors.As finds the *ServiceError of a ClientService error.
type ClientError struct {
	// Kind is the reason.
	Kind ClientErrorKind

	// Err is the cause: the error of the encoding, of the transport, of the service or of the decoding.
	Err error
}

// Error gets the text of the error: the kind, and the cause after it.
//
// The error of a service is its own text.
func (e *ClientError) Error() string {
	switch e.Kind {
	case ClientInvalidRequest:
		return "invalid request: " + e.Err.Error()
	case ClientTransport:
		return "transport error: " + e.Err.Error()
	case ClientService:
		return e.Err.Error()
	case ClientInvalidResponse:
		return "invalid response: " + e.Err.Error()
	default:
		return "unknown client error: " + e.Err.Error()
	}
}

// Unwrap gets the cause.
func (e *ClientError) Unwrap() error {
	return e.Err
}
