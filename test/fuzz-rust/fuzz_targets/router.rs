//! Checks any query, content type, and authorization on each generated service router.

#![no_main]

mod support;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::request::Parts as RequestParts;
use axum::http::{HeaderValue, Request, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use libfuzzer_sys::fuzz_target;
use proto_packet::service::{
    Authorize, Format, Service, ServiceError, ServiceErrorReason, authorized_router, router,
};
use proto_packet_test::services::{GreeterService, NamesService, SilentService};
use std::sync::{Arc, LazyLock};
use support::{FuzzGreeter, FuzzNames, FuzzSilent, handle, run};
use tower::ServiceExt;

/// The authorization token accepted by [FuzzAuthorizer].
const VALID_TOKEN: &[u8] = b"Bearer ok";

/// An authorizer that checks the `Authorization` header.
struct FuzzAuthorizer;

impl Authorize for FuzzAuthorizer {
    type Context = ();

    async fn authorize(
        &self,
        _service: &str,
        _call: &str,
        parts: &RequestParts,
    ) -> Result<Self::Context, ServiceError> {
        let Some(value) = parts.headers.get(AUTHORIZATION) else {
            return Err(ServiceErrorReason::Unauthorized.into());
        };
        if value.as_bytes() == VALID_TOKEN {
            Ok(())
        } else {
            Err(ServiceErrorReason::Forbidden.into())
        }
    }
}

/// The router of every service, merged like a server with more than one service.
static ROUTER: LazyLock<Router> = LazyLock::new(|| {
    router(Arc::new(GreeterService::new(FuzzGreeter)))
        .merge(router(Arc::new(NamesService::new(FuzzNames))))
        .merge(router(Arc::new(SilentService::new(FuzzSilent))))
});

/// The authorized router of every service.
static AUTH_ROUTER: LazyLock<Router> = LazyLock::new(|| {
    let authorizer: Arc<FuzzAuthorizer> = Arc::new(FuzzAuthorizer);
    authorized_router(
        Arc::new(GreeterService::new(FuzzGreeter)),
        authorizer.clone(),
    )
    .merge(authorized_router(
        Arc::new(NamesService::new(FuzzNames)),
        authorizer.clone(),
    ))
    .merge(authorized_router(
        Arc::new(SilentService::new(FuzzSilent)),
        authorizer,
    ))
});

/// The status, content type, and body of a response.
type Parts = (StatusCode, Option<HeaderValue>, Bytes);

/// Gets the parts of the `response`.
fn parts(response: Response) -> Parts {
    let status: StatusCode = response.status();
    let content_type: Option<HeaderValue> = response.headers().get(CONTENT_TYPE).cloned();
    let body: Bytes = run(to_bytes(response.into_body(), usize::MAX)).unwrap();
    (status, content_type, body)
}

/// Creates a request for `call` with `query`, `content_type`, optional `auth`, and `body`.
///
/// # Note
/// - An empty `query` or `content_type` isn't sent.
/// - `None` is a header or URI that HTTP can't send.
fn request<S>(
    call: &str,
    query: &[u8],
    content_type: &[u8],
    auth: Option<&[u8]>,
    body: &[u8],
) -> Option<Request<Body>>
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
    if let Some(auth) = auth {
        request = request.header(AUTHORIZATION, HeaderValue::from_bytes(auth).ok()?);
    }
    request.body(Body::from(body.to_vec())).ok()
}

/// Gets the format with the media type of the `content_type`.
///
/// # Note
/// - The parameters of the media type are ignored, and so is its case.
fn media_type_format(content_type: &[u8]) -> Option<Format> {
    let media_type: &[u8] = content_type
        .split(|byte: &u8| *byte == b';')
        .next()
        .unwrap_or_default()
        .trim_ascii();
    [Format::Binary, Format::Json]
        .into_iter()
        .find(|format: &Format| media_type.eq_ignore_ascii_case(format.media_type().as_bytes()))
}

/// Gets the format the router must pick for `query` and `content_type`.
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

/// Checks `call` on both the plain and authorized routers.
fn check_call<S>(service: &S, call: &str, query: &[u8], content_type: &[u8], body: &[u8])
where
    S: Service<Context = ()>,
{
    let Some(plain_request) = request::<S>(call, query, content_type, None, body) else {
        return;
    };
    let expected: Parts = match expected_format(plain_request.uri().query(), content_type) {
        Some(format) => match handle(service, call, format, body) {
            Ok(response) => {
                let media_type: HeaderValue = HeaderValue::from_static(format.media_type());
                (StatusCode::OK, Some(media_type), Bytes::from(response))
            }
            Err(error) => parts(error.into_response()),
        },
        None => parts(ServiceError::from(ServiceErrorReason::UnsupportedMediaType).into_response()),
    };
    let response: Response = run(ROUTER.clone().oneshot(plain_request)).unwrap();
    assert_eq!(parts(response), expected, "{call}");

    let missing_auth = request::<S>(call, query, content_type, None, body).unwrap();
    let unauthorized: Parts =
        parts(ServiceError::from(ServiceErrorReason::Unauthorized).into_response());
    let response: Response = run(AUTH_ROUTER.clone().oneshot(missing_auth)).unwrap();
    assert_eq!(parts(response), unauthorized, "{call}: unauthorized");

    let wrong_token: &[u8] = if content_type == VALID_TOKEN {
        b"Bearer wrong"
    } else {
        content_type
    };
    if let Some(bad_auth) = request::<S>(call, query, content_type, Some(wrong_token), body) {
        let forbidden: Parts =
            parts(ServiceError::from(ServiceErrorReason::Forbidden).into_response());
        let response: Response = run(AUTH_ROUTER.clone().oneshot(bad_auth)).unwrap();
        assert_eq!(parts(response), forbidden, "{call}: forbidden");
    }

    let valid_auth = request::<S>(call, query, content_type, Some(VALID_TOKEN), body).unwrap();
    let response: Response = run(AUTH_ROUTER.clone().oneshot(valid_auth)).unwrap();
    assert_eq!(parts(response), expected, "{call}: authorized");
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
