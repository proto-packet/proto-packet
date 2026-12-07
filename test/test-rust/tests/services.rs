use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::http::header::CONTENT_TYPE;
use axum::http::{Request, StatusCode};
use proto_packet::service::{Format, Service, ServiceError, ServiceErrorReason, router};
use proto_packet::types::Float64;
use proto_packet_test::enums::colors::Color;
use proto_packet_test::services::{
    GreetRequest, GreetResponse, Greeter, GreeterService, Names, NamesService, Silent,
    SilentService,
};
use proto_packet_test::structs::nested::Point;
use std::future::Future;
use std::num::NonZeroU16;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use tower::ServiceExt;

/// The greeter of the tests.
#[derive(Debug, Default)]
struct TestGreeter;

impl Greeter for TestGreeter {
    async fn greet(&self, request: GreetRequest) -> Result<GreetResponse, ServiceError> {
        let name: &str = request.name().ok_or(ServiceErrorReason::BadRequest)?;
        Ok(GreetResponse::default().with_greeting(Some(format!("Hello, {name}!"))))
    }

    async fn step(&self, request: Point) -> Result<Point, ServiceError> {
        Ok(Point::new(request.x() + 1, request.y() + 1))
    }

    async fn color(&self, request: u16) -> Result<Option<Color>, ServiceError> {
        Ok(NonZeroU16::new(request).map(Color::from_tag_number))
    }

    async fn sum(&self, request: Vec<u32>) -> Result<u64, ServiceError> {
        Ok(request.into_iter().map(u64::from).sum())
    }
}

/// The service with calls named like keywords & like functions of the tests.
#[derive(Debug, Default)]
struct TestNames;

impl Names for TestNames {
    async fn r#type(&self, request: u32) -> Result<u32, ServiceError> {
        Ok(request + 1)
    }

    async fn self_(&self, request: u32) -> Result<u32, ServiceError> {
        Ok(request + 2)
    }

    async fn handle(&self, request: u32) -> Result<u32, ServiceError> {
        Ok(request + 3)
    }

    async fn new_(&self, request: u32) -> Result<u32, ServiceError> {
        Ok(request + 4)
    }
}

/// The service without calls of the tests.
#[derive(Debug, Default)]
struct TestSilent;

impl Silent for TestSilent {}

/// Runs the `future`, which never waits, to its end.
fn run<F>(future: F) -> F::Output
where
    F: Future,
{
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future waits"),
    }
}

/// Handles the `call` with the binary `request` with the `service`.
fn handle<S>(service: &S, call: &str, request: &[u8]) -> Result<Vec<u8>, ServiceError>
where
    S: Service,
{
    run(service.handle(call, Format::Binary, request))
}

/// Handles the `call` with the JSON `request` with the `service`. Gets the JSON response.
fn handle_json<S>(service: &S, call: &str, request: &str) -> Result<String, ServiceError>
where
    S: Service,
{
    run(service.handle(call, Format::Json, request.as_bytes()))
        .map(|response: Vec<u8>| String::from_utf8(response).unwrap())
}

/// Encodes the `value`.
fn encode<T>(value: &T) -> Vec<u8>
where
    T: proto_packet::io::Element,
{
    proto_packet::support::encode_response(Format::Binary, value).unwrap()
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
    let response: Vec<u8> = handle(&service, "greet", &encode(&request)).unwrap();
    assert_eq!(
        GreetResponse::decode_from_slice(&response)
            .unwrap()
            .greeting(),
        Some("Hello, Ada!")
    );

    let response: Vec<u8> = handle(&service, "step", &encode(&Point::new(1, 2))).unwrap();
    assert_eq!(
        Point::decode_from_slice(&response).unwrap(),
        Point::new(2, 3)
    );

    // a response is any type, like a request
    let response: Vec<u8> = handle(&service, "color", &encode(&2u16)).unwrap();
    assert_eq!(response, encode(&Some(Color::Green)));
    let response: Vec<u8> = handle(&service, "color", &encode(&0u16)).unwrap();
    assert_eq!(response, encode(&None::<Color>));

    let response: Vec<u8> = handle(&service, "sum", &encode(&vec![1u32, 2, 3])).unwrap();
    assert_eq!(response, encode(&6u64));
}

/// Gets the reason of the error of the `result`.
fn reason<T>(result: Result<T, ServiceError>) -> Result<T, ServiceErrorReason> {
    result.map_err(|error: ServiceError| error.reason())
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
        handle(&service, "greet", &encode(&GreetRequest::default())),
        Err(bad_request.into())
    );

    let silent: SilentService<TestSilent> = SilentService::new(TestSilent);
    assert_eq!(handle(&silent, "anything", &[]), Err(not_found.into()));
}

#[test]
fn json_calls() {
    let service: GreeterService<TestGreeter> = GreeterService::new(TestGreeter);

    // the request & the response are in their serde forms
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

    // a type without serde forms is only binary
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
        let bytes: Vec<u8> = handle(&service, call, &encode(&1u32)).unwrap();
        assert_eq!(bytes, encode(&response), "call: {call}");
    }
}

/// Posts the `request` to the `path` of the `router`. Gets the status & the body.
async fn post(router: Router, path: &str, request: Vec<u8>) -> (StatusCode, Bytes) {
    let (status, _, body) = post_with_type(router, path, request).await;
    (status, body)
}

/// Posts the `request` to the `path` of the `router`. Gets the status, the content type & the
/// body.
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

#[tokio::test]
async fn routes() {
    let router: Router = router(Arc::new(GreeterService::new(TestGreeter)));

    let (status, body) = post(
        router.clone(),
        "/services.Greeter/step",
        encode(&Point::new(5, 6)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(Point::decode_from_slice(&body).unwrap(), Point::new(6, 7));

    // an error is its status, with its reason phrase & its message as the body
    let (status, body) = post(router.clone(), "/services.Greeter/step", vec![1]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, "Bad Request: expected at least 8 bytes, got 1");

    let (status, _) = post(router, "/services.Greeter/missing", Vec::default()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn route_formats() {
    let router: Router = router(Arc::new(GreeterService::new(TestGreeter)));
    let point: Vec<u8> = encode(&Point::new(5, 6));
    let json: Vec<u8> = br#"{"x":5,"y":6}"#.to_vec();

    // the `fmt` query parameter is the format, which is binary without it
    let test_cases: [(&str, &Vec<u8>, &str, &[u8]); 4] = [
        (
            "",
            &point,
            "application/octet-stream",
            &encode(&Point::new(6, 7)),
        ),
        (
            "?fmt=binary",
            &point,
            "application/octet-stream",
            &encode(&Point::new(6, 7)),
        ),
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
