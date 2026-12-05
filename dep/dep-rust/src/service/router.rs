use crate::service::{Format, Service, ServiceError, ServiceErrorReason};
use axum::Router;
use axum::body::Bytes;
use axum::extract::RawQuery;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

/// The query parameter with the name of the format of a call.
const FORMAT_PARAM: &str = "fmt";

/// Creates the axum router of the `service`.
///
/// # Note
/// - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
/// - The request is the body, & so is the response.
/// - The `Content-Type` of the request is the format of the request & the response.
/// - The `fmt` query parameter is the format when it is given. (ex: `?fmt=json`)
/// - The format is binary without either.
/// - A format that isn't supported is `UnsupportedMediaType`.
/// - An error is its HTTP status, with its reason phrase & its message as the body.
/// - The body limit is axum's default, so add a `DefaultBodyLimit` layer for larger calls.
///
/// # Panics
/// Panics if two calls have the same path, or if a name isn't a valid path segment.
pub fn router<S>(service: Arc<S>) -> Router
where
    S: Service + 'static,
{
    let mut router: Router = Router::new();
    for call in S::CALLS {
        let path: String = format!("/{}/{call}", S::NAME);
        let service: Arc<S> = service.clone();
        router = router.route(
            path.as_str(),
            axum::routing::post(
                move |RawQuery(query): RawQuery, headers: HeaderMap, request: Bytes| {
                    handle_call(service.clone(), call, query, headers, request)
                },
            ),
        );
    }
    router
}

/// Handles the `call` of the `service` with the `query`, the `headers` & the `request`.
async fn handle_call<S>(
    service: Arc<S>,
    call: &'static str,
    query: Option<String>,
    headers: HeaderMap,
    request: Bytes,
) -> Response
where
    S: Service,
{
    let format: Format = match call_format(query.as_deref(), headers.get(CONTENT_TYPE)) {
        Ok(format) => format,
        Err(error) => return error.into_response(),
    };
    match service.handle(call, format, &request).await {
        Ok(response) => (
            StatusCode::OK,
            [(CONTENT_TYPE, format.media_type())],
            response,
        )
            .into_response(),
        Err(error) => error.into_response(),
    }
}

/// Gets the format of a call from the `fmt` parameter of its `query`, or from its `content_type`.
///
/// # Errors
/// Returns an `UnsupportedMediaType` error if the format isn't a [Format].
fn call_format(
    query: Option<&str>,
    content_type: Option<&HeaderValue>,
) -> Result<Format, ServiceError> {
    let format: Option<Format> = match (format_param(query), content_type) {
        (Some(name), _) => Format::from_name(name),
        (None, Some(content_type)) => media_type(content_type).and_then(Format::from_media_type),
        (None, None) => Some(Format::Binary),
    };
    format.ok_or_else(|| ServiceErrorReason::UnsupportedMediaType.into())
}

/// Gets the media type of the `content_type`, without its parameters.
///
/// # Note
/// - A parameter can have bytes that aren't ASCII, so the parameters are cut off first.
fn media_type(content_type: &HeaderValue) -> Option<&str> {
    let media_type: &[u8] = content_type
        .as_bytes()
        .split(|byte: &u8| *byte == b';')
        .next()?;
    std::str::from_utf8(media_type)
        .ok()
        .filter(|media_type: &&str| media_type.is_ascii())
}

/// Gets the value of the `fmt` parameter of the `query`.
fn format_param(query: Option<&str>) -> Option<&str> {
    query?.split('&').find_map(|param: &str| {
        param
            .strip_prefix(FORMAT_PARAM)
            .and_then(|rest: &str| rest.strip_prefix('='))
    })
}
