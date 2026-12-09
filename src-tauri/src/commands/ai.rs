//! Credential, analyze, multi-source generate, and context-aware assist commands.
//! API keys cross IPC once and are never logged, stored in SQLite, or echoed.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::ai::assist::{
    build_proposal_assist_prompt, build_text_assist_prompt, sanitize_assist_proposal, AssistAction,
};
use crate::ai::chunk::{
    cap_chunks, chunk_text, format_extracted_blocks, TextChunk, CHUNK_TARGET_CHARS,
    MAX_GENERATE_CHUNKS,
};
use crate::ai::local::{
    generate_local_graph, run_local_assist, LocalSegment, LOCAL_MODEL_ID, LOCAL_PROVIDER_ID,
};
use crate::ai::merge::{merge_proposals, push_warning, PartialProposal};
use crate::ai::prompt::graph_prompt_with_options;
use crate::ai::{
    analyze_image_with_fallback, analyze_with_fallback, complete_text_with_fallback,
    propose_prompt_with_fallback, redact, AiGraphResponse, AiProvider, AiSettings, EngineMode,
    ProviderKind,
};
use crate::db::ids::check_uuid;
use crate::db::model::Source;
use crate::db::repo::runs::GenerationRun;
use crate::db::repo::{extracts, projects, runs, sources};
use crate::db::time::now_timestamp;
use crate::error::AppError;
use crate::limits::{self, char_len};
use crate::secrets::{CredentialSlot, SecretStore};
use crate::state::AppState;

use super::parse::parse;
use super::{lock_ai_settings, lock_secrets, lock_workspace, reject, run_blocking};

const KEY_MESSAGE: &str = "apiKey must be a string of 10 to 512 characters";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    pub configured: bool,
    pub key_suffix: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialsStatus {
    pub primary: String,
    pub fallback: bool,
    pub nim: KeyStatus,
    pub gemini: KeyStatus,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialFlag {
    pub configured: bool,
    pub provider: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub provider: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeOutcome {
    pub proposal_id: String,
    pub project_id: String,
    pub provider: String,
    pub model: String,
    pub proposal: AiGraphResponse,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAssistResult {
    pub action: String,
    pub provider: String,
    pub model: String,
    pub text: Option<String>,
    pub proposal: Option<AnalyzeOutcome>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsResponse {
    pub engine_mode: String,
    pub primary: String,
    pub fallback: bool,
    pub nim_base_url: String,
    pub nim_text_model: String,
    pub nim_vision_model: String,
    pub gemini_text_model: String,
    pub gemini_vision_model: String,
}

#[tauri::command]
pub fn ai_credentials_status(state: State<'_, AppState>) -> Result<CredentialsStatus, String> {
    let secrets = lock_secrets(&state);
    let settings = lock_ai_settings(&state);
    credentials_status(secrets.as_ref(), &settings).map_err(reject)
}

#[tauri::command]
pub fn ai_set_credential(
    state: State<'_, AppState>,
    request: Value,
) -> Result<CredentialFlag, String> {
    let secrets = lock_secrets(&state);
    set_credential(secrets.as_ref(), request).map_err(reject)
}

#[tauri::command]
pub fn ai_clear_credential(
    state: State<'_, AppState>,
    request: Value,
) -> Result<CredentialFlag, String> {
    let secrets = lock_secrets(&state);
    clear_credential(secrets.as_ref(), request).map_err(reject)
}

#[tauri::command]
pub async fn ai_test_connection(
    state: State<'_, AppState>,
) -> Result<ConnectionTestResult, String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let primary = lock_ai_settings(&state).primary;
        test_provider(&state, primary)
    })
    .await
}

#[tauri::command]
pub async fn ai_test_nim_connection(
    state: State<'_, AppState>,
) -> Result<ConnectionTestResult, String> {
    let state = state.inner().clone();
    run_blocking(move || test_provider(&state, ProviderKind::Nim)).await
}

#[tauri::command]
pub async fn ai_test_gemini_connection(
    state: State<'_, AppState>,
) -> Result<ConnectionTestResult, String> {
    let state = state.inner().clone();
    run_blocking(move || test_provider(&state, ProviderKind::Gemini)).await
}

#[tauri::command]
pub fn ai_get_settings(state: State<'_, AppState>) -> Result<AiSettingsResponse, String> {
    Ok(settings_response(&lock_ai_settings(&state)))
}

#[tauri::command]
pub fn ai_set_settings(
    state: State<'_, AppState>,
    request: Value,
) -> Result<AiSettingsResponse, String> {
    set_settings_impl(&state, request).map_err(reject)
}

pub(crate) fn set_settings_impl(
    state: &AppState,
    request: Value,
) -> Result<AiSettingsResponse, AppError> {
    let mut settings = lock_ai_settings(state);
    apply_settings(&mut settings, request)?;
    save_ai_settings_file(state.app_data_dir(), &settings)?;
    state.nim.set_config(crate::ai::NimConfig {
        base_url: settings.nim_base_url.clone(),
        text_model: settings.nim_text_model.clone(),
        vision_model: settings.nim_vision_model.clone(),
    });
    state.gemini.set_models(
        settings.gemini_text_model.clone(),
        settings.gemini_vision_model.clone(),
    );
    Ok(settings_response(&settings))
}

pub(crate) fn load_ai_settings_file(app_data_dir: &std::path::Path) -> AiSettings {
    let path = app_data_dir.join("ai-settings.json");
    let mut settings = AiSettings::default();
    if let Ok(bytes) = std::fs::read(&path) {
        if let Ok(json) = serde_json::from_slice::<Value>(&bytes) {
            let _ = apply_settings(&mut settings, json);
        }
    }
    settings
}

pub(crate) fn save_ai_settings_file(
    app_data_dir: &std::path::Path,
    settings: &AiSettings,
) -> Result<(), AppError> {
    std::fs::create_dir_all(app_data_dir)
        .map_err(|err| AppError::io(format!("settings directory: {err}")))?;
    let payload = serde_json::to_vec_pretty(&settings_response(settings)).map_err(|err| {
        AppError::new(
            crate::error::AppErrorCode::Internal,
            format!("serialize settings: {err}"),
        )
    })?;
    let tmp = app_data_dir.join("ai-settings.json.tmp");
    let dst = app_data_dir.join("ai-settings.json");
    std::fs::write(&tmp, payload).map_err(|err| AppError::io(format!("write settings: {err}")))?;
    std::fs::rename(&tmp, &dst).map_err(|err| AppError::io(format!("persist settings: {err}")))?;
    Ok(())
}

#[tauri::command]
pub async fn ai_analyze(
    state: State<'_, AppState>,
    request: Value,
) -> Result<AnalyzeOutcome, String> {
    let state = state.inner().clone();
    run_blocking(move || analyze_impl(&state, request)).await
}

#[tauri::command]
pub async fn ai_generate(
    state: State<'_, AppState>,
    request: Value,
) -> Result<AnalyzeOutcome, String> {
    let state = state.inner().clone();
    run_blocking(move || generate_impl(&state, request)).await
}

#[tauri::command]
pub async fn ai_assist(
    state: State<'_, AppState>,
    request: Value,
) -> Result<AiAssistResult, String> {
    let state = state.inner().clone();
    run_blocking(move || assist_impl(&state, request)).await
}

fn analyze_impl(state: &AppState, request: Value) -> Result<AnalyzeOutcome, AppError> {
    if request.get("sourceId").is_some() {
        let loaded = {
            let workspace = lock_workspace(state);
            load_ready_image(workspace.connection(), &request)?
        };
        let (settings, nim_key, gemini_key) = snapshot_ai_auth(state)?;
        let choice = analyze_image_with_fallback(
            &settings,
            &state.nim,
            &state.gemini,
            nim_key.as_deref(),
            gemini_key.as_deref(),
            &loaded.source_id,
            loaded.mime,
            &loaded.bytes,
        )?;
        return Ok(AnalyzeOutcome {
            proposal_id: uuid::Uuid::new_v4().to_string(),
            project_id: loaded.project_id,
            provider: choice.provider.as_str().to_string(),
            model: choice.model,
            proposal: choice.proposal,
            warnings: Vec::new(),
        });
    }
    let (settings, nim_key, gemini_key) = snapshot_ai_auth(state)?;
    analyze_text_with_keys(
        &settings,
        &state.nim,
        &state.gemini,
        nim_key.as_deref(),
        gemini_key.as_deref(),
        request,
    )
}

fn snapshot_ai_auth(
    state: &AppState,
) -> Result<(AiSettings, Option<String>, Option<String>), AppError> {
    let settings = lock_ai_settings(state).clone();
    let secrets = lock_secrets(state);
    let nim_key = secrets.api_key(CredentialSlot::Nim)?;
    let gemini_key = secrets.api_key(CredentialSlot::Gemini)?;
    Ok((settings, nim_key, gemini_key))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawGenerateRequest {
    project_id: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    source_ids: Vec<String>,
    #[serde(default)]
    focus: Option<String>,
    #[serde(default)]
    mode: Option<String>,
}

pub(crate) fn generate_impl(state: &AppState, request: Value) -> Result<AnalyzeOutcome, AppError> {
    let raw: RawGenerateRequest = parse(request)?;
    check_uuid(&raw.project_id, "projectId")?;

    if let Some(t) = &raw.text {
        if char_len(t) > limits::MAX_EXTRACT_CHARS_PER_SOURCE {
            return Err(AppError::validation(format!(
                "text exceeds {} characters",
                limits::MAX_EXTRACT_CHARS_PER_SOURCE
            )));
        }
    }
    if raw.source_ids.len() > limits::MAX_SOURCES_PER_ANALYZE {
        return Err(AppError::validation(format!(
            "sourceIds accepts at most {} ids",
            limits::MAX_SOURCES_PER_ANALYZE
        )));
    }

    let mut unique_source_ids: Vec<String> = Vec::with_capacity(raw.source_ids.len());
    for id in &raw.source_ids {
        check_uuid(id, "sourceIds")?;
        if !unique_source_ids.contains(id) {
            unique_source_ids.push(id.clone());
        }
    }

    if let Some(f) = &raw.focus {
        if char_len(f) > limits::FOCUS_MAX {
            return Err(AppError::validation(format!(
                "focus exceeds {} characters",
                limits::FOCUS_MAX
            )));
        }
    }

    let typed_text = raw
        .text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let focus = raw
        .focus
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    if typed_text.is_none() && unique_source_ids.is_empty() {
        return Err(AppError::validation("Provide text or at least one source"));
    }

    let (raw_chunks, images) = {
        let workspace = lock_workspace(state);
        let conn = workspace.connection();
        let _project = projects::get(conn, &raw.project_id)?;

        let mut chunks: Vec<TextChunk> = Vec::new();
        let mut loaded_images: Vec<LoadedImage> = Vec::new();

        if let Some(t) = &typed_text {
            for piece in chunk_text(t, CHUNK_TARGET_CHARS) {
                chunks.push(TextChunk {
                    source_id: None,
                    title: None,
                    text: piece,
                });
            }
        }

        for source_id in &unique_source_ids {
            let source = sources::get(conn, source_id)?;
            if source.project_id != raw.project_id {
                return Err(AppError::not_found("source is not in this project"));
            }
            if source.extract_status != "ready" {
                return Err(AppError::validation(format!(
                    "source '{}' is not ready for analysis",
                    source.title
                )));
            }
            if source.kind == "image" {
                loaded_images.push(load_ready_image_from_row(&raw.project_id, source)?);
            } else {
                let extract = extracts::get_for_source(conn, source_id)?;
                let formatted = extract
                    .as_ref()
                    .map(|content| format_extracted_blocks(&content.text, &content.blocks))
                    .unwrap_or_default();
                for piece in chunk_text(&formatted, CHUNK_TARGET_CHARS) {
                    chunks.push(TextChunk {
                        source_id: Some(source_id.clone()),
                        title: Some(source.title.clone()),
                        text: piece,
                    });
                }
            }
        }
        (chunks, loaded_images)
    };

    let (text_chunks, cap_warning) = cap_chunks(raw_chunks, MAX_GENERATE_CHUNKS);
    if text_chunks.is_empty() && images.is_empty() {
        return Err(AppError::validation(
            "Selected sources contain no analyzable text or images",
        ));
    }

    let (settings, nim_key, gemini_key) = snapshot_ai_auth(state)?;
    let effective_mode = match raw.mode.as_deref() {
        Some(m) => EngineMode::parse(m)?,
        None => settings.engine_mode,
    };

    if effective_mode == EngineMode::Local {
        let mut segments: Vec<LocalSegment> = text_chunks
            .iter()
            .map(|c| LocalSegment {
                source_id: c.source_id.clone(),
                title: c.title.clone(),
                text: c.text.clone(),
            })
            .collect();
        let mut ocr_warnings: Vec<String> = Vec::new();
        for img in &images {
            match crate::extract::extract_image_ocr(std::path::Path::new(&img.raw_uri)) {
                Ok(lines) => {
                    let md = crate::extract::ocr_lines_to_markdown(&lines, Some(&img.title));
                    if !md.trim().is_empty() {
                        segments.push(LocalSegment {
                            source_id: Some(img.source_id.clone()),
                            title: Some(img.title.clone()),
                            text: md,
                        });
                    } else {
                        push_warning(
                            &mut ocr_warnings,
                            format!("No readable text found in image '{}'.", img.title),
                        );
                    }
                }
                Err(err) => {
                    push_warning(
                        &mut ocr_warnings,
                        format!("Local OCR skipped '{}': {}", img.title, err.message),
                    );
                }
            }
        }
        let (proposal, mut warnings) = generate_local_graph(&segments, focus.as_deref())?;
        for w in ocr_warnings {
            push_warning(&mut warnings, w);
        }
        if let Some(warning) = cap_warning {
            push_warning(&mut warnings, warning);
        }
        let proposal_id = uuid::Uuid::new_v4().to_string();
        let request_meta = serde_json::json!({
            "projectId": raw.project_id,
            "sourceIds": unique_source_ids,
            "hasText": typed_text.is_some(),
            "focus": focus,
            "mode": "local",
        })
        .to_string();
        let proposal_json = serde_json::to_string(&proposal)
            .map_err(|_| AppError::invariant("failed to serialize local proposal"))?;
        {
            let workspace = lock_workspace(state);
            runs::insert(
                workspace.connection(),
                &GenerationRun {
                    id: proposal_id.clone(),
                    project_id: raw.project_id.clone(),
                    model: LOCAL_MODEL_ID.to_string(),
                    status: "succeeded".to_string(),
                    request_json: request_meta,
                    proposal_json: Some(proposal_json),
                    error_json: None,
                    created_at: now_timestamp(),
                },
            )?;
        }
        return Ok(AnalyzeOutcome {
            proposal_id,
            project_id: raw.project_id,
            provider: LOCAL_PROVIDER_ID.to_string(),
            model: LOCAL_MODEL_ID.to_string(),
            proposal,
            warnings,
        });
    }

    let mut partials: Vec<PartialProposal> = Vec::with_capacity(text_chunks.len() + images.len());
    let mut chosen_provider: Option<ProviderKind> = None;
    let mut chosen_model: Option<String> = None;

    let total_text_chunks = text_chunks.len();
    for (idx, chunk) in text_chunks.iter().enumerate() {
        let body = if let Some(title) = &chunk.title {
            format!("Source title: {title}\n\n{}", chunk.text)
        } else {
            chunk.text.clone()
        };
        let prompt =
            graph_prompt_with_options(&body, focus.as_deref(), Some((idx + 1, total_text_chunks)));
        let choice = propose_prompt_with_fallback(
            &settings,
            &state.nim,
            &state.gemini,
            nim_key.as_deref(),
            gemini_key.as_deref(),
            &prompt,
        )?;
        chosen_provider = Some(choice.provider);
        chosen_model = Some(choice.model);
        partials.push(PartialProposal {
            proposal: choice.proposal,
            source_id: chunk.source_id.clone(),
        });
    }

    for img in images {
        let choice = analyze_image_with_fallback(
            &settings,
            &state.nim,
            &state.gemini,
            nim_key.as_deref(),
            gemini_key.as_deref(),
            &img.source_id,
            img.mime,
            &img.bytes,
        )?;
        if chosen_provider.is_none() {
            chosen_provider = Some(choice.provider);
            chosen_model = Some(choice.model);
        }
        partials.push(PartialProposal {
            proposal: choice.proposal,
            source_id: Some(img.source_id),
        });
    }

    let mut merged = merge_proposals(partials);
    if let Some(warning) = cap_warning {
        push_warning(&mut merged.warnings, warning);
    }

    let proposal_id = uuid::Uuid::new_v4().to_string();
    let provider_str = chosen_provider
        .unwrap_or(settings.primary)
        .as_str()
        .to_string();
    let model_str = chosen_model.unwrap_or_else(|| state.nim.text_model());

    let request_meta = serde_json::json!({
        "projectId": raw.project_id,
        "sourceIds": unique_source_ids,
        "hasText": typed_text.is_some(),
        "focus": focus,
    })
    .to_string();
    let proposal_json = serde_json::to_string(&merged.proposal)
        .map_err(|_| AppError::invariant("failed to serialize merged proposal"))?;

    {
        let workspace = lock_workspace(state);
        runs::insert(
            workspace.connection(),
            &GenerationRun {
                id: proposal_id.clone(),
                project_id: raw.project_id.clone(),
                model: model_str.clone(),
                status: "succeeded".to_string(),
                request_json: request_meta,
                proposal_json: Some(proposal_json),
                error_json: None,
                created_at: now_timestamp(),
            },
        )?;
    }

    Ok(AnalyzeOutcome {
        proposal_id,
        project_id: raw.project_id,
        provider: provider_str,
        model: model_str,
        proposal: merged.proposal,
        warnings: merged.warnings,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawAssistRequest {
    project_id: String,
    action: String,
    #[serde(default)]
    node_ids: Vec<String>,
    #[serde(default)]
    edge_ids: Vec<String>,
    #[serde(default)]
    instruction: Option<String>,
    #[serde(default)]
    mode: Option<String>,
}

pub(crate) fn assist_impl(state: &AppState, request: Value) -> Result<AiAssistResult, AppError> {
    let raw: RawAssistRequest = parse(request)?;
    check_uuid(&raw.project_id, "projectId")?;
    let action = AssistAction::parse(&raw.action)?;

    if raw.node_ids.len() > 50 {
        return Err(AppError::validation("nodeIds accepts at most 50 ids"));
    }
    if raw.edge_ids.len() > 50 {
        return Err(AppError::validation("edgeIds accepts at most 50 ids"));
    }
    for id in &raw.node_ids {
        check_uuid(id, "nodeIds")?;
    }
    for id in &raw.edge_ids {
        check_uuid(id, "edgeIds")?;
    }
    if let Some(inst) = &raw.instruction {
        if char_len(inst) > limits::FOCUS_MAX {
            return Err(AppError::validation(format!(
                "instruction exceeds {} characters",
                limits::FOCUS_MAX
            )));
        }
    }

    let graph = {
        let workspace = lock_workspace(state);
        crate::graph::load_graph(workspace.connection(), &raw.project_id)?
    };

    let (settings, nim_key, gemini_key) = snapshot_ai_auth(state)?;
    let effective_mode = match raw.mode.as_deref() {
        Some(m) => EngineMode::parse(m)?,
        None => settings.engine_mode,
    };

    if effective_mode == EngineMode::Local {
        let local_out = run_local_assist(action, &graph, &raw.node_ids, &raw.edge_ids)?;
        let proposal_outcome = local_out.proposal.map(|proposal| AnalyzeOutcome {
            proposal_id: uuid::Uuid::new_v4().to_string(),
            project_id: raw.project_id.clone(),
            provider: LOCAL_PROVIDER_ID.to_string(),
            model: LOCAL_MODEL_ID.to_string(),
            proposal,
            warnings: local_out.warnings,
        });
        return Ok(AiAssistResult {
            action: action.as_str().to_string(),
            provider: LOCAL_PROVIDER_ID.to_string(),
            model: LOCAL_MODEL_ID.to_string(),
            text: local_out.text,
            proposal: proposal_outcome,
        });
    }

    if action.is_text_action() {
        let prompt = build_text_assist_prompt(
            action,
            &graph,
            &raw.node_ids,
            &raw.edge_ids,
            raw.instruction.as_deref(),
        )?;
        let choice = complete_text_with_fallback(
            &settings,
            &state.nim,
            &state.gemini,
            nim_key.as_deref(),
            gemini_key.as_deref(),
            &prompt,
        )?;
        let max_chars = if action == AssistAction::SummarizeNode {
            limits::NODE_SUMMARY_MAX
        } else {
            limits::NODE_SUMMARY_MAX * 4
        };
        let clipped: String = choice.text.trim().chars().take(max_chars).collect();
        return Ok(AiAssistResult {
            action: action.as_str().to_string(),
            provider: choice.provider.as_str().to_string(),
            model: choice.model,
            text: Some(clipped),
            proposal: None,
        });
    }

    let prompt =
        build_proposal_assist_prompt(action, &graph, &raw.node_ids, raw.instruction.as_deref())?;
    let choice = propose_prompt_with_fallback(
        &settings,
        &state.nim,
        &state.gemini,
        nim_key.as_deref(),
        gemini_key.as_deref(),
        &prompt,
    )?;
    let (clean_proposal, warnings) = sanitize_assist_proposal(action, &graph, choice.proposal);
    let provider_str = choice.provider.as_str().to_string();
    let model_str = choice.model;
    let outcome = AnalyzeOutcome {
        proposal_id: uuid::Uuid::new_v4().to_string(),
        project_id: raw.project_id,
        provider: provider_str.clone(),
        model: model_str.clone(),
        proposal: clean_proposal,
        warnings,
    };

    Ok(AiAssistResult {
        action: action.as_str().to_string(),
        provider: provider_str,
        model: model_str,
        text: None,
        proposal: Some(outcome),
    })
}

fn test_provider(state: &AppState, kind: ProviderKind) -> Result<ConnectionTestResult, AppError> {
    let slot = slot_for(kind);
    let api_key = {
        let secrets = lock_secrets(state);
        secrets.api_key(slot)?.ok_or_else(|| {
            AppError::unconfigured(format!("{} API key is not configured", kind.as_str()))
        })?
    };
    let result = match kind {
        ProviderKind::Nim => state.nim.test_connection(&api_key),
        ProviderKind::Gemini => state.gemini.test_connection(&api_key),
    };
    result.map_err(|err| AppError::new(err.code, redact(&err.message, &api_key, 500)))?;
    let model = match kind {
        ProviderKind::Nim => state.nim.text_model(),
        ProviderKind::Gemini => state.gemini.text_model(),
    };
    Ok(ConnectionTestResult {
        ok: true,
        provider: kind.as_str().to_string(),
        model,
    })
}

pub(crate) fn credentials_status(
    store: &dyn SecretStore,
    settings: &AiSettings,
) -> Result<CredentialsStatus, AppError> {
    Ok(CredentialsStatus {
        primary: settings.primary.as_str().to_string(),
        fallback: settings.fallback,
        nim: key_status(store, CredentialSlot::Nim)?,
        gemini: key_status(store, CredentialSlot::Gemini)?,
    })
}

fn key_status(store: &dyn SecretStore, slot: CredentialSlot) -> Result<KeyStatus, AppError> {
    let key = store.api_key(slot)?;
    Ok(KeyStatus {
        configured: key.is_some(),
        key_suffix: key.as_deref().and_then(key_suffix),
    })
}

fn key_suffix(api_key: &str) -> Option<String> {
    let count = api_key.chars().count();
    if count < 4 {
        return None;
    }
    let skip = count - 4;
    Some(api_key.chars().skip(skip).collect())
}

pub(crate) fn set_credential(
    store: &dyn SecretStore,
    request: Value,
) -> Result<CredentialFlag, AppError> {
    let (slot, api_key) = parse_set(request)?;
    store.set_api_key(slot, &api_key)?;
    Ok(CredentialFlag {
        configured: true,
        provider: slot_kind(slot).as_str().to_string(),
    })
}

pub(crate) fn clear_credential(
    store: &dyn SecretStore,
    request: Value,
) -> Result<CredentialFlag, AppError> {
    let slot = parse_provider_only(request)?;
    store.clear_api_key(slot)?;
    Ok(CredentialFlag {
        configured: false,
        provider: slot_kind(slot).as_str().to_string(),
    })
}

#[cfg(test)]
pub(crate) fn analyze_text(
    store: &dyn SecretStore,
    settings: &AiSettings,
    nim: &crate::ai::NimProvider,
    gemini: &crate::ai::GeminiProvider,
    request: Value,
) -> Result<AnalyzeOutcome, AppError> {
    let nim_key = store.api_key(CredentialSlot::Nim)?;
    let gemini_key = store.api_key(CredentialSlot::Gemini)?;
    analyze_text_with_keys(
        settings,
        nim,
        gemini,
        nim_key.as_deref(),
        gemini_key.as_deref(),
        request,
    )
}

fn analyze_text_with_keys(
    settings: &AiSettings,
    nim: &crate::ai::NimProvider,
    gemini: &crate::ai::GeminiProvider,
    nim_key: Option<&str>,
    gemini_key: Option<&str>,
    request: Value,
) -> Result<AnalyzeOutcome, AppError> {
    let text_request = parse_analyze_text(request)?;
    let choice = analyze_with_fallback(
        settings,
        nim,
        gemini,
        nim_key,
        gemini_key,
        &text_request.text,
    )?;
    Ok(AnalyzeOutcome {
        proposal_id: uuid::Uuid::new_v4().to_string(),
        project_id: text_request.project_id,
        provider: choice.provider.as_str().to_string(),
        model: choice.model,
        proposal: choice.proposal,
        warnings: Vec::new(),
    })
}

#[derive(Debug)]
struct LoadedImage {
    project_id: String,
    source_id: String,
    title: String,
    raw_uri: String,
    mime: &'static str,
    bytes: Vec<u8>,
}

fn load_ready_image(conn: &rusqlite::Connection, request: &Value) -> Result<LoadedImage, AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Raw {
        project_id: String,
        source_id: String,
    }
    let raw: Raw = serde_json::from_value(request.clone())
        .map_err(|_| AppError::validation("projectId and sourceId must be UUIDs"))?;
    check_uuid(&raw.project_id, "projectId")?;
    let source = sources::get(conn, &raw.source_id)?;
    if source.project_id != raw.project_id {
        return Err(AppError::not_found("source is not in this project"));
    }
    load_ready_image_from_row(&raw.project_id, source)
}

fn load_ready_image_from_row(project_id: &str, source: Source) -> Result<LoadedImage, AppError> {
    if source.kind != "image" || source.extract_status != "ready" {
        return Err(AppError::validation(
            "image analysis requires a ready image source",
        ));
    }
    let raw_uri = source
        .raw_uri
        .ok_or_else(|| AppError::validation("image source has no file"))?;
    let file = crate::extract::read_classified(&raw_uri)?;
    if !file.import_type.is_image() {
        return Err(AppError::validation("file contents do not match the type"));
    }
    if source.checksum.as_deref() != Some(file.checksum.as_str()) {
        return Err(AppError::validation("image file changed since import"));
    }
    let mime = file
        .import_type
        .mime()
        .ok_or_else(|| AppError::validation("file contents do not match the type"))?;
    Ok(LoadedImage {
        project_id: project_id.to_string(),
        source_id: source.id,
        title: source.title,
        raw_uri,
        mime,
        bytes: file.bytes,
    })
}

#[cfg(test)]
fn analyze_image(
    store: &dyn SecretStore,
    settings: &AiSettings,
    nim: &crate::ai::NimProvider,
    gemini: &crate::ai::GeminiProvider,
    image: LoadedImage,
) -> Result<AnalyzeOutcome, AppError> {
    let nim_key = store.api_key(CredentialSlot::Nim)?;
    let gemini_key = store.api_key(CredentialSlot::Gemini)?;
    let choice = analyze_image_with_fallback(
        settings,
        nim,
        gemini,
        nim_key.as_deref(),
        gemini_key.as_deref(),
        &image.source_id,
        image.mime,
        &image.bytes,
    )?;
    Ok(AnalyzeOutcome {
        proposal_id: uuid::Uuid::new_v4().to_string(),
        project_id: image.project_id,
        provider: choice.provider.as_str().to_string(),
        model: choice.model,
        proposal: choice.proposal,
        warnings: Vec::new(),
    })
}

fn apply_settings(settings: &mut AiSettings, request: Value) -> Result<(), AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Patch {
        engine_mode: Option<String>,
        primary: Option<String>,
        fallback: Option<bool>,
        nim_base_url: Option<String>,
        nim_text_model: Option<String>,
        nim_vision_model: Option<String>,
        gemini_text_model: Option<String>,
        gemini_vision_model: Option<String>,
    }
    let patch: Patch = serde_json::from_value(request)
        .map_err(|_| AppError::validation("settings patch is invalid"))?;
    if patch.engine_mode.is_none()
        && patch.primary.is_none()
        && patch.fallback.is_none()
        && patch.nim_base_url.is_none()
        && patch.nim_text_model.is_none()
        && patch.nim_vision_model.is_none()
        && patch.gemini_text_model.is_none()
        && patch.gemini_vision_model.is_none()
    {
        return Err(AppError::validation("settings patch is empty"));
    }
    if let Some(mode) = patch.engine_mode {
        settings.engine_mode = EngineMode::parse(&mode)?;
    }
    if let Some(primary) = patch.primary {
        settings.primary = ProviderKind::parse(&primary)?;
    }
    if let Some(fallback) = patch.fallback {
        settings.fallback = fallback;
    }
    if let Some(url) = patch.nim_base_url {
        settings.nim_base_url = check_base_url(&url)?;
    }
    if let Some(model) = patch.nim_text_model {
        settings.nim_text_model = check_model(&model)?;
    }
    if let Some(model) = patch.nim_vision_model {
        settings.nim_vision_model = check_model(&model)?;
    }
    if let Some(model) = patch.gemini_text_model {
        settings.gemini_text_model = check_model(&model)?;
    }
    if let Some(model) = patch.gemini_vision_model {
        settings.gemini_vision_model = check_model(&model)?;
    }
    Ok(())
}

fn check_base_url(url: &str) -> Result<String, AppError> {
    let url = url.trim().trim_end_matches('/').to_string();
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains('@') {
        return Err(AppError::validation(
            "nimBaseUrl must be an http(s) URL without embedded credentials",
        ));
    }
    Ok(url)
}

fn check_model(model: &str) -> Result<String, AppError> {
    let model = model.trim().to_string();
    if model.is_empty() || model.chars().count() > 200 || model.chars().any(char::is_whitespace) {
        return Err(AppError::validation(
            "model id must be 1 to 200 characters without spaces",
        ));
    }
    Ok(model)
}

fn settings_response(settings: &AiSettings) -> AiSettingsResponse {
    AiSettingsResponse {
        engine_mode: settings.engine_mode.as_str().to_string(),
        primary: settings.primary.as_str().to_string(),
        fallback: settings.fallback,
        nim_base_url: settings.nim_base_url.clone(),
        nim_text_model: settings.nim_text_model.clone(),
        nim_vision_model: settings.nim_vision_model.clone(),
        gemini_text_model: settings.gemini_text_model.clone(),
        gemini_vision_model: settings.gemini_vision_model.clone(),
    }
}

fn parse_set(value: Value) -> Result<(CredentialSlot, String), AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Request {
        provider: String,
        api_key: String,
    }
    let request: Request =
        serde_json::from_value(value).map_err(|_| AppError::validation(KEY_MESSAGE))?;
    let slot = slot_for(ProviderKind::parse(&request.provider)?);
    let len = char_len(&request.api_key);
    if !(10..=512).contains(&len) {
        return Err(AppError::validation(KEY_MESSAGE));
    }
    Ok((slot, request.api_key))
}

fn parse_provider_only(value: Value) -> Result<CredentialSlot, AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Request {
        provider: String,
    }
    let request: Request = serde_json::from_value(value)
        .map_err(|_| AppError::validation("provider must be nim or gemini"))?;
    Ok(slot_for(ProviderKind::parse(&request.provider)?))
}

fn parse_analyze_text(value: Value) -> Result<AnalyzeTextRequest, AppError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Raw {
        project_id: String,
        text: String,
    }
    let raw: Raw = serde_json::from_value(value)
        .map_err(|_| AppError::validation("projectId must be a UUID and text must be a string"))?;
    check_uuid(&raw.project_id, "projectId")?;
    let text = raw.text.trim().to_string();
    if text.is_empty() {
        return Err(AppError::validation("Source text is empty"));
    }
    if char_len(&text) > crate::limits::MAX_ANALYZE_CONTEXT_CHARS {
        return Err(AppError::validation(format!(
            "Analyze context exceeds {} characters",
            crate::limits::MAX_ANALYZE_CONTEXT_CHARS
        )));
    }
    Ok(AnalyzeTextRequest {
        project_id: raw.project_id,
        text,
    })
}

struct AnalyzeTextRequest {
    project_id: String,
    text: String,
}

fn slot_for(kind: ProviderKind) -> CredentialSlot {
    match kind {
        ProviderKind::Nim => CredentialSlot::Nim,
        ProviderKind::Gemini => CredentialSlot::Gemini,
    }
}

fn slot_kind(slot: CredentialSlot) -> ProviderKind {
    match slot {
        CredentialSlot::Nim => ProviderKind::Nim,
        CredentialSlot::Gemini => ProviderKind::Gemini,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{GeminiProvider, HttpClient, HttpRequest, HttpResponse, NimProvider};
    use crate::db::model::ConceptNode;
    use crate::graph::{apply_and_record, GraphPatch, History};
    use crate::secrets::MemorySecretStore;

    const NIM_KEY: &str = "nvapi-test-key-not-real";
    const GEMINI_KEY: &str = "test-gemini-key-not-real";

    struct Scripted {
        responses: std::sync::Mutex<Vec<Result<HttpResponse, AppError>>>,
    }

    impl Scripted {
        fn new(mut responses: Vec<Result<HttpResponse, AppError>>) -> Self {
            responses.reverse();
            Self {
                responses: std::sync::Mutex::new(responses),
            }
        }
    }

    impl HttpClient for Scripted {
        fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, AppError> {
            assert!(!request.url.contains(&request.api_key));
            self.responses.lock().unwrap().pop().unwrap_or_else(|| {
                Err(AppError::network(
                    "fake HTTP client has no scripted response",
                ))
            })
        }
    }

    fn nim_envelope(text: &str) -> HttpResponse {
        HttpResponse {
            status: 200,
            body: serde_json::json!({
                "choices": [{ "message": { "content": text } }]
            })
            .to_string(),
        }
    }

    fn graph_response(kind: &str) -> HttpResponse {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/fixtures/ai/valid-proposal.json"
        ))
        .unwrap();
        let body = if kind == "nim" {
            serde_json::json!({ "choices": [{ "message": { "content": text } }] })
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
    fn status_masks_each_key_to_four_characters() {
        let store = MemorySecretStore::new();
        let settings = AiSettings::default();
        let missing = credentials_status(&store, &settings).unwrap();
        let json = serde_json::to_string(&missing).unwrap();
        assert!(json.contains("\"primary\":\"nim\""));
        assert!(json.contains("\"keySuffix\":null"));
        assert!(!json.contains("nvapi"));

        set_credential(
            &store,
            serde_json::json!({ "provider": "nim", "apiKey": NIM_KEY }),
        )
        .unwrap();
        set_credential(
            &store,
            serde_json::json!({ "provider": "gemini", "apiKey": GEMINI_KEY }),
        )
        .unwrap();
        let ready = serde_json::to_string(&credentials_status(&store, &settings).unwrap()).unwrap();
        assert!(ready.contains("\"keySuffix\":\"real\""));
        assert!(!ready.contains("nvapi-"));
        assert!(!ready.contains("test-gemini-key"));
        clear_credential(&store, serde_json::json!({ "provider": "nim" })).unwrap();
        assert!(store.api_key(CredentialSlot::Nim).unwrap().is_none());
        assert!(store.api_key(CredentialSlot::Gemini).unwrap().is_some());
    }

    #[test]
    fn analyze_names_gemini_when_nim_returns_503() {
        let store = MemorySecretStore::new();
        store.set_api_key(CredentialSlot::Nim, NIM_KEY).unwrap();
        store
            .set_api_key(CredentialSlot::Gemini, GEMINI_KEY)
            .unwrap();
        let settings = AiSettings::default();
        let nim = NimProvider::new(Box::new(Scripted::new(vec![Ok(HttpResponse {
            status: 503,
            body: "down".into(),
        })])));
        let gemini =
            GeminiProvider::new(Box::new(Scripted::new(vec![Ok(graph_response("gemini"))])));
        let result = analyze_text(
            &store,
            &settings,
            &nim,
            &gemini,
            serde_json::json!({
                "projectId": "11111111-1111-4111-8111-111111111111",
                "text": "Photosynthesis."
            }),
        )
        .unwrap();
        assert_eq!(result.provider, "gemini");
        assert_eq!(result.model, "gemini-2.5-flash");
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains(NIM_KEY));
        assert!(!json.contains(GEMINI_KEY));
    }

    #[test]
    fn settings_default_to_nim_and_can_switch_primary() {
        let mut settings = AiSettings::default();
        assert_eq!(settings.primary, ProviderKind::Nim);
        assert!(settings.fallback);
        apply_settings(
            &mut settings,
            serde_json::json!({ "primary": "gemini", "fallback": false }),
        )
        .unwrap();
        assert_eq!(settings.primary, ProviderKind::Gemini);
        assert!(!settings.fallback);
        let response = settings_response(&settings);
        assert_eq!(
            response.nim_vision_model,
            "nvidia/nemotron-3.5-super-vl-120b-a12b"
        );
        assert_eq!(response.gemini_vision_model, "gemini-2.5-flash");
    }

    #[test]
    fn image_analyze_returns_a_proposal_and_does_not_store_it() {
        let mut workspace = crate::db::Workspace::open_in_memory().unwrap();
        let project = crate::db::repo::projects::create(workspace.connection(), "Atlas").unwrap();
        let dir = std::env::temp_dir().join(format!("weivgraph-vis-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shot.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\nrest").unwrap();
        let imported = crate::db::repo::sources::import_paths(
            workspace.connection_mut(),
            &project.id,
            &[path.to_string_lossy().into_owned()],
        )
        .unwrap();
        let request = serde_json::json!({
            "projectId": project.id,
            "sourceId": imported[0].source.id,
        });
        let loaded = load_ready_image(workspace.connection(), &request).unwrap();
        let store = MemorySecretStore::new();
        store.set_api_key(CredentialSlot::Nim, NIM_KEY).unwrap();
        let settings = AiSettings {
            fallback: false,
            ..AiSettings::default()
        };
        let nim = NimProvider::new(Box::new(Scripted::new(vec![Ok(graph_response("nim"))])));
        let gemini = GeminiProvider::new(Box::new(Scripted::new(vec![])));
        let result = analyze_image(&store, &settings, &nim, &gemini, loaded).unwrap();
        assert_eq!(result.provider, "nim");
        assert_eq!(result.model, "nvidia/nemotron-3.5-super-vl-120b-a12b");
        let source_id = imported[0].source.id.clone();
        assert!(result
            .proposal
            .nodes
            .iter()
            .all(|node| node.source_ids == [source_id.as_str()]));
        assert!(!serde_json::to_string(&result).unwrap().contains(NIM_KEY));
        let runs: i64 = workspace
            .connection()
            .query_row("SELECT COUNT(*) FROM generation_runs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(runs, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ai_generate_merges_note_and_image_sources_and_records_run() {
        let mut workspace = crate::db::Workspace::open_in_memory().unwrap();
        let project = projects::create(workspace.connection(), "Gen Project").unwrap();
        let dir = std::env::temp_dir().join(format!("weivgraph-gen-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        let note = sources::create_note(
            workspace.connection_mut(),
            &project.id,
            "Field Notes",
            "Chlorophyll captures light in chloroplasts.",
        )
        .unwrap();
        let img_path = dir.join("diagram.png");
        std::fs::write(&img_path, b"\x89PNG\r\n\x1a\ndiagram").unwrap();
        let img = sources::import_paths(
            workspace.connection_mut(),
            &project.id,
            &[img_path.to_string_lossy().into_owned()],
        )
        .unwrap()
        .pop()
        .unwrap();

        let store = MemorySecretStore::new();
        store.set_api_key(CredentialSlot::Nim, NIM_KEY).unwrap();
        let nim = NimProvider::new(Box::new(Scripted::new(vec![
            Ok(graph_response("nim")),
            Ok(graph_response("nim")),
        ])));
        let gemini = GeminiProvider::new(Box::new(Scripted::new(vec![])));
        let state = AppState::with_providers(
            workspace,
            dir.clone(),
            Box::new(store),
            nim,
            gemini,
            AiSettings::default(),
        );

        let outcome = generate_impl(
            &state,
            serde_json::json!({
                "projectId": project.id,
                "text": null,
                "sourceIds": [note.source.id, img.source.id],
                "focus": "Cellular energy",
                "mode": "cloud",
            }),
        )
        .unwrap();

        assert_eq!(outcome.project_id, project.id);
        assert_eq!(outcome.provider, "nim");
        // Both responses propose the same 2 labels ("Photosynthesis", "Chlorophyll") -> merged into 2 nodes with BOTH sourceIds!
        assert_eq!(outcome.proposal.nodes.len(), 2);
        for node in &outcome.proposal.nodes {
            assert_eq!(
                node.source_ids,
                vec![note.source.id.clone(), img.source.id.clone()]
            );
        }

        let recorded =
            runs::list_for_project(lock_workspace(&state).connection(), &project.id).unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].id, outcome.proposal_id);
        assert_eq!(recorded[0].status, "succeeded");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ai_assist_handles_text_summary_and_graph_expansion() {
        let mut workspace = crate::db::Workspace::open_in_memory().unwrap();
        let project = projects::create(workspace.connection(), "Assist Project").unwrap();
        let node_id = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1";
        let now = now_timestamp();
        let patch: GraphPatch = serde_json::from_value(serde_json::json!({
            "projectId": project.id,
            "baseRevision": 0,
            "ops": [{
                "op": "create_node",
                "node": ConceptNode {
                    id: node_id.to_string(),
                    project_id: project.id.clone(),
                    label: "Photosynthesis".to_string(),
                    summary: None,
                    kind: "concept".to_string(),
                    props: serde_json::Map::new(),
                    source_ids: Vec::new(),
                    origin: "user".to_string(),
                    created_at: now.clone(),
                    updated_at: now,
                }
            }]
        }))
        .unwrap();
        let mut history = History::default();
        apply_and_record(&mut workspace, &mut history, patch).unwrap();

        let dir = std::env::temp_dir().join(format!("weivgraph-assist-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = MemorySecretStore::new();
        store.set_api_key(CredentialSlot::Nim, NIM_KEY).unwrap();

        let expand_json = serde_json::json!({
            "nodes": [{
                "tempId": "tmp_calvin",
                "label": "Calvin Cycle",
                "summary": "Light-independent reactions.",
                "kind": "concept",
                "props": {},
                "sourceIds": []
            }],
            "edges": [{
                "tempId": "tmp_edge_1",
                "sourceRef": node_id,
                "targetRef": "tmp_calvin",
                "relation": "parent_of",
                "label": null,
                "weight": null,
                "props": {}
            }],
            "removedNodeIds": [],
            "removedEdgeIds": [],
            "notes": null
        })
        .to_string();

        let nim = NimProvider::new(Box::new(Scripted::new(vec![
            Ok(nim_envelope(
                "Photosynthesis converts light energy into chemical energy.",
            )),
            Ok(nim_envelope(&expand_json)),
        ])));
        let gemini = GeminiProvider::new(Box::new(Scripted::new(vec![])));
        let state = AppState::with_providers(
            workspace,
            dir.clone(),
            Box::new(store),
            nim,
            gemini,
            AiSettings::default(),
        );

        let sum = assist_impl(
            &state,
            serde_json::json!({
                "projectId": project.id,
                "action": "summarize_node",
                "nodeIds": [node_id],
                "edgeIds": [],
                "instruction": null,
                "mode": "cloud",
            }),
        )
        .unwrap();
        assert_eq!(sum.action, "summarize_node");
        assert!(sum.text.unwrap().contains("converts light energy"));
        assert!(sum.proposal.is_none());

        let expanded = assist_impl(
            &state,
            serde_json::json!({
                "projectId": project.id,
                "action": "expand_node",
                "nodeIds": [node_id],
                "edgeIds": [],
                "instruction": "Focus on dark reactions",
                "mode": "cloud",
            }),
        )
        .unwrap();
        assert_eq!(expanded.action, "expand_node");
        assert!(expanded.text.is_none());
        let outcome = expanded.proposal.expect("expand proposal");
        assert_eq!(outcome.proposal.nodes.len(), 1);
        assert_eq!(outcome.proposal.edges.len(), 1);
        assert_eq!(outcome.proposal.edges[0].source_ref, node_id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ai_settings_persist_across_app_state_restart_and_short_keys_hide_suffix() {
        let dir = std::env::temp_dir().join(format!("weivgraph-settings-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let ws1 = crate::db::Workspace::open_in_memory().unwrap();
        let state1 = AppState::new(ws1, dir.clone());
        let saved = set_settings_impl(
            &state1,
            serde_json::json!({
                "primary": "gemini",
                "fallback": false,
                "nimTextModel": "nvidia/custom-model",
            }),
        )
        .unwrap();
        assert_eq!(saved.primary, "gemini");
        assert!(!saved.fallback);

        let ws2 = crate::db::Workspace::open_in_memory().unwrap();
        let state2 = AppState::new(ws2, dir.clone());
        let loaded = lock_ai_settings(&state2);
        assert_eq!(loaded.primary, ProviderKind::Gemini);
        assert!(!loaded.fallback);
        assert_eq!(loaded.nim_text_model, "nvidia/custom-model");
        assert_eq!(state2.nim.text_model(), "nvidia/custom-model");
        assert_eq!(key_suffix("abc"), None);
        assert_eq!(key_suffix("abcdefgh"), Some("efgh".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_local_mode_generates_graph_without_any_api_keys() {
        let workspace = crate::db::Workspace::open_in_memory().unwrap();
        let project = projects::create(workspace.connection(), "Offline Space").unwrap();
        let dir = std::env::temp_dir().join(format!("weivgraph-local-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState::with_providers(
            workspace,
            dir.clone(),
            Box::new(MemorySecretStore::new()),
            NimProvider::new(Box::new(Scripted::new(vec![]))),
            GeminiProvider::new(Box::new(Scripted::new(vec![]))),
            AiSettings::default(),
        );

        let outcome = generate_impl(
            &state,
            serde_json::json!({
                "projectId": project.id,
                "text": "# Operating Systems\n## Memory\n- Virtual Memory: Abstracts physical RAM.\n- Paging: Splits address space into fixed frames.",
                "sourceIds": [],
                "focus": null,
            }),
        )
        .unwrap();

        assert_eq!(outcome.provider, "local");
        assert_eq!(outcome.model, crate::ai::local::LOCAL_MODEL_ID);
        assert!(outcome.proposal.nodes.len() >= 3);
        assert!(outcome
            .proposal
            .nodes
            .iter()
            .any(|n| n.label == "Operating Systems"));
        assert!(!outcome.proposal.edges.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
