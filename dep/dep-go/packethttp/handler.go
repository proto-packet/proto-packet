// Package packethttp serves and calls the services of the ProtoPacket runtime over HTTP, with
// net/http.
//
// It is a package of its own, so a program that doesn't use HTTP doesn't link net/http.
package packethttp

import (
	"context"
	"errors"
	"io"
	"net/http"
	"strings"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// formatParam is the query parameter with the name of the format of a call.
const formatParam = "fmt"

// DefaultBodyLimit is the most bytes of a request that Handler reads, which is axum's default.
const DefaultBodyLimit = 2 << 20

// Authorizer authorizes a call of a service with its request. Gets the ctx the call runs with.
//
//   - The ctx is the context of the request, so the ctx it gets is usually made from it.
//   - It fails, like with Unauthorized or Forbidden, if the call isn't authorized.
//   - It runs before the request is read, so a call that isn't authorized isn't decoded.
type Authorizer func(
	ctx context.Context,
	service, call string,
	r *http.Request,
) (context.Context, error)

// Handler creates the HTTP handler of the service, which authorizes every call.
//
//   - Each call is a POST to /{name}/{call}. (ex: /services.Greeter/greet)
//   - The request is the body, and so is the response.
//   - The Content-Type of the request is the format of the request and the response.
//   - The fmt query parameter is the format when it is given. (ex: ?fmt=json)
//   - The format is binary without either.
//   - A format that isn't supported is UnsupportedMediaType.
//   - An error is its HTTP status, with its reason phrase and its message as the body.
//   - An error that isn't a *protopacket.ServiceError is InternalServerError, without its message.
//   - A request of more than DefaultBodyLimit bytes is 413 Content Too Large.
//   - The body of a refused call is read up to the limit and dropped, before the response.
func Handler(service protopacket.Service) http.Handler {
	return HandlerWithBodyLimit(service, DefaultBodyLimit)
}

// HandlerWithBodyLimit creates the HTTP handler of the service, like Handler, with the limit as
// the most bytes of a request.
func HandlerWithBodyLimit(service protopacket.Service, limit int64) http.Handler {
	return AuthorizedHandlerWithBodyLimit(service, authorizeAll, limit)
}

// AuthorizedHandler creates the HTTP handler of the service, like Handler, with the authorizer.
//
//   - A call is authorized first, then a format that isn't supported is UnsupportedMediaType.
//   - The call runs with the ctx that the authorizer gets.
func AuthorizedHandler(service protopacket.Service, authorize Authorizer) http.Handler {
	return AuthorizedHandlerWithBodyLimit(service, authorize, DefaultBodyLimit)
}

// AuthorizedHandlerWithBodyLimit creates the HTTP handler of the service, like AuthorizedHandler.
//
// The limit is the most bytes of a request.
func AuthorizedHandlerWithBodyLimit(
	service protopacket.Service,
	authorize Authorizer,
	limit int64,
) http.Handler {
	h := &handler{
		service:   service,
		authorize: authorize,
		limit:     limit,
		calls:     make(map[string]string),
	}
	for _, call := range service.Calls() {
		h.calls["/"+service.Name()+"/"+call] = call
	}
	return h
}

// authorizeAll is the authorizer that authorizes every call, with the context of its request.
func authorizeAll(ctx context.Context, _, _ string, _ *http.Request) (context.Context, error) {
	return ctx, nil
}

// handler is the HTTP handler of a service.
type handler struct {
	service protopacket.Service

	// authorize authorizes a call, and gets the ctx it runs with.
	authorize Authorizer

	// limit is the most bytes of a request.
	limit int64

	// calls are the calls of the service by their paths.
	calls map[string]string
}

// ServeHTTP handles the call at the path of the request.
func (h *handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	call, ok := h.calls[r.URL.EscapedPath()]
	if !ok {
		h.refuse(w, r, &protopacket.ServiceError{Reason: protopacket.ReasonNotFound})
		return
	}
	if r.Method != http.MethodPost {
		w.Header().Set("Allow", http.MethodPost)
		h.refuse(w, r, &protopacket.ServiceError{Reason: protopacket.ReasonMethodNotAllowed})
		return
	}
	ctx, err := h.authorize(r.Context(), h.service.Name(), call, r)
	if err != nil {
		h.refuse(w, r, err)
		return
	}
	format, ok := callFormat(r)
	if !ok {
		h.refuse(w, r, &protopacket.ServiceError{Reason: protopacket.ReasonUnsupportedMediaType})
		return
	}
	request, err := io.ReadAll(http.MaxBytesReader(w, r.Body, h.limit))
	var tooLarge *http.MaxBytesError
	if errors.As(err, &tooLarge) {
		writeText(w, http.StatusRequestEntityTooLarge, "Content Too Large")
		return
	} else if err != nil {
		writeError(w, &protopacket.ServiceError{Reason: protopacket.ReasonBadRequest})
		return
	}
	response, err := h.service.Handle(ctx, call, format, request)
	if err != nil {
		writeError(w, err)
		return
	}
	w.Header().Set("Content-Type", format.MediaType())
	w.WriteHeader(http.StatusOK)
	w.Write(response)
}

// refuse writes the error of a call, once the body of its request is read up to the limit and
// dropped.
//
//   - The connection of a large body that isn't read is closed, and a client that is still sending
//     the body can get an error of its connection in place of the response.
//   - A client that expects 100 Continue hasn't sent the body.
func (h *handler) refuse(w http.ResponseWriter, r *http.Request, err error) {
	if r.Header.Get("Expect") == "" && r.ContentLength <= h.limit {
		io.Copy(io.Discard, io.LimitReader(r.Body, h.limit))
	}
	writeError(w, err)
}

// callFormat gets the format of a call from the fmt parameter of its query, or its Content-Type.
//
// A parameter of a media type can have bytes that aren't ASCII, so the parameters are cut first.
func callFormat(r *http.Request) (protopacket.Format, bool) {
	if name, ok := queryParam(r.URL.RawQuery, formatParam); ok {
		return protopacket.FormatFromName(name)
	}
	if contentType := r.Header.Values("Content-Type"); len(contentType) > 0 {
		if len(contentType) > 1 {
			return protopacket.FormatBinary, false
		}
		mediaType, _, _ := strings.Cut(contentType[0], ";")
		if !isASCII(mediaType) {
			return protopacket.FormatBinary, false
		}
		return protopacket.FormatFromMediaType(mediaType)
	}
	return protopacket.FormatBinary, true
}

// queryParam gets the value of the first parameter of the raw query with the name.
func queryParam(query, name string) (string, bool) {
	for _, param := range strings.Split(query, "&") {
		if value, ok := strings.CutPrefix(param, name+"="); ok {
			return value, true
		}
	}
	return "", false
}

// isASCII checks if each byte of the text is ASCII.
func isASCII(text string) bool {
	for i := 0; i < len(text); i++ {
		if text[i] >= 0x80 {
			return false
		}
	}
	return true
}

// writeError writes the error: its HTTP status, with its reason phrase and its message as the body.
func writeError(w http.ResponseWriter, err error) {
	var serviceErr *protopacket.ServiceError
	if !errors.As(err, &serviceErr) {
		serviceErr = &protopacket.ServiceError{Reason: protopacket.ReasonInternalServerError}
	}
	body := serviceErr.Reason.ReasonPhrase()
	if message, ok := serviceErr.Message.Get(); ok {
		body += ": " + message
	}
	writeText(w, serviceErr.Reason.StatusCode(), body)
}

// writeText writes the status, with the body as plain text.
func writeText(w http.ResponseWriter, status int, body string) {
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	w.WriteHeader(status)
	io.WriteString(w, body)
}
