use crate::service::{ClientError, Format, ServiceError, ServiceErrorReason, Transport};
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use reqwest::{Client, Response};

/// A transport that calls a service over HTTP, like its router serves it.
///
/// # Note
/// - Each call is a `POST` of its request to `{url}/{name}/{call}`, with the media type of its format.
/// - An error is the reason of its status, with the body after its reason phrase as its message.
/// - A status that isn't a reason is a `Transport` error.
/// - An `https` URL needs a TLS feature of reqwest.
#[derive(Clone, Debug)]
pub struct HttpTransport {
    client: Client,
    url: String,
    headers: HeaderMap,
    format: Format,
}

impl HttpTransport {
    //! Construction

    /// Creates a new [HttpTransport] of the services at the `url`. (ex: `https://example.com/api`)
    pub fn new<U>(url: U) -> Self
    where
        U: Into<String>,
    {
        Self::from_client(Client::new(), url)
    }

    /// Creates a new [HttpTransport] of the services at the `url`, which calls with the `client`.
    pub fn from_client<U>(client: Client, url: U) -> Self
    where
        U: Into<String>,
    {
        let mut url: String = url.into();
        while url.ends_with('/') {
            url.pop();
        }
        Self {
            client,
            url,
            headers: HeaderMap::default(),
            format: Format::Binary,
        }
    }

    /// Sets the header with the `name` to the `value` for every call. (ex: `Authorization`)
    pub fn with_header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.headers.insert(name, value);
        self
    }

    /// Sets the `format` of the requests & the responses, which is binary by default.
    pub const fn with_format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }
}

impl Transport for HttpTransport {
    fn format(&self) -> Format {
        self.format
    }

    async fn call(
        &self,
        service: &str,
        call: &str,
        request: Vec<u8>,
    ) -> Result<Vec<u8>, ClientError> {
        let response: Response = self
            .client
            .post(format!("{}/{service}/{call}", self.url))
            .headers(self.headers.clone())
            .header(CONTENT_TYPE, self.format.media_type())
            .body(request)
            .send()
            .await
            .map_err(|error: reqwest::Error| ClientError::Transport(Box::new(error)))?;
        let status: u16 = response.status().as_u16();
        let body: Vec<u8> = response
            .bytes()
            .await
            .map_err(|error: reqwest::Error| ClientError::Transport(Box::new(error)))?
            .to_vec();
        if status == 200 {
            Ok(body)
        } else {
            Err(status_error(status, &body))
        }
    }
}

/// Gets the error of a response with the `status` & the `body`, which isn't a success.
fn status_error(status: u16, body: &[u8]) -> ClientError {
    let Some(reason) = ServiceErrorReason::from_status_code(status) else {
        return ClientError::Transport(format!("unexpected status: {status}").into());
    };
    let error: ServiceError = ServiceError::new(reason);
    let message: Option<&str> = std::str::from_utf8(body)
        .ok()
        .and_then(|body: &str| body.strip_prefix(reason.reason_phrase()))
        .and_then(|rest: &str| rest.strip_prefix(": "));
    match message {
        Some(message) => error.with_message(message).into(),
        None => error.into(),
    }
}
