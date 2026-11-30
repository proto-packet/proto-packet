use crate::service::{Format, Service, ServiceError, ServiceErrorReason};
use axum::Router;
use axum::body::Bytes;
use axum::extract::RawQuery;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

/// The query parameter with the name of the format of a call.
const FORMAT_PARAM: &str = "fmt";

/// Creates the axum router of the `service`.
///
/// # Note
/// - Each call is a `POST` to `/{name}/{call}`, with the request as the body & the response as
///   the body of the answer. (ex: `/services.calls.Greeter/greet`)
/// - The `fmt` query parameter is the format of the request & the response, which is binary
///   without it. (ex: `?fmt=json`) A format that isn't supported is `UnsupportedMediaType`.
/// - An error is its HTTP status, with its reason phrase as the body.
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
            axum::routing::post(move |RawQuery(query): RawQuery, request: Bytes| {
                let service: Arc<S> = service.clone();
                async move {
                    let format: Format = match format(query.as_deref()) {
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
            }),
        );
    }
    router
}

/// Gets the format of the `query` of a call.
///
/// # Errors
/// Returns an `UnsupportedMediaType` error if the format has no name of a [Format].
fn format(query: Option<&str>) -> Result<Format, ServiceError> {
    let name: Option<&str> = query.and_then(|query: &str| {
        query.split('&').find_map(|param: &str| {
            param
                .strip_prefix(FORMAT_PARAM)
                .and_then(|rest: &str| rest.strip_prefix('='))
        })
    });
    match name {
        Some(name) => {
            Format::from_name(name).ok_or_else(|| ServiceErrorReason::UnsupportedMediaType.into())
        }
        None => Ok(Format::Binary),
    }
}

impl IntoResponse for ServiceError {
    fn into_response(self) -> Response {
        let status: StatusCode = StatusCode::from_u16(self.reason().status_code())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, self.reason().reason_phrase()).into_response()
    }
}
