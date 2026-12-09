//! NIM + Gemini providers, prompts, chunking, merging, assist, and proposal validation.
//! HTTP stays in this crate. The renderer never sees an API key.

pub(crate) mod assist;
pub(crate) mod chunk;
mod gemini;
mod http;
mod image;
pub(crate) mod local;
pub(crate) mod local_model;
pub(crate) mod local_nlp;
pub(crate) mod merge;
mod nim;
mod parse;
pub(crate) mod prompt;
mod repair;
mod router;

pub(crate) use gemini::{production_gemini, AiProvider, GeminiProvider};
pub(crate) use http::redact;
#[cfg(test)]
pub(crate) use http::{HttpClient, HttpRequest, HttpResponse};
pub(crate) use nim::{NimConfig, NimProvider};
pub(crate) use parse::AiGraphResponse;
pub(crate) use router::{
    analyze_image_with_fallback, analyze_with_fallback, complete_text_with_fallback,
    propose_prompt_with_fallback, AiSettings, EngineMode, ProviderKind,
};
