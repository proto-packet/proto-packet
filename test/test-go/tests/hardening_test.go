package tests

import (
	"bytes"
	"context"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/dep/dep-go/packethttp"
	"github.com/proto-packet/proto-packet/test/test-go/schema/services"
)

type failingBody struct{}

func (failingBody) Read([]byte) (int, error) {
	return 0, errors.New("secret disk error")
}

func (failingBody) Close() error { return nil }

func TestHardeningHTTP(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch {
		case strings.HasSuffix(r.URL.Path, "/redirect"):
			http.Redirect(w, r, "/other", http.StatusFound)
		case strings.HasSuffix(r.URL.Path, "/echo"):
			w.WriteHeader(http.StatusOK)
			io.WriteString(w, r.URL.Path+"|"+r.URL.RawQuery+"|"+r.Header.Get("X-Test"))
		case strings.HasSuffix(r.URL.Path, "/big"):
			w.WriteHeader(http.StatusOK)
			w.Write(make([]byte, 64))
		case strings.HasSuffix(r.URL.Path, "/proxy502"):
			w.WriteHeader(http.StatusBadGateway)
			io.WriteString(w, "upstream gateway failed")
		case strings.HasSuffix(r.URL.Path, "/badutf8"):
			w.WriteHeader(http.StatusBadGateway)
			w.Write([]byte{0xFF, 0xFE})
		default:
			w.WriteHeader(http.StatusNotFound)
		}
	}))
	defer server.Close()

	// Default client disables redirects.
	transport := packethttp.NewTransport(server.URL+"/api/?v=1#frag").WithHeader("X-Test", "ok")
	_, err := transport.Call(context.Background(), "services.Greeter", "redirect", nil)
	var clientErr *protopacket.ClientError
	if !errors.As(err, &clientErr) || clientErr.Kind != protopacket.ClientTransport {
		t.Fatalf("expected transport error on redirect, got %v", err)
	}

	// Preserves base URL query and sends headers safely.
	got, err := transport.Call(context.Background(), "services.Greeter", "echo", nil)
	if err != nil {
		t.Fatal(err)
	}
	if string(got) != "/api/services.Greeter/echo|v=1|ok" {
		t.Fatalf("unexpected echo: %q", string(got))
	}

	// Rejects unsafe segments and non-HTTP base URLs.
	for _, bad := range []string{"", ".", "..", "a/b", "a\\b", "a?b", "a#b", "a%2Fb", "a\nb"} {
		if _, err := transport.Call(context.Background(), bad, "echo", nil); err == nil {
			t.Fatalf("accepted unsafe service segment %q", bad)
		}
		if _, err := transport.Call(context.Background(), "services.Greeter", bad, nil); err == nil {
			t.Fatalf("accepted unsafe call segment %q", bad)
		}
	}
	if _, err := packethttp.NewTransport("file:///etc/passwd").Call(context.Background(), "s", "c", nil); err == nil {
		t.Fatal("accepted file:// URL")
	}

	// Rejects invalid Format.
	if _, err := transport.WithFormat(protopacket.Format(99)).Call(context.Background(), "services.Greeter", "echo", nil); err == nil {
		t.Fatal("accepted invalid format")
	}

	// Enforces max response bytes.
	capped := transport.WithMaxResponseBytes(32)
	if _, err := capped.Call(context.Background(), "services.Greeter", "big", nil); !errors.As(err, &clientErr) || clientErr.Kind != protopacket.ClientTransport {
		t.Fatalf("expected transport error on oversized response, got %v", err)
	}

	// Preserves proxy 502 UTF-8 message and strips invalid UTF-8.
	_, err = capped.Call(context.Background(), "services.Greeter", "proxy502", nil)
	var serviceErr *protopacket.ServiceError
	if !errors.As(err, &serviceErr) || serviceErr.Reason != protopacket.ReasonBadGateway || serviceErr.Message.Or("") != "upstream gateway failed" {
		t.Fatalf("unexpected proxy 502 error: %v", err)
	}
	_, err = capped.Call(context.Background(), "services.Greeter", "badutf8", nil)
	if !errors.As(err, &serviceErr) || serviceErr.Reason != protopacket.ReasonBadGateway || serviceErr.Message.Valid {
		t.Fatalf("expected empty detail for invalid UTF-8 502, got %v", err)
	}

	// Handler strips internal I/O errors from 400 and rejects multiple Content-Type headers.
	handler := packethttp.Handler(services.NewGreeterService(testGreeter{}))
	req := httptest.NewRequest(http.MethodPost, "/services.Greeter/step", failingBody{})
	rec := httptest.NewRecorder()
	handler.ServeHTTP(rec, req)
	if rec.Code != http.StatusBadRequest || rec.Body.String() != "Bad Request" {
		t.Fatalf("unexpected failing body response: %d %q", rec.Code, rec.Body.String())
	}

	dupCT := httptest.NewRequest(http.MethodPost, "/services.Greeter/step", bytes.NewReader(nil))
	dupCT.Header.Add("Content-Type", "application/json")
	dupCT.Header.Add("Content-Type", "application/octet-stream")
	rec = httptest.NewRecorder()
	handler.ServeHTTP(rec, dupCT)
	if rec.Code != http.StatusUnsupportedMediaType {
		t.Fatalf("expected 415 for multiple Content-Type headers, got %d", rec.Code)
	}

	// EncodeResponse strips internal codec error details from 500.
	_, err = protopacket.EncodeResponse(
		protopacket.FormatBinary,
		func(e *protopacket.Encoder) { e.Fail(protopacket.ErrTooLarge) },
		func(w *protopacket.JSONWriter) {},
	)
	if !errors.As(err, &serviceErr) || serviceErr.Reason != protopacket.ReasonInternalServerError || serviceErr.Message.Valid {
		t.Fatalf("expected bare 500 from EncodeResponse, got %v", err)
	}
}

func TestHardeningCodecsAndJSON(t *testing.T) {
	// MessageReader rejects highCount > 65535 - 64 as ErrInvalidMessage.
	badHigh := []byte{0xC0, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0}
	var message protopacket.MessageReader
	if err := message.Start(badHigh, protopacket.MaxLevels, nil); !errors.Is(err, protopacket.ErrInvalidMessage) {
		t.Fatalf("expected ErrInvalidMessage, got %v", err)
	}

	// Duplicate null optional fields are rejected on messages, including name + tag.
	for _, dup := range []string{
		`{"name":null,"name":"Ada"}`,
		`{"name":"Ada","name":null}`,
		`{"name":null,"name":null}`,
		`{"name":null,"1":"QWRh"}`,
	} {
		var msg services.GreetRequest
		if err := msg.UnmarshalJSON([]byte(dup)); err == nil {
			t.Fatalf("accepted duplicate message field: %s", dup)
		}
	}

	// Unknown fields in reverse order parse in O(N log N) and reject duplicates.
	var sb strings.Builder
	sb.WriteByte('{')
	for tag := 2100; tag > 100; tag-- {
		if tag < 2100 {
			sb.WriteByte(',')
		}
		sb.WriteString(`"` + strconv.Itoa(tag) + `":"AQ=="`)
	}
	sb.WriteByte('}')
	var msg services.GreetRequest
	if err := msg.UnmarshalJSON([]byte(sb.String())); err != nil {
		t.Fatal(err)
	}
	if len(msg.UnknownFields) != 2000 || msg.UnknownFields[0].Tag != 101 || msg.UnknownFields[1999].Tag != 2100 {
		t.Fatalf("unexpected unknown fields count/order: %d", len(msg.UnknownFields))
	}
	if err := msg.UnmarshalJSON([]byte(`{"200":"AQ==","100":"AQ==","200":"Ag=="}`)); err == nil {
		t.Fatal("accepted duplicate unknown field")
	}

	// Rejects leading '+' in quoted integer parsers.
	if _, ok := protopacket.ParseUint64Text([]byte("+1")); ok {
		t.Fatal("accepted +1 in ParseUint64Text")
	}
	if _, ok := protopacket.ParseInt64Text([]byte("+1")); ok {
		t.Fatal("accepted +1 in ParseInt64Text")
	}
	if _, ok := protopacket.ParseUint128("+1"); ok {
		t.Fatal("accepted +1 in ParseUint128")
	}
	if _, ok := protopacket.ParseInt128("+1"); ok {
		t.Fatal("accepted +1 in ParseInt128")
	}

	// Exact f16 shortest decimal and full-precision f128 parsing past 1000 digits.
	f16Half, _ := protopacket.Float16FromBits(0x0800)
	if f16Half.String() != "0.0001221" {
		t.Fatalf("unexpected f16 0x0800 string: %s", f16Half.String())
	}
	longFraction := "1." + strings.Repeat("0", 11_700) + "5"
	parsed128, ok := protopacket.ParseFloat128(longFraction)
	if !ok || parsed128 != protopacket.Float128From(1.0) {
		t.Fatalf("failed to parse long f128: ok=%v val=%v", ok, parsed128)
	}

	// Optional rejects truncated fixed-size absent payload.
	if _, _, err := protopacket.Optional([]byte{0}, 4); err == nil {
		t.Fatal("accepted truncated absent fixed-size optional")
	}

	// CheckBitArray rejects empty/wrong-length buffer without panicking.
	if err := protopacket.CheckBitArray(nil, 3); err == nil {
		t.Fatal("accepted nil buffer for 3-bit array")
	}

	// CompareEncoded separates unencodable values from valid empty messages.
	var emptyMsg services.GreetRequest
	if protopacket.CompareEncoded(nil, &emptyMsg) == 0 {
		t.Fatal("treated unencodable nil as equal to valid empty message")
	}

	// ByteArray JSON rejects wrong base64 length early.
	var target [3]byte
	reader := protopacket.NewJSONReader([]byte(`"` + strings.Repeat("A", 1024) + `"`))
	reader.ByteArray(target[:])
	if reader.Finish() == nil {
		t.Fatal("accepted wrong-length base64 in ByteArray")
	}

	// Leading-zero fixed and bigint parsing.
	if v, ok := protopacket.ParseFixed64[protopacket.D10, protopacket.D2](strings.Repeat("0", 5000) + "1.25"); !ok || v.Scaled() != 125 {
		t.Fatalf("unexpected padded fixed64: ok=%v v=%v", ok, v)
	}
	if v, ok := protopacket.ParseBigInt(strings.Repeat("0", 5000) + "1"); !ok || v.Int64() != 1 {
		t.Fatalf("unexpected padded bigint: ok=%v v=%v", ok, v)
	}
}
