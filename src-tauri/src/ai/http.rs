//! Blocking HTTP client for NVIDIA NIM. The API key is a Bearer token, never part of the URL.

use std::time::Duration;

use crate::error::AppError;
use crate::limits::char_len;

pub const AUTHORIZATION_HEADER: &str = "Authorization";

pub struct HttpRequest {
    pub method: &'static str,
    pub url: String,
    pub api_key: String,
    pub body: Option<Vec<u8>>,
}

pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

pub trait HttpClient: Send + Sync {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError>;
}

pub struct UreqClient {
    agent: ureq::Agent,
}

impl UreqClient {
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(30))
            .timeout_connect(Duration::from_secs(10))
            .redirects(0)
            .build();
        Self { agent }
    }
}

impl HttpClient for UreqClient {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
        let call = self
            .agent
            .request(request.method, &request.url)
            .set(
                AUTHORIZATION_HEADER,
                &format!("Bearer {}", request.api_key),
            );
        let result = if let Some(body) = &request.body {
            call.send_bytes(body)
        } else {
            call.call()
        };
        match result {
            Ok(response) => read_response(response),
            Err(ureq::Error::Status(status, response)) => {
                let mut http = read_response(response)?;
                http.status = status;
                Ok(http)
            }
            Err(ureq::Error::Transport(err)) => Err(AppError::network(redact(
                &err.to_string(),
                &request.api_key,
                500,
            ))),
        }
    }
}

fn read_response(response: ureq::Response) -> Result<HttpResponse, AppError> {
    let status = response.status();
    let body = response
        .into_string()
        .map_err(|_| AppError::network("NIM response was not valid text"))?;
    if body.len() > 1_000_000 {
        return Err(AppError::provider("NIM response exceeded 1MB"));
    }
    Ok(HttpResponse { status, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_token_is_redacted_and_not_a_query_string() {
        let key = "nvapi-test-key-not-real";
        let value = format!("Bearer {key}");
        assert_eq!(AUTHORIZATION_HEADER, "Authorization");
        assert!(value.starts_with("Bearer "));
        assert!(!value.contains('?'));
        let redacted = redact(&value, key, 100);
        assert!(!redacted.contains(key));
        assert!(redacted.contains("[redacted]"));
    }
}

pub fn redact(message: &str, secret: &str, max_chars: usize) -> String {
    let cleaned = if secret.is_empty() {
        message.to_string()
    } else {
        message.replace(secret, "[redacted]")
    };
    if char_len(&cleaned) <= max_chars {
        cleaned
    } else {
        cleaned.chars().take(max_chars).collect()
    }
}
