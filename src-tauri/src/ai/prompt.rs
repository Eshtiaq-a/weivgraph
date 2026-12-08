//! Fixed prompts for `gemini-2.5-flash`. The model must return `AiGraphResponse` JSON.

const GRAPH_INSTRUCTIONS: &str = "\
Convert the source text into one JSON object for a knowledge graph proposal.
Return JSON only. No markdown.
The object has nodes, edges, removedNodeIds, removedEdgeIds, and notes.
Each node has tempId, label, summary, kind, props, and sourceIds.
Each edge has tempId, sourceRef, targetRef, relation, label, weight, and props.
Rules:
- tempId matches tmp_[A-Za-z0-9_-]{1,64} and is unique across nodes and edges.
- kind is concept, fact, person, or event.
- relation is related_to, parent_of, supports, contradicts, example_of, or derived_from.
- sourceRef and targetRef are a tempId in this proposal or a UUID. They must differ.
- At most 200 nodes and 400 edges.
- Do not include position, id, projectId, origin, or any React Flow field.
- Node labels are non-empty and at most 200 characters.
- summary, label on an edge, weight, and notes may be null.

Source text:
---
";

pub fn graph_prompt(source_text: &str) -> String {
    let mut prompt = String::with_capacity(GRAPH_INSTRUCTIONS.len() + source_text.len() + 5);
    prompt.push_str(GRAPH_INSTRUCTIONS);
    prompt.push_str(source_text);
    prompt.push_str("\n---\n");
    prompt
}

pub fn image_graph_prompt(source_id: &str) -> String {
    format!(
        "{GRAPH_INSTRUCTIONS}\
         The source is the attached image.\n\
         Set every node sourceIds to [\"{source_id}\"].\n\
         ---\n\
         image source {source_id}\n\
         ---\n"
    )
}

pub fn repair_prompt(rejected: &str, reason: &str) -> String {
    format!(
        "The previous JSON was rejected: {reason}\n\
         Return only a corrected JSON object with the same schema. No markdown.\n\
         Rejected output:\n\
         {rejected}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_names_the_schema_and_includes_the_source() {
        let prompt = graph_prompt("Chlorophyll captures light.");
        assert!(prompt.contains("Chlorophyll captures light."));
        assert!(prompt.contains("parent_of"));
        assert!(prompt.contains("Do not include position"));
        assert!(!prompt.to_ascii_lowercase().contains("openai"));
        assert!(!prompt.to_ascii_lowercase().contains("gpt-"));
    }

    #[test]
    fn repair_prompt_includes_the_reason_once() {
        let prompt = repair_prompt("{bad", "unknown field position");
        assert!(prompt.contains("unknown field position"));
        assert!(prompt.contains("{bad"));
        assert!(prompt.contains("corrected JSON"));
    }
}
