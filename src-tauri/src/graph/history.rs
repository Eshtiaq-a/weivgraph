//! In-memory undo stack. It is not a table. `revision` is what SQLite stores.

use std::collections::HashMap;

use crate::db::model::{ConceptNode, KnowledgeGraph, LayoutPosition, RelationEdge};
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq)]
pub struct GraphSnapshot {
    pub nodes: Vec<ConceptNode>,
    pub edges: Vec<RelationEdge>,
    pub layouts: Vec<LayoutPosition>,
}

impl GraphSnapshot {
    pub fn from_graph(graph: &KnowledgeGraph) -> Self {
        Self {
            nodes: graph.nodes.clone(),
            edges: graph.edges.clone(),
            layouts: graph.layouts.clone(),
        }
    }
}

#[derive(Debug, Default)]
struct Stacks {
    undo: Vec<GraphSnapshot>,
    redo: Vec<GraphSnapshot>,
}

#[derive(Debug, Default)]
pub struct History {
    projects: HashMap<String, Stacks>,
}

const MAX_HISTORY_ENTRIES: usize = 100;

impl History {
    /// Remember the graph from before an accepted patch and drop redo.
    pub fn record_change(&mut self, project_id: &str, before: GraphSnapshot) {
        let stacks = self.stacks(project_id);
        stacks.undo.push(before);
        if stacks.undo.len() > MAX_HISTORY_ENTRIES {
            let excess = stacks.undo.len() - MAX_HISTORY_ENTRIES;
            stacks.undo.drain(0..excess);
        }
        stacks.redo.clear();
    }

    pub fn pop_undo(&mut self, project_id: &str) -> Result<GraphSnapshot, AppError> {
        self.stacks(project_id)
            .undo
            .pop()
            .ok_or_else(|| AppError::validation("Nothing to undo"))
    }

    pub fn pop_redo(&mut self, project_id: &str) -> Result<GraphSnapshot, AppError> {
        self.stacks(project_id)
            .redo
            .pop()
            .ok_or_else(|| AppError::validation("Nothing to redo"))
    }

    pub fn push_undo(&mut self, project_id: &str, snapshot: GraphSnapshot) {
        let stacks = self.stacks(project_id);
        stacks.undo.push(snapshot);
        if stacks.undo.len() > MAX_HISTORY_ENTRIES {
            let excess = stacks.undo.len() - MAX_HISTORY_ENTRIES;
            stacks.undo.drain(0..excess);
        }
    }

    pub fn push_redo(&mut self, project_id: &str, snapshot: GraphSnapshot) {
        self.stacks(project_id).redo.push(snapshot);
    }

    pub fn forget(&mut self, project_id: &str) {
        self.projects.remove(project_id);
    }

    fn stacks(&mut self, project_id: &str) -> &mut Stacks {
        self.projects.entry(project_id.to_string()).or_default()
    }
}
