package tests

import (
	"bufio"
	"bytes"
	"context"
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"slices"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/dep/dep-go/packethttp"
	"github.com/proto-packet/proto-packet/test/test-go/schema/enums/colors"
	"github.com/proto-packet/proto-packet/test/test-go/schema/services"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/nested"
	subservices "github.com/proto-packet/proto-packet/test/test-go/schema/sub_services"
)

// testGreeter is the greeter of the tests.
type testGreeter struct{}

func (testGreeter) Greet(
	_ context.Context,
	request services.GreetRequest,
) (services.GreetResponse, error) {
	name, ok := request.Name.Get()
	if !ok {
		return services.GreetResponse{}, &protopacket.ServiceError{
			Reason: protopacket.ReasonBadRequest,
		}
	}
	return services.GreetResponse{Greeting: protopacket.Some("Hello, " + name + "!")}, nil
}

func (testGreeter) Step(_ context.Context, request nested.Point) (nested.Point, error) {
	return nested.Point{X: request.X + 1, Y: request.Y + 1}, nil
}

func (testGreeter) Color(
	_ context.Context,
	request uint16,
) (protopacket.Option[colors.Color], error) {
	if request == 0 {
		return protopacket.None[colors.Color](), nil
	}
	return protopacket.Some(colors.Color(request)), nil
}

func (testGreeter) Sum(_ context.Context, request []uint32) (uint64, error) {
	var sum uint64
	for _, n := range request {
		sum += uint64(n)
	}
	return sum, nil
}

// failingGreeter is a greeter whose greetings fail with the error.
type failingGreeter struct {
	testGreeter
	err error
}

func (g failingGreeter) Greet(
	context.Context,
	services.GreetRequest,
) (services.GreetResponse, error) {
	return services.GreetResponse{}, g.err
}

// testNames is the service with calls named like keywords and like the methods of its wrapper.
type testNames struct{}

func (testNames) Type(_ context.Context, request uint32) (uint32, error) {
	return request + 1, nil
}

func (testNames) Self(_ context.Context, request uint32) (uint32, error) {
	return request + 2, nil
}

func (testNames) Handle(_ context.Context, request uint32) (uint32, error) {
	return request + 3, nil
}

func (testNames) New(_ context.Context, request uint32) (uint32, error) {
	return request + 4, nil
}

// testItems is the service whose prices are 100 times the numbers of its items.
type testItems struct{}

func (testItems) Price(_ context.Context, request uint32) (uint64, error) {
	return uint64(request) * 100, nil
}

// testCarts is the service whose carts have one more item than their numbers.
type testCarts struct{}

func (testCarts) Count(_ context.Context, request uint32) (uint32, error) {
	return request + 1, nil
}

// testSilent is the service without calls.
type testSilent struct{}

// keyContext is the context key of the number that the calls of addingNames add to a request.
type keyContext struct{}

// addingNames is the service whose calls add the number in their ctx to a request.
type addingNames struct{}

func (addingNames) Type(ctx context.Context, request uint32) (uint32, error) {
	return request + ctx.Value(keyContext{}).(uint32), nil
}

func (addingNames) Self(ctx context.Context, request uint32) (uint32, error) {
	return request + ctx.Value(keyContext{}).(uint32), nil
}

func (addingNames) Handle(ctx context.Context, request uint32) (uint32, error) {
	return request + ctx.Value(keyContext{}).(uint32), nil
}

func (addingNames) New(ctx context.Context, request uint32) (uint32, error) {
	return request + ctx.Value(keyContext{}).(uint32), nil
}

// numberKeys is the authorizer whose key is the number that it puts in the ctx.
//
// The new call needs a key of at least 100.
func numberKeys(t *testing.T) packethttp.Authorizer {
	return func(
		ctx context.Context,
		service, call string,
		r *http.Request,
	) (context.Context, error) {
		if service != "services.Names" {
			t.Errorf("service: %s", service)
		}
		key, err := strconv.ParseUint(r.Header.Get("Authorization"), 10, 32)
		if err != nil {
			return nil, &protopacket.ServiceError{Reason: protopacket.ReasonUnauthorized}
		}
		if call == "new" && key < 100 {
			return nil, &protopacket.ServiceError{Reason: protopacket.ReasonForbidden}
		}
		return context.WithValue(ctx, keyContext{}, uint32(key)), nil
	}
}

// fixedTransport is the transport that answers every call with the same response or error, in its format.
type fixedTransport struct {
	format   protopacket.Format
	response []byte
	err      error
}

func (t fixedTransport) Format() protopacket.Format {
	return t.format
}

func (t fixedTransport) Call(context.Context, string, string, []byte) ([]byte, error) {
	return t.response, t.err
}

// handle handles the call with the binary request with the service.
func handle(service protopacket.Service, call string, request []byte) ([]byte, error) {
	return service.Handle(context.Background(), call, protopacket.FormatBinary, request)
}

// handleJSON handles the call with the JSON request with the service. Gets the JSON response.
func handleJSON(service protopacket.Service, call, request string) (string, error) {
	ctx := context.Background()
	response, err := service.Handle(ctx, call, protopacket.FormatJSON, []byte(request))
	return string(response), err
}

// reason gets the reason of the service error of the error, or 0 when it isn't one.
func reason(err error) protopacket.ServiceErrorReason {
	var serviceErr *protopacket.ServiceError
	if errors.As(err, &serviceErr) {
		return serviceErr.Reason
	}
	return 0
}

// checkServiceError checks that the error of the call is the service error.
func checkServiceError(t *testing.T, call string, err error, want protopacket.ServiceError) {
	t.Helper()
	var serviceErr *protopacket.ServiceError
	if !errors.As(err, &serviceErr) || *serviceErr != want {
		t.Errorf("%s: %v, want %v", call, err, &want)
	}
}

// checkClientKind checks that the error of the call is a client error of the kind.
func checkClientKind(t *testing.T, call string, err error, kind protopacket.ClientErrorKind) {
	t.Helper()
	var clientErr *protopacket.ClientError
	if !errors.As(err, &clientErr) || clientErr.Kind != kind {
		t.Errorf("%s: %v, want kind %d", call, err, kind)
	}
}

// checkClientReason checks that the error of the call is a service error with the reason.
func checkClientReason(t *testing.T, call string, err error, want protopacket.ServiceErrorReason) {
	t.Helper()
	checkClientKind(t, call, err, protopacket.ClientService)
	if reason(err) != want {
		t.Errorf("%s: %v, want %v", call, err, want)
	}
}

// post posts the request to the path of the handler, with the content type when it isn't empty.
//
// Gets the status, the content type and the body.
func post(handler http.Handler, path, contentType string, request []byte) (int, string, string) {
	r := httptest.NewRequest(http.MethodPost, path, bytes.NewReader(request))
	if contentType != "" {
		r.Header.Set("Content-Type", contentType)
	}
	w := httptest.NewRecorder()
	handler.ServeHTTP(w, r)
	return w.Code, w.Header().Get("Content-Type"), w.Body.String()
}

// postWithKey posts the request to the path of the handler, with the key when it isn't empty.
//
// Gets the status and the body.
func postWithKey(handler http.Handler, path, key string, request []byte) (int, string) {
	r := httptest.NewRequest(http.MethodPost, path, bytes.NewReader(request))
	if key != "" {
		r.Header.Set("Authorization", key)
	}
	w := httptest.NewRecorder()
	handler.ServeHTTP(w, r)
	return w.Code, w.Body.String()
}

// TestServiceNames checks the names of the services and of their calls.
func TestServiceNames(t *testing.T) {
	greeter := services.NewGreeterService(testGreeter{})
	if name := greeter.Name(); name != "services.Greeter" {
		t.Errorf("name: %s", name)
	}
	if calls := greeter.Calls(); !slices.Equal(calls, []string{"greet", "step", "color", "sum"}) {
		t.Errorf("calls: %v", calls)
	}
	names := services.NewNamesService(testNames{})
	if calls := names.Calls(); !slices.Equal(calls, []string{"type", "self", "handle", "new"}) {
		t.Errorf("calls: %v", calls)
	}
	if calls := services.NewSilentService(testSilent{}).Calls(); len(calls) != 0 {
		t.Errorf("calls: %v", calls)
	}
}

// TestServiceCalls checks calls with binary requests and responses.
func TestServiceCalls(t *testing.T) {
	service := services.NewGreeterService(testGreeter{})

	request := services.GreetRequest{Name: protopacket.Some("Ada")}
	response, err := handle(service, "greet", encode(t, &request))
	var greeting services.GreetResponse
	if err != nil || greeting.UnmarshalBinary(response) != nil {
		t.Fatalf("greet %x: %v", response, err)
	}
	if greeting.Greeting != protopacket.Some("Hello, Ada!") {
		t.Errorf("greeting: %v", greeting.Greeting)
	}

	response, err = handle(service, "step", []byte{1, 0, 0, 0, 2, 0, 0, 0})
	var point nested.Point
	if err != nil || point.UnmarshalBinary(response) != nil || point != (nested.Point{X: 2, Y: 3}) {
		t.Errorf("step %x: %v", response, err)
	}

	// a response is any type, like a request: an optional enum is its tag number, or zero
	for _, tag := range [][]byte{{2, 0}, {0, 0}} {
		response, err := handle(service, "color", tag)
		if err != nil || !bytes.Equal(response, tag) {
			t.Errorf("color %x: %x, %v", tag, response, err)
		}
	}

	// a list is its elements
	response, err = handle(service, "sum", []byte{1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0})
	if err != nil || !bytes.Equal(response, binary.LittleEndian.AppendUint64(nil, 6)) {
		t.Errorf("sum: %x, %v", response, err)
	}
}

// TestServiceErrorReasons checks that each reason is an HTTP status, which it is shown as.
//
// An error with the reason is answered with the status, and with the message after its phrase.
func TestServiceErrorReasons(t *testing.T) {
	reasons := []protopacket.ServiceErrorReason{
		protopacket.ReasonBadRequest,
		protopacket.ReasonUnauthorized,
		protopacket.ReasonForbidden,
		protopacket.ReasonNotFound,
		protopacket.ReasonMethodNotAllowed,
		protopacket.ReasonRequestTimeout,
		protopacket.ReasonConflict,
		protopacket.ReasonUnsupportedMediaType,
		protopacket.ReasonTooManyRequests,
		protopacket.ReasonInternalServerError,
		protopacket.ReasonNotImplemented,
		protopacket.ReasonBadGateway,
		protopacket.ReasonServiceUnavailable,
		protopacket.ReasonGatewayTimeout,
	}
	greeting := encode(t, &services.GreetRequest{})
	for _, reason := range reasons {
		code := reason.StatusCode()
		phrase := http.StatusText(code)
		status := fmt.Sprintf("%d %s", code, phrase)
		if reason.ReasonPhrase() != phrase || reason.String() != status {
			t.Errorf("%d: %s, %s", code, reason.ReasonPhrase(), reason)
		}

		// a message says more than the reason
		err := &protopacket.ServiceError{Reason: reason}
		if err.Error() != status {
			t.Errorf("%d: %s", code, err)
		}
		err.Message = protopacket.Some("why")
		if err.Error() != status+": why" {
			t.Errorf("%d: %s", code, err)
		}
		handler := packethttp.Handler(services.NewGreeterService(failingGreeter{err: err}))
		found, _, body := post(handler, "/services.Greeter/greet", "", greeting)
		if found != code || body != phrase+": why" {
			t.Errorf("%d: %d %s", code, found, body)
		}
	}

	// a reason the runtime doesn't have is an internal server error
	if reason := protopacket.ServiceErrorReason(0); reason.String() != "500 Internal Server Error" {
		t.Errorf("0: %s", reason)
	}
}

// TestServiceErrors checks the calls that fail.
func TestServiceErrors(t *testing.T) {
	service := services.NewGreeterService(testGreeter{})
	notFound := protopacket.ServiceError{Reason: protopacket.ReasonNotFound}
	badRequest := protopacket.ServiceError{Reason: protopacket.ReasonBadRequest}

	// a call the service doesn't have
	_, err := handle(service, "missing", nil)
	checkServiceError(t, "missing", err, notFound)

	// a request that isn't valid for the call, with the reason it isn't as the message
	_, err = handle(service, "step", []byte{1, 2, 3})
	checkServiceError(t, "step", err, protopacket.ServiceError{
		Reason:  protopacket.ReasonBadRequest,
		Message: protopacket.Some("expected at least 8 bytes, got 3"),
	})
	_, err = handle(service, "greet", []byte{0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xFF})
	if reason(err) != protopacket.ReasonBadRequest {
		t.Errorf("greet: %v", err)
	}

	// an error of the call itself, as it is
	greeting := encode(t, &services.GreetRequest{})
	_, err = handle(service, "greet", greeting)
	checkServiceError(t, "greet", err, badRequest)
	failure := errors.New("failure")
	_, err = handle(services.NewGreeterService(failingGreeter{err: failure}), "greet", greeting)
	if err != failure {
		t.Errorf("greet: %v", err)
	}

	_, err = handle(services.NewSilentService(testSilent{}), "anything", nil)
	checkServiceError(t, "anything", err, notFound)
}

// TestServiceJSONCalls checks calls with JSON requests and responses.
func TestServiceJSONCalls(t *testing.T) {
	service := services.NewGreeterService(testGreeter{})

	// the request and the response are in their JSON forms
	for _, c := range []struct{ call, request, response string }{
		{"greet", `{"name":"Ada"}`, `{"greeting":"Hello, Ada!"}`},
		{"step", `{"x":1,"y":2}`, `{"x":2,"y":3}`},
		{"color", "2", `"Green"`},
		{"color", "0", "null"},
		// a u64 is text
		{"sum", "[1,2,3]", `"6"`},
	} {
		response, err := handleJSON(service, c.call, c.request)
		if err != nil || response != c.response {
			t.Errorf("%s %s: %s, %v", c.call, c.request, response, err)
		}
	}

	// a request that isn't a value of the type
	for _, c := range []struct{ call, request string }{{"step", `{"x":1}`}, {"sum", "{"}} {
		_, err := handleJSON(service, c.call, c.request)
		if reason(err) != protopacket.ReasonBadRequest {
			t.Errorf("%s %s: %v", c.call, c.request, err)
		}
	}
}

// TestServiceJSONFloats checks that a float is read as the nearest one.
//
// So it reads back from the JSON it is written as.
func TestServiceJSONFloats(t *testing.T) {
	value := 6.55e78
	var read float64
	writeJSON := func(w *protopacket.JSONWriter) { w.Float64(value) }
	readJSON := func(r *protopacket.JSONReader) { read = r.Float64() }
	text, err := protopacket.EncodeResponse(protopacket.FormatJSON, nil, writeJSON)
	if err != nil {
		t.Fatal(err)
	}
	err = protopacket.DecodeRequest(protopacket.FormatJSON, text, nil, readJSON)
	if err != nil || read != value {
		t.Errorf("%s: %v, %v", text, read, err)
	}
}

// TestServiceFormats checks the formats, by their names and by their media types.
func TestServiceFormats(t *testing.T) {
	var zero protopacket.Format
	if zero != protopacket.FormatBinary {
		t.Errorf("default: %d", zero)
	}
	for _, format := range []protopacket.Format{protopacket.FormatBinary, protopacket.FormatJSON} {
		if found, ok := protopacket.FormatFromName(format.Name()); !ok || found != format {
			t.Errorf("%s: %d", format.Name(), found)
		}
		if found, ok := protopacket.FormatFromMediaType(format.MediaType()); !ok || found != format {
			t.Errorf("%s: %d", format.MediaType(), found)
		}
	}
	if found, ok := protopacket.FormatFromName("yml"); ok {
		t.Errorf("yml: %d", found)
	}
	mediaType := "Application/JSON; charset=utf-8"
	if found, ok := protopacket.FormatFromMediaType(mediaType); !ok || found != protopacket.FormatJSON {
		t.Errorf("%s: %d", mediaType, found)
	}

	// only the case of ASCII letters is ignored, so a long `s` isn't an `s`
	for _, mediaType := range []string{"text/plain", "application/octet-ſtream"} {
		if found, ok := protopacket.FormatFromMediaType(mediaType); ok {
			t.Errorf("%s: %d", mediaType, found)
		}
	}

	// a format the runtime doesn't have isn't supported
	unknown := protopacket.Format(2)
	if name, mediaType := unknown.Name(), unknown.MediaType(); name != "" || mediaType != "" {
		t.Errorf("unknown: %s, %s", name, mediaType)
	}
	service := services.NewGreeterService(testGreeter{})
	_, err := service.Handle(context.Background(), "step", unknown, make([]byte, 8))
	if reason(err) != protopacket.ReasonUnsupportedMediaType {
		t.Errorf("decode: %v", err)
	}
	_, err = protopacket.EncodeResponse(unknown, nil, nil)
	if reason(err) != protopacket.ReasonUnsupportedMediaType {
		t.Errorf("encode: %v", err)
	}
}

// TestServiceCallsNamedLikeKeywords checks the calls named like keywords and like methods.
func TestServiceCallsNamedLikeKeywords(t *testing.T) {
	service := services.NewNamesService(testNames{})
	for _, c := range []struct {
		call     string
		response uint32
	}{{"type", 2}, {"self", 3}, {"handle", 4}, {"new", 5}} {
		response, err := handle(service, c.call, []byte{1, 0, 0, 0})
		want := binary.LittleEndian.AppendUint32(nil, c.response)
		if err != nil || !bytes.Equal(response, want) {
			t.Errorf("%s: %x, %v", c.call, response, err)
		}
	}
}

// serviceVector is a call of a test service, which the test project of each language checks.
//
// A binary request or response is hex, and a JSON one is its text.
type serviceVector struct {
	Service  string  `json:"service"`
	Call     string  `json:"call"`
	Format   string  `json:"format"`
	Request  string  `json:"request"`
	Response *string `json:"response"`
	Status   int     `json:"status"`
}

// readServiceVectors reads the calls of the test services that every language shares.
func readServiceVectors(t *testing.T) []serviceVector {
	t.Helper()
	file, err := os.Open("../../vectors/services.jsonl")
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	var vectors []serviceVector
	scanner := bufio.NewScanner(file)
	for scanner.Scan() {
		var v serviceVector
		if err := json.Unmarshal(scanner.Bytes(), &v); err != nil {
			t.Fatal(err)
		}
		vectors = append(vectors, v)
	}
	if err := scanner.Err(); err != nil {
		t.Fatal(err)
	}
	return vectors
}

// vectorBytes gets the bytes of the text of a vector in the format.
func vectorBytes(t *testing.T, format protopacket.Format, text string) []byte {
	t.Helper()
	if format == protopacket.FormatBinary {
		return unhex(t, text)
	}
	return []byte(text)
}

// TestServiceVectors checks each call of the test services: its response or its status.
func TestServiceVectors(t *testing.T) {
	testServices := map[string]protopacket.Service{
		"services.Greeter": services.NewGreeterService(testGreeter{}),
		"services.Names":   services.NewNamesService(testNames{}),
		"services.Silent":  services.NewSilentService(testSilent{}),
	}
	vectors := readServiceVectors(t)
	if len(vectors) == 0 {
		t.Fatal("no vectors")
	}
	for i, v := range vectors {
		service, ok := testServices[v.Service]
		format, known := protopacket.FormatFromName(v.Format)
		if !ok || !known {
			t.Errorf("line %d: no service %s or format %s", i+1, v.Service, v.Format)
			continue
		}
		request := vectorBytes(t, format, v.Request)
		response, err := service.Handle(context.Background(), v.Call, format, request)
		switch {
		case v.Response == nil:
			if err == nil || reason(err).StatusCode() != v.Status {
				t.Errorf("line %d: %x, %v, want %d", i+1, response, err, v.Status)
			}
		case err != nil:
			t.Errorf("line %d: %v", i+1, err)
		case !bytes.Equal(response, vectorBytes(t, format, *v.Response)):
			t.Errorf("line %d: %x, want %s", i+1, response, *v.Response)
		}
	}
}

// TestServiceRoutes checks the calls of a service over HTTP.
func TestServiceRoutes(t *testing.T) {
	handler := packethttp.Handler(services.NewGreeterService(testGreeter{}))

	point := encode(t, &nested.Point{X: 5, Y: 6})
	status, _, body := post(handler, "/services.Greeter/step", "", point)
	var stepped nested.Point
	if status != http.StatusOK || stepped.UnmarshalBinary([]byte(body)) != nil {
		t.Errorf("step: %d %x", status, body)
	} else if stepped != (nested.Point{X: 6, Y: 7}) {
		t.Errorf("step: %+v", stepped)
	}

	// an error is its status, with its reason phrase and its message as the body
	status, _, body = post(handler, "/services.Greeter/step", "", []byte{1})
	if status != http.StatusBadRequest || body != "Bad Request: expected at least 8 bytes, got 1" {
		t.Errorf("step: %d %s", status, body)
	}
	status, _, _ = post(handler, "/services.Greeter/missing", "", nil)
	if status != http.StatusNotFound {
		t.Errorf("missing: %d", status)
	}

	// another method on the path of a call
	w := httptest.NewRecorder()
	handler.ServeHTTP(w, httptest.NewRequest(http.MethodGet, "/services.Greeter/step", nil))
	if w.Code != http.StatusMethodNotAllowed || w.Header().Get("Allow") != http.MethodPost {
		t.Errorf("get: %d", w.Code)
	}

	// an error that isn't a service error is an internal server error, without its message
	failing := services.NewGreeterService(failingGreeter{err: errors.New("failure")})
	greeting := encode(t, &services.GreetRequest{})
	status, _, body = post(packethttp.Handler(failing), "/services.Greeter/greet", "", greeting)
	if status != http.StatusInternalServerError || body != "Internal Server Error" {
		t.Errorf("greet: %d %s", status, body)
	}
}

// TestServiceRouteBodyLimits checks the most bytes of a request of a call over HTTP.
func TestServiceRouteBodyLimits(t *testing.T) {
	service := services.NewGreeterService(testGreeter{})
	const path = "/services.Greeter/step"
	point := encode(t, &nested.Point{X: 5, Y: 6})

	// a request of the limit is read, and a longer one is Content Too Large
	limited := packethttp.HandlerWithBodyLimit(service, int64(len(point)))
	if status, _, _ := post(limited, path, "", point); status != http.StatusOK {
		t.Errorf("limit: %d", status)
	}
	status, _, body := post(limited, path, "", append(point, 0))
	if status != http.StatusRequestEntityTooLarge || body != "Content Too Large" {
		t.Errorf("over the limit: %d %s", status, body)
	}

	// the default limit
	handler := packethttp.Handler(service)
	status, _, _ = post(handler, path, "", make([]byte, packethttp.DefaultBodyLimit+1))
	if status != http.StatusRequestEntityTooLarge {
		t.Errorf("over the default limit: %d", status)
	}
}

// TestServiceRouteFormats checks the formats of the calls of a service over HTTP.
func TestServiceRouteFormats(t *testing.T) {
	handler := packethttp.Handler(services.NewGreeterService(testGreeter{}))
	const path = "/services.Greeter/step"
	point := encode(t, &nested.Point{X: 5, Y: 6})
	stepped := string([]byte{6, 0, 0, 0, 7, 0, 0, 0})
	jsonPoint := []byte(`{"x":5,"y":6}`)

	// the fmt query parameter is the format, which is binary without it
	for _, c := range []struct {
		query       string
		request     []byte
		contentType string
		response    string
	}{
		{"", point, "application/octet-stream", stepped},
		{"?fmt=binary", point, "application/octet-stream", stepped},
		{"?fmt=json", jsonPoint, "application/json", `{"x":6,"y":7}`},
		{"?a=b&fmt=json", jsonPoint, "application/json", `{"x":6,"y":7}`},
	} {
		status, contentType, body := post(handler, path+c.query, "", c.request)
		if status != http.StatusOK || contentType != c.contentType || body != c.response {
			t.Errorf("query %s: %d %s %x", c.query, status, contentType, body)
		}
	}

	// a format that isn't supported
	for _, query := range []string{"?fmt=yml", "?fmt="} {
		status, _, body := post(handler, path+query, "", jsonPoint)
		if status != http.StatusUnsupportedMediaType || body != "Unsupported Media Type" {
			t.Errorf("query %s: %d %s", query, status, body)
		}
	}

	// the content type is the format without the fmt parameter, which is used first
	// its parameters are ignored, even with a byte that isn't ASCII
	for _, c := range []struct {
		query       string
		contentType string
		request     []byte
		status      int
	}{
		{"", "application/json", jsonPoint, http.StatusOK},
		{"", "application/octet-stream", point, http.StatusOK},
		{"?fmt=binary", "application/json", point, http.StatusOK},
		{"", "text/plain", jsonPoint, http.StatusUnsupportedMediaType},
		{"", "Application/JSON ; charset=utf-8", jsonPoint, http.StatusOK},
		{"", "application/json; title=\xFF", jsonPoint, http.StatusOK},
		{"", "application/json\xFF", jsonPoint, http.StatusUnsupportedMediaType},
	} {
		status, _, _ := post(handler, path+c.query, c.contentType, c.request)
		if status != c.status {
			t.Errorf("query %s, content type %q: %d", c.query, c.contentType, status)
		}
	}

	// a JSON request that isn't valid
	if status, _, _ := post(handler, path+"?fmt=json", "", point); status != http.StatusBadRequest {
		t.Errorf("JSON: %d", status)
	}
}

// TestServiceRouteAuthorization checks the calls of a service over HTTP with an authorizer.
func TestServiceRouteAuthorization(t *testing.T) {
	handler := packethttp.AuthorizedHandler(services.NewNamesService(addingNames{}), numberKeys(t))
	one := binary.LittleEndian.AppendUint32(nil, 1)

	// the ctx of a call is from its authorizer, which gets the call
	for _, c := range []struct {
		call   string
		key    string
		status int
		body   string
	}{
		{"type", "10", http.StatusOK, string(binary.LittleEndian.AppendUint32(nil, 11))},
		{"new", "100", http.StatusOK, string(binary.LittleEndian.AppendUint32(nil, 101))},
		{"type", "", http.StatusUnauthorized, "Unauthorized"},
		{"type", "ten", http.StatusUnauthorized, "Unauthorized"},
		{"new", "10", http.StatusForbidden, "Forbidden"},
		{"missing", "10", http.StatusNotFound, "Not Found"},
	} {
		status, body := postWithKey(handler, "/services.Names/"+c.call, c.key, one)
		if status != c.status || body != c.body {
			t.Errorf("call %s, key %q: %d %x", c.call, c.key, status, body)
		}
	}

	// a call is authorized before its format is checked and its request is read
	for _, path := range []string{"/services.Names/type", "/services.Names/type?fmt=yml"} {
		if status, _ := postWithKey(handler, path, "", []byte{1}); status != http.StatusUnauthorized {
			t.Errorf("%s: %d", path, status)
		}
	}
	status, _ := postWithKey(handler, "/services.Names/type", "10", []byte{1})
	if status != http.StatusBadRequest {
		t.Errorf("authorized: %d", status)
	}
}

// sendParts sends the head of a request and the parts of its body, one after another. Gets the
// response.
func sendParts(t *testing.T, conn net.Conn, head string, parts ...[]byte) (int, string) {
	t.Helper()
	for _, part := range append([][]byte{[]byte(head)}, parts...) {
		if _, err := conn.Write(part); err != nil {
			t.Fatalf("write: %v", err)
		}
		// the server has the time to refuse the call before the next part
		time.Sleep(50 * time.Millisecond)
	}
	response, err := http.ReadResponse(bufio.NewReader(conn), nil)
	if err != nil {
		t.Fatalf("read: %v", err)
	}
	defer response.Body.Close()
	body, err := io.ReadAll(response.Body)
	if err != nil {
		t.Fatalf("read: %v", err)
	}
	return response.StatusCode, string(body)
}

// The body of a refused call is read and dropped, so the client gets the response.
func TestServiceRefusedBodies(t *testing.T) {
	handler := packethttp.AuthorizedHandler(services.NewNamesService(addingNames{}), numberKeys(t))
	server := httptest.NewServer(handler)
	defer server.Close()
	connect := func() net.Conn {
		conn, err := net.Dial("tcp", strings.TrimPrefix(server.URL, "http://"))
		if err != nil {
			t.Fatalf("dial: %v", err)
		}
		conn.SetDeadline(time.Now().Add(10 * time.Second))
		return conn
	}
	start := "POST /services.Names/type HTTP/1.1\r\nHost: test\r\n"

	// the connection is kept for the next call, so the whole body is read
	conn := connect()
	defer conn.Close()
	half := make([]byte, 300_000)
	for range 2 {
		status, body := sendParts(t, conn, start+"Content-Length: 600000\r\n\r\n", half, half)
		if status != 401 || body != "Unauthorized" {
			t.Errorf("got %d %q", status, body)
		}
	}

	// a client that expects 100 Continue hasn't sent the body, and nothing is read of a body whose
	// length is more than the limit
	for _, headers := range []string{
		"Content-Length: 600000\r\nExpect: 100-continue\r\n\r\n",
		"Content-Length: 1000000000\r\n\r\n",
	} {
		conn := connect()
		defer conn.Close()
		status, body := sendParts(t, conn, start+headers)
		if status != 401 || body != "Unauthorized" {
			t.Errorf("%q: got %d %q", headers, status, body)
		}
	}
}

// TestSubServiceClients checks the clients of sub-services, which have the transport of their client.
func TestSubServiceClients(t *testing.T) {
	ctx := context.Background()
	items := protopacket.NewLocalTransport(subservices.NewItemsService(testItems{}))
	shop := subservices.NewShopClient(items)
	names := subservices.NewSubNamesClient(items)
	for _, c := range []struct {
		name   string
		client *subservices.ItemsClient
	}{
		{"items", shop.Items()},
		{"carts.items", shop.Carts().Items()},
		{"transport", names.Transport()},
		{"new", names.New()},
		{"type", names.Type()},
		{"self", names.Self()},
		{"property", names.Property()},
		{"goods", names.Goods()},
	} {
		if price, err := c.client.Price(ctx, 3); err != nil || price != 300 {
			t.Errorf("%s: %d, %v", c.name, price, err)
		}
	}
	_, err := shop.Carts().Count(ctx, 5)
	checkClientReason(t, "count", err, protopacket.ReasonNotFound)

	// a service with calls and a sub-service
	carts := protopacket.NewLocalTransport(subservices.NewCartsService(testCarts{}))
	count, err := subservices.NewShopClient(carts).Carts().Count(ctx, 5)
	if err != nil || count != 6 {
		t.Errorf("count: %d, %v", count, err)
	}

	// a sub-service of another schema file
	greeter := protopacket.NewLocalTransport(services.NewGreeterService(testGreeter{}))
	sum, err := subservices.NewShopClient(greeter).Greeter().Sum(ctx, []uint32{1, 2, 3})
	if err != nil || sum != 6 {
		t.Errorf("sum: %d, %v", sum, err)
	}
}

// TestClients checks the calls of clients through a local transport.
func TestClients(t *testing.T) {
	ctx := context.Background()
	greeter := services.NewGreeterService(testGreeter{})
	client := services.NewGreeterClient(protopacket.NewLocalTransport(greeter))

	greeting, err := client.Greet(ctx, services.GreetRequest{Name: protopacket.Some("Ada")})
	if err != nil || greeting.Greeting != protopacket.Some("Hello, Ada!") {
		t.Errorf("greet: %v, %v", greeting.Greeting, err)
	}
	point, err := client.Step(ctx, nested.Point{X: 1, Y: 2})
	if err != nil || point != (nested.Point{X: 2, Y: 3}) {
		t.Errorf("step: %+v, %v", point, err)
	}
	color, err := client.Color(ctx, 2)
	if err != nil || color != protopacket.Some(colors.ColorGreen) {
		t.Errorf("color 2: %v, %v", color, err)
	}
	color, err = client.Color(ctx, 0)
	if err != nil || color.Valid {
		t.Errorf("color 0: %v, %v", color, err)
	}
	sum, err := client.Sum(ctx, []uint32{1, 2, 3})
	if err != nil || sum != 6 {
		t.Errorf("sum: %d, %v", sum, err)
	}

	// an error of the call
	_, err = client.Greet(ctx, services.GreetRequest{})
	checkClientReason(t, "greet", err, protopacket.ReasonBadRequest)

	// the calls of a client are named like the methods of the interface
	transport := protopacket.NewLocalTransport(services.NewNamesService(testNames{}))
	names := services.NewNamesClient(transport)
	for _, c := range []struct {
		call     string
		method   func(context.Context, uint32) (uint32, error)
		response uint32
	}{
		{"type", names.Type, 2},
		{"self", names.Self, 3},
		{"handle", names.Handle, 4},
		{"new", names.New, 5},
	} {
		if response, err := c.method(ctx, 1); err != nil || response != c.response {
			t.Errorf("%s: %d, %v", c.call, response, err)
		}
	}
}

// TestJSONClients checks the calls of clients in JSON.
func TestJSONClients(t *testing.T) {
	ctx := context.Background()
	greeter := services.NewGreeterService(testGreeter{})
	transport := protopacket.NewLocalTransport(greeter).WithFormat(protopacket.FormatJSON)
	if format := transport.Format(); format != protopacket.FormatJSON {
		t.Errorf("format: %d", format)
	}
	client := services.NewGreeterClient(transport)

	// a call is in the format of the transport
	greeting, err := client.Greet(ctx, services.GreetRequest{Name: protopacket.Some("Ada")})
	if err != nil || greeting.Greeting != protopacket.Some("Hello, Ada!") {
		t.Errorf("greet: %v, %v", greeting.Greeting, err)
	}
	point, err := client.Step(ctx, nested.Point{X: 1, Y: 2})
	if err != nil || point != (nested.Point{X: 2, Y: 3}) {
		t.Errorf("step: %+v, %v", point, err)
	}
	color, err := client.Color(ctx, 2)
	if err != nil || color != protopacket.Some(colors.ColorGreen) {
		t.Errorf("color: %v, %v", color, err)
	}
	sum, err := client.Sum(ctx, []uint32{1, 2, 3})
	if err != nil || sum != 6 {
		t.Errorf("sum: %d, %v", sum, err)
	}
	_, err = client.Greet(ctx, services.GreetRequest{})
	checkClientReason(t, "greet", err, protopacket.ReasonBadRequest)

	// a response that isn't JSON of the type
	fixed := fixedTransport{format: protopacket.FormatJSON, response: []byte(`{"x":1}`)}
	_, err = services.NewGreeterClient(fixed).Step(ctx, nested.Point{X: 1, Y: 2})
	checkClientKind(t, "step", err, protopacket.ClientInvalidResponse)
}

// TestClientErrors checks the calls of clients that fail.
func TestClientErrors(t *testing.T) {
	// a local transport calls with the ctx of each call
	ctx := context.WithValue(context.Background(), keyContext{}, uint32(10))
	transport := protopacket.NewLocalTransport(services.NewNamesService(addingNames{}))
	if response, err := services.NewNamesClient(transport).Type(ctx, 1); err != nil || response != 11 {
		t.Errorf("type: %d, %v", response, err)
	}

	// a local transport only has its own service
	_, err := transport.Call(ctx, "services.Greeter", "type", []byte{1, 0, 0, 0})
	checkClientReason(t, "services.Greeter", err, protopacket.ReasonNotFound)
	_, err = transport.Call(ctx, "services.Names", "missing", nil)
	checkClientReason(t, "missing", err, protopacket.ReasonNotFound)

	// an error of a local call, as it is
	failure := errors.New("failure")
	failing := protopacket.NewLocalTransport(services.NewGreeterService(failingGreeter{err: failure}))
	_, err = services.NewGreeterClient(failing).Greet(ctx, services.GreetRequest{})
	checkClientKind(t, "greet", err, protopacket.ClientService)
	if !errors.Is(err, failure) {
		t.Errorf("greet: %v", err)
	}

	// a response that isn't a value of the type
	client := services.NewGreeterClient(fixedTransport{response: []byte{1, 2, 3}})
	_, err = client.Step(ctx, nested.Point{X: 1, Y: 2})
	checkClientKind(t, "step", err, protopacket.ClientInvalidResponse)

	// an error of a transport that isn't a client error
	client = services.NewGreeterClient(fixedTransport{err: failure})
	_, err = client.Step(ctx, nested.Point{X: 1, Y: 2})
	checkClientKind(t, "step", err, protopacket.ClientTransport)
	if !errors.Is(err, failure) {
		t.Errorf("step: %v", err)
	}
}

// TestHTTPClients checks the calls of clients over HTTP.
func TestHTTPClients(t *testing.T) {
	names := services.NewNamesService(addingNames{})
	mux := http.NewServeMux()
	mux.Handle("/services.Names/", packethttp.AuthorizedHandler(names, numberKeys(t)))
	mux.Handle("/services.Greeter/", packethttp.Handler(services.NewGreeterService(testGreeter{})))
	mux.HandleFunc("/services.Greeter/teapot", func(w http.ResponseWriter, _ *http.Request) {
		w.WriteHeader(http.StatusTeapot)
	})
	server := httptest.NewServer(mux)
	defer server.Close()
	ctx := context.Background()

	// a call goes to the handler, and the headers of its transport go with it
	transport := packethttp.NewTransport(server.URL + "/")
	client := services.NewGreeterClient(transport)
	point, err := client.Step(ctx, nested.Point{X: 1, Y: 2})
	if err != nil || point != (nested.Point{X: 2, Y: 3}) {
		t.Errorf("step: %+v, %v", point, err)
	}
	sum, err := client.Sum(ctx, []uint32{1, 2, 3})
	if err != nil || sum != 6 {
		t.Errorf("sum: %d, %v", sum, err)
	}
	keyed := services.NewNamesClient(transport.WithHeader("Authorization", "10"))
	if response, err := keyed.Type(ctx, 1); err != nil || response != 11 {
		t.Errorf("type: %d, %v", response, err)
	}

	// an error is the reason of its status, with its message from the body
	_, err = keyed.New(ctx, 1)
	checkClientReason(t, "new", err, protopacket.ReasonForbidden)
	_, err = services.NewNamesClient(transport).Type(ctx, 1)
	checkClientReason(t, "type", err, protopacket.ReasonUnauthorized)
	_, err = transport.Call(ctx, "services.Greeter", "step", []byte{1})
	checkClientKind(t, "step", err, protopacket.ClientService)
	checkServiceError(t, "step", err, protopacket.ServiceError{
		Reason:  protopacket.ReasonBadRequest,
		Message: protopacket.Some("expected at least 8 bytes, got 1"),
	})
	_, err = transport.Call(ctx, "services.Greeter", "missing", nil)
	checkClientReason(t, "missing", err, protopacket.ReasonNotFound)

	// a call in JSON, and its error
	jsonTransport := transport.WithFormat(protopacket.FormatJSON)
	client = services.NewGreeterClient(jsonTransport)
	point, err = client.Step(ctx, nested.Point{X: 1, Y: 2})
	if err != nil || point != (nested.Point{X: 2, Y: 3}) {
		t.Errorf("JSON step: %+v, %v", point, err)
	}
	sum, err = client.Sum(ctx, []uint32{1, 2, 3})
	if err != nil || sum != 6 {
		t.Errorf("JSON sum: %d, %v", sum, err)
	}
	_, err = client.Greet(ctx, services.GreetRequest{})
	checkClientReason(t, "JSON greet", err, protopacket.ReasonBadRequest)
	_, err = jsonTransport.Call(ctx, "services.Greeter", "step", []byte("[1]"))
	checkClientReason(t, "JSON step", err, protopacket.ReasonBadRequest)

	// a status that isn't a reason
	_, err = transport.Call(ctx, "services.Greeter", "teapot", nil)
	checkClientKind(t, "teapot", err, protopacket.ClientTransport)
}

// TestHTTPConnections tests that an HTTP transport keeps the connections of the calls it made at once.
func TestHTTPConnections(t *testing.T) {
	const calls = 32
	var connections atomic.Int64
	var round sync.WaitGroup
	handler := func(w http.ResponseWriter, r *http.Request) {
		round.Done()
		round.Wait() // so each call of a round has its own connection
		_, _ = io.Copy(w, r.Body)
	}
	server := httptest.NewUnstartedServer(http.HandlerFunc(handler))
	server.Config.ConnState = func(_ net.Conn, state http.ConnState) {
		if state == http.StateNew {
			connections.Add(1)
		}
	}
	server.Start()
	defer server.Close()
	transport := packethttp.NewTransport(server.URL)
	for range 3 {
		var done sync.WaitGroup
		round.Add(calls)
		done.Add(calls)
		for range calls {
			go func() {
				defer done.Done()
				response, err := transport.Call(context.Background(), "service", "call", []byte{1})
				if err != nil || !bytes.Equal(response, []byte{1}) {
					t.Errorf("call: %v, %v", response, err)
				}
			}()
		}
		done.Wait()
	}
	if got := connections.Load(); got != calls {
		t.Errorf("expected %d connections, got %d", calls, got)
	}
}
