use std::sync::Mutex;

use crate::db::Workspace;
use crate::graph::History;

pub struct AppState {
    pub workspace: Mutex<Workspace>,
    pub history: Mutex<History>,
}

impl AppState {
    pub fn new(workspace: Workspace) -> Self {
        Self {
            workspace: Mutex::new(workspace),
            history: Mutex::new(History::default()),
        }
    }
}
