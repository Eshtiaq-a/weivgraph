//! Embedded 32-feature supervised Logistic Regression concept-salience classifier
//! (`weivgraph-local-ml-v4`) + Code-to-Concept Summarizer.
//!
//! Trained offline by `scripts/train_local_concept_model.py` on 357 multi-domain labeled
//! examples using 5-fold stratified cross-validation (L2-regularized Logistic Regression):
//! - 5-Fold OOF @ thr=0.50: Accuracy = 98.88%, Precision = 99.43%, Recall = 98.31%, F1 = 0.9887
//!
//! Predicts `P(keep_as_graph_node | text, context)` so Instant Local Mode keeps genuine
//! concepts and rejects code syntax, shell/SQL commands, academic citations, generic meta
//! headers (`Introduction`, `Overview`, `References`), video/web UI chrome, vague filler,
//! dangling clauses, math fragments, and OCR artifacts.

use std::collections::HashSet;

use super::local_nlp::{format_concept_label, is_stopword};

/// Decision threshold for keeping a candidate as a graph concept node (99.4% OOF precision).
pub const KEEP_THRESHOLD: f64 = 0.50;

/// Trained 32-feature Logistic Regression weights (`weivgraph-local-ml-v6`, 521 multi-domain examples,
/// 5-Fold OOF: Accuracy = 99.04%, Precision = 99.62%, Recall = 98.50%, F1 = 0.9906).
pub const WEIGHTS: [f64; 32] = [
    -3.119090, // 0: bias
    0.476259,  // 1: word_count_ideal
    0.124451,  // 2: char_len_ideal
    -0.051146, // 3: alpha_ratio
    -0.692519, // 4: code_syntax_density
    -0.338765, // 5: unbalanced_brackets
    -0.169627, // 6: starts_with_syntax
    -0.580106, // 7: ends_with_open_syntax
    -0.671559, // 8: code_keyword_ratio
    -0.940800, // 9: stopword_ratio
    -0.268160, // 10: article_fragment
    1.689260,  // 11: proper_or_title_ratio
    0.404073,  // 12: is_valid_acronym
    -0.340997, // 13: raw_identifier_like
    -0.334573, // 14: short_var_name
    -0.410794, // 15: ocr_broken_token
    1.944980,  // 16: has_definition
    0.143731,  // 17: is_heading
    2.844210,  // 18: rake_norm
    -0.270201, // 19: tfidf_norm
    0.511973,  // 20: mention_spread
    0.809027,  // 21: in_relation
    0.357527,  // 22: focus_match
    -0.375215, // 23: numeric_chrome_noise
    -1.968470, // 24: is_generic_meta_header
    -1.196070, // 25: is_vague_filler_phrase
    -1.093550, // 26: is_citation_or_ref
    -0.821675, // 27: is_ui_or_web_chrome
    -0.402003, // 28: is_dangling_clause
    -0.458813, // 29: is_math_equation_frag
    1.498570,  // 30: has_domain_concept_suffix
    -0.277143, // 31: is_shell_or_sql_cmd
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
    "elif",
    "nullptr",
    "null",
    "none",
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
    "lambda",
    "self",
    "try",
    "catch",
    "except",
    "finally",
    "throw",
];

const SHORT_VAR_NAMES: &[&str] = &[
    "ptr", "tmp", "temp", "val", "var", "num", "str", "arr", "vec", "idx", "cnt", "len", "buf",
    "res", "ret", "cur", "curr", "prev", "nxt", "obj", "arg", "args", "err", "msg", "src", "dst",
    "foo", "bar", "baz", "i", "j", "k", "n", "m", "x", "y", "z", "a", "b", "c", "p", "q",
];

const VALID_ACRONYMS: &[&str] = &[
    "AI", "ML", "DL", "NLP", "LLM", "CNN", "RNN", "GAN", "GPU", "CPU", "TPU", "RAM", "ROM", "SSD",
    "HDD", "OS", "API", "REST", "RPC", "GRPC", "HTTP", "HTTPS", "TCP", "UDP", "IP", "DNS", "TLS",
    "SSL", "SSH", "SQL", "NOSQL", "ACID", "CRUD", "DOM", "HTML", "CSS", "JSON", "XML", "YAML",
    "BFS", "DFS", "BST", "AVL", "DAG", "DP", "OOP", "FP", "MVC", "MVVM", "CI", "CD", "JWT",
    "OAUTH", "DNA", "RNA", "ATP", "ADP", "NADPH", "CO2", "H2O", "O2", "MRI", "ECG", "GDP", "CPI",
    "ROI", "KPI", "SLA", "UX", "UI", "OCR", "IPC", "PDF", "SVG", "PNG", "SIMD", "HBM", "LSTM",
    "VAE", "RLHF", "LORA", "RAG", "HNSW", "CAP", "TLB", "JIT", "BPE",
];

const GENERIC_META_HEADERS: &[&str] = &[
    "overview",
    "introduction",
    "intro",
    "conclusion",
    "summary",
    "references",
    "bibliography",
    "table of contents",
    "contents",
    "agenda",
    "outline",
    "objectives",
    "goals",
    "key takeaways",
    "takeaways",
    "recap",
    "review",
    "appendix",
    "acknowledgments",
    "acknowledgements",
    "abstract",
    "background",
    "homework",
    "exercise",
    "exercises",
    "quiz",
    "practice",
    "practice problem",
    "questions",
    "any questions",
    "thank you",
    "thanks",
    "next slide",
    "welcome",
    "welcome back",
    "getting started",
    "let's get started",
    "lets get started",
    "prerequisites",
    "further reading",
    "resources",
    "links",
    "notes",
    "misc",
    "other",
    "details",
    "more info",
    "faq",
    "q&a",
    "related work",
    "future work",
    "experimental setup",
    "limitations",
    "broader impact",
    "ethics statement",
    "reproducibility statement",
    "supplementary material",
    "proof",
    "q.e.d",
    "corresponding author",
    "equal contribution",
    "other information",
    "general concepts",
    "important points",
    "additional notes",
    "key concepts",
    "basic principles",
    "main ideas",
    "final thoughts",
    "discussion",
    "motivation",
    "results summary",
    "pros and cons",
    "advantages",
    "disadvantages",
];

const VAGUE_FILLER_PHRASES: &[&str] = &[
    "good idea",
    "better way",
    "best way",
    "many people",
    "some people",
    "some cases",
    "most cases",
    "different types",
    "many types",
    "other hand",
    "on the other hand",
    "real world",
    "first step",
    "next step",
    "last step",
    "final step",
    "last time",
    "next time",
    "new version",
    "main reason",
    "big problem",
    "simple method",
    "basic concept",
    "important point",
    "various factors",
    "certain conditions",
    "high level",
    "low level",
    "best practice",
    "best practices",
    "common mistake",
    "common mistakes",
    "in this video",
    "in this lecture",
    "in this article",
    "as shown above",
    "as shown below",
    "as we saw",
    "as mentioned",
    "let us see",
    "let's see",
    "for more details",
    "here is how",
    "something like this",
    "very important thing",
    "the beginning",
    "the end",
    "the start",
    "the top",
    "the bottom",
    "the rest",
    "the first",
    "the second",
    "the third",
    "the last",
    "a way",
    "this part",
    "that part",
    "this section",
    "in daily life",
    "for better performance",
    "to save memory",
    "which is faster",
    "in most scenarios",
    "at the same time",
    "for this reason",
    "on average",
    "easy to implement",
    "widely used today",
    "a common approach",
    "several key benefits",
    "many real applications",
    "this helps users",
    "it reduces errors",
    "makes it simpler",
    "allows faster access",
    "improves overall speed",
    "requires more space",
    "works in practice",
    "handles edge cases",
    "scales well",
    "runs in parallel",
    "very small overhead",
];

const UI_WEB_CHROME: &[&str] = &[
    "click here",
    "read more",
    "learn more",
    "see more",
    "show more",
    "show less",
    "sign in",
    "log in",
    "sign up",
    "subscribe",
    "unsubscribe",
    "share",
    "save",
    "report",
    "search",
    "cookie settings",
    "accept all",
    "reject all",
    "privacy policy",
    "terms of service",
    "terms of use",
    "autoplay",
    "1080p",
    "1080p hd",
    "720p",
    "4k",
    "cc",
    "captions",
    "skip ad",
    "loading",
    "menu",
    "home",
    "back",
    "next",
    "previous",
    "edit",
    "delete",
    "cancel",
    "submit",
    "close",
    "done",
    "ok",
    "download",
    "upload",
    "copy link",
    "bookmark",
    "like",
    "comment",
    "follow",
    "mute",
    "unmute",
    "fullscreen",
    "settings",
    "help",
    "support",
    "contact us",
];

const DANGLING_STARTS: &[&str] = &[
    "used to",
    "works by",
    "allows us",
    "is called",
    "are called",
    "can be",
    "will be",
    "must be",
    "depends on",
    "leads to",
    "based on",
    "compared to",
    "in order to",
    "such as",
    "according to",
    "due to",
    "because of",
    "as well as",
    "instead of",
    "rather than",
    "in addition",
    "for example",
    "for instance",
    "note that",
    "remember that",
    "means that",
    "shows that",
    "refers to",
];

const DANGLING_ENDS: &[&str] = &[
    "of", "to", "in", "on", "at", "by", "for", "with", "from", "into", "about", "that", "which",
    "who", "where", "when", "and", "or", "but", "as", "is", "are", "was", "were", "be", "being",
];

const CONCEPT_SUFFIXES: &[&str] = &[
    "tion", "sion", "ment", "ity", "ism", "ology", "graphy", "ics", "ing", "izer", "iser", "ator",
    "itor", "er", "or", "ance", "ence", "ware", "base", "graph", "tree", "list", "sort", "search",
    "cache", "lock", "index", "model", "layer", "space", "flow", "rate", "cost", "law", "rule",
    "cycle", "chain", "policy", "theory", "effect", "load", "memory",
];

const SHELL_SQL_PREFIXES: &[&str] = &[
    "pip install",
    "pip3 install",
    "npm ",
    "pnpm ",
    "yarn ",
    "cargo ",
    "brew ",
    "apt ",
    "sudo ",
    "git ",
    "curl ",
    "wget ",
    "docker ",
    "kubectl ",
    "cd ",
    "ls ",
    "mkdir ",
    "rm ",
    "chmod ",
    "select ",
    "insert into",
    "update ",
    "delete from",
    "create table",
    "alter table",
    "drop table",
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
            rake_norm: 0.40,
            tfidf_norm: 0.40,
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

/// Extract the exact 32-feature vector matching `scripts/train_local_concept_model.py`.
pub fn extract_features(text: &str, ctx: CandidateContext) -> [f64; 32] {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    let lower_clean = lower.trim_matches(|c: char| {
        matches!(c, ' ' | '.' | ',' | ':' | ';' | '!' | '?' | '-' | '–' | '—')
    });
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
        .filter(|c| c.is_alphabetic() || c.is_whitespace() || matches!(*c, '-' | '/' | '\''))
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
        "printf(", "__",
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
        .collect::<String>()
        .to_ascii_uppercase();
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
    let numeric_chrome = if ((digits as f64 / clen.max(1) as f64) >= 0.38 && clen <= 18)
        || lower.ends_with(" am")
        || lower.ends_with(" pm")
        || lower.ends_with('%')
        || lower.ends_with("°c")
        || lower.ends_with("°f")
        || lower.ends_with(" ms")
        || lower.ends_with(" gb")
        || lower.ends_with(" mb")
        || lower.ends_with(" kb")
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.")
        || lower.starts_with("page ")
        || lower.starts_with("slide ")
        || lower.starts_with("0x")
        || lower.starts_with('$')
    {
        1.0
    } else {
        0.0
    };

    let is_meta_header = if GENERIC_META_HEADERS.contains(&lower_clean)
        || (wc <= 3
            && [
                "step ",
                "part ",
                "chapter ",
                "section ",
                "lecture ",
                "unit ",
                "module ",
                "week ",
                "lesson ",
                "slide ",
                "appendix ",
            ]
            .iter()
            .any(|p| lower_clean.starts_with(p))
            && t.chars().any(|c| c.is_ascii_digit()))
    {
        1.0
    } else {
        0.0
    };

    let is_vague_filler = if VAGUE_FILLER_PHRASES.contains(&lower_clean)
        || [
            "in this video",
            "in this lecture",
            "as we saw",
            "let's ",
            "lets ",
            "here is ",
            "we can ",
        ]
        .iter()
        .any(|p| lower_clean.starts_with(p))
    {
        1.0
    } else {
        0.0
    };

    let is_citation = if lower.contains("et al")
        || t.contains('@')
        || [
            "fig.",
            "fig ",
            "figure ",
            "table ",
            "eq.",
            "eq ",
            "equation ",
            "doi:",
            "arxiv:",
            "isbn",
            "issn",
            "vol.",
            "pp.",
            "algorithm ",
            "theorem ",
            "lemma ",
            "published as ",
            "preprint",
            "proceedings of ",
            "copyright",
            "nsf grant",
            "journal of ",
            "ieee transactions",
            "mit press",
            "springer",
        ]
        .iter()
        .any(|p| lower_clean.starts_with(p))
        || (wc <= 5 && (lower.contains("university of ") || lower.contains("department of ")))
    {
        1.0
    } else {
        0.0
    };

    let is_ui_chrome = if UI_WEB_CHROME.contains(&lower_clean)
        || (t.contains(':')
            && t.contains('/')
            && t.chars().any(|c| c.is_ascii_digit())
            && clen <= 18)
    {
        1.0
    } else {
        0.0
    };

    let is_dangling = if DANGLING_STARTS.iter().any(|p| lower_clean.starts_with(p))
        || (wc >= 2
            && raw_tokens
                .last()
                .is_some_and(|last| DANGLING_ENDS.contains(&last.as_str())))
    {
        1.0
    } else {
        0.0
    };

    let math_ops = t
        .chars()
        .filter(|c| matches!(*c, '+' | '=' | '*' | '/' | '^' | '<' | '>'))
        .count();
    let is_math_eq = if math_ops >= 2
        || (t.contains(" = ") && clen <= 28)
        || (lower.starts_with("f(") && t.contains('='))
    {
        1.0
    } else {
        0.0
    };

    let has_concept_suffix = if is_ui_chrome == 0.0
        && is_citation == 0.0
        && is_meta_header == 0.0
        && raw_tokens.iter().any(|tok| {
            tok.len() >= 5
                && CONCEPT_SUFFIXES.iter().any(|suf| tok.ends_with(suf))
                && !CODE_KEYWORDS.contains(&tok.as_str())
                && !is_stopword(tok)
        }) {
        1.0
    } else {
        0.0
    };

    let is_shell_sql = if SHELL_SQL_PREFIXES
        .iter()
        .any(|p| lower_clean.starts_with(p))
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
        is_meta_header,
        is_vague_filler,
        is_citation,
        is_ui_chrome,
        is_dangling,
        is_math_eq,
        has_concept_suffix,
        is_shell_sql,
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

/// Fast detector for programming code, shell, and SQL lines so code blocks are summarized
/// semantically instead of turned line-by-line into graph nodes.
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
    if SHELL_SQL_PREFIXES.iter().any(|p| lower.starts_with(p)) {
        return true;
    }
    if t.starts_with("//")
        || t.starts_with("/*")
        || t.starts_with("import ")
        || (t.starts_with("from ") && lower.contains(" import "))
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
/// (e.g., `Node Structure`, `Dynamic Memory Allocation`, `List Traversal`, `Head Pointer Update`)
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

    if lower.contains("head") && (lower.contains("newnode") || lower.contains("newno")) {
        push_unique(
            "Head Pointer Update".to_string(),
            "Updates the `head` pointer to link a newly allocated node into the front of the list."
                .to_string(),
            "concept",
        );
    }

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
    fn trained_ml_model_separates_real_concepts_from_code_citations_headers_and_filler() {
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
                    rake_norm: 0.65,
                    ..Default::default()
                },
            ),
            (
                "Node Structure",
                CandidateContext {
                    has_definition: true,
                    rake_norm: 0.75,
                    ..Default::default()
                },
            ),
            (
                "Dynamic Memory Allocation",
                CandidateContext {
                    has_definition: true,
                    rake_norm: 0.85,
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
            (
                "CAP Theorem",
                CandidateContext {
                    is_heading: true,
                    rake_norm: 0.8,
                    ..Default::default()
                },
            ),
            (
                "Cognitive Load",
                CandidateContext {
                    has_definition: true,
                    in_relation: true,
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
            (
                "int main() {",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
            ("while (ptr != NULL) {", CandidateContext::default()),
            ("= NULL) {", CandidateContext::default()),
            ("head = newNo de", CandidateContext::default()),
            (
                "ptr",
                CandidateContext {
                    mention_spread: 0.8,
                    ..Default::default()
                },
            ),
            ("the beginning", CandidateContext::default()),
            ("the End", CandidateContext::default()),
            (
                "Overview",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
            (
                "Introduction",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
            (
                "Conclusion",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
            (
                "References",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
            (
                "Key Takeaways",
                CandidateContext {
                    is_heading: true,
                    ..Default::default()
                },
            ),
            ("Vaswani et al. 2017", CandidateContext::default()),
            ("Fig. 3.2", CandidateContext::default()),
            ("arXiv:2305.10403", CandidateContext::default()),
            ("Privacy Policy", CandidateContext::default()),
            ("Click Here", CandidateContext::default()),
            ("Subscribe", CandidateContext::default()),
            ("0:45 / 12:30", CandidateContext::default()),
            ("good idea", CandidateContext::default()),
            ("many people", CandidateContext::default()),
            ("in order to", CandidateContext::default()),
            ("pip install torch", CandidateContext::default()),
            ("SELECT * FROM users", CandidateContext::default()),
            ("f(x) = ax + b", CandidateContext::default()),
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
