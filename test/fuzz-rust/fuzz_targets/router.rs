//! Checks any query & content type on each call of each generated service, through its router.

#![no_main]

mod support;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, Request, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use libfuzzer_sys::fuzz_target;
use proto_packet::service::{Format, Service, ServiceError, ServiceErrorReason, router};
use proto_packet_test::services::{GreeterService, NamesService, SilentService};
use std::sync::{Arc, LazyLock};
use support::{FuzzGreeter, FuzzNames, FuzzSilent, handle, run};
use tower::ServiceExt;

/// The router of every service, merged like a server with more than one service.
static ROUTER: LazyLock<Router> = LazyLock::new(|| {
    router(Arc::new(GreeterService::new(FuzzGreeter)))
        .merge(router(Arc::new(NamesService::new(FuzzNames))))
        .merge(router(Arc::new(SilentService::new(FuzzSilent))))
});

/// The status, the content type & the body of a response.
type Parts = (StatusCode, Option<HeaderValue>, Bytes);

/// Gets the parts of the `response`.
fn parts(response: Response) -> Parts {
    let status: StatusCode = response.status();
    let content_type: Option<HeaderValue> = response.headers().get(CONTENT_TYPE).cloned();
    let body: Bytes = run(to_bytes(response.into_body(), usize::MAX)).unwrap();
    (status, content_type, body)
}

/// Creates the request of the `call` of the service with the `query`, `content_type` & `body`.
///
/// # Note
/// - An empty `query` or `content_type` isn't sent.
/// - `None` is a `query` or a `content_type` that HTTP can't send.
fn request<S>(call: &str, query: &[u8], content_type: &[u8], body: &[u8]) -> Option<Request<Body>>
where
    S: Service,
{
    let mut uri: Vec<u8> = format!("/{}/{call}", S::NAME).into_bytes();
    if !query.is_empty() {
        uri.push(b'?');
        uri.extend_from_slice(query);
    }
    let mut request = Request::post(Uri::try_from(uri).ok()?);
    if !content_type.is_empty() {
        request = request.header(CONTENT_TYPE, HeaderValue::from_bytes(content_type).ok()?);
    }
    request.body(Body::from(body.to_vec())).ok()
}

/// Gets the format with the media type of the `content_type`.
///
/// # Note
/// - The parameters of the media type are ignored, & so is its case.
/// - A `content_type` with a byte that isn't ASCII has no format, even in a parameter.
fn media_type_format(content_type: &[u8]) -> Option<Format> {
    if !content_type.is_ascii() {
        return None;
    }
    let media_type: &[u8] = content_type
        .split(|byte: &u8| *byte == b';')
        .next()
        .unwrap_or_default()
        .trim_ascii();
    [Format::Binary, Format::Json]
        .into_iter()
        .find(|format: &Format| media_type.eq_ignore_ascii_case(format.media_type().as_bytes()))
}

/// Gets the format the router must pick for the `query` & the `content_type` of a request.
///
/// # Note
/// - The first `fmt` parameter of the `query` names the format.
/// - Without one the format is the one of the `content_type`.
/// - Without either the format is binary.
/// - `None` is a format that isn't supported.
fn expected_format(query: Option<&str>, content_type: &[u8]) -> Option<Format> {
    let name: Option<&str> = query
        .unwrap_or_default()
        .split('&')
        .find_map(|param: &str| {
            let (key, name): (&str, &str) = param.split_once('=')?;
            (key == "fmt").then_some(name)
        });
    match name {
        Some(name) => [Format::Binary, Format::Json]
            .into_iter()
            .find(|format: &Format| format.name() == name),
        None if content_type.is_empty() => Some(Format::Binary),
        None => media_type_format(content_type),
    }
}

/// Checks the `call` of the `service` with the `query`, the `content_type` & the `body`.
///
/// # Note
/// - A format that isn't supported is an unsupported media type.
/// - The response is the one the service gives for the format, with its media type.
/// - An error of the service is its response.
fn check_call<S>(service: &S, call: &str, query: &[u8], content_type: &[u8], body: &[u8])
where
    S: Service,
{
    let Some(request) = request::<S>(call, query, content_type, body) else {
        return;
    };
    let expected: Parts = match expected_format(request.uri().query(), content_type) {
        Some(format) => match handle(service, call, format, body) {
            Ok(response) => {
                let media_type: HeaderValue = HeaderValue::from_static(format.media_type());
                (StatusCode::OK, Some(media_type), Bytes::from(response))
            }
            Err(error) => parts(error.into_response()),
        },
        None => parts(ServiceError::from(ServiceErrorReason::UnsupportedMediaType).into_response()),
    };
    let response: Response = run(ROUTER.clone().oneshot(request)).unwrap();
    assert_eq!(parts(response), expected, "{call}");
}

fuzz_target!(|bytes: &[u8]| {
    let mut lines = bytes.splitn(3, |byte: &u8| *byte == b'\n');
    let query: &[u8] = lines.next().unwrap_or_default();
    let content_type: &[u8] = lines.next().unwrap_or_default();
    let body: &[u8] = lines.next().unwrap_or_default();

    let greeter: GreeterService<FuzzGreeter> = GreeterService::new(FuzzGreeter);
    for call in GreeterService::<FuzzGreeter>::CALLS {
        check_call(&greeter, call, query, content_type, body);
    }

    let names: NamesService<FuzzNames> = NamesService::new(FuzzNames);
    for call in NamesService::<FuzzNames>::CALLS {
        check_call(&names, call, query, content_type, body);
    }
});
