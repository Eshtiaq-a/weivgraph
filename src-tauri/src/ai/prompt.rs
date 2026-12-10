//! Prompts for NIM and Gemini. Proposal prompts must return `AiGraphResponse` JSON.

pub const GRAPH_SCHEMA_RULES: &str = "\
Return JSON only. No markdown.
The object has nodes, edges, removedNodeIds, removedEdgeIds, and notes.
Each node has tempId, label, summary, kind, props, and sourceIds.
Each edge has tempId, sourceRef, targetRef, relation, label, weight, and props.
Schema rules:
- tempId matches tmp_[A-Za-z0-9_-]{1,64} and is unique across nodes and edges.
- kind is concept, fact, person, or event.
- relation is related_to, parent_of, supports, contradicts, example_of, or derived_from.
- sourceRef and targetRef are a tempId in this proposal or a UUID. They must differ.
- At most 200 nodes and 400 edges.
- Do not include position, id, projectId, origin, or any React Flow field.
- Node labels are non-empty and at most 200 characters.
- summary, label on an edge, weight, and notes may be null.
Researcher quality rules:
- Represent the document's intellectual structure, NOT one node per sentence or every heading.
- Create nodes only for distinct, independently understandable concepts, methodologies, processes, findings, or entities.
- Fold minor explanations, supporting details, and ordinary examples into the parent node's summary instead of spawning extra nodes.
- Give every node a concise, specific title (2-6 words; never a full sentence, never generic headers like Introduction, Overview, Details, or References).
- Write grounded, informative summaries explaining what the concept means, its function, and key facts/figures from the source without repeating the title or parent summary.
- Merge duplicates, synonyms, and abbreviation/full-form pairs into one canonical node.
- Create edges only when a genuine semantic relationship is supported by the source, using precise edge labels (is a, part of, causes, depends on, results in, supports, contradicts, explains, uses, requires, compared with).
- Strictly ground all facts, figures, and relationships in the source; never invent external information.";

pub fn graph_prompt(source_text: &str) -> String {
    graph_prompt_with_options(source_text, None, None)
}

pub fn graph_prompt_with_options(
    source_text: &str,
    focus: Option<&str>,
    chunk_info: Option<(usize, usize)>,
) -> String {
    let mut prompt = String::with_capacity(GRAPH_SCHEMA_RULES.len() + source_text.len() + 256);
    prompt
        .push_str("Convert the source text into one JSON object for a knowledge graph proposal.\n");
    prompt.push_str(GRAPH_SCHEMA_RULES);
    prompt.push('\n');
    if let Some((part, total)) = chunk_info {
        if total > 1 {
            prompt.push_str(&format!(
                "\nChunk context: part {part} of {total}. Extract the concepts and relationships in this segment."
            ));
        }
    }
    if let Some(focus_text) = focus.map(str::trim).filter(|s| !s.is_empty()) {
        prompt.push_str(&format!("\nFocus instruction: {focus_text}"));
    }
    prompt.push_str("\n\nSource text:\n---\n");
    prompt.push_str(source_text);
    prompt.push_str("\n---\n");
    prompt
}

pub fn image_graph_prompt(source_id: &str) -> String {
    format!(
        "Convert the source image into one JSON object for a knowledge graph proposal.\n\
         {GRAPH_SCHEMA_RULES}\n\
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
    fn prompt_with_options_includes_focus_and_chunk_indicator() {
        let prompt = graph_prompt_with_options(
            "Mitochondria generate ATP.",
            Some("Focus on cellular respiration"),
            Some((2, 5)),
        );
        assert!(prompt.contains("part 2 of 5"));
        assert!(prompt.contains("Focus instruction: Focus on cellular respiration"));
        assert!(prompt.contains("Mitochondria generate ATP."));
    }

    #[test]
    fn repair_prompt_includes_the_reason_once() {
        let prompt = repair_prompt("{bad", "unknown field position");
        assert!(prompt.contains("unknown field position"));
        assert!(prompt.contains("{bad"));
        assert!(prompt.contains("corrected JSON"));
    }
}
