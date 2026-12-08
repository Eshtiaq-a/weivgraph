//! Graph invariants match `knowledgeGraphSchema` in `src/domain/graph/schema.ts`.
//! Writes run in one SQLite transaction. Undo state stays in memory.

mod history;
mod patch;
mod persist;
mod validate;

#[cfg(test)]
mod tests;

pub use history::History;
pub use patch::GraphPatch;
pub use persist::{apply_and_record, load_graph, open_project, redo, undo};
