//! Gemini provider, prompt, and proposal validation.
//! HTTP stays in this crate. The renderer never sees an API key.

mod gemini;
mod http;
mod image;
mod nim;
mod parse;
mod prompt;
mod repair;
mod router;

pub(crate) use gemini::{production_gemini, AiProvider, GeminiProvider};
pub(crate) use http::redact;
#[cfg(test)]
pub(crate) use http::{HttpClient, HttpRequest, HttpResponse};
pub(crate) use nim::{NimConfig, NimProvider};
pub(crate) use parse::AiGraphResponse;
pub(crate) use router::{
    analyze_image_with_fallback, analyze_with_fallback, AiSettings, ProviderKind,
};
