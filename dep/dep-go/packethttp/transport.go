package packethttp

import (
	"bytes"
	"context"
	"errors"
	"io"
	"net/http"
	"strconv"
	"strings"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// Transport is a protopacket.Transport that calls services over HTTP, like Handler serves them.
//
//   - Each call is a POST of its request to {url}/{service}/{call}, with the media type of its format.
//   - An error is the reason of its status, with the body after its reason phrase as its message.
//   - A status that isn't a reason is a ClientTransport error.
type Transport struct {
	client *http.Client

	// url is the URL of the services, without a trailing /.
	url string

	// header is the header of every call.
	header http.Header

	// format is the format of the requests & the responses.
	format protopacket.Format
}

// NewTransport creates a new [Transport] of the services at the url. (ex: https://example.com/api)
//
// It calls with http.DefaultClient, in the binary format.
func NewTransport(url string) *Transport {
	return NewTransportWithClient(http.DefaultClient, url)
}

// NewTransportWithClient creates a new [Transport] like NewTransport, which calls with the client.
func NewTransportWithClient(client *http.Client, url string) *Transport {
	return &Transport{
		client: client,
		url:    strings.TrimRight(url, "/"),
		header: make(http.Header),
	}
}

// WithHeader gets a copy of the transport that sets the header for every call. (ex: Authorization)
func (t *Transport) WithHeader(name, value string) *Transport {
	header := t.header.Clone()
	header.Set(name, value)
	return &Transport{client: t.client, url: t.url, header: header, format: t.format}
}

// WithFormat gets a copy of the transport that calls in the format.
//
// The service answers in the format of the request.
func (t *Transport) WithFormat(format protopacket.Format) *Transport {
	return &Transport{client: t.client, url: t.url, header: t.header, format: format}
}

// Format gets the format of the requests & the responses.
func (t *Transport) Format() protopacket.Format {
	return t.format
}

// Call calls the call of the service with the request, in the format of the transport.
func (t *Transport) Call(
	ctx context.Context,
	service, call string,
	request []byte,
) ([]byte, error) {
	url := t.url + "/" + service + "/" + call
	r, err := http.NewRequestWithContext(ctx, http.MethodPost, url, bytes.NewReader(request))
	if err != nil {
		return nil, &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	for name, values := range t.header {
		r.Header[name] = values
	}
	r.Header.Set("Content-Type", t.format.MediaType())
	response, err := t.client.Do(r)
	if err != nil {
		return nil, &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	defer response.Body.Close()
	body, err := io.ReadAll(response.Body)
	if err != nil {
		return nil, &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	if response.StatusCode != http.StatusOK {
		return nil, statusError(response.StatusCode, body)
	}
	return body, nil
}

// statusError gets the error of a response with the status & the body, which isn't a success.
func statusError(status int, body []byte) error {
	reason, ok := protopacket.ReasonFromStatusCode(status)
	if !ok {
		err := errors.New("unexpected status: " + strconv.Itoa(status))
		return &protopacket.ClientError{Kind: protopacket.ClientTransport, Err: err}
	}
	serviceErr := &protopacket.ServiceError{Reason: reason}
	if message, ok := strings.CutPrefix(string(body), reason.ReasonPhrase()+": "); ok {
		serviceErr.Message = protopacket.Some(message)
	}
	return &protopacket.ClientError{Kind: protopacket.ClientService, Err: serviceErr}
}
