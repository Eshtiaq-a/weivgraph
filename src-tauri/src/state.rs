use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::ai::{production_gemini, AiSettings, GeminiProvider, NimProvider};
use crate::db::Workspace;
use crate::graph::History;
use crate::secrets::{platform_store, SecretStore};

pub struct AppStateInner {
    pub workspace: Mutex<Workspace>,
    pub history: Mutex<History>,
    pub secrets: Mutex<Box<dyn SecretStore>>,
    pub nim: NimProvider,
    pub gemini: GeminiProvider,
    pub ai_settings: Mutex<AiSettings>,
    pub app_data_dir: PathBuf,
}

#[derive(Clone)]
pub struct AppState(Arc<AppStateInner>);

impl AppState {
    pub fn new(workspace: Workspace, app_data_dir: PathBuf) -> Self {
        Self(Arc::new(AppStateInner {
            workspace: Mutex::new(workspace),
            history: Mutex::new(History::default()),
            secrets: Mutex::new(platform_store()),
            nim: NimProvider::production(),
            gemini: production_gemini(),
            ai_settings: Mutex::new(AiSettings::default()),
            app_data_dir,
        }))
    }

    #[cfg(test)]
    pub(crate) fn with_providers(
        workspace: Workspace,
        app_data_dir: PathBuf,
        secrets: Box<dyn SecretStore>,
        nim: NimProvider,
        gemini: GeminiProvider,
        settings: AiSettings,
    ) -> Self {
        Self(Arc::new(AppStateInner {
            workspace: Mutex::new(workspace),
            history: Mutex::new(History::default()),
            secrets: Mutex::new(secrets),
            nim,
            gemini,
            ai_settings: Mutex::new(settings),
            app_data_dir,
        }))
    }

    pub fn app_data_dir(&self) -> &Path {
        &self.0.app_data_dir
    }
}

impl Deref for AppState {
    type Target = AppStateInner;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
