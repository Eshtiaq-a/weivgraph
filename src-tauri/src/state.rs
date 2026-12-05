use std::sync::Mutex;

use crate::db::Workspace;
use crate::graph::History;
use crate::secrets::{platform_store, SecretStore};

pub struct AppState {
    pub workspace: Mutex<Workspace>,
    pub history: Mutex<History>,
    pub secrets: Mutex<Box<dyn SecretStore>>,
}

impl AppState {
    pub fn new(workspace: Workspace) -> Self {
        Self {
            workspace: Mutex::new(workspace),
            history: Mutex::new(History::default()),
            secrets: Mutex::new(platform_store()),
        }
    }
}
