//! NIM is the default primary. Gemini is the backup when fallback is on.

use super::gemini::AiProvider;
use super::http::redact;
use super::parse::AiGraphResponse;
use super::repair::fallback_eligible;
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Nim,
    Gemini,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nim => "nim",
            Self::Gemini => "gemini",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Nim => Self::Gemini,
            Self::Gemini => Self::Nim,
        }
    }

    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value {
            "nim" => Ok(Self::Nim),
            "gemini" => Ok(Self::Gemini),
            _ => Err(AppError::validation("provider must be nim or gemini")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineMode {
    Local,
    Cloud,
}

impl EngineMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Cloud => "cloud",
        }
    }

    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value {
            "local" => Ok(Self::Local),
            "cloud" => Ok(Self::Cloud),
            _ => Err(AppError::validation("engineMode must be local or cloud")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiSettings {
    pub engine_mode: EngineMode,
    pub primary: ProviderKind,
    pub fallback: bool,
    pub nim_base_url: String,
    pub nim_text_model: String,
    pub nim_vision_model: String,
    pub gemini_text_model: String,
    pub gemini_vision_model: String,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            engine_mode: EngineMode::Local,
            primary: ProviderKind::Nim,
            fallback: true,
            nim_base_url: super::nim::DEFAULT_BASE_URL.to_string(),
            nim_text_model: super::nim::DEFAULT_TEXT_MODEL.to_string(),
            nim_vision_model: super::nim::DEFAULT_VISION_MODEL.to_string(),
            gemini_text_model: super::gemini::DEFAULT_GEMINI_MODEL.to_string(),
            gemini_vision_model: super::gemini::DEFAULT_GEMINI_VISION_MODEL.to_string(),
        }
    }
}

#[derive(Debug)]
pub struct ProviderChoice {
    pub provider: ProviderKind,
    pub model: String,
    pub proposal: AiGraphResponse,
}

#[derive(Debug)]
pub struct TextChoice {
    pub provider: ProviderKind,
    pub model: String,
    pub text: String,
}

pub fn analyze_with_fallback(
    settings: &AiSettings,
    nim: &dyn AiProvider,
    gemini: &dyn AiProvider,
    nim_key: Option<&str>,
    gemini_key: Option<&str>,
    text: &str,
) -> Result<ProviderChoice, AppError> {
    let primary = settings.primary;
    let secondary = primary.other();
    let primary_key = key_for(primary, nim_key, gemini_key);
    let secondary_key = key_for(secondary, nim_key, gemini_key);

    let Some(primary_key) = primary_key else {
        let Some(secondary_key) = secondary_key else {
            return Err(AppError::unconfigured(
                "No NVIDIA NIM or Gemini API key is configured",
            ));
        };
        return run(
            secondary,
            provider(secondary, nim, gemini),
            secondary_key,
            text,
        );
    };

    match run(primary, provider(primary, nim, gemini), primary_key, text) {
        Ok(choice) => Ok(choice),
        Err(err) if settings.fallback && fallback_eligible(&err) => {
            let Some(secondary_key) = secondary_key else {
                return Err(err);
            };
            run(
                secondary,
                provider(secondary, nim, gemini),
                secondary_key,
                text,
            )
        }
        Err(err) => Err(err),
    }
}

fn key_for<'a>(
    kind: ProviderKind,
    nim_key: Option<&'a str>,
    gemini_key: Option<&'a str>,
) -> Option<&'a str> {
    match kind {
        ProviderKind::Nim => nim_key.filter(|key| !key.trim().is_empty()),
        ProviderKind::Gemini => gemini_key.filter(|key| !key.trim().is_empty()),
    }
}

fn provider<'a>(
    kind: ProviderKind,
    nim: &'a dyn AiProvider,
    gemini: &'a dyn AiProvider,
) -> &'a dyn AiProvider {
    match kind {
        ProviderKind::Nim => nim,
        ProviderKind::Gemini => gemini,
    }
}

fn run(
    kind: ProviderKind,
    provider: &dyn AiProvider,
    api_key: &str,
    text: &str,
) -> Result<ProviderChoice, AppError> {
    let model = provider.text_model();
    let proposal = provider.propose_graph(api_key, text)?;
    Ok(ProviderChoice {
        provider: kind,
        model,
        proposal,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn analyze_image_with_fallback(
    settings: &AiSettings,
    nim: &dyn AiProvider,
    gemini: &dyn AiProvider,
    nim_key: Option<&str>,
    gemini_key: Option<&str>,
    source_id: &str,
    mime: &str,
    bytes: &[u8],
) -> Result<ProviderChoice, AppError> {
    let primary = settings.primary;
    let secondary = primary.other();
    let primary_key = key_for(primary, nim_key, gemini_key);
    let secondary_key = key_for(secondary, nim_key, gemini_key);
    let Some(primary_key) = primary_key else {
        let Some(secondary_key) = secondary_key else {
            return Err(AppError::unconfigured(
                "No NVIDIA NIM or Gemini API key is configured",
            ));
        };
        return run_image(
            secondary,
            provider(secondary, nim, gemini),
            secondary_key,
            source_id,
            mime,
            bytes,
        );
    };
    match run_image(
        primary,
        provider(primary, nim, gemini),
        primary_key,
        source_id,
        mime,
        bytes,
    ) {
        Ok(choice) => Ok(choice),
        Err(err) if settings.fallback && fallback_eligible(&err) => {
            let Some(secondary_key) = secondary_key else {
                return Err(err);
            };
            run_image(
                secondary,
                provider(secondary, nim, gemini),
                secondary_key,
                source_id,
                mime,
                bytes,
            )
        }
        Err(err) => Err(err),
    }
}

fn run_image(
    kind: ProviderKind,
    provider: &dyn AiProvider,
    api_key: &str,
    source_id: &str,
    mime: &str,
    bytes: &[u8],
) -> Result<ProviderChoice, AppError> {
    let model = provider.vision_model();
    let proposal = provider.propose_graph_from_image(api_key, source_id, mime, bytes)?;
    Ok(ProviderChoice {
        provider: kind,
        model,
        proposal,
    })
}

pub fn propose_prompt_with_fallback(
    settings: &AiSettings,
    nim: &dyn AiProvider,
    gemini: &dyn AiProvider,
    nim_key: Option<&str>,
    gemini_key: Option<&str>,
    prompt: &str,
) -> Result<ProviderChoice, AppError> {
    let primary = settings.primary;
    let secondary = primary.other();
    let primary_key = key_for(primary, nim_key, gemini_key);
    let secondary_key = key_for(secondary, nim_key, gemini_key);

    let Some(primary_key) = primary_key else {
        let Some(secondary_key) = secondary_key else {
            return Err(AppError::unconfigured(
                "No NVIDIA NIM or Gemini API key is configured",
            ));
        };
        return run_prompt(
            secondary,
            provider(secondary, nim, gemini),
            secondary_key,
            prompt,
        );
    };

    match run_prompt(primary, provider(primary, nim, gemini), primary_key, prompt) {
        Ok(choice) => Ok(choice),
        Err(err) if settings.fallback && fallback_eligible(&err) => {
            let Some(secondary_key) = secondary_key else {
                return Err(err);
            };
            run_prompt(
                secondary,
                provider(secondary, nim, gemini),
                secondary_key,
                prompt,
            )
        }
        Err(err) => Err(err),
    }
}

fn run_prompt(
    kind: ProviderKind,
    provider: &dyn AiProvider,
    api_key: &str,
    prompt: &str,
) -> Result<ProviderChoice, AppError> {
    let model = provider.text_model();
    let proposal = provider
        .propose_graph_with_prompt(api_key, prompt)
        .map_err(|err| AppError::new(err.code, redact(&err.message, api_key, 500)))?;
    Ok(ProviderChoice {
        provider: kind,
        model,
        proposal,
    })
}

pub fn complete_text_with_fallback(
    settings: &AiSettings,
    nim: &dyn AiProvider,
    gemini: &dyn AiProvider,
    nim_key: Option<&str>,
    gemini_key: Option<&str>,
    prompt: &str,
) -> Result<TextChoice, AppError> {
    let primary = settings.primary;
    let secondary = primary.other();
    let primary_key = key_for(primary, nim_key, gemini_key);
    let secondary_key = key_for(secondary, nim_key, gemini_key);

    let Some(primary_key) = primary_key else {
        let Some(secondary_key) = secondary_key else {
            return Err(AppError::unconfigured(
                "No NVIDIA NIM or Gemini API key is configured",
            ));
        };
        return run_text(
            secondary,
            provider(secondary, nim, gemini),
            secondary_key,
            prompt,
        );
    };

    match run_text(primary, provider(primary, nim, gemini), primary_key, prompt) {
        Ok(choice) => Ok(choice),
        Err(err) if settings.fallback && fallback_eligible(&err) => {
            let Some(secondary_key) = secondary_key else {
                return Err(err);
            };
            run_text(
                secondary,
                provider(secondary, nim, gemini),
                secondary_key,
                prompt,
            )
        }
        Err(err) => Err(err),
    }
}

fn run_text(
    kind: ProviderKind,
    provider: &dyn AiProvider,
    api_key: &str,
    prompt: &str,
) -> Result<TextChoice, AppError> {
    let model = provider.text_model();
    let text = provider
        .complete_text(api_key, prompt)
        .map_err(|err| AppError::new(err.code, redact(&err.message, api_key, 500)))?;
    Ok(TextChoice {
        provider: kind,
        model,
        text,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::ai::gemini::GeminiProvider;
    use crate::ai::http::{HttpClient, HttpRequest, HttpResponse};
    use crate::ai::nim::NimProvider;
    use crate::error::AppErrorCode;

    const NIM_KEY: &str = "nvapi-test-key-not-real";
    const GEMINI_KEY: &str = "test-gemini-key-not-real";

    struct Scripted {
        responses: Mutex<Vec<Result<HttpResponse, AppError>>>,
        calls: Mutex<usize>,
    }

    impl Scripted {
        fn new(mut responses: Vec<Result<HttpResponse, AppError>>) -> Self {
            responses.reverse();
            Self {
                responses: Mutex::new(responses),
                calls: Mutex::new(0),
            }
        }
    }

    impl HttpClient for Scripted {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            assert!(!request.url.contains(&request.api_key));
            *self.calls.lock().unwrap() += 1;
            self.responses.lock().unwrap().pop().unwrap_or_else(|| {
                Err(AppError::network(
                    "fake HTTP client has no scripted response",
                ))
            })
        }
    }

    fn graph_body(provider: &str) -> HttpResponse {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/fixtures/ai/valid-proposal.json"
        ))
        .unwrap();
        let body = if provider == "nim" {
            serde_json::json!({
                "choices": [{ "message": { "content": text } }]
            })
        } else {
            serde_json::json!({
                "candidates": [{ "content": { "parts": [{ "text": text }] } }]
            })
        };
        HttpResponse {
            status: 200,
            body: body.to_string(),
        }
    }

    #[test]
    fn provider_names_round_trip() {
        assert_eq!(ProviderKind::Nim.as_str(), "nim");
        assert_eq!(ProviderKind::parse("gemini").unwrap(), ProviderKind::Gemini);
        assert!(ProviderKind::parse("openai").is_err());
    }

    #[test]
    fn falls_back_to_gemini_after_a_nim_outage() {
        let nim_http = Scripted::new(vec![Ok(HttpResponse {
            status: 503,
            body: "down".into(),
        })]);
        let gemini_http = Scripted::new(vec![Ok(graph_body("gemini"))]);
        let choice = analyze_with_fallback(
            &AiSettings::default(),
            &NimProvider::new(Box::new(nim_http)),
            &GeminiProvider::new(Box::new(gemini_http)),
            Some(NIM_KEY),
            Some(GEMINI_KEY),
            "Photosynthesis.",
        )
        .unwrap();
        assert_eq!(choice.provider, ProviderKind::Gemini);
        assert_eq!(choice.model, "gemini-2.5-flash");
        assert_eq!(choice.proposal.nodes.len(), 2);
    }

    #[test]
    fn does_not_fall_back_when_the_user_cancels() {
        let nim = CancelNim;
        let gemini_http = Scripted::new(vec![]);
        let err = analyze_with_fallback(
            &AiSettings::default(),
            &nim,
            &GeminiProvider::new(Box::new(gemini_http)),
            Some(NIM_KEY),
            Some(GEMINI_KEY),
            "Photosynthesis.",
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Cancelled);
    }

    #[test]
    fn does_not_fall_back_when_the_toggle_is_off() {
        let settings = AiSettings {
            fallback: false,
            ..AiSettings::default()
        };
        let err = analyze_with_fallback(
            &settings,
            &NimProvider::new(Box::new(Scripted::new(vec![Ok(HttpResponse {
                status: 503,
                body: "down".into(),
            })]))),
            &GeminiProvider::new(Box::new(Scripted::new(vec![Ok(graph_body("gemini"))]))),
            Some(NIM_KEY),
            Some(GEMINI_KEY),
            "Photosynthesis.",
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Provider);
    }

    #[test]
    fn one_gemini_key_is_enough_when_nim_is_unset() {
        let choice = analyze_with_fallback(
            &AiSettings::default(),
            &NimProvider::new(Box::new(Scripted::new(vec![]))),
            &GeminiProvider::new(Box::new(Scripted::new(vec![Ok(graph_body("gemini"))]))),
            None,
            Some(GEMINI_KEY),
            "Photosynthesis.",
        )
        .unwrap();
        assert_eq!(choice.provider, ProviderKind::Gemini);
    }

    struct CancelNim;

    impl AiProvider for CancelNim {
        fn test_connection(&self, _api_key: &str) -> Result<(), AppError> {
            Ok(())
        }
        fn propose_graph(
            &self,
            _api_key: &str,
            _source_text: &str,
        ) -> Result<AiGraphResponse, AppError> {
            Err(AppError::new(AppErrorCode::Cancelled, "stopped"))
        }

        fn propose_graph_from_image(
            &self,
            _api_key: &str,
            _source_id: &str,
            _mime: &str,
            _bytes: &[u8],
        ) -> Result<AiGraphResponse, AppError> {
            Err(AppError::new(AppErrorCode::Cancelled, "stopped"))
        }
    }
}
