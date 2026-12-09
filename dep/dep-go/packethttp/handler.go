// Package packethttp serves the services of the ProtoPacket runtime over HTTP, with net/http.
//
// It is a package of its own, so a program that doesn't serve HTTP doesn't link net/http.
package packethttp

import (
	"errors"
	"io"
	"net/http"
	"strings"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// formatParam is the query parameter with the name of the format of a call.
const formatParam = "fmt"

// Handler creates the HTTP handler of the service.
//
//   - Each call is a POST to /{name}/{call}. (ex: /services.Greeter/greet)
//   - The request is the body, & so is the response.
//   - The Content-Type of the request is the format of the request & the response.
//   - The fmt query parameter is the format when it is given. (ex: ?fmt=json)
//   - The format is binary without either.
//   - A format that isn't supported is UnsupportedMediaType.
//   - An error is its HTTP status, with its reason phrase & its message as the body.
//   - An error that isn't a *protopacket.ServiceError is InternalServerError, without its message.
//   - The body has no limit, so wrap the handler with http.MaxBytesHandler for one.
func Handler(service protopacket.Service) http.Handler {
	h := &handler{service: service, calls: make(map[string]string)}
	for _, call := range service.Calls() {
		h.calls["/"+service.Name()+"/"+call] = call
	}
	return h
}

// handler is the HTTP handler of a service.
type handler struct {
	service protopacket.Service

	// calls are the calls of the service by their paths.
	calls map[string]string
}

// ServeHTTP handles the call at the path of the request.
func (h *handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	call, ok := h.calls[r.URL.EscapedPath()]
	if !ok {
		writeError(w, &protopacket.ServiceError{Reason: protopacket.ReasonNotFound})
		return
	}
	if r.Method != http.MethodPost {
		w.Header().Set("Allow", http.MethodPost)
		writeError(w, &protopacket.ServiceError{Reason: protopacket.ReasonMethodNotAllowed})
		return
	}
	request, err := io.ReadAll(r.Body)
	if err != nil {
		writeError(w, &protopacket.ServiceError{
			Reason:  protopacket.ReasonBadRequest,
			Message: protopacket.Some(err.Error()),
		})
		return
	}
	format, ok := callFormat(r)
	if !ok {
		writeError(w, &protopacket.ServiceError{Reason: protopacket.ReasonUnsupportedMediaType})
		return
	}
	response, err := h.service.Handle(r.Context(), call, format, request)
	if err != nil {
		writeError(w, err)
		return
	}
	w.Header().Set("Content-Type", format.MediaType())
	w.WriteHeader(http.StatusOK)
	w.Write(response)
}

// callFormat gets the format of a call from the fmt parameter of its query, or its Content-Type.
//
// A parameter of a media type can have bytes that aren't ASCII, so the parameters are cut first.
func callFormat(r *http.Request) (protopacket.Format, bool) {
	if name, ok := queryParam(r.URL.RawQuery, formatParam); ok {
		return protopacket.FormatFromName(name)
	}
	if contentType := r.Header.Values("Content-Type"); len(contentType) > 0 {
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

// writeError writes the error: its HTTP status, with its reason phrase & its message as the body.
func writeError(w http.ResponseWriter, err error) {
	var serviceErr *protopacket.ServiceError
	if !errors.As(err, &serviceErr) {
		serviceErr = &protopacket.ServiceError{Reason: protopacket.ReasonInternalServerError}
	}
	body := serviceErr.Reason.ReasonPhrase()
	if message, ok := serviceErr.Message.Get(); ok {
		body += ": " + message
	}
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	w.WriteHeader(serviceErr.Reason.StatusCode())
	io.WriteString(w, body)
}
