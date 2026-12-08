use std::sync::Mutex;

use crate::ai::{production_gemini, AiSettings, GeminiProvider, NimProvider};
use crate::db::Workspace;
use crate::graph::History;
use crate::secrets::{platform_store, SecretStore};

pub struct AppState {
    pub workspace: Mutex<Workspace>,
    pub history: Mutex<History>,
    pub secrets: Mutex<Box<dyn SecretStore>>,
    pub nim: Mutex<NimProvider>,
    pub gemini: Mutex<GeminiProvider>,
    pub ai_settings: Mutex<AiSettings>,
}

impl AppState {
    pub fn new(workspace: Workspace) -> Self {
        Self {
            workspace: Mutex::new(workspace),
            history: Mutex::new(History::default()),
            secrets: Mutex::new(platform_store()),
            nim: Mutex::new(NimProvider::production()),
            gemini: Mutex::new(production_gemini()),
            ai_settings: Mutex::new(AiSettings::default()),
        }
    }
}
