//! Gemini provider, prompt, and proposal validation.
//! HTTP stays in this crate. The renderer never sees an API key.

mod gemini;
mod http;
mod parse;
mod prompt;

pub(crate) use gemini::{production_provider, AiProvider, DEFAULT_GEMINI_MODEL, PROVIDER_ID};
pub(crate) use http::redact;

#[cfg(test)]
pub(crate) use parse::AiGraphResponse;
