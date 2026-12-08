//! Gemini provider, prompt, and proposal validation.
//! HTTP stays in this crate. The renderer never sees an API key.

mod gemini;
mod http;
mod nim;
mod parse;
mod prompt;
mod repair;
mod router;

#[allow(unused_imports)] // used by the analyze command tests
pub(crate) use gemini::GeminiProvider;
pub(crate) use gemini::{production_provider, AiProvider, DEFAULT_GEMINI_MODEL, PROVIDER_ID};
pub(crate) use http::redact;
#[allow(unused_imports)]
pub(crate) use http::{HttpClient, HttpRequest, HttpResponse};
pub(crate) use parse::AiGraphResponse;
