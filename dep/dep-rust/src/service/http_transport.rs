use crate::service::{ClientError, Format, ServiceError, ServiceErrorReason, Transport};
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{Client, Response, Url};
use std::time::Duration;

/// A transport that calls a service over HTTP, like its router serves it.
///
/// # Note
/// - Each call is a `POST` of its request to `{url}/{name}/{call}`, with the media type of its format.
/// - Redirects are disabled on the default client so requests are not replayed elsewhere.
/// - An error is the reason of its status, with the body after its reason phrase as its message.
/// - A status that isn't a reason is a `Transport` error.
/// - An `https` URL needs a TLS feature of reqwest.
#[derive(Clone, Debug)]
pub struct HttpTransport {
    client: Client,
    url: String,
    headers: HeaderMap,
    format: Format,
    max_response_bytes: usize,
}

impl HttpTransport {
    //! Constants

    /// The default maximum response size in bytes.
    pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

    /// The default connection timeout for [HttpTransport::new].
    const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

    /// The default total request timeout for [HttpTransport::new].
    const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

    /// The maximum initial buffer capacity pre-allocated from an untrusted content length.
    const MAX_INITIAL_CAPACITY: usize = 64 * 1024;
}

impl HttpTransport {
    //! Construction

    /// Creates a new [HttpTransport] of the services at the `url`. (ex: `https://example.com/api`)
    ///
    /// # Note
    /// - The default client disables redirects and sets connection and request timeouts.
    pub fn new<U>(url: U) -> Self
    where
        U: Into<String>,
    {
        let client: Client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(Self::DEFAULT_CONNECT_TIMEOUT)
            .timeout(Self::DEFAULT_TIMEOUT)
            .build()
            .unwrap_or_else(|_| Client::new());
        Self::from_client(client, url)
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
            max_response_bytes: Self::DEFAULT_MAX_RESPONSE_BYTES,
        }
    }

    /// Sets the header with the `name` to the `value` for every call. (ex: `Authorization`)
    pub fn with_header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.headers.insert(name, value);
        self
    }

    /// Sets the `format` of the requests and the responses, which is binary by default.
    pub const fn with_format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }

    /// Sets the maximum response size in bytes.
    pub const fn with_max_response_bytes(mut self, max_bytes: usize) -> Self {
        self.max_response_bytes = max_bytes;
        self
    }
}

impl HttpTransport {
    //! URLs

    /// Builds the target URL for the `service` and `call`.
    fn build_url(&self, service: &str, call: &str) -> Result<Url, ClientError> {
        if !is_valid_segment(service) {
            return Err(ClientError::Transport(
                format!("invalid service name: {service}").into(),
            ));
        }
        if !is_valid_segment(call) {
            return Err(ClientError::Transport(
                format!("invalid call name: {call}").into(),
            ));
        }
        let mut url: Url = Url::parse(self.url.as_str())
            .map_err(|error| ClientError::Transport(Box::new(error)))?;
        {
            let mut segments = url.path_segments_mut().map_err(|()| {
                ClientError::Transport("base URL cannot have path segments".into())
            })?;
            segments.pop_if_empty();
            segments.push(service);
            segments.push(call);
        }
        Ok(url)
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
        let url: Url = self.build_url(service, call)?;
        let media_type: HeaderValue = HeaderValue::from_static(self.format.media_type());
        let mut headers: HeaderMap = self.headers.clone();
        headers.insert(CONTENT_TYPE, media_type.clone());
        headers.entry(ACCEPT).or_insert(media_type);
        let response: Response = self
            .client
            .post(url)
            .headers(headers)
            .body(request)
            .send()
            .await
            .map_err(|error: reqwest::Error| ClientError::Transport(Box::new(error)))?;
        let status: u16 = response.status().as_u16();
        let body: Vec<u8> = read_body(response, self.max_response_bytes).await?;
        if status == 200 {
            Ok(body)
        } else {
            Err(status_error(status, &body))
        }
    }
}

/// Checks if a service or call name is a single safe URL path segment.
fn is_valid_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && !segment
            .bytes()
            .any(|b: u8| matches!(b, b'/' | b'\\' | b'?' | b'#' | b'%') || b.is_ascii_control())
}

/// Reads the `response` body up to `max_bytes`.
async fn read_body(mut response: Response, max_bytes: usize) -> Result<Vec<u8>, ClientError> {
    if let Some(len) = response.content_length()
        && len > max_bytes as u64
    {
        return Err(ClientError::Transport(
            format!("response exceeds limit of {max_bytes} bytes").into(),
        ));
    }
    let Some(first) = response
        .chunk()
        .await
        .map_err(|error: reqwest::Error| ClientError::Transport(Box::new(error)))?
    else {
        return Ok(Vec::new());
    };
    if first.len() > max_bytes {
        return Err(ClientError::Transport(
            format!("response exceeds limit of {max_bytes} bytes").into(),
        ));
    }
    let Some(second) = response
        .chunk()
        .await
        .map_err(|error: reqwest::Error| ClientError::Transport(Box::new(error)))?
    else {
        return Ok(Vec::from(first));
    };
    let total: usize = first.len().saturating_add(second.len());
    if total > max_bytes {
        return Err(ClientError::Transport(
            format!("response exceeds limit of {max_bytes} bytes").into(),
        ));
    }
    let initial_cap: usize = response
        .content_length()
        .and_then(|len: u64| usize::try_from(len).ok())
        .map_or(total, |len: usize| {
            len.min(max_bytes)
                .min(HttpTransport::MAX_INITIAL_CAPACITY)
                .max(total)
        });
    let mut body: Vec<u8> = Vec::with_capacity(initial_cap);
    body.extend_from_slice(&first);
    body.extend_from_slice(&second);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error: reqwest::Error| ClientError::Transport(Box::new(error)))?
    {
        if chunk.len() > max_bytes - body.len() {
            return Err(ClientError::Transport(
                format!("response exceeds limit of {max_bytes} bytes").into(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Gets the error of a response with the `status` and the `body`, which isn't a success.
fn status_error(status: u16, body: &[u8]) -> ClientError {
    let Some(reason) = ServiceErrorReason::from_status_code(status) else {
        return ClientError::Transport(format!("unexpected status: {status}").into());
    };
    let error: ServiceError = ServiceError::new(reason);
    let message: Option<&str> = std::str::from_utf8(body).ok().and_then(|text: &str| {
        if let Some(rest) = text.strip_prefix(reason.reason_phrase()) {
            if rest.is_empty() {
                None
            } else if let Some(msg) = rest.strip_prefix(": ") {
                Some(msg)
            } else {
                Some(text)
            }
        } else if text.is_empty() {
            None
        } else {
            Some(text)
        }
    });
    match message {
        Some(message) => error.with_message(message).into(),
        None => error.into(),
    }
}
