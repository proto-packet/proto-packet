#[macro_use]
mod support;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::http::header::AUTHORIZATION;
use axum::http::header::CONTENT_TYPE;
use axum::http::request::Parts;
use axum::http::{Request, StatusCode};
use axum::response::IntoResponse;
use proto_packet::service::{
    Authorize, ClientError, Format, HttpTransport, LocalTransport, Service, ServiceError,
    ServiceErrorReason, Transport, authorized_router, router,
};
use proto_packet::types::Float64;
use proto_packet_test::enums::colors::Color;
use proto_packet_test::services::{
    GreetRequest, GreetRequestBuf, GreetRequestRef, GreetRequestView, GreetResponse,
    GreetResponseBuf, GreetResponseRef, GreetResponseView, Greeter, GreeterClient, GreeterService,
    Names, NamesClient, NamesService, Silent, SilentService,
};
use proto_packet_test::structs::nested::Point;
use proto_packet_test::sub_services::{
    Carts, CartsClient, CartsService, Items, ItemsClient, ItemsService, ShopClient, SubNamesClient,
};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::num::NonZeroU16;
use std::sync::Arc;
use std::time::Duration;
use support::run;
use tower::ServiceExt;

/// The greeter of the tests.
#[derive(Debug, Default)]
struct TestGreeter;

impl Greeter for TestGreeter {
    type Context = ();

    async fn greet(
        &self,
        _context: &(),
        request: GreetRequest,
    ) -> Result<GreetResponse, ServiceError> {
        let name: &str = request.name().ok_or(ServiceErrorReason::BadRequest)?;
        Ok(GreetResponse::default().with_greeting(Some(format!("Hello, {name}!"))))
    }

    async fn step(&self, _context: &(), request: Point) -> Result<Point, ServiceError> {
        Ok(Point::new(request.x() + 1, request.y() + 1))
    }

    async fn color(&self, _context: &(), request: u16) -> Result<Option<Color>, ServiceError> {
        Ok(NonZeroU16::new(request).map(Color::from_tag_number))
    }

    async fn sum(&self, _context: &(), request: Vec<u32>) -> Result<u64, ServiceError> {
        Ok(request.into_iter().map(u64::from).sum())
    }
}

/// The service with calls named like keywords and like functions of the tests.
#[derive(Debug, Default)]
struct TestNames;

impl Names for TestNames {
    type Context = ();

    async fn r#type(&self, _context: &(), request: u32) -> Result<u32, ServiceError> {
        Ok(request + 1)
    }

    async fn self_(&self, _context: &(), request: u32) -> Result<u32, ServiceError> {
        Ok(request + 2)
    }

    async fn handle(&self, _context: &(), request: u32) -> Result<u32, ServiceError> {
        Ok(request + 3)
    }

    async fn new_(&self, _context: &(), request: u32) -> Result<u32, ServiceError> {
        Ok(request + 4)
    }
}

/// The items of the tests, whose prices are 100 times their numbers.
#[derive(Debug, Default)]
struct TestItems;

impl Items for TestItems {
    type Context = ();

    async fn price(&self, _context: &(), request: u32) -> Result<u64, ServiceError> {
        Ok(u64::from(request) * 100)
    }
}

/// The carts of the tests, which have one more item than their numbers.
#[derive(Debug, Default)]
struct TestCarts;

impl Carts for TestCarts {
    type Context = ();

    async fn count(&self, _context: &(), request: u32) -> Result<u32, ServiceError> {
        Ok(request + 1)
    }
}

/// The service without calls of the tests.
#[derive(Debug, Default)]
struct TestSilent;

impl Silent for TestSilent {
    type Context = ();
}

/// The service of the tests with a context, which is the number its calls add to a request.
#[derive(Debug, Default)]
struct AddingNames;

impl Names for AddingNames {
    type Context = u32;

    async fn r#type(&self, context: &u32, request: u32) -> Result<u32, ServiceError> {
        Ok(request + context)
    }

    async fn self_(&self, context: &u32, request: u32) -> Result<u32, ServiceError> {
        Ok(request + context)
    }

    async fn handle(&self, context: &u32, request: u32) -> Result<u32, ServiceError> {
        Ok(request + context)
    }

    async fn new_(&self, context: &u32, request: u32) -> Result<u32, ServiceError> {
        Ok(request + context)
    }
}

/// The authorizer of the tests, whose key is the number that is the context.
///
/// # Note
/// - The `new` call needs a key of at least 100.
#[derive(Debug, Default)]
struct NumberKeys;

impl Authorize for NumberKeys {
    type Context = u32;

    async fn authorize(
        &self,
        service: &str,
        call: &str,
        parts: &Parts,
    ) -> Result<Self::Context, ServiceError> {
        assert_eq!(service, "services.Names");
        let key: u32 = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|key| key.to_str().ok()?.parse().ok())
            .ok_or(ServiceErrorReason::Unauthorized)?;
        if call == "new" && key < 100 {
            return Err(ServiceErrorReason::Forbidden.into());
        }
        Ok(key)
    }
}

/// The transport of the tests that answers every call with the same response, in its format.
#[derive(Debug, Default)]
struct FixedTransport(Format, Vec<u8>);

impl Transport for FixedTransport {
    fn format(&self) -> Format {
        self.0
    }

    async fn call(
        &self,
        _service: &str,
        _call: &str,
        _request: Vec<u8>,
    ) -> Result<Vec<u8>, ClientError> {
        Ok(self.1.clone())
    }
}

/// Handles the `call` with the binary `request` with the `service`.
fn handle<S>(service: &S, call: &str, request: &[u8]) -> Result<Vec<u8>, ServiceError>
where
    S: Service<Context = ()>,
{
    run(service.handle(&(), call, Format::Binary, request))
}

/// Handles the `call` with the JSON `request` with the `service`. Gets the JSON response.
fn handle_json<S>(service: &S, call: &str, request: &str) -> Result<String, ServiceError>
where
    S: Service<Context = ()>,
{
    run(service.handle(&(), call, Format::Json, request.as_bytes()))
        .map(|response: Vec<u8>| String::from_utf8(response).unwrap())
}

/// Gets the reason of the error of the `result`.
fn reason<T>(result: Result<T, ServiceError>) -> Result<T, ServiceErrorReason> {
    result.map_err(|error: ServiceError| error.reason())
}

/// The calls of the test services, which the test project of each language checks too.
///
/// # Note
/// - A line has the `service`, the `call`, the `format` and the `request`.
/// - It has the `response`, or the `status` of the error.
/// - A binary request or response is hex, and a JSON one is its text.
const VECTORS: &str = include_str!("../../vectors/services.jsonl");

/// Handles the `call` with the `request` in the `format` with the test service named `service`.
fn handle_vector(
    service: &str,
    call: &str,
    format: Format,
    request: &[u8],
) -> Result<Vec<u8>, ServiceError> {
    match service {
        "services.Greeter" => {
            run(GreeterService::new(TestGreeter).handle(&(), call, format, request))
        }
        "services.Names" => run(NamesService::new(TestNames).handle(&(), call, format, request)),
        "services.Silent" => run(SilentService::new(TestSilent).handle(&(), call, format, request)),
        _ => panic!("expected a test service: {service}"),
    }
}

/// Gets the bytes of the `text` of a vector in the `format`.
fn vector_bytes(format: Format, text: &str) -> Vec<u8> {
    match format {
        Format::Binary => (0..text.len())
            .step_by(2)
            .map(|i: usize| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect(),
        _ => text.as_bytes().to_vec(),
    }
}

/// Posts the `request` to the `path` of the `router`. Gets the status and the body.
async fn post(router: Router, path: &str, request: Vec<u8>) -> (StatusCode, Bytes) {
    let (status, _, body) = post_with_type(router, path, request).await;
    (status, body)
}

/// Posts the `request` to the `path` of the `router`.
///
/// Gets the status, the content type and the body.
async fn post_with_type(
    router: Router,
    path: &str,
    request: Vec<u8>,
) -> (StatusCode, Option<String>, Bytes) {
    let request: Request<Body> = Request::post(path).body(Body::from(request)).unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status: StatusCode = response.status();
    let content_type: Option<String> = response
        .headers()
        .get(CONTENT_TYPE)
        .map(|value| value.to_str().unwrap().to_string());
    (
        status,
        content_type,
        to_bytes(response.into_body(), usize::MAX).await.unwrap(),
    )
}

/// Posts the `request` to the `path` of the `router` with the `key`. Gets the status and the body.
async fn post_with_key(
    router: Router,
    path: &str,
    key: Option<&str>,
    request: Vec<u8>,
) -> (StatusCode, Bytes) {
    let mut request: Request<Body> = Request::post(path).body(Body::from(request)).unwrap();
    if let Some(key) = key {
        request
            .headers_mut()
            .insert(AUTHORIZATION, key.parse().unwrap());
    }
    let response = router.oneshot(request).await.unwrap();
    let status: StatusCode = response.status();
    (
        status,
        to_bytes(response.into_body(), usize::MAX).await.unwrap(),
    )
}

/// Gets the reason of the service error of the `result`.
///
/// # Panics
/// Panics if the error isn't from the service.
fn client_reason<T>(result: Result<T, ClientError>) -> Result<T, ServiceErrorReason> {
    result.map_err(|error: ClientError| match error {
        ClientError::Service(error) => error.reason(),
        error => panic!("expected a service error: {error}"),
    })
}

/// Serves the `router` on a local port. Gets the URL of its services.
async fn serve(router: Router) -> String {
    let listener: tokio::net::TcpListener =
        tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address: SocketAddr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{address}/")
}

#[test]
fn names() {
    assert_eq!(GreeterService::<TestGreeter>::NAME, "services.Greeter");
    assert_eq!(
        GreeterService::<TestGreeter>::CALLS,
        ["greet", "step", "color", "sum"]
    );
    assert_eq!(
        NamesService::<TestNames>::CALLS,
        ["type", "self", "handle", "new"]
    );
    assert!(SilentService::<TestSilent>::CALLS.is_empty());
}

#[test]
fn calls() {
    let service: GreeterService<TestGreeter> = GreeterService::new(TestGreeter);

    let request: GreetRequest = GreetRequest::default().with_name(Some("Ada".to_string()));
    let response: Vec<u8> = handle(&service, "greet", &encode!(&request)).unwrap();
    assert_eq!(
        GreetResponse::decode_from_slice(&response)
            .unwrap()
            .greeting(),
        Some("Hello, Ada!")
    );

    let response: Vec<u8> = handle(&service, "step", &[1, 0, 0, 0, 2, 0, 0, 0]).unwrap();
    assert_eq!(
        Point::decode_from_slice(&response).unwrap(),
        Point::new(2, 3)
    );

    // a response is any type, like a request: an optional enum is its tag number, or zero
    assert_eq!(handle(&service, "color", &[2, 0]), Ok(vec![2, 0]));
    assert_eq!(handle(&service, "color", &[0, 0]), Ok(vec![0, 0]));

    // a list is its elements
    let request: [u8; 12] = [1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0];
    assert_eq!(
        handle(&service, "sum", &request),
        Ok(6u64.to_le_bytes().to_vec())
    );
}

#[test]
fn forms() {
    for value in [
        GreetRequest::default(),
        GreetRequest::default().with_name(Some("Ada".to_string())),
    ] {
        check_forms!(
            &value,
            GreetRequest,
            GreetRequestRef,
            GreetRequestBuf,
            GreetRequestView
        );
    }
    for value in [
        GreetResponse::default(),
        GreetResponse::default().with_greeting(Some("Hello, Ada!".to_string())),
    ] {
        check_forms!(
            &value,
            GreetResponse,
            GreetResponseRef,
            GreetResponseBuf,
            GreetResponseView
        );
    }
}

#[tokio::test]
async fn error_reasons() {
    // each reason is an HTTP status, which it is shown as and answered with
    let reasons: [ServiceErrorReason; 14] = [
        ServiceErrorReason::BadRequest,
        ServiceErrorReason::Unauthorized,
        ServiceErrorReason::Forbidden,
        ServiceErrorReason::NotFound,
        ServiceErrorReason::MethodNotAllowed,
        ServiceErrorReason::RequestTimeout,
        ServiceErrorReason::Conflict,
        ServiceErrorReason::UnsupportedMediaType,
        ServiceErrorReason::TooManyRequests,
        ServiceErrorReason::InternalServerError,
        ServiceErrorReason::NotImplemented,
        ServiceErrorReason::BadGateway,
        ServiceErrorReason::ServiceUnavailable,
        ServiceErrorReason::GatewayTimeout,
    ];
    for reason in reasons {
        let status: StatusCode = StatusCode::from_u16(reason.status_code()).unwrap();
        let phrase: &str = status.canonical_reason().unwrap();
        assert_eq!(reason.reason_phrase(), phrase, "{reason:?}");
        assert_eq!(reason.to_string(), status.to_string(), "{reason:?}");

        // a message says more than the reason
        let error: ServiceError = ServiceError::new(reason);
        assert_eq!(error.to_string(), status.to_string(), "{reason:?}");
        let error: ServiceError = error.with_message("why");
        assert_eq!(error.to_string(), format!("{status}: why"), "{reason:?}");
        let response = error.into_response();
        assert_eq!(response.status(), status, "{reason:?}");
        let body: Bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(body, format!("{phrase}: why"), "{reason:?}");
    }
}

#[test]
fn errors() {
    let service: GreeterService<TestGreeter> = GreeterService::new(TestGreeter);
    let not_found: ServiceErrorReason = ServiceErrorReason::NotFound;
    let bad_request: ServiceErrorReason = ServiceErrorReason::BadRequest;

    // a call the service doesn't have
    assert_eq!(handle(&service, "missing", &[]), Err(not_found.into()));

    // a request that isn't valid for the call, with the reason it isn't as the message
    let error: ServiceError = handle(&service, "step", &[1, 2, 3]).unwrap_err();
    assert_eq!(error.reason(), bad_request);
    assert_eq!(error.message(), Some("expected at least 8 bytes, got 3"));
    assert_eq!(
        reason(handle(
            &service,
            "greet",
            &[0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xFF]
        )),
        Err(bad_request)
    );

    // an error of the call itself
    assert_eq!(
        handle(&service, "greet", &encode!(&GreetRequest::default())),
        Err(bad_request.into())
    );

    let silent: SilentService<TestSilent> = SilentService::new(TestSilent);
    assert_eq!(handle(&silent, "anything", &[]), Err(not_found.into()));
}

#[test]
fn json_calls() {
    let service: GreeterService<TestGreeter> = GreeterService::new(TestGreeter);

    // the request and the response are in their serde forms
    let test_cases: [(&str, &str, &str); 5] = [
        (
            "greet",
            r#"{"name":"Ada"}"#,
            r#"{"greeting":"Hello, Ada!"}"#,
        ),
        ("step", r#"{"x":1,"y":2}"#, r#"{"x":2,"y":3}"#),
        ("color", "2", r#""Green""#),
        ("color", "0", "null"),
        // a `u64` is text
        ("sum", "[1,2,3]", r#""6""#),
    ];
    for (call, request, response) in test_cases {
        assert_eq!(
            handle_json(&service, call, request).as_deref(),
            Ok(response),
            "call: {call}, request: {request}"
        );
    }

    // a request that isn't a value of the type
    let bad_request: ServiceErrorReason = ServiceErrorReason::BadRequest;
    assert_eq!(
        reason(handle_json(&service, "step", r#"{"x":1}"#)),
        Err(bad_request)
    );
    assert_eq!(reason(handle_json(&service, "sum", "{")), Err(bad_request));
}

#[test]
fn json_floats() {
    // a float is read as the nearest one, so it reads back from the JSON it is written as
    let value: Float64 = Float64::new(6.55e78);
    let json: Vec<u8> =
        proto_packet::support::encode_serial_response(Format::Json, &value).unwrap();
    assert_eq!(
        reason(proto_packet::support::decode_serial_request(
            Format::Json,
            json.as_slice()
        )),
        Ok(value)
    );
}

#[test]
fn formats() {
    assert_eq!(Format::default(), Format::Binary);
    for format in [Format::Binary, Format::Json] {
        assert_eq!(Format::from_name(format.name()), Some(format));
    }
    assert_eq!(Format::from_name("yml"), None);
    for format in [Format::Binary, Format::Json] {
        assert_eq!(Format::from_media_type(format.media_type()), Some(format));
    }
    assert_eq!(
        Format::from_media_type("Application/JSON; charset=utf-8"),
        Some(Format::Json)
    );
    assert_eq!(Format::from_media_type("text/plain"), None);

    // code that is generated without serde forms uses functions that are only binary
    let unsupported: ServiceErrorReason = ServiceErrorReason::UnsupportedMediaType;
    assert_eq!(
        reason(proto_packet::support::decode_request::<u32>(
            Format::Json,
            b"1"
        )),
        Err(unsupported)
    );
    assert_eq!(
        reason(proto_packet::support::encode_response(Format::Json, &1u32)),
        Err(unsupported)
    );
}

#[test]
fn calls_named_like_keywords() {
    let service: NamesService<TestNames> = NamesService::new(TestNames);
    for (call, response) in [("type", 2u32), ("self", 3), ("handle", 4), ("new", 5)] {
        let bytes: Vec<u8> = handle(&service, call, &1u32.to_le_bytes()).unwrap();
        assert_eq!(bytes, response.to_le_bytes(), "call: {call}");
    }
}

#[test]
fn vectors() {
    for line in VECTORS.lines() {
        let vector: serde_json::Value = serde_json::from_str(line).unwrap();
        let text = |key: &str| -> String { vector[key].as_str().unwrap().to_string() };
        let format: Format = Format::from_name(&text("format")).unwrap();
        let expected: Result<Vec<u8>, u16> = match vector.get("response") {
            Some(_) => Ok(vector_bytes(format, &text("response"))),
            None => Err(u16::try_from(vector["status"].as_u64().unwrap()).unwrap()),
        };
        let request: Vec<u8> = vector_bytes(format, &text("request"));
        let found: Result<Vec<u8>, u16> =
            handle_vector(&text("service"), &text("call"), format, &request)
                .map_err(|error: ServiceError| error.reason().status_code());
        assert_eq!(found, expected, "vector: {line}");
    }
}

#[tokio::test]
async fn routes() {
    let router: Router = router(Arc::new(GreeterService::new(TestGreeter)));

    let (status, body) = post(
        router.clone(),
        "/services.Greeter/step",
        encode!(&Point::new(5, 6)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(Point::decode_from_slice(&body).unwrap(), Point::new(6, 7));

    // an error is its status, with its reason phrase and its message as the body
    let (status, body) = post(router.clone(), "/services.Greeter/step", vec![1]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, "Bad Request: expected at least 8 bytes, got 1");

    let (status, _) = post(router, "/services.Greeter/missing", Vec::default()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn route_formats() {
    let router: Router = router(Arc::new(GreeterService::new(TestGreeter)));
    let point: Vec<u8> = encode!(&Point::new(5, 6));
    let stepped: [u8; 8] = [6, 0, 0, 0, 7, 0, 0, 0];
    let json: Vec<u8> = br#"{"x":5,"y":6}"#.to_vec();

    // the `fmt` query parameter is the format, which is binary without it
    let test_cases: [(&str, &Vec<u8>, &str, &[u8]); 4] = [
        ("", &point, "application/octet-stream", &stepped),
        ("?fmt=binary", &point, "application/octet-stream", &stepped),
        ("?fmt=json", &json, "application/json", br#"{"x":6,"y":7}"#),
        (
            "?a=b&fmt=json",
            &json,
            "application/json",
            br#"{"x":6,"y":7}"#,
        ),
    ];
    for (query, request, content_type, response) in test_cases {
        let path: String = format!("/services.Greeter/step{query}");
        let (status, found, body) = post_with_type(router.clone(), &path, request.clone()).await;
        assert_eq!(status, StatusCode::OK, "query: {query}");
        assert_eq!(found.as_deref(), Some(content_type), "query: {query}");
        assert_eq!(body, response, "query: {query}");
    }

    // a format that isn't supported
    for query in ["?fmt=yml", "?fmt="] {
        let path: String = format!("/services.Greeter/step{query}");
        let (status, body) = post(router.clone(), &path, json.clone()).await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "query: {query}");
        assert_eq!(body, "Unsupported Media Type", "query: {query}");
    }

    // the content type is the format without the `fmt` parameter, which is used first
    // its parameters are ignored, even with a byte that isn't ASCII
    let unsupported: StatusCode = StatusCode::UNSUPPORTED_MEDIA_TYPE;
    let test_cases: [(&str, &[u8], &Vec<u8>, StatusCode); 7] = [
        ("", b"application/json", &json, StatusCode::OK),
        ("", b"application/octet-stream", &point, StatusCode::OK),
        ("?fmt=binary", b"application/json", &point, StatusCode::OK),
        ("", b"text/plain", &json, unsupported),
        (
            "",
            b"Application/JSON ; charset=utf-8",
            &json,
            StatusCode::OK,
        ),
        ("", b"application/json; title=\xFF", &json, StatusCode::OK),
        ("", b"application/json\xFF", &json, unsupported),
    ];
    for (query, content_type, request, expected) in test_cases {
        let request: Request<Body> = Request::post(format!("/services.Greeter/step{query}"))
            .header(CONTENT_TYPE, content_type)
            .body(Body::from(request.clone()))
            .unwrap();
        let status: StatusCode = router.clone().oneshot(request).await.unwrap().status();
        let content_type: String = content_type.escape_ascii().to_string();
        assert_eq!(
            status, expected,
            "query: {query}, content type: {content_type}"
        );
    }

    // a JSON request that isn't valid
    let (status, _) = post(router, "/services.Greeter/step?fmt=json", point).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn route_authorization() {
    let router: Router = authorized_router(
        Arc::new(NamesService::new(AddingNames)),
        Arc::new(NumberKeys),
    );
    let one: Vec<u8> = 1u32.to_le_bytes().to_vec();

    // the context of a call is from its authorizer, which gets the call
    let test_cases: [(&str, Option<&str>, StatusCode, &[u8]); 6] = [
        ("type", Some("10"), StatusCode::OK, &11u32.to_le_bytes()),
        ("new", Some("100"), StatusCode::OK, &101u32.to_le_bytes()),
        ("type", None, StatusCode::UNAUTHORIZED, b"Unauthorized"),
        (
            "type",
            Some("ten"),
            StatusCode::UNAUTHORIZED,
            b"Unauthorized",
        ),
        ("new", Some("10"), StatusCode::FORBIDDEN, b"Forbidden"),
        ("missing", Some("10"), StatusCode::NOT_FOUND, b""),
    ];
    for (call, key, status, body) in test_cases {
        let path: String = format!("/services.Names/{call}");
        let found = post_with_key(router.clone(), &path, key, one.clone()).await;
        assert_eq!(
            found,
            (status, Bytes::copy_from_slice(body)),
            "call: {call}, key: {key:?}"
        );
    }

    // a call is authorized before its format is checked and its request is read
    let test_cases: [&str; 2] = ["/services.Names/type", "/services.Names/type?fmt=yml"];
    for path in test_cases {
        let (status, _) = post_with_key(router.clone(), path, None, vec![1]).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "path: {path}");
    }
    let (status, _) = post_with_key(router, "/services.Names/type", Some("10"), vec![1]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// Sends the `head` of a request and the parts of its `body`, one after another. Gets the response.
///
/// # Note
/// - The body of the response is the `text`.
fn send_parts(stream: &mut TcpStream, head: &str, body: &[&[u8]], text: &str) -> String {
    stream.write_all(head.as_bytes()).unwrap();
    for part in body {
        stream.write_all(part).unwrap();
        // the server has the time to refuse the call before the next part
        std::thread::sleep(Duration::from_millis(50));
    }
    let end: String = format!("\r\n\r\n{text}");
    let mut response: Vec<u8> = Vec::new();
    while !response.ends_with(end.as_bytes()) {
        let mut byte: [u8; 1] = [0];
        stream.read_exact(&mut byte).unwrap();
        response.push(byte[0]);
    }
    String::from_utf8(response).unwrap()
}

/// Checks that the body of a refused call is read and dropped, so the client gets the response.
#[tokio::test]
#[cfg_attr(miri, ignore)]
async fn refused_bodies() {
    let service: Arc<NamesService<AddingNames>> = Arc::new(NamesService::new(AddingNames));
    let url: String = serve(authorized_router(service, Arc::new(NumberKeys))).await;
    let address: String = url["http://".len()..url.len() - 1].to_string();
    let check = move || {
        let mut stream: TcpStream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let start: &str = "POST /services.Names/type HTTP/1.1\r\nHost: test\r\n";

        // the connection is kept for the next call, so the whole body is read
        let half: Vec<u8> = vec![0; 300_000];
        let head: String = format!("{start}Content-Length: 600000\r\n\r\n");
        for _ in 0..2 {
            let parts: [&[u8]; 2] = [&half, &half];
            let response: String = send_parts(&mut stream, &head, &parts, "Unauthorized");
            assert!(response.starts_with("HTTP/1.1 401 "), "{response}");
        }

        // a client that expects `100 Continue` hasn't sent the body
        let head: String = format!("{start}Content-Length: 600000\r\nExpect: 100-continue\r\n\r\n");
        let response: String = send_parts(&mut stream, &head, &[], "Unauthorized");
        assert!(response.starts_with("HTTP/1.1 401 "), "{response}");

        // nothing is read of a body whose length is more than the limit
        let mut stream: TcpStream = TcpStream::connect(stream.peer_addr().unwrap()).unwrap();
        let head: String = format!("{start}Content-Length: 1000000000\r\n\r\n");
        let response: String = send_parts(&mut stream, &head, &[], "Unauthorized");
        assert!(response.starts_with("HTTP/1.1 401 "), "{response}");
    };
    tokio::task::spawn_blocking(check).await.unwrap();
}

#[test]
fn clients() {
    let transport = LocalTransport::new(GreeterService::new(TestGreeter), ());
    let client: GreeterClient<_> = GreeterClient::new(transport);

    let request: GreetRequest = GreetRequest::default().with_name(Some("Ada".to_string()));
    let response: GreetResponse = run(client.greet(&request)).unwrap();
    assert_eq!(response.greeting(), Some("Hello, Ada!"));
    assert_eq!(
        run(client.step(&Point::new(1, 2))).unwrap(),
        Point::new(2, 3)
    );
    assert_eq!(run(client.color(2)).unwrap(), Some(Color::Green));
    assert_eq!(run(client.color(0)).unwrap(), None);
    assert_eq!(run(client.sum(&[1, 2, 3])).unwrap(), 6);

    // an error of the call
    let bad_request: ServiceErrorReason = ServiceErrorReason::BadRequest;
    assert_eq!(
        client_reason(run(client.greet(&GreetRequest::default()))),
        Err(bad_request)
    );

    // the calls of a client are named like the functions of the trait
    let transport = LocalTransport::new(NamesService::new(TestNames), ());
    let client: NamesClient<_> = NamesClient::new(transport);
    assert_eq!(run(client.r#type(1)).unwrap(), 2);
    assert_eq!(run(client.self_(1)).unwrap(), 3);
    assert_eq!(run(client.handle(1)).unwrap(), 4);
    assert_eq!(run(client.new_(1)).unwrap(), 5);
}

#[test]
fn sub_service_clients() {
    // the client of a sub-service has the transport of its client
    let items = LocalTransport::new(ItemsService::new(TestItems), ());
    let shop: ShopClient<_> = ShopClient::new(&items);
    assert_eq!(run(shop.items().price(3)).unwrap(), 300);
    let carts: CartsClient<_> = shop.carts();
    let nested: ItemsClient<_> = carts.items();
    assert_eq!(run(nested.price(4)).unwrap(), 400);
    let not_found: ServiceErrorReason = ServiceErrorReason::NotFound;
    assert_eq!(client_reason(run(carts.count(5))), Err(not_found));

    // a service with calls and a sub-service
    let shop: ShopClient<_> =
        ShopClient::new(LocalTransport::new(CartsService::new(TestCarts), ()));
    assert_eq!(run(shop.carts().count(5)).unwrap(), 6);

    // a sub-service of another schema file
    let shop: ShopClient<_> =
        ShopClient::new(LocalTransport::new(GreeterService::new(TestGreeter), ()));
    assert_eq!(run(shop.greeter().sum(&[1, 2, 3])).unwrap(), 6);
    let shop: ShopClient<_> =
        ShopClient::new(LocalTransport::new(NamesService::new(TestNames), ()));
    assert_eq!(run(shop.names().handle(1)).unwrap(), 4);

    // sub-services named like the members of a client and like keywords
    let names: SubNamesClient<_> = SubNamesClient::new(&items);
    assert_eq!(run(names.transport_().price(1)).unwrap(), 100);
    assert_eq!(run(names.new_().price(2)).unwrap(), 200);
    assert_eq!(run(names.r#type().price(3)).unwrap(), 300);
    assert_eq!(run(names.self_().price(4)).unwrap(), 400);
    assert_eq!(run(names.property().price(5)).unwrap(), 500);
    assert_eq!(run(names.goods().price(6)).unwrap(), 600);
}

#[test]
fn json_clients() {
    let transport =
        LocalTransport::new(GreeterService::new(TestGreeter), ()).with_format(Format::Json);
    assert_eq!(transport.format(), Format::Json);
    let client: GreeterClient<_> = GreeterClient::new(transport);

    // a call is in the format of the transport
    let request: GreetRequest = GreetRequest::default().with_name(Some("Ada".to_string()));
    let response: GreetResponse = run(client.greet(&request)).unwrap();
    assert_eq!(response.greeting(), Some("Hello, Ada!"));
    assert_eq!(
        run(client.step(&Point::new(1, 2))).unwrap(),
        Point::new(2, 3)
    );
    assert_eq!(run(client.color(2)).unwrap(), Some(Color::Green));
    assert_eq!(run(client.sum(&[1, 2, 3])).unwrap(), 6);
    let bad_request: ServiceErrorReason = ServiceErrorReason::BadRequest;
    assert_eq!(
        client_reason(run(client.greet(&GreetRequest::default()))),
        Err(bad_request)
    );

    // a response that isn't JSON of the type
    let client: GreeterClient<_> =
        GreeterClient::new(FixedTransport(Format::Json, b"{\"x\":1}".to_vec()));
    let found: Result<Point, ClientError> = run(client.step(&Point::new(1, 2)));
    assert!(
        matches!(found, Err(ClientError::InvalidResponse(_))),
        "{found:?}"
    );
}

#[test]
fn client_errors() {
    // a local transport gives every call the same context
    let client: NamesClient<_> =
        NamesClient::new(LocalTransport::new(NamesService::new(AddingNames), 10));
    assert_eq!(run(client.r#type(1)).unwrap(), 11);
    let transport = LocalTransport::new(NamesService::new(AddingNames), 10);

    // a local transport only has its own service
    let not_found: ServiceErrorReason = ServiceErrorReason::NotFound;
    let found: Result<Vec<u8>, ClientError> =
        run(transport.call("services.Greeter", "type", vec![1, 0, 0, 0]));
    assert_eq!(client_reason(found), Err(not_found));
    let found: Result<Vec<u8>, ClientError> =
        run(transport.call("services.Names", "missing", Vec::default()));
    assert_eq!(client_reason(found), Err(not_found));

    // a response that isn't a value of the type
    let client: GreeterClient<_> =
        GreeterClient::new(FixedTransport(Format::Binary, vec![1, 2, 3]));
    let found: Result<Point, ClientError> = run(client.step(&Point::new(1, 2)));
    assert!(
        matches!(found, Err(ClientError::InvalidResponse(_))),
        "{found:?}"
    );
}

#[tokio::test]
#[cfg_attr(miri, ignore)]
async fn http_clients() {
    let names: Router = authorized_router(
        Arc::new(NamesService::new(AddingNames)),
        Arc::new(NumberKeys),
    );
    let greeter: Router = router(Arc::new(GreeterService::new(TestGreeter)));
    let teapot: Router = Router::new().route(
        "/services.Greeter/teapot",
        axum::routing::post(|| async { StatusCode::IM_A_TEAPOT }),
    );
    let url: String = serve(names.merge(greeter).merge(teapot)).await;

    // a call goes to the router, and its headers go with it
    let transport: HttpTransport = HttpTransport::new(url.as_str());
    let client: GreeterClient<_> = GreeterClient::new(transport.clone());
    assert_eq!(
        client.step(&Point::new(1, 2)).await.unwrap(),
        Point::new(2, 3)
    );
    assert_eq!(client.sum(&[1, 2, 3]).await.unwrap(), 6);
    let keyed: HttpTransport = transport
        .clone()
        .with_header(AUTHORIZATION, "10".parse().unwrap());
    let client: NamesClient<_> = NamesClient::new(keyed.clone());
    assert_eq!(client.r#type(1).await.unwrap(), 11);

    // an error is the reason of its status, with its message from the body
    let forbidden: ServiceErrorReason = ServiceErrorReason::Forbidden;
    assert_eq!(client_reason(client.new_(1).await), Err(forbidden));
    let unauthorized: ServiceErrorReason = ServiceErrorReason::Unauthorized;
    let found: Result<u32, ClientError> = NamesClient::new(transport.clone()).r#type(1).await;
    assert_eq!(client_reason(found), Err(unauthorized));
    let found: Result<Vec<u8>, ClientError> =
        transport.call("services.Greeter", "step", vec![1]).await;
    let error: ServiceError = found.unwrap_err().service_error().unwrap().clone();
    assert_eq!(error.reason(), ServiceErrorReason::BadRequest);
    assert_eq!(error.message(), Some("expected at least 8 bytes, got 1"));
    let found: Result<Vec<u8>, ClientError> = transport
        .call("services.Greeter", "missing", Vec::default())
        .await;
    assert_eq!(client_reason(found), Err(ServiceErrorReason::NotFound));

    // a call in JSON, and its error
    let json: HttpTransport = transport.clone().with_format(Format::Json);
    let client: GreeterClient<_> = GreeterClient::new(json.clone());
    assert_eq!(
        client.step(&Point::new(1, 2)).await.unwrap(),
        Point::new(2, 3)
    );
    assert_eq!(client.sum(&[1, 2, 3]).await.unwrap(), 6);
    let found: Result<GreetResponse, ClientError> = client.greet(&GreetRequest::default()).await;
    assert_eq!(client_reason(found), Err(ServiceErrorReason::BadRequest));
    let found: Result<Vec<u8>, ClientError> =
        json.call("services.Greeter", "step", b"[1]".to_vec()).await;
    assert_eq!(client_reason(found), Err(ServiceErrorReason::BadRequest));

    // a status that isn't a reason
    let found: Result<Vec<u8>, ClientError> = transport
        .call("services.Greeter", "teapot", Vec::default())
        .await;
    assert!(matches!(found, Err(ClientError::Transport(_))), "{found:?}");
}

/// A binary-only service used to verify early `415` format rejection before body buffering.
#[derive(Debug, Default)]
struct BinaryOnlyService;

impl Service for BinaryOnlyService {
    type Context = ();

    const NAME: &'static str = "services.BinaryOnly";

    const CALLS: &'static [&'static str] = &["echo"];

    fn supports_format(&self, format: Format) -> bool {
        proto_packet::support::supports_format(format)
    }

    async fn handle(
        &self,
        _context: &(),
        call: &str,
        format: Format,
        request: &[u8],
    ) -> Result<Vec<u8>, ServiceError> {
        if call != "echo" {
            return Err(ServiceErrorReason::NotFound.into());
        }
        let value: u32 = proto_packet::support::decode_request(format, request)?;
        proto_packet::support::encode_response(format, &value)
    }
}

#[tokio::test]
async fn router_early_415_and_sanitized_500() {
    use axum::extract::DefaultBodyLimit;
    use proto_packet_test::levels::messages::Vine;

    // Unsupported format fails with `415` before buffering a body exceeding the body limit.
    let limited: Router = router(Arc::new(BinaryOnlyService)).layer(DefaultBodyLimit::max(4));
    let oversized_json: Request<Body> = Request::post("/services.BinaryOnly/echo")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(vec![b'0'; 64]))
        .unwrap();
    let response = limited.clone().oneshot(oversized_json).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // Binary requests past the body limit still return `413 Payload Too Large`.
    let oversized_binary: Request<Body> = Request::post("/services.BinaryOnly/echo")
        .header(CONTENT_TYPE, "application/octet-stream")
        .body(Body::from(vec![0u8; 64]))
        .unwrap();
    let response = limited.oneshot(oversized_binary).await.unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Response encoding failures return `500` without leaking raw internal error text.
    let mut too_deep: Vine = Vine::default().with_length(Some(1));
    for _ in 0..64 {
        too_deep = Vine::default().with_next(Some(Box::new(too_deep)));
    }
    let err: ServiceError =
        proto_packet::support::encode_response(Format::Binary, &too_deep).unwrap_err();
    assert_eq!(err.reason(), ServiceErrorReason::InternalServerError);
    assert_eq!(err.message(), None);

    let err: ServiceError =
        proto_packet::support::encode_serial_response(Format::Binary, &too_deep).unwrap_err();
    assert_eq!(err.reason(), ServiceErrorReason::InternalServerError);
    assert_eq!(err.message(), None);
}

#[tokio::test]
#[cfg_attr(miri, ignore)]
async fn http_transport_hardening() {
    use axum::extract::DefaultBodyLimit;
    use axum::http::{HeaderMap, HeaderValue, Uri};
    use std::io::{Read, Write};

    let custom: Router = Router::new()
        .route(
            "/services.Check/single_ct",
            axum::routing::post(|headers: HeaderMap| async move {
                let count: usize = headers.get_all(CONTENT_TYPE).iter().count();
                let ct: &str = headers
                    .get(CONTENT_TYPE)
                    .and_then(|v: &HeaderValue| v.to_str().ok())
                    .unwrap_or("");
                assert_eq!(count, 1, "expected one Content-Type header");
                assert_eq!(ct, "application/octet-stream");
                StatusCode::OK
            }),
        )
        .route(
            "/api/services.Check/query",
            axum::routing::post(|uri: Uri| async move {
                assert_eq!(uri.path(), "/api/services.Check/query");
                assert_eq!(uri.query(), Some("token=secret"));
                StatusCode::OK
            }),
        )
        .route(
            "/services.Check/redirect",
            axum::routing::post(|| async {
                (
                    StatusCode::TEMPORARY_REDIRECT,
                    [(axum::http::header::LOCATION, "/services.Check/single_ct")],
                )
            }),
        )
        .route(
            "/services.Check/large",
            axum::routing::post(|| async { (StatusCode::OK, vec![0xABu8; 32]) }),
        )
        .route(
            "/services.Check/proxy_502",
            axum::routing::post(|| async { (StatusCode::BAD_GATEWAY, "upstream timed out") }),
        )
        .route(
            "/services.Check/empty_502",
            axum::routing::post(|| async { (StatusCode::BAD_GATEWAY, "") }),
        )
        .route(
            "/services.Check/limit",
            axum::routing::post(|_body: Bytes| async { StatusCode::OK })
                .layer(DefaultBodyLimit::max(4)),
        );
    let url: String = serve(custom).await;

    // A user-provided `Content-Type` header is overwritten rather than duplicated.
    let transport: HttpTransport = HttpTransport::new(url.as_str())
        .with_header(CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    transport
        .call("services.Check", "single_ct", Vec::new())
        .await
        .unwrap();

    // Base URL query strings are preserved instead of corrupted by path concatenation.
    let with_query: HttpTransport = HttpTransport::new(format!("{url}api?token=secret"));
    with_query
        .call("services.Check", "query", Vec::new())
        .await
        .unwrap();

    // Path traversal and query/fragment injection in service or call names are rejected.
    let plain: HttpTransport = HttpTransport::new(url.as_str());
    for (service, call) in [
        ("../admin", "single_ct"),
        ("services.Check", "../single_ct"),
        ("services.Check", "single_ct?fmt=json"),
        ("services.Check", "single_ct#frag"),
        ("services.Check", "a/b"),
        ("services.Check", "%2e%2e"),
        ("", "single_ct"),
        ("services.Check", ""),
    ] {
        let found: Result<Vec<u8>, ClientError> = plain.call(service, call, Vec::new()).await;
        assert!(
            matches!(found, Err(ClientError::Transport(_))),
            "service={service:?}, call={call:?}, found={found:?}"
        );
    }

    // Default client does not follow HTTP redirects.
    let found: Result<Vec<u8>, ClientError> =
        plain.call("services.Check", "redirect", Vec::new()).await;
    assert!(matches!(found, Err(ClientError::Transport(_))), "{found:?}");

    // Bounded response limit rejects oversized responses with Content-Length.
    let bounded: HttpTransport = plain.clone().with_max_response_bytes(16);
    let found: Result<Vec<u8>, ClientError> =
        bounded.call("services.Check", "large", Vec::new()).await;
    assert!(matches!(found, Err(ClientError::Transport(_))), "{found:?}");

    // Bounded response limit also rejects oversized chunked responses without Content-Length.
    let listener: std::net::TcpListener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let chunked_addr: SocketAddr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut req_buf: [u8; 512] = [0; 512];
        let _ = socket.read(&mut req_buf);
        let response: &[u8] = concat!(
            "HTTP/1.1 200 OK\r\n",
            "Transfer-Encoding: chunked\r\n\r\n",
            "10\r\n0123456789abcdef\r\n",
            "10\r\n0123456789abcdef\r\n",
            "0\r\n\r\n"
        )
        .as_bytes();
        let _ = socket.write_all(response);
    });
    let chunked_transport: HttpTransport =
        HttpTransport::new(format!("http://{chunked_addr}")).with_max_response_bytes(16);
    let found: Result<Vec<u8>, ClientError> = chunked_transport
        .call("services.Check", "chunked", Vec::new())
        .await;
    assert!(matches!(found, Err(ClientError::Transport(_))), "{found:?}");

    // Non-conforming proxy error bodies are preserved as the service error message.
    let err: ServiceError = plain
        .call("services.Check", "proxy_502", Vec::new())
        .await
        .unwrap_err()
        .service_error()
        .unwrap()
        .clone();
    assert_eq!(err.reason(), ServiceErrorReason::BadGateway);
    assert_eq!(err.message(), Some("upstream timed out"));

    let err: ServiceError = plain
        .call("services.Check", "empty_502", Vec::new())
        .await
        .unwrap_err()
        .service_error()
        .unwrap()
        .clone();
    assert_eq!(err.reason(), ServiceErrorReason::BadGateway);
    assert_eq!(err.message(), None);

    // `413 Payload Too Large` maps to a transport error.
    let found: Result<Vec<u8>, ClientError> =
        plain.call("services.Check", "limit", vec![0u8; 32]).await;
    assert!(matches!(found, Err(ClientError::Transport(_))), "{found:?}");
}
