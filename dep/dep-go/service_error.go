package protopacket

import "strconv"

// ServiceErrorReason is the reason for a service error, which is an HTTP status.
//
// A reason the runtime doesn't have is an InternalServerError.
type ServiceErrorReason uint8

const (
	// ReasonBadRequest is 400 Bad Request.
	ReasonBadRequest ServiceErrorReason = iota + 1

	// ReasonUnauthorized is 401 Unauthorized.
	ReasonUnauthorized

	// ReasonForbidden is 403 Forbidden.
	ReasonForbidden

	// ReasonNotFound is 404 Not Found.
	ReasonNotFound

	// ReasonMethodNotAllowed is 405 Method Not Allowed.
	ReasonMethodNotAllowed

	// ReasonRequestTimeout is 408 Request Timeout.
	ReasonRequestTimeout

	// ReasonConflict is 409 Conflict.
	ReasonConflict

	// ReasonUnsupportedMediaType is 415 Unsupported Media Type.
	ReasonUnsupportedMediaType

	// ReasonTooManyRequests is 429 Too Many Requests.
	ReasonTooManyRequests

	// ReasonInternalServerError is 500 Internal Server Error.
	ReasonInternalServerError

	// ReasonNotImplemented is 501 Not Implemented.
	ReasonNotImplemented

	// ReasonBadGateway is 502 Bad Gateway.
	ReasonBadGateway

	// ReasonServiceUnavailable is 503 Service Unavailable.
	ReasonServiceUnavailable

	// ReasonGatewayTimeout is 504 Gateway Timeout.
	ReasonGatewayTimeout
)

// ReasonFromStatusCode gets the reason with the HTTP status code.
func ReasonFromStatusCode(code int) (ServiceErrorReason, bool) {
	for reason := ReasonBadRequest; reason <= ReasonGatewayTimeout; reason++ {
		if reason.StatusCode() == code {
			return reason, true
		}
	}
	return 0, false
}

// StatusCode gets the HTTP status code.
func (r ServiceErrorReason) StatusCode() int {
	switch r {
	case ReasonBadRequest:
		return 400
	case ReasonUnauthorized:
		return 401
	case ReasonForbidden:
		return 403
	case ReasonNotFound:
		return 404
	case ReasonMethodNotAllowed:
		return 405
	case ReasonRequestTimeout:
		return 408
	case ReasonConflict:
		return 409
	case ReasonUnsupportedMediaType:
		return 415
	case ReasonTooManyRequests:
		return 429
	case ReasonNotImplemented:
		return 501
	case ReasonBadGateway:
		return 502
	case ReasonServiceUnavailable:
		return 503
	case ReasonGatewayTimeout:
		return 504
	default:
		return 500
	}
}

// ReasonPhrase gets the HTTP reason phrase. (ex: Not Found)
func (r ServiceErrorReason) ReasonPhrase() string {
	switch r {
	case ReasonBadRequest:
		return "Bad Request"
	case ReasonUnauthorized:
		return "Unauthorized"
	case ReasonForbidden:
		return "Forbidden"
	case ReasonNotFound:
		return "Not Found"
	case ReasonMethodNotAllowed:
		return "Method Not Allowed"
	case ReasonRequestTimeout:
		return "Request Timeout"
	case ReasonConflict:
		return "Conflict"
	case ReasonUnsupportedMediaType:
		return "Unsupported Media Type"
	case ReasonTooManyRequests:
		return "Too Many Requests"
	case ReasonNotImplemented:
		return "Not Implemented"
	case ReasonBadGateway:
		return "Bad Gateway"
	case ReasonServiceUnavailable:
		return "Service Unavailable"
	case ReasonGatewayTimeout:
		return "Gateway Timeout"
	default:
		return "Internal Server Error"
	}
}

// String gets the status code and the reason phrase. (ex: 404 Not Found)
func (r ServiceErrorReason) String() string {
	return strconv.Itoa(r.StatusCode()) + " " + r.ReasonPhrase()
}

// ServiceError is an error of a call of a service.
type ServiceError struct {
	// Reason is the HTTP status of the error.
	Reason ServiceErrorReason

	// Message says more than the reason. (ex: why a request is bad)
	Message Option[string]
}

// Error gets the text of the error: the reason, and the message after it when there is one.
func (e *ServiceError) Error() string {
	if message, ok := e.Message.Get(); ok {
		return e.Reason.String() + ": " + message
	}
	return e.Reason.String()
}
