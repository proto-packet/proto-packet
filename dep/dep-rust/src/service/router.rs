use crate::service::{
    Authorize, Format, NoAuthorization, Service, ServiceError, ServiceErrorReason,
};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{FromRequest, Request};
use axum::http::header::CONTENT_TYPE;
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

/// The query parameter with the name of the format of a call.
const FORMAT_PARAM: &str = "fmt";

/// Creates the axum router of the `service`, which authorizes every call.
///
/// # Note
/// - It is the [authorized_router] of an authorizer with no context.
///
/// # Panics
/// Panics if two calls have the same path, or if a name isn't a valid path segment.
pub fn router<S>(service: Arc<S>) -> Router
where
    S: Service<Context = ()> + 'static,
{
    authorized_router(service, Arc::new(NoAuthorization))
}

/// Creates the axum router of the `service`, with the `authorizer` of its calls.
///
/// # Note
/// - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
/// - The request is the body, and so is the response.
/// - The `Content-Type` of the request is the format of the request and the response.
/// - The `fmt` query parameter is the format when it is given. (ex: `?fmt=json`)
/// - The format is binary without either.
/// - A call is authorized first, then a format that isn't supported is `UnsupportedMediaType`.
/// - An error is its HTTP status, with its reason phrase and its message as the body.
/// - The body limit is axum's default, so add a `DefaultBodyLimit` layer for larger calls.
///
/// # Panics
/// Panics if two calls have the same path, or if a name isn't a valid path segment.
pub fn authorized_router<S, A>(service: Arc<S>, authorizer: Arc<A>) -> Router
where
    S: Service + 'static,
    A: Authorize<Context = S::Context> + 'static,
{
    let mut router: Router = Router::new();
    for call in S::CALLS {
        let path: String = format!("/{}/{call}", S::NAME);
        let service: Arc<S> = service.clone();
        let authorizer: Arc<A> = authorizer.clone();
        router = router.route(
            path.as_str(),
            axum::routing::post(move |request: Request| {
                handle_call(service.clone(), authorizer.clone(), call, request)
            }),
        );
    }
    router
}

/// Handles the `call` of the `service` with the `request`, once the `authorizer` authorizes it.
async fn handle_call<S, A>(
    service: Arc<S>,
    authorizer: Arc<A>,
    call: &'static str,
    request: Request,
) -> Response
where
    S: Service,
    A: Authorize<Context = S::Context>,
{
    let (parts, body): (Parts, Body) = request.into_parts();
    let context: S::Context = match authorizer.authorize(S::NAME, call, &parts).await {
        Ok(context) => context,
        Err(error) => return error.into_response(),
    };
    let format: Format = match call_format(parts.uri.query(), parts.headers.get(CONTENT_TYPE)) {
        Ok(format) => format,
        Err(error) => return error.into_response(),
    };
    if !service.supports_format(format) {
        return ServiceError::from(ServiceErrorReason::UnsupportedMediaType).into_response();
    }
    let request: Bytes = match Bytes::from_request(Request::from_parts(parts, body), &()).await {
        Ok(request) => request,
        Err(rejection) => return rejection.into_response(),
    };
    match service.handle(&context, call, format, &request).await {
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
