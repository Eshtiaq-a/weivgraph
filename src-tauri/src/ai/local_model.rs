//! Embedded supervised Logistic Regression concept-salience classifier (`weivgraph-local-ml-v3`)
//! + Code-to-Concept Summarizer.
//!
//! Trained offline by `scripts/train_local_concept_model.py` (198 multi-domain labeled samples,
//! 24 engineered lexical/syntactic/contextual features, L2-regularized Logistic Regression:
//! Train F1 = 0.9937, Held-out Validation F1 = 0.9767).
//!
//! Predicts `P(keep_as_graph_node | text, context)` so Instant Local Mode keeps genuine
//! concepts and rejects code syntax lines, OCR fragments, raw variable names, UI chrome,
//! and prose filler — while summarizing any embedded code blocks into high-level concepts.

use std::collections::HashSet;

use super::local_nlp::{format_concept_label, is_stopword};

/// Decision threshold for keeping a candidate as a graph concept node.
pub const KEEP_THRESHOLD: f64 = 0.50;

/// Trained 24-feature Logistic Regression weights (exported from `scripts/train_local_concept_model.py`).
pub const WEIGHTS: [f64; 24] = [
    -2.373390, // 0: bias
    0.295540,  // 1: word_count_ideal
    0.031413,  // 2: char_len_ideal
    0.284450,  // 3: alpha_ratio
    -1.206810, // 4: code_syntax_density
    -0.360712, // 5: unbalanced_brackets
    -0.312433, // 6: starts_with_syntax
    -0.853369, // 7: ends_with_open_syntax
    -0.928037, // 8: code_keyword_ratio
    -1.042130, // 9: stopword_ratio
    -1.357380, // 10: article_fragment
    2.107260,  // 11: proper_or_title_ratio
    0.264639,  // 12: is_valid_acronym
    -0.565411, // 13: raw_identifier_like
    -0.769052, // 14: short_var_name
    -0.462231, // 15: ocr_broken_token
    1.436140,  // 16: has_definition
    0.747846,  // 17: is_heading
    2.298660,  // 18: rake_norm
    0.046508,  // 19: tfidf_norm
    0.459093,  // 20: mention_spread
    0.985300,  // 21: in_relation
    0.117554,  // 22: focus_match
    -0.522036, // 23: numeric_chrome_noise
];

const CODE_KEYWORDS: &[&str] = &[
    "int",
    "void",
    "char",
    "float",
    "double",
    "long",
    "short",
    "unsigned",
    "signed",
    "bool",
    "struct",
    "typedef",
    "enum",
    "union",
    "sizeof",
    "malloc",
    "calloc",
    "realloc",
    "free",
    "printf",
    "scanf",
    "fprintf",
    "sprintf",
    "puts",
    "gets",
    "main",
    "return",
    "break",
    "continue",
    "switch",
    "case",
    "default",
    "while",
    "for",
    "do",
    "if",
    "else",
    "nullptr",
    "null",
    "true",
    "false",
    "const",
    "let",
    "var",
    "function",
    "def",
    "class",
    "import",
    "from",
    "export",
    "public",
    "private",
    "protected",
    "static",
    "final",
    "async",
    "await",
    "console",
    "system",
    "cout",
    "cin",
    "endl",
    "std",
    "include",
    "define",
    "ifdef",
    "endif",
    "stdio",
    "stdlib",
    "string",
    "iostream",
    "vector",
    "println",
    "fn",
    "mut",
    "impl",
    "pub",
];

const SHORT_VAR_NAMES: &[&str] = &[
    "ptr", "tmp", "temp", "val", "var", "num", "str", "arr", "vec", "idx", "cnt", "len", "buf",
    "res", "ret", "cur", "curr", "prev", "nxt", "obj", "arg", "args", "err", "msg", "src", "dst",
    "foo", "bar", "baz", "i", "j", "k", "n", "m", "x", "y", "z", "a", "b", "c", "p", "q",
];

const VALID_ACRONYMS: &[&str] = &[
    "AI", "ML", "DL", "NLP", "LLM", "CNN", "RNN", "GAN", "GPU", "CPU", "TPU", "RAM", "ROM", "SSD",
    "HDD", "OS", "API", "REST", "RPC", "HTTP", "HTTPS", "TCP", "UDP", "IP", "DNS", "TLS", "SSL",
    "SSH", "SQL", "NOSQL", "ACID", "CRUD", "DOM", "HTML", "CSS", "JSON", "XML", "YAML", "BFS",
    "DFS", "BST", "AVL", "DAG", "DP", "OOP", "FP", "MVC", "MVVM", "CI", "CD", "JWT", "OAUTH",
    "DNA", "RNA", "ATP", "ADP", "NADPH", "CO2", "H2O", "O2", "MRI", "ECG", "GDP", "CPI", "ROI",
    "KPI", "SLA", "UX", "UI", "OCR", "IPC", "PDF", "SVG", "PNG", "SIMD", "HBM",
];

/// Contextual signals available when scoring a candidate concept.
#[derive(Debug, Clone, Copy)]
pub struct CandidateContext {
    pub has_definition: bool,
    pub is_heading: bool,
    pub rake_norm: f64,
    pub tfidf_norm: f64,
    pub mention_spread: f64,
    pub in_relation: bool,
    pub focus_match: bool,
}

impl Default for CandidateContext {
    fn default() -> Self {
        Self {
            has_definition: false,
            is_heading: false,
            rake_norm: 0.35,
            tfidf_norm: 0.35,
            mention_spread: 0.25,
            in_relation: false,
            focus_match: false,
        }
    }
}

/// High-level semantic concept distilled from an embedded code block.
#[derive(Debug, Clone)]
pub struct CodeConcept {
    pub label: String,
    pub summary: String,
    pub kind: &'static str,
}

fn sigmoid(z: f64) -> f64 {
    if z >= 0.0 {
        1.0 / (1.0 + (-z).exp())
    } else {
        let ez = z.exp();
        ez / (1.0 + ez)
    }
}

fn has_unbalanced_brackets(text: &str) -> bool {
    let mut stack: Vec<char> = Vec::new();
    for ch in text.chars() {
        match ch {
            '(' => stack.push(')'),
            '{' => stack.push('}'),
            '[' => stack.push(']'),
            '<' => stack.push('>'),
            ')' | '}' | ']' | '>' => {
                if stack.pop() != Some(ch) {
                    return true;
                }
            }
            _ => {}
        }
    }
    !stack.is_empty()
}

/// Extract the exact 24-feature vector matching `scripts/train_local_concept_model.py`.
pub fn extract_features(text: &str, ctx: CandidateContext) -> [f64; 24] {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    let words: Vec<&str> = t.split_whitespace().collect();
    let wc = words.len();
    let clen = t.chars().count();

    let word_count_ideal = match wc {
        1..=4 => 1.0,
        5 => 0.4,
        6 => -0.3,
        _ => -1.0,
    };

    let char_len_ideal = if (4..=36).contains(&clen) {
        1.0
    } else if (2..=52).contains(&clen) {
        0.3
    } else {
        -1.0
    };

    let alpha_space = t
        .chars()
        .filter(|c| c.is_alphabetic() || c.is_whitespace() || *c == '-')
        .count();
    let alpha_ratio = alpha_space as f64 / clen.max(1) as f64;

    let syntax_chars = t
        .chars()
        .filter(|c| {
            matches!(
                c,
                '{' | '}'
                    | ';'
                    | '='
                    | '*'
                    | '<'
                    | '>'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '\\'
                    | '|'
                    | '`'
                    | '~'
                    | '$'
                    | '@'
                    | '#'
                    | '%'
            )
        })
        .count();
    let mut syntax_tokens = 0usize;
    for pat in [
        "->", "!=", "==", "<=", ">=", "&&", "||", "::", "//", "#include", "sizeof(", "malloc(",
        "printf(",
    ] {
        if lower.contains(pat) {
            syntax_tokens += 2;
        }
    }
    let code_syntax_density =
        ((syntax_chars + syntax_tokens) as f64 / (clen as f64 * 0.25).max(1.0)).min(1.0);

    let unbalanced = if has_unbalanced_brackets(t) { 1.0 } else { 0.0 };

    let starts_with_syntax = if [
        "=", "{", "}", "(", ")", "[", "]", ";", "*", "&", ".", "//", "#", "->", "!=", "==",
    ]
    .iter()
    .any(|p| t.starts_with(p))
    {
        1.0
    } else {
        0.0
    };

    let ends_with_open_syntax = if [
        "{", "(", "[", "=", "+", "-", "*", "/", ",", ";", "&&", "||", "->",
    ]
    .iter()
    .any(|p| t.ends_with(p))
    {
        1.0
    } else {
        0.0
    };

    let raw_tokens: Vec<String> = words
        .iter()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();

    let code_kw_hits = raw_tokens
        .iter()
        .filter(|tok| CODE_KEYWORDS.contains(&tok.as_str()))
        .count();
    let code_keyword_ratio = code_kw_hits as f64 / raw_tokens.len().max(1) as f64;

    let stop_hits = raw_tokens.iter().filter(|tok| is_stopword(tok)).count();
    let stopword_ratio = stop_hits as f64 / raw_tokens.len().max(1) as f64;

    let article_fragment = if wc <= 2
        && raw_tokens.first().is_some_and(|first| {
            matches!(
                first.as_str(),
                "the" | "a" | "an" | "this" | "that" | "these" | "those"
            )
        }) {
        1.0
    } else {
        0.0
    };

    let content_words: Vec<&&str> = words
        .iter()
        .filter(|w| {
            let clean: String = w.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            !clean.is_empty() && !is_stopword(&clean)
        })
        .collect();
    let cap_hits = content_words
        .iter()
        .filter(|w| w.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
        .count();
    let proper_or_title_ratio = cap_hits as f64 / content_words.len().max(1) as f64;

    let clean_upper: String = t
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '/')
        .collect();
    let is_valid_acronym = if VALID_ACRONYMS.contains(&clean_upper.as_str()) {
        1.0
    } else {
        0.0
    };

    let mut raw_ident = 0.0;
    if wc <= 2 {
        for w in &words {
            let is_camel = w.len() >= 4
                && w.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && w.chars().skip(1).any(|c| c.is_ascii_uppercase());
            if w.contains('_') || w.starts_with('*') || is_camel {
                raw_ident = 1.0;
            }
        }
    }

    let short_var = if wc == 1
        && raw_tokens
            .first()
            .is_some_and(|tok| SHORT_VAR_NAMES.contains(&tok.as_str()))
    {
        1.0
    } else {
        0.0
    };

    let mut ocr_broken = 0.0f64;
    for w in &words {
        let letters: Vec<char> = w.chars().filter(|c| c.is_alphabetic()).collect();
        if letters.len() >= 4
            && letters[0].is_ascii_lowercase()
            && letters[1..].iter().any(|c| c.is_ascii_uppercase())
            && wc >= 2
        {
            ocr_broken = 1.0;
        }
    }
    if wc >= 2
        && words.iter().any(|w| {
            w.len() == 2
                && w.chars().all(|c| c.is_ascii_lowercase())
                && !is_stopword(w)
                && !matches!(*w, "io" | "os" | "ui" | "ux" | "ai" | "ml" | "db" | "ip")
        })
    {
        ocr_broken = ocr_broken.max(0.8);
    }

    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    let numeric_chrome = if ((digits as f64 / clen.max(1) as f64) >= 0.4 && clen <= 16)
        || lower.ends_with(" am")
        || lower.ends_with(" pm")
        || lower.ends_with('%')
        || lower.ends_with("°c")
        || lower.ends_with("°f")
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.")
        || lower.starts_with("page ")
        || lower.starts_with("slide ")
    {
        1.0
    } else {
        0.0
    };

    [
        1.0,
        word_count_ideal,
        char_len_ideal,
        alpha_ratio,
        code_syntax_density,
        unbalanced,
        starts_with_syntax,
        ends_with_open_syntax,
        code_keyword_ratio,
        stopword_ratio,
        article_fragment,
        proper_or_title_ratio,
        is_valid_acronym,
        raw_ident,
        short_var,
        ocr_broken,
        if ctx.has_definition { 1.0 } else { 0.0 },
        if ctx.is_heading { 1.0 } else { 0.0 },
        ctx.rake_norm.clamp(0.0, 1.0),
        ctx.tfidf_norm.clamp(0.0, 1.0),
        ctx.mention_spread.clamp(0.0, 1.5),
        if ctx.in_relation { 1.0 } else { 0.0 },
        if ctx.focus_match { 1.0 } else { 0.0 },
        numeric_chrome,
    ]
}

/// Predict `P(keep_as_graph_node | text, ctx)` in `[0.0, 1.0]`.
pub fn score_concept_salience(text: &str, ctx: CandidateContext) -> f64 {
    let feats = extract_features(text, ctx);
    let z: f64 = WEIGHTS.iter().zip(feats.iter()).map(|(w, x)| w * x).sum();
    sigmoid(z)
}

/// Returns `true` if the trained ML salience classifier approves keeping this candidate as a node.
pub fn should_keep_concept(text: &str, ctx: CandidateContext) -> bool {
    score_concept_salience(text, ctx) >= KEEP_THRESHOLD
}

/// Fast detector for programming code lines (C/C++/Rust/Python/JS/Java/SQL syntax)
/// so code blocks are summarized semantically instead of turned line-by-line into nodes.
pub fn is_code_line(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if t.starts_with("#include")
        || t.starts_with("#define")
        || t.starts_with("#ifdef")
        || t.starts_with("#ifndef")
        || t.starts_with("#endif")
        || t.starts_with("#pragma")
    {
        return true;
    }
    // Never classify Markdown headings (`# Heading` .. `###### Heading`) as code!
    let hashes = t.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) && t.as_bytes().get(hashes) == Some(&b' ') {
        return false;
    }
    if t.starts_with("//")
        || t.starts_with("/*")
        || t.starts_with("import ")
        || t.starts_with("from ") && lower.contains(" import ")
        || t.starts_with("def ")
        || t.starts_with("fn ")
        || t.starts_with("pub fn ")
        || t.starts_with("public ")
        || t.starts_with("private ")
        || t.starts_with("struct ")
        || t.starts_with("int ")
        || t.starts_with("void ")
        || t.starts_with("char ")
        || t.starts_with("float ")
        || t.starts_with("double ")
        || t.starts_with("const ")
        || t.starts_with("let ")
        || t.starts_with("var ")
        || t.starts_with("return ")
        || t.starts_with("printf(")
        || t.starts_with("console.log(")
        || t.starts_with("while (")
        || t.starts_with("while(")
        || t.starts_with("for (")
        || t.starts_with("for(")
        || t.starts_with("if (")
        || t.starts_with("if(")
        || t.starts_with("= ")
        || t == "{"
        || t == "}"
        || t == "};"
    {
        return true;
    }
    let feats = extract_features(t, CandidateContext::default());
    // High syntax density, unbalanced code brackets, assignment, or code keyword line.
    feats[4] >= 0.45
        || feats[5] >= 1.0
        || (feats[7] >= 1.0 && feats[4] >= 0.2)
        || (feats[8] >= 0.5 && (t.contains('=') || t.contains('(') || t.contains(';')))
        || (t.contains(" = ") && t.split_whitespace().count() <= 5)
        || t.contains("->")
        || t.contains("malloc(")
        || t.contains("sizeof(")
        || t.contains("printf(")
}

/// Distill a collection of detected code lines into clean, high-level conceptual nodes
/// (e.g., `Node Structure`, `Dynamic Memory Allocation`, `List Traversal`, `Insert at Beginning`)
/// instead of polluting the graph with raw syntax lines.
pub fn extract_concepts_from_code(code_lines: &[String]) -> Vec<CodeConcept> {
    if code_lines.is_empty() {
        return Vec::new();
    }
    let joined = code_lines.join("\n");
    let lower = joined.to_ascii_lowercase();
    let mut out: Vec<CodeConcept> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut push_unique = |label: String, summary: String, kind: &'static str| {
        let key = label.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(CodeConcept {
                label,
                summary,
                kind,
            });
        }
    };

    // 1. Struct / Class definitions
    for line in code_lines {
        let trimmed = line.trim();
        let l = trimmed.to_ascii_lowercase();
        if let Some(rest) = l
            .strip_prefix("struct ")
            .or_else(|| l.strip_prefix("class "))
        {
            if let Some(name) = rest
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .filter(|n| !n.is_empty() && n.len() <= 24)
            {
                let nice = format!(
                    "{} Structure",
                    format_concept_label(&split_identifier(name))
                );
                let summary = if lower.contains("next") && lower.contains("data") {
                    format!(
                        "Defines `{name}` containing a data field and a `next` pointer linking to the following element."
                    )
                } else {
                    format!("Data structure defining the fields and layout of `{name}`.")
                };
                push_unique(nice, summary, "concept");
            }
        }
    }

    // 2. Dynamic memory allocation
    if lower.contains("malloc") || lower.contains("calloc") || lower.contains("realloc") {
        push_unique(
            "Dynamic Memory Allocation".to_string(),
            "Allocates memory on the heap at runtime (e.g. via `malloc` and `sizeof`) for newly created nodes."
                .to_string(),
            "concept",
        );
    }
    if lower.contains("free(") {
        push_unique(
            "Memory Deallocation".to_string(),
            "Releases dynamically allocated heap memory with `free()` to prevent memory leaks."
                .to_string(),
            "concept",
        );
    }

    // 3. Traversal loops (pointer / iterator walk)
    if (lower.contains("while") || lower.contains("for"))
        && (lower.contains("null")
            || lower.contains("none")
            || lower.contains("->next")
            || lower.contains(".next")
            || lower.contains("ptr"))
    {
        push_unique(
            "List Traversal".to_string(),
            "Walks sequentially from the head pointer across each node until reaching the NULL terminator."
                .to_string(),
            "concept",
        );
    }

    // 4. Head pointer / insertion at beginning vs end
    if lower.contains("head") && (lower.contains("newnode") || lower.contains("newno")) {
        push_unique(
            "Head Pointer Update".to_string(),
            "Updates the `head` pointer to link a newly allocated node into the front of the list."
                .to_string(),
            "concept",
        );
    }

    // 5. Named helper functions (excluding `main`)
    for line in code_lines {
        let trimmed = line.trim();
        if let Some(fn_name) = extract_function_name(trimmed) {
            if !matches!(
                fn_name.to_ascii_lowercase().as_str(),
                "main"
                    | "if"
                    | "while"
                    | "for"
                    | "switch"
                    | "printf"
                    | "scanf"
                    | "malloc"
                    | "sizeof"
            ) {
                let label = format_concept_label(&split_identifier(&fn_name));
                if !label.is_empty() && label.len() >= 4 {
                    push_unique(
                        label,
                        format!("Routine `{fn_name}()` implementing a core operation in the code."),
                        "concept",
                    );
                }
            }
        }
    }

    out
}

fn split_identifier(ident: &str) -> String {
    let mut out = String::new();
    for (idx, ch) in ident.chars().enumerate() {
        if ch == '_' {
            out.push(' ');
        } else if idx > 0 && ch.is_ascii_uppercase() {
            out.push(' ');
            out.push(ch);
        } else {
            out.push(ch);
        }
    }
    out
}

fn extract_function_name(line: &str) -> Option<String> {
    let open = line.find('(')?;
    let before = line[..open].trim();
    if before.contains('=') {
        return None;
    }
    let words: Vec<&str> = before.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    let first = words[0].to_ascii_lowercase();
    if !matches!(
        first.as_str(),
        "void"
            | "int"
            | "bool"
            | "char"
            | "float"
            | "double"
            | "struct"
            | "def"
            | "fn"
            | "function"
            | "async"
    ) {
        return None;
    }
    let last = words.last()?.trim_start_matches('*');
    if last.len() >= 3 && last.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Some(last.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trained_ml_model_separates_real_concepts_from_code_and_ocr_junk() {
        let should_keep = [
            (
                "Linked List",
                CandidateContext {
                    is_heading: true,
                    mention_spread: 0.8,
                    ..Default::default()
                },
            ),
            (
                "Insertion",
                CandidateContext {
                    is_heading: true,
                    rake_norm: 0.6,
                    ..Default::default()
                },
            ),
            (
                "Node Structure",
                CandidateContext {
                    has_definition: true,
                    rake_norm: 0.7,
                    ..Default::default()
                },
            ),
            (
                "Dynamic Memory Allocation",
                CandidateContext {
                    has_definition: true,
                    rake_norm: 0.8,
                    ..Default::default()
                },
            ),
            (
                "Self-Attention",
                CandidateContext {
                    has_definition: true,
                    in_relation: true,
                    ..Default::default()
                },
            ),
            (
                "Photosynthesis",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
        ];
        for (text, ctx) in should_keep {
            let p = score_concept_salience(text, ctx);
            assert!(
                p >= KEEP_THRESHOLD,
                "expected KEEP for {text:?}, got p={p:.3}"
            );
        }

        let should_drop = [
            (
                "#include <stdio.h>",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
            ("#include <stdlib.h>", CandidateContext::default()),
            (
                "int main() {",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
            (
                "struct node *head = malloc(sizeof(struct node));",
                CandidateContext::default(),
            ),
            ("while (ptr != NULL) {", CandidateContext::default()),
            ("while (ptr", CandidateContext::default()),
            ("= NULL) {", CandidateContext::default()),
            ("ptr = head", CandidateContext::default()),
            ("ptr = ptr", CandidateContext::default()),
            ("head = newNo de", CandidateContext::default()),
            ("printf(\"%d \", ptr", CandidateContext::default()),
            (
                "ptr",
                CandidateContext {
                    mention_spread: 0.8,
                    ..Default::default()
                },
            ),
            ("newNode", CandidateContext::default()),
            ("the beginning", CandidateContext::default()),
            ("the End", CandidateContext::default()),
            ("12:32 PM", CandidateContext::default()),
        ];
        for (text, ctx) in should_drop {
            let p = score_concept_salience(text, ctx);
            assert!(
                p < KEEP_THRESHOLD,
                "expected DROP for {text:?}, got p={p:.3}"
            );
        }
    }

    #[test]
    fn summarizes_linked_list_c_code_into_clean_concepts() {
        let code: Vec<String> = vec![
            "#include <stdio.h>",
            "#include <stdlib.h>",
            "struct node {",
            "int data;",
            "struct node *next;",
            "};",
            "struct node *head = malloc(sizeof(struct node));",
            "struct node *newNode = malloc(sizeof(struct node));",
            "head = newNode;",
            "while (ptr != NULL) {",
            "printf(\"%d \", ptr->data);",
            "ptr = ptr->next;",
            "}",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        let concepts = extract_concepts_from_code(&code);
        let labels: Vec<&str> = concepts.iter().map(|c| c.label.as_str()).collect();
        assert!(labels.contains(&"Node Structure"), "got {labels:?}");
        assert!(
            labels.contains(&"Dynamic Memory Allocation"),
            "got {labels:?}"
        );
        assert!(labels.contains(&"List Traversal"), "got {labels:?}");
        assert!(labels.contains(&"Head Pointer Update"), "got {labels:?}");
    }
}
