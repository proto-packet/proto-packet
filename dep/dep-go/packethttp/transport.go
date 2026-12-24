package packethttp

import (
	"bytes"
	"context"
	"errors"
	"io"
	"net"
	"net/http"
	"net/url"
	"slices"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// DefaultMaxResponseBytes is the default maximum response body size in bytes.
const DefaultMaxResponseBytes int64 = 64 << 20

// defaultClient is the hardened HTTP client used by NewTransport.
//
// It keeps the connections of up to 1,000 calls at once to a host, where the default is 2.
var defaultClient = &http.Client{
	Timeout: 30 * time.Second,
	Transport: &http.Transport{
		DialContext:         (&net.Dialer{Timeout: 10 * time.Second}).DialContext,
		IdleConnTimeout:     90 * time.Second,
		MaxIdleConnsPerHost: 1000,
	},
	CheckRedirect: func(*http.Request, []*http.Request) error {
		return http.ErrUseLastResponse
	},
}

// Transport is a protopacket.Transport that calls services over HTTP, like Handler serves them.
//
//   - Each call is a POST of its request to {url}/{service}/{call}, with the media type of its format.
//   - An error is the reason of its status, with the body after its reason phrase as its message.
//   - A status that isn't a reason is a ClientTransport error.
type Transport struct {
	client *http.Client

	// url is the base URL of the services.
	url string

	// header is the header of every call.
	header http.Header

	// format is the format of the requests and the responses.
	format protopacket.Format

	// maxResponseBytes is the maximum response body size in bytes.
	maxResponseBytes int64
}

// NewTransport creates a new [Transport] of the services at the url. (ex: https://example.com/api)
//
// It calls with a default client that disables redirects and enforces timeouts, in the binary format.
func NewTransport(url string) *Transport {
	return NewTransportWithClient(defaultClient, url)
}

// NewTransportWithClient creates a new [Transport] like NewTransport, which calls with the client.
func NewTransportWithClient(client *http.Client, url string) *Transport {
	if client == nil {
		client = defaultClient
	}
	return &Transport{
		client:           client,
		url:              url,
		header:           make(http.Header),
		maxResponseBytes: DefaultMaxResponseBytes,
	}
}

// WithHeader gets a copy of the transport that sets the header for every call. (ex: Authorization)
func (t *Transport) WithHeader(name, value string) *Transport {
	header := t.header.Clone()
	header.Set(name, value)
	return &Transport{
		client:           t.client,
		url:              t.url,
		header:           header,
		format:           t.format,
		maxResponseBytes: t.maxResponseBytes,
	}
}

// WithFormat gets a copy of the transport that calls in the format.
//
// The service answers in the format of the request.
func (t *Transport) WithFormat(format protopacket.Format) *Transport {
	return &Transport{
		client:           t.client,
		url:              t.url,
		header:           t.header,
		format:           format,
		maxResponseBytes: t.maxResponseBytes,
	}
}

// WithMaxResponseBytes gets a copy of the transport with the maximum response body size in bytes.
func (t *Transport) WithMaxResponseBytes(limit int64) *Transport {
	return &Transport{
		client:           t.client,
		url:              t.url,
		header:           t.header,
		format:           t.format,
		maxResponseBytes: limit,
	}
}

// Format gets the format of the requests and the responses.
func (t *Transport) Format() protopacket.Format {
	return t.format
}

// Call calls the call of the service with the request, in the format of the transport.
func (t *Transport) Call(
	ctx context.Context,
	service, call string,
	request []byte,
) ([]byte, error) {
	mediaType := t.format.MediaType()
	if mediaType == "" {
		return nil, &protopacket.ClientError{
			Kind: protopacket.ClientTransport,
			Err:  errors.New("unsupported format"),
		}
	}
	if t.maxResponseBytes < 0 {
		return nil, &protopacket.ClientError{
			Kind: protopacket.ClientTransport,
			Err:  errors.New("negative max response bytes"),
		}
	}
	target, err := buildCallURL(t.url, service, call)
	if err != nil {
		return nil, &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	r, err := http.NewRequestWithContext(ctx, http.MethodPost, target, bytes.NewReader(request))
	if err != nil {
		return nil, &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	for name, values := range t.header {
		r.Header[name] = slices.Clone(values)
	}
	r.Header.Set("Content-Type", mediaType)
	response, err := t.client.Do(r)
	if err != nil {
		return nil, &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	defer response.Body.Close()
	if response.ContentLength > t.maxResponseBytes {
		return nil, &protopacket.ClientError{
			Kind: protopacket.ClientTransport,
			Err:  errors.New("response exceeds limit"),
		}
	}
	body, err := io.ReadAll(io.LimitReader(response.Body, t.maxResponseBytes+1))
	if err != nil {
		return nil, &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	if int64(len(body)) > t.maxResponseBytes {
		return nil, &protopacket.ClientError{
			Kind: protopacket.ClientTransport,
			Err:  errors.New("response exceeds limit"),
		}
	}
	if response.StatusCode != http.StatusOK {
		return nil, statusError(response.StatusCode, body)
	}
	return body, nil
}

// buildCallURL builds the call URL from the base URL, service, and call, preserving query and fragment.
func buildCallURL(base, service, call string) (string, error) {
	if !isSafeSegment(service) {
		return "", errors.New("invalid service segment")
	}
	if !isSafeSegment(call) {
		return "", errors.New("invalid call segment")
	}
	parsed, err := url.Parse(base)
	if err != nil {
		return "", err
	}
	if (parsed.Scheme != "http" && parsed.Scheme != "https") || parsed.Host == "" {
		return "", errors.New("base URL must be an absolute http or https URL")
	}
	parsed.Path = strings.TrimRight(parsed.Path, "/") + "/" + service + "/" + call
	parsed.RawPath = ""
	return parsed.String(), nil
}

// isSafeSegment checks that a URL path segment is non-empty and free of separators or control characters.
func isSafeSegment(segment string) bool {
	if segment == "" || segment == "." || segment == ".." {
		return false
	}
	for i := 0; i < len(segment); i++ {
		c := segment[i]
		if c == '/' || c == '\\' || c == '?' || c == '#' || c == '%' || c <= 0x1F || c == 0x7F {
			return false
		}
	}
	return true
}

// statusError gets the error of a response with the status and the body, which isn't a success.
func statusError(status int, body []byte) error {
	reason, ok := protopacket.ReasonFromStatusCode(status)
	if !ok {
		err := errors.New("unexpected status: " + strconv.Itoa(status))
		return &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	serviceErr := &protopacket.ServiceError{Reason: reason}
	if len(body) > 0 && utf8.Valid(body) {
		text := string(body)
		if message, ok := strings.CutPrefix(text, reason.ReasonPhrase()+": "); ok {
			serviceErr.Message = protopacket.Some(message)
		} else if text != reason.ReasonPhrase() {
			serviceErr.Message = protopacket.Some(text)
		}
	}
	return &protopacket.ClientError{Kind: protopacket.ClientService, Err: serviceErr}
}
