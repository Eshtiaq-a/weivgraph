//! Pure-Rust offline NLP toolkit powering `weivgraph-local-v2`.
//!
//! Provides:
//! - Document cleaning (PDF running headers/footers, boilerplate, page markers)
//! - Light deterministic English stemming & comprehensive stopword filtering
//! - Abbreviation-aware sentence splitting
//! - Hybrid Concept / Keyphrase extraction (RAKE + Definition Mining + Acronym/Proper-Noun boost)
//! - Semantic Relation Triple extraction across 30+ English relation patterns
//! - TF-IDF cosine similarity & automatic hierarchical topic clustering

use std::collections::{HashMap, HashSet};

use crate::limits;

use super::local_model::{score_concept_salience, CandidateContext, KEEP_THRESHOLD};

/// Comprehensive English stopwords (function words + generic prose filler).
const STOPWORDS: &[&str] = &[
    "a",
    "about",
    "above",
    "across",
    "actually",
    "after",
    "again",
    "against",
    "all",
    "almost",
    "alone",
    "along",
    "already",
    "also",
    "although",
    "always",
    "am",
    "among",
    "an",
    "and",
    "another",
    "any",
    "anyone",
    "anything",
    "are",
    "around",
    "as",
    "at",
    "back",
    "basically",
    "be",
    "became",
    "because",
    "become",
    "becomes",
    "been",
    "before",
    "being",
    "below",
    "beside",
    "between",
    "both",
    "but",
    "by",
    "call",
    "called",
    "can",
    "cannot",
    "chapter",
    "come",
    "could",
    "did",
    "do",
    "does",
    "doing",
    "done",
    "down",
    "during",
    "each",
    "either",
    "else",
    "enough",
    "etc",
    "even",
    "ever",
    "every",
    "everyone",
    "everything",
    "example",
    "far",
    "few",
    "figure",
    "first",
    "for",
    "found",
    "from",
    "further",
    "generally",
    "get",
    "gets",
    "getting",
    "give",
    "given",
    "gives",
    "go",
    "goes",
    "going",
    "good",
    "got",
    "great",
    "had",
    "has",
    "have",
    "having",
    "he",
    "her",
    "here",
    "hers",
    "herself",
    "him",
    "himself",
    "his",
    "how",
    "however",
    "i",
    "if",
    "important",
    "in",
    "indeed",
    "instead",
    "into",
    "is",
    "it",
    "its",
    "itself",
    "just",
    "keep",
    "kind",
    "know",
    "known",
    "large",
    "last",
    "later",
    "least",
    "less",
    "let",
    "like",
    "likely",
    "little",
    "long",
    "look",
    "made",
    "main",
    "mainly",
    "make",
    "makes",
    "making",
    "many",
    "may",
    "maybe",
    "me",
    "mean",
    "means",
    "might",
    "more",
    "moreover",
    "most",
    "mostly",
    "much",
    "must",
    "my",
    "myself",
    "need",
    "needs",
    "neither",
    "never",
    "new",
    "next",
    "no",
    "none",
    "nor",
    "not",
    "note",
    "nothing",
    "now",
    "of",
    "off",
    "often",
    "oh",
    "ok",
    "on",
    "once",
    "one",
    "only",
    "onto",
    "or",
    "order",
    "other",
    "others",
    "our",
    "ours",
    "out",
    "over",
    "own",
    "page",
    "part",
    "particular",
    "people",
    "per",
    "perhaps",
    "point",
    "possible",
    "put",
    "quite",
    "rather",
    "really",
    "regarding",
    "right",
    "said",
    "same",
    "say",
    "says",
    "second",
    "section",
    "see",
    "seem",
    "seems",
    "seen",
    "several",
    "shall",
    "she",
    "should",
    "show",
    "shown",
    "shows",
    "simply",
    "since",
    "small",
    "so",
    "some",
    "someone",
    "something",
    "sometimes",
    "soon",
    "still",
    "stuff",
    "such",
    "sure",
    "table",
    "take",
    "taken",
    "takes",
    "talk",
    "tell",
    "than",
    "that",
    "the",
    "their",
    "theirs",
    "them",
    "themselves",
    "then",
    "there",
    "therefore",
    "these",
    "they",
    "thing",
    "things",
    "think",
    "third",
    "this",
    "those",
    "though",
    "three",
    "through",
    "thus",
    "time",
    "to",
    "today",
    "together",
    "too",
    "toward",
    "towards",
    "try",
    "two",
    "under",
    "until",
    "up",
    "upon",
    "us",
    "use",
    "used",
    "useful",
    "uses",
    "using",
    "usually",
    "various",
    "very",
    "via",
    "video",
    "want",
    "was",
    "way",
    "ways",
    "we",
    "well",
    "were",
    "what",
    "whatever",
    "when",
    "where",
    "whereas",
    "whether",
    "which",
    "while",
    "who",
    "whom",
    "whose",
    "why",
    "will",
    "with",
    "within",
    "without",
    "work",
    "works",
    "would",
    "yet",
    "you",
    "your",
    "yours",
    "yourself",
];

/// Lead-in filler phrases stripped from the start of concept labels.
const LABEL_LEAD_INS: &[&str] = &[
    "for example, ",
    "for instance, ",
    "in summary, ",
    "in conclusion, ",
    "in addition, ",
    "in other words, ",
    "note that ",
    "remember that ",
    "keep in mind that ",
    "it is important to note that ",
    "this means that ",
    "this means ",
    "essentially, ",
    "basically, ",
    "specifically, ",
    "importantly, ",
    "notably, ",
    "finally, ",
    "firstly, ",
    "secondly, ",
    "thirdly, ",
    "however, ",
    "therefore, ",
    "moreover, ",
    "furthermore, ",
    "on the other hand, ",
    "as a result, ",
    "in contrast, ",
    "the concept of ",
    "the idea of ",
    "the process of ",
];

/// Extracted concept with salience score, canonical display label, and supporting sentences.
#[derive(Debug, Clone)]
pub struct ExtractedConcept {
    pub label: String,
    pub stem_key: String,
    pub summary: Option<String>,
    pub kind: &'static str,
    /// Indices of sentences where this concept appears (used for co-occurrence clustering).
    pub sentence_indices: HashSet<usize>,
}

/// Extracted semantic relation between two concepts (by their `stem_key`).
#[derive(Debug, Clone)]
pub struct ExtractedRelation {
    pub source_key: String,
    pub target_key: String,
    pub relation: &'static str,
    pub label: &'static str,
    pub weight: f64,
}

pub fn is_stopword(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    STOPWORDS.binary_search(&lower.as_str()).is_ok()
}

/// Fast, deterministic English light stemmer so singular/plural and common suffixes unify.
pub fn stem_token(raw: &str) -> String {
    let w = raw.to_ascii_lowercase();
    if w.len() <= 3 {
        return w;
    }
    if let Some(base) = w.strip_suffix("ies") {
        if base.len() >= 2 {
            return format!("{base}y");
        }
    }
    if let Some(base) = w.strip_suffix("ation") {
        if base.len() >= 3 {
            return format!("{base}at");
        }
    }
    if let Some(base) = w.strip_suffix("ment") {
        if base.len() >= 3 {
            return base.to_string();
        }
    }
    if let Some(base) = w.strip_suffix("ness") {
        if base.len() >= 3 {
            return base.to_string();
        }
    }
    if let Some(base) = w.strip_suffix("ing") {
        if base.len() >= 4 {
            return base.to_string();
        }
    }
    if let Some(base) = w.strip_suffix("ed") {
        if base.len() >= 4 {
            return base.to_string();
        }
    }
    if let Some(base) = w.strip_suffix("es") {
        if base.len() >= 3
            && (base.ends_with("sh")
                || base.ends_with('x')
                || base.ends_with("ss")
                || base.ends_with('z'))
        {
            return base.to_string();
        }
    }
    if let Some(base) = w.strip_suffix('s') {
        if base.len() >= 3 && !base.ends_with('s') && !base.ends_with('u') && !base.ends_with('i') {
            return base.to_string();
        }
    }
    w
}

/// Canonical stem-normalized key for matching near-identical concept phrases.
pub fn stem_phrase_key(phrase: &str) -> String {
    let mut parts: Vec<String> = phrase
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| !is_stopword(t) || t.len() <= 2)
        .map(|t| stem_token(&t))
        .collect();
    if parts.is_empty() {
        parts = phrase
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(stem_token)
            .collect();
    }
    parts.join(" ")
}

/// Stemmed significant tokens for TF-IDF and semantic overlap.
pub fn stemmed_tokens(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| (t.len() >= 3 || t.chars().all(|c| c.is_ascii_uppercase())) && !is_stopword(t))
        .map(|t| stem_token(&t))
        .collect()
}

pub fn stemmed_token_set(text: &str) -> HashSet<String> {
    stemmed_tokens(text).into_iter().collect()
}

/// Strip repeated PDF running headers/footers, page markers, and bare URLs.
pub fn clean_document_text(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut freq: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        let t = line.trim();
        if !t.is_empty() && t.len() <= 72 && !t.starts_with('#') && !t.starts_with('-') {
            *freq.entry(t.to_ascii_lowercase()).or_insert(0) += 1;
        }
    }

    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let t = line.trim();
        if t.starts_with("[Page ") && t.ends_with(']') {
            out.push("");
            continue;
        }
        // Drop lines repeated 3+ times (PDF running headers/footers/copyright notices).
        if !t.is_empty()
            && t.len() <= 72
            && freq.get(&t.to_ascii_lowercase()).copied().unwrap_or(0) >= 3
        {
            continue;
        }
        // Drop bare URL-only lines.
        if (t.starts_with("http://") || t.starts_with("https://"))
            && t.split_whitespace().count() == 1
        {
            continue;
        }
        out.push(line);
    }
    out.join("\n")
}

/// Abbreviation-aware sentence splitter.
pub fn split_sentences_smart(text: &str) -> Vec<String> {
    const ABBREVS: &[&str] = &[
        "e.g.", "i.e.", "vs.", "dr.", "mr.", "mrs.", "ms.", "prof.", "fig.", "eq.", "no.", "st.",
        "etc.", "al.", "approx.", "inc.", "ltd.",
    ];
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        cur.push(ch);
        let is_term = matches!(ch, '.' | '!' | '?');
        if is_term {
            let next_is_space_or_end = i + 1 >= chars.len() || chars[i + 1].is_whitespace();
            let prev_is_digit = i > 0 && chars[i - 1].is_ascii_digit();
            let next_is_digit = i + 1 < chars.len() && chars[i + 1].is_ascii_digit();
            let lower_tail = cur
                .split_whitespace()
                .last()
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_abbrev = ABBREVS.contains(&lower_tail.as_str())
                || (ch == '.' && lower_tail.len() == 2 && lower_tail.ends_with('.'));
            let is_decimal = ch == '.' && prev_is_digit && next_is_digit;
            if next_is_space_or_end && !is_abbrev && !is_decimal && cur.trim().len() >= 12 {
                out.push(cur.trim().to_string());
                cur.clear();
            }
        }
        i += 1;
    }
    let rem = cur.trim();
    if !rem.is_empty() {
        out.push(rem.to_string());
    }
    out
}

/// Strip leading prose filler ("For example,", "Note that", etc.) from a candidate label.
pub fn strip_label_lead_ins(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    loop {
        let lower = s.to_ascii_lowercase();
        let mut matched = false;
        for lead in LABEL_LEAD_INS {
            if lower.starts_with(lead) && s.len() > lead.len() + 3 {
                s = s[lead.len()..].trim().to_string();
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }
    // Capitalize first letter if lowercased after stripping filler.
    let mut chars = s.chars();
    if let Some(first) = chars.next() {
        if first.is_ascii_lowercase() {
            return format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
        }
    }
    s
}

/// Clean a candidate concept phrase into a crisp title (preserving acronyms & technical casing).
pub fn format_concept_label(raw: &str) -> String {
    let stripped = strip_label_lead_ins(
        &raw.replace("**", "")
            .replace("__", "")
            .replace('`', "")
            .replace("[[", "")
            .replace("]]", ""),
    );
    let trimmed = stripped
        .trim()
        .trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';' | ':' | '.'))
        .trim();
    // Only strip outer wrapping parens/brackets if they wrap the entire label.
    let trimmed = if (trimmed.starts_with('(') && trimmed.ends_with(')'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        trimmed[1..trimmed.len() - 1].trim()
    } else {
        trimmed
    };
    if trimmed.is_empty() {
        return String::new();
    }
    // If all-lowercase, title-case significant words so nodes look polished.
    let has_upper = trimmed.chars().any(|c| c.is_ascii_uppercase());
    let formatted = if !has_upper {
        trimmed
            .split_whitespace()
            .enumerate()
            .map(|(idx, word)| {
                if idx > 0 && is_stopword(word) && word.len() <= 3 {
                    word.to_string()
                } else {
                    let mut c = word.chars();
                    match c.next() {
                        Some(first) => format!("{}{}", first.to_ascii_uppercase(), c.as_str()),
                        None => String::new(),
                    }
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        trimmed.to_string()
    };
    formatted.chars().take(limits::NODE_LABEL_MAX).collect()
}

/// Extract explicit `(subject, definition)` pairs from a prose sentence.
pub fn mine_sentence_definition(sentence: &str) -> Option<(String, String)> {
    // Pattern 1: "Term: definition" or "Term — definition"
    for sep in [": ", " — ", " – "] {
        if let Some((left, right)) = sentence.split_once(sep) {
            let lhs = clean_subject_phrase(left);
            let rhs = right.trim();
            if is_valid_concept_phrase(&lhs) && rhs.len() >= 10 {
                return Some((lhs, rhs.to_string()));
            }
        }
    }

    // Pattern 2: "X is a/an/the ...", "X refers to ...", "X means ...", "X represents ..."
    let lower = sentence.to_ascii_lowercase();
    for cue in [
        " is a ",
        " is an ",
        " is the ",
        " are the ",
        " refers to ",
        " is defined as ",
        " means ",
        " represents ",
        " stands for ",
    ] {
        if let Some(pos) = lower.find(cue) {
            let left = &sentence[..pos];
            let lhs = clean_subject_phrase(left);
            if is_valid_concept_phrase(&lhs) {
                return Some((lhs, sentence.trim().to_string()));
            }
        }
    }

    // Pattern 3: "Full Name (ACRONYM) ..."
    if let (Some(open), Some(close)) = (sentence.find(" ("), sentence.find(')')) {
        if close > open + 3 && close - open <= 12 {
            let acro = sentence[open + 2..close].trim();
            if acro.len() >= 2
                && acro.len() <= 8
                && acro
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                let before = clean_subject_phrase(&sentence[..open]);
                if is_valid_concept_phrase(&before) {
                    return Some((format!("{before} ({acro})"), sentence.trim().to_string()));
                }
            }
        }
    }

    None
}

fn clean_subject_phrase(raw: &str) -> String {
    let stripped = strip_label_lead_ins(raw);
    let mut words: Vec<&str> = stripped.split_whitespace().collect();
    // Strip leading articles ("The", "A", "An", "In")
    while let Some(&first) = words.first() {
        let fl = first.to_ascii_lowercase();
        if matches!(
            fl.as_str(),
            "the" | "a" | "an" | "in" | "on" | "at" | "by" | "with" | "this" | "these" | "that"
        ) {
            words.remove(0);
        } else {
            break;
        }
    }
    format_concept_label(&words.join(" "))
}

pub fn is_valid_concept_phrase(phrase: &str) -> bool {
    let trimmed = phrase.trim();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.is_empty() || words.len() > 5 || trimmed.len() < 2 || trimmed.len() > 56 {
        return false;
    }
    // Must contain at least one non-stopword alphanumeric token of len >= 2
    let meaningful = words.iter().filter(|w| {
        let clean: String = w.chars().filter(|c| c.is_alphanumeric()).collect();
        clean.len() >= 2 && !is_stopword(&clean)
    });
    if meaningful.count() == 0 {
        return false;
    }
    // Reject pure numbers or URLs
    if trimmed.contains("http")
        || trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || c == '.')
    {
        return false;
    }
    true
}

/// Extract high-signal concepts from prose using hybrid RAKE + Definition Mining +
/// Capitalized/Acronym detection + Focus boosting.
pub fn extract_prose_concepts(
    sentences: &[String],
    title_hint: Option<&str>,
    focus_terms: &HashSet<String>,
    max_concepts: usize,
) -> Vec<ExtractedConcept> {
    if sentences.is_empty() {
        return Vec::new();
    }

    struct SentCandidate {
        label: String,
        bonus: f64,
        is_def: bool,
        def_text: Option<String>,
    }

    // 1. Collect candidate phrases per sentence (RAKE chunks + capitalized sequences + definitions).
    let mut word_freq: HashMap<String, f64> = HashMap::new();
    let mut word_deg: HashMap<String, f64> = HashMap::new();
    let mut candidates_per_sent: Vec<Vec<SentCandidate>> = Vec::new();

    let title_stems: HashSet<String> = title_hint.map(stemmed_token_set).unwrap_or_default();

    for (s_idx, sent) in sentences.iter().enumerate() {
        let mut sent_cands: Vec<SentCandidate> = Vec::new();

        // A. Explicit definition mining (highest precision!)
        if let Some((term, def)) = mine_sentence_definition(sent) {
            sent_cands.push(SentCandidate {
                label: term,
                bonus: 6.0,
                is_def: true,
                def_text: Some(def),
            });
        }

        // B. RAKE phrase splitting (contiguous non-stopword sequences of 1..=4 words)
        let rake_phrases = extract_rake_candidates(sent);
        for phrase in rake_phrases {
            let stems: Vec<String> = stemmed_tokens(&phrase);
            let deg = stems.len().saturating_sub(1) as f64;
            for st in &stems {
                *word_freq.entry(st.clone()).or_insert(0.0) += 1.0;
                *word_deg.entry(st.clone()).or_insert(0.0) += deg + 1.0;
            }
            if is_valid_concept_phrase(&phrase) {
                let mut bonus = 0.0;
                // Acronym or multi-word capitalized technical term boost
                let is_acronym = phrase.len() >= 2
                    && phrase.len() <= 7
                    && phrase
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
                let cap_words = phrase
                    .split_whitespace()
                    .filter(|w| w.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
                    .count();
                if is_acronym {
                    bonus += 2.2;
                } else if cap_words >= 2 {
                    bonus += 2.5;
                } else if s_idx == 0 {
                    bonus += 1.2;
                }
                sent_cands.push(SentCandidate {
                    label: format_concept_label(&phrase),
                    bonus,
                    is_def: false,
                    def_text: None,
                });
            }
        }
        candidates_per_sent.push(sent_cands);
    }

    // 2. Aggregate candidates by canonical stem key.
    struct Agg {
        best_label: String,
        best_label_priority: u8,
        score: f64,
        mentions: usize,
        sentence_indices: HashSet<usize>,
        explicit_def: Option<String>,
        is_defined: bool,
    }
    let mut agg: HashMap<String, Agg> = HashMap::new();

    for (s_idx, cands) in candidates_per_sent.iter().enumerate() {
        for cand in cands {
            let label = &cand.label;
            let bonus = &cand.bonus;
            let is_def = &cand.is_def;
            let def_text = &cand.def_text;
            let key = stem_phrase_key(label);
            if key.is_empty() {
                continue;
            }
            let stems = stemmed_tokens(label);
            if stems.is_empty() {
                continue;
            }
            // RAKE score = sum(deg(w) / freq(w))
            let rake: f64 = stems
                .iter()
                .map(|st| {
                    let f = word_freq.get(st).copied().unwrap_or(1.0).max(1.0);
                    let d = word_deg.get(st).copied().unwrap_or(1.0);
                    d / f
                })
                .sum();
            let focus_boost =
                if !focus_terms.is_empty() && stems.iter().any(|st| focus_terms.contains(st)) {
                    4.5
                } else {
                    0.0
                };
            let title_boost = if stems.iter().any(|st| title_stems.contains(st)) {
                1.2
            } else {
                0.0
            };
            let pos_boost = if s_idx == 0 { 1.0 } else { 0.0 };
            let delta = rake + bonus + focus_boost + title_boost + pos_boost;

            // Prefer labels with explicit definitions or cleaner capitalization.
            let priority = if *is_def {
                3
            } else if label.chars().any(|c| c.is_ascii_uppercase()) {
                2
            } else {
                1
            };

            let entry = agg.entry(key).or_insert_with(|| Agg {
                best_label: label.clone(),
                best_label_priority: priority,
                score: 0.0,
                mentions: 0,
                sentence_indices: HashSet::new(),
                explicit_def: None,
                is_defined: false,
            });
            entry.score += delta;
            entry.mentions += 1;
            entry.sentence_indices.insert(s_idx);
            if priority > entry.best_label_priority
                || (priority == entry.best_label_priority
                    && label.len() > entry.best_label.len()
                    && label.len() <= 38)
            {
                entry.best_label = label.clone();
                entry.best_label_priority = priority;
            }
            if *is_def {
                entry.is_defined = true;
                if entry.explicit_def.is_none() {
                    entry.explicit_def = def_text.clone();
                }
            }
        }
    }

    // 3. Score and filter concepts through the trained Logistic Regression salience classifier.
    let max_raw_score = agg.values().map(|a| a.score).fold(1.0f64, f64::max);
    let mut ranked: Vec<(String, Agg)> = agg
        .into_iter()
        .filter_map(|(key, mut a)| {
            let spread = (a.sentence_indices.len() as f64).ln_1p();
            let rake_norm = (a.score / max_raw_score).clamp(0.0, 1.0);
            let stems = stemmed_tokens(&a.best_label);
            let focus_match =
                !focus_terms.is_empty() && stems.iter().any(|st| focus_terms.contains(st));
            let in_relation = a.sentence_indices.iter().any(|&idx| {
                sentences
                    .get(idx)
                    .and_then(|s| detect_relation_cue(s))
                    .is_some()
            });
            let ctx = CandidateContext {
                has_definition: a.is_defined,
                is_heading: false,
                rake_norm,
                tfidf_norm: (0.3 + 0.7 * rake_norm).min(1.0),
                mention_spread: spread,
                in_relation,
                focus_match,
            };
            let prob = score_concept_salience(&a.best_label, ctx);
            if prob < KEEP_THRESHOLD {
                return None;
            }
            a.score *= (1.0 + 0.65 * spread) * (0.4 + prob);
            Some((key, a))
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.1.score
            .partial_cmp(&a.1.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // 4. Filter out redundant sub-phrases when a stronger super-phrase covers the exact same sentences.
    let mut selected: Vec<ExtractedConcept> = Vec::new();
    for (key, a) in ranked {
        if selected.len() >= max_concepts {
            break;
        }
        let redundant = selected.iter().any(|prev| {
            let prev_words: HashSet<&str> = prev.stem_key.split_whitespace().collect();
            let cur_words: HashSet<&str> = key.split_whitespace().collect();
            let is_subset = cur_words.is_subset(&prev_words) || prev_words.is_subset(&cur_words);
            if !is_subset {
                return false;
            }
            let same_sents = a.sentence_indices.is_subset(&prev.sentence_indices);
            same_sents && !a.is_defined
        });
        if redundant {
            continue;
        }

        // Synthesize a clean 1-2 sentence summary for this concept.
        let summary = if let Some(def) = a.explicit_def {
            Some(truncate_sentence(&def, limits::NODE_SUMMARY_MAX))
        } else {
            let mut sent_ids: Vec<usize> = a.sentence_indices.iter().copied().collect();
            sent_ids.sort_unstable();
            let combined: String = sent_ids
                .into_iter()
                .take(2)
                .filter_map(|idx| sentences.get(idx))
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            if combined.is_empty() {
                None
            } else {
                Some(truncate_sentence(&combined, limits::NODE_SUMMARY_MAX))
            }
        };

        let kind = classify_concept_kind(summary.as_deref().unwrap_or(&a.best_label));
        selected.push(ExtractedConcept {
            label: a.best_label,
            stem_key: key,
            summary,
            kind,
            sentence_indices: a.sentence_indices,
        });
    }

    selected
}

fn extract_rake_candidates(sentence: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Vec<String> = Vec::new();

    for raw_tok in sentence.split_whitespace() {
        let breaks_before = raw_tok.starts_with(['(', '[', '"']);
        let breaks_after =
            raw_tok.ends_with([',', ';', ':', '.', '!', '?', ')', ']', '"', '—', '–']);
        let cleaned = raw_tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '/');
        if breaks_before && !current.is_empty() {
            flush_rake_chunk(&mut current, &mut out);
        }
        let lower = cleaned.to_ascii_lowercase();
        let keep = !cleaned.is_empty()
            && !is_stopword(&lower)
            && (cleaned.len() >= 2)
            && !cleaned.chars().all(|c| c.is_ascii_digit());

        if keep {
            current.push(cleaned.to_string());
            if current.len() >= 4 {
                flush_rake_chunk(&mut current, &mut out);
            }
        } else if !current.is_empty() {
            flush_rake_chunk(&mut current, &mut out);
        }
        if breaks_after && !current.is_empty() {
            flush_rake_chunk(&mut current, &mut out);
        }
    }
    if !current.is_empty() {
        flush_rake_chunk(&mut current, &mut out);
    }
    out
}

fn flush_rake_chunk(current: &mut Vec<String>, out: &mut Vec<String>) {
    if !current.is_empty() {
        out.push(current.join(" "));
        current.clear();
    }
}

/// Ordered semantic cue patterns: `(cue_substring, graph_relation, human_edge_label, reverse_direction)`.
const RELATION_CUES: &[(&str, &str, &str, bool)] = &[
    // Contrast / comparison / opposition
    (" contrasts with ", "contradicts", "contrasts with", false),
    (" compared with ", "contradicts", "compared with", false),
    (" compared to ", "contradicts", "compared with", false),
    (" in contrast to ", "contradicts", "contrasts with", false),
    (" differs from ", "contradicts", "differs from", false),
    (" conflicts with ", "contradicts", "conflicts with", false),
    (" opposes ", "contradicts", "opposes", false),
    (" contradicts ", "contradicts", "contradicts", false),
    (" replaces ", "contradicts", "replaces", false),
    (" instead of ", "contradicts", "instead of", false),
    (" unlike ", "contradicts", "unlike", false),
    (" whereas ", "contradicts", "whereas", false),
    (" versus ", "contradicts", "compared with", false),
    (" vs. ", "contradicts", "compared with", false),
    (" vs ", "contradicts", "compared with", false),
    // Examples / taxonomy (IS_A, EXAMPLE_OF)
    (" is an example of ", "example_of", "example of", false),
    (" is a type of ", "example_of", "is a", false),
    (" is a kind of ", "example_of", "is a", false),
    (" is a form of ", "example_of", "is a", false),
    (" such as ", "example_of", "example of", true),
    (" for example ", "example_of", "example of", true),
    (" for instance ", "example_of", "example of", true),
    (" e.g. ", "example_of", "example of", true),
    // Explanation / support / enablement / usage
    (" explains ", "supports", "explains", false),
    (" explain ", "supports", "explains", false),
    (" accounts for ", "supports", "explains", false),
    // Composition / hierarchy (PART_OF)
    (" is part of ", "parent_of", "part of", true),
    (" part of ", "parent_of", "part of", true),
    (" component of ", "parent_of", "part of", true),
    // Causation / dependency / derivation
    (" causes ", "derived_from", "causes", false),
    (" cause ", "derived_from", "causes", false),
    (" leads to ", "derived_from", "leads to", false),
    (" lead to ", "derived_from", "leads to", false),
    (" results in ", "derived_from", "results in", false),
    (" produces ", "derived_from", "produces", false),
    (" produce ", "derived_from", "produces", false),
    (" triggers ", "derived_from", "triggers", false),
    (" generates ", "derived_from", "generates", false),
    (" derives from ", "derived_from", "derived from", false),
    (" derived from ", "derived_from", "derived from", false),
    (" depends on ", "derived_from", "depends on", false),
    (" depend on ", "derived_from", "depends on", false),
    (" relies on ", "derived_from", "relies on", false),
    (" rely on ", "derived_from", "relies on", false),
    (" requires ", "derived_from", "requires", false),
    (" require ", "derived_from", "requires", false),
    (" built on ", "derived_from", "built on", false),
    // Support / enablement / usage
    (" enables ", "supports", "enables", false),
    (" enable ", "supports", "enables", false),
    (" improves ", "supports", "improves", false),
    (" improve ", "supports", "improves", false),
    (" accelerates ", "supports", "accelerates", false),
    (" accelerate ", "supports", "accelerates", false),
    (" enhances ", "supports", "enhances", false),
    (" solves ", "supports", "solves", false),
    (" prevents ", "supports", "prevents", false),
    (" prevent ", "supports", "prevents", false),
    (" reduces ", "supports", "reduces", false),
    (" reduce ", "supports", "reduces", false),
    (" optimizes ", "supports", "optimizes", false),
    (" supports ", "supports", "supports", false),
    (" support ", "supports", "supports", false),
    (" confirms ", "supports", "confirms", false),
    (" proves ", "supports", "proves", false),
    (" uses ", "supports", "uses", false),
    (" use ", "supports", "uses", false),
    (" applies ", "supports", "applies", false),
    (" leverages ", "supports", "uses", false),
    // Composition / hierarchy
    (" consists of ", "parent_of", "consists of", false),
    (" consist of ", "parent_of", "consists of", false),
    (" comprises ", "parent_of", "comprises", false),
    (" includes ", "parent_of", "includes", false),
    (" include ", "parent_of", "includes", false),
    (" contains ", "parent_of", "contains", false),
    (" contain ", "parent_of", "contains", false),
    (" divided into ", "parent_of", "divided into", false),
];

/// Detect the strongest semantic relation cue inside a single text span.
pub fn detect_relation_cue(text: &str) -> Option<(&'static str, &'static str)> {
    let normalized = text.to_ascii_lowercase().replace([',', ';', '(', ')'], " ");
    let padded = format!(" {normalized} ");
    for &(cue, rel, label, _) in RELATION_CUES {
        if padded.contains(cue) {
            return Some((rel, label));
        }
    }
    None
}

/// Extract typed, labeled semantic triples `(A -> B)` from sentences where two
/// extracted concepts co-occur around an explicit English relation cue.
pub fn extract_semantic_relations(
    sentences: &[String],
    concepts: &[ExtractedConcept],
) -> Vec<ExtractedRelation> {
    if concepts.len() < 2 {
        return Vec::new();
    }
    let mut relations: Vec<ExtractedRelation> = Vec::new();
    let mut seen: HashSet<(String, String, &'static str)> = HashSet::new();

    for sent in sentences {
        let lower = format!(" {} ", sent.to_ascii_lowercase());
        // Locate all concepts mentioned in this sentence with their character offset.
        let mut hits: Vec<(usize, &ExtractedConcept)> = Vec::new();
        for c in concepts {
            let needle = c.label.to_ascii_lowercase();
            if let Some(pos) = lower.find(&needle) {
                hits.push((pos, c));
            } else if c.stem_key.len() >= 4 {
                if let Some(pos) = lower.find(&c.stem_key) {
                    hits.push((pos, c));
                }
            }
        }
        if hits.len() < 2 {
            continue;
        }
        hits.sort_by_key(|(pos, _)| *pos);

        // Check adjacent and near pairs for a relation cue sitting between them.
        for i in 0..hits.len() {
            for j in (i + 1)..hits.len().min(i + 3) {
                let (pos_a, ca) = hits[i];
                let (pos_b, cb) = hits[j];
                if ca.stem_key == cb.stem_key || pos_b <= pos_a {
                    continue;
                }
                let start = (pos_a + ca.label.len()).min(lower.len());
                let end = pos_b.min(lower.len());
                if start >= end {
                    continue;
                }
                let between = &lower[start..end];
                if let Some(&(_, rel, label, reverse)) = RELATION_CUES
                    .iter()
                    .find(|&&(cue, _, _, _)| between.contains(cue.trim()))
                {
                    let (src, dst) = if reverse {
                        (cb.stem_key.clone(), ca.stem_key.clone())
                    } else {
                        (ca.stem_key.clone(), cb.stem_key.clone())
                    };
                    if seen.insert((src.clone(), dst.clone(), rel)) {
                        relations.push(ExtractedRelation {
                            source_key: src,
                            target_key: dst,
                            relation: rel,
                            label,
                            weight: 0.85,
                        });
                    }
                }
            }
        }
    }

    relations
}

/// Compute TF-IDF cosine similarity between two documents given precomputed IDF map.
pub fn build_idf(docs: &[Vec<String>]) -> HashMap<String, f64> {
    let n = docs.len().max(1) as f64;
    let mut df: HashMap<String, usize> = HashMap::new();
    for doc in docs {
        let unique: HashSet<&String> = doc.iter().collect();
        for tok in unique {
            *df.entry(tok.clone()).or_insert(0) += 1;
        }
    }
    df.into_iter()
        .map(|(tok, count)| (tok, ((n + 1.0) / (count as f64 + 1.0)).ln() + 1.0))
        .collect()
}

pub fn tfidf_cosine(
    doc_a: &[String],
    doc_b: &[String],
    idf: &HashMap<String, f64>,
) -> (f64, Vec<String>) {
    if doc_a.is_empty() || doc_b.is_empty() {
        return (0.0, Vec::new());
    }
    let mut tf_a: HashMap<&str, f64> = HashMap::new();
    for t in doc_a {
        *tf_a.entry(t.as_str()).or_insert(0.0) += 1.0;
    }
    let mut tf_b: HashMap<&str, f64> = HashMap::new();
    for t in doc_b {
        *tf_b.entry(t.as_str()).or_insert(0.0) += 1.0;
    }

    let mut dot = 0.0;
    let mut shared: Vec<(f64, String)> = Vec::new();
    for (&tok, &ca) in &tf_a {
        if let Some(&cb) = tf_b.get(tok) {
            let w = idf.get(tok).copied().unwrap_or(1.0);
            let contrib = ca * cb * w * w;
            dot += contrib;
            shared.push((contrib, tok.to_string()));
        }
    }
    if dot <= 0.0 {
        return (0.0, Vec::new());
    }
    let norm_a: f64 = tf_a
        .iter()
        .map(|(&t, &c)| {
            let w = idf.get(t).copied().unwrap_or(1.0);
            (c * w).powi(2)
        })
        .sum::<f64>()
        .sqrt();
    let norm_b: f64 = tf_b
        .iter()
        .map(|(&t, &c)| {
            let w = idf.get(t).copied().unwrap_or(1.0);
            (c * w).powi(2)
        })
        .sum::<f64>()
        .sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        return (0.0, Vec::new());
    }
    shared.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let top_terms = shared.into_iter().take(2).map(|(_, t)| t).collect();
    (dot / (norm_a * norm_b), top_terms)
}

/// Automatically cluster extracted concepts into a clean 2- or 3-level hierarchy
/// (`Root -> Theme Hubs -> Child Concepts`) using sentence co-occurrence + TF-IDF affinity.
///
/// Returns `(hub_indices, parent_of_index)` where `parent_of_index[i] = Some(hub_idx)` for
/// child concepts assigned under a theme hub (or `None` if `i` is itself a hub).
pub fn cluster_concepts_into_themes(
    concepts: &[ExtractedConcept],
    root_stem_key: Option<&str>,
) -> (Vec<usize>, HashMap<usize, usize>) {
    if concepts.len() <= 5 {
        return ((0..concepts.len()).collect(), HashMap::new());
    }

    let docs: Vec<Vec<String>> = concepts
        .iter()
        .map(|c| {
            let mut s = c.label.clone();
            if let Some(ref sum) = c.summary {
                s.push(' ');
                s.push_str(sum);
            }
            stemmed_tokens(&s)
        })
        .collect();
    let idf = build_idf(&docs);

    // Choose 3..=5 primary theme hubs that are high-salience yet mutually distinct.
    let target_hubs = match concepts.len() {
        6..=9 => 3,
        10..=15 => 4,
        _ => 5,
    };

    let mut hubs: Vec<usize> = Vec::new();
    for (idx, c) in concepts.iter().enumerate() {
        if hubs.len() >= target_hubs {
            break;
        }
        if root_stem_key.is_some_and(|rk| rk == c.stem_key) {
            continue;
        }
        let too_close = hubs.iter().any(|&h| {
            let (sim, _) = tfidf_cosine(&docs[idx], &docs[h], &idf);
            sim >= 0.45
        });
        if !too_close {
            hubs.push(idx);
        }
    }
    if hubs.is_empty() {
        hubs.push(0);
    }

    let hub_set: HashSet<usize> = hubs.iter().copied().collect();
    let mut parent_map: HashMap<usize, usize> = HashMap::new();

    for (idx, c) in concepts.iter().enumerate() {
        if hub_set.contains(&idx) || root_stem_key.is_some_and(|rk| rk == c.stem_key) {
            continue;
        }
        let mut best_hub = hubs[0];
        let mut best_affinity = -1.0f64;
        for &h in &hubs {
            let co_occur = c
                .sentence_indices
                .intersection(&concepts[h].sentence_indices)
                .count() as f64;
            let (sim, _) = tfidf_cosine(&docs[idx], &docs[h], &idf);
            let affinity = sim * 2.0 + co_occur * 0.75;
            if affinity > best_affinity {
                best_affinity = affinity;
                best_hub = h;
            }
        }
        parent_map.insert(idx, best_hub);
    }

    (hubs, parent_map)
}

pub fn classify_concept_kind(text: &str) -> &'static str {
    let lower = text.to_ascii_lowercase();
    let has_year = text
        .split(|c: char| !c.is_ascii_digit())
        .any(|tok| tok.len() == 4 && tok.parse::<u32>().is_ok_and(|y| (1700..=2100).contains(&y)));
    if has_year
        || lower.contains("discovered in")
        || lower.contains("launched in")
        || lower.contains("founded in")
        || lower.contains("introduced in")
        || lower.contains("released in")
    {
        return "event";
    }
    let has_metric = text.contains('%')
        || lower.contains("million")
        || lower.contains("billion")
        || lower.contains("ms ")
        || lower.contains("seconds");
    if has_metric {
        return "fact";
    }
    "concept"
}

pub fn truncate_sentence(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    if let Some(last_space) = prefix.rfind(' ') {
        format!("{}…", prefix[..last_space].trim_end())
    } else {
        format!("{prefix}…")
    }
}

/// Extract explicit `Full Name (ACRONYM)` abbreviation mappings from document text.
/// Returns `lowercase_acronym -> canonical_stem_key_of_full_name`.
pub fn extract_abbreviation_map(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut rest = text;
    while let Some(open) = rest.find(" (") {
        let after = &rest[open + 2..];
        let Some(close) = after.find(')') else {
            break;
        };
        let acro = after[..close].trim();
        if (2..=8).contains(&acro.len())
            && acro
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && acro.chars().any(|c| c.is_ascii_uppercase())
        {
            // Look backwards up to `acro.len() + 2` words before ` (`
            let before = &rest[..open];
            let tail_words: Vec<&str> = before
                .split_whitespace()
                .rev()
                .take(acro.len() + 2)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let candidate = tail_words
                .join(" ")
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != ' ')
                .to_string();
            let full_key = stem_phrase_key(&candidate);
            if !full_key.is_empty() {
                map.insert(acro.to_ascii_lowercase(), full_key);
            }
        }
        rest = &after[close + 1..];
    }
    map
}

/// Compute an initialism from a multi-word concept label (e.g. "Natural Language Processing" -> "nlp").
fn label_initialism(label: &str) -> Option<String> {
    let words: Vec<&str> = label
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !is_stopword(w))
        .collect();
    if words.len() < 2 || words.len() > 6 {
        return None;
    }
    let init: String = words
        .iter()
        .filter_map(|w| w.chars().next())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    Some(init)
}

/// Returns true if two concept labels represent the same underlying concept
/// (identical stems, abbreviation ↔ full-form, or high stemmed-token Jaccard overlap >= 0.78).
pub fn are_equivalent_concepts(
    label_a: &str,
    label_b: &str,
    abbr_map: &HashMap<String, String>,
) -> bool {
    let key_a = stem_phrase_key(label_a);
    let key_b = stem_phrase_key(label_b);
    if key_a.is_empty() || key_b.is_empty() {
        return false;
    }
    if key_a == key_b {
        return true;
    }

    // Explicit `Full Name (ACRONYM)` mapping from the document or embedded in either label.
    let strip_paren_acro = |s: &str| -> (String, Option<String>) {
        if let (Some(open), Some(close)) = (s.find(" ("), s.rfind(')')) {
            if close > open + 2 {
                let base = s[..open].trim().to_string();
                let acro = s[open + 2..close].trim().to_ascii_lowercase();
                return (base, Some(acro));
            }
        }
        (s.trim().to_string(), None)
    };
    let (base_a, acro_a) = strip_paren_acro(label_a);
    let (base_b, acro_b) = strip_paren_acro(label_b);
    let low_a = base_a.to_ascii_lowercase();
    let low_b = base_b.to_ascii_lowercase();
    if acro_a.as_deref() == Some(low_b.as_str())
        || acro_b.as_deref() == Some(low_a.as_str())
        || stem_phrase_key(&base_a) == stem_phrase_key(&base_b)
    {
        return true;
    }
    if abbr_map
        .get(&low_a)
        .is_some_and(|full| full == &key_b || key_b.contains(full.as_str()))
        || abbr_map
            .get(&low_b)
            .is_some_and(|full| full == &key_a || key_a.contains(full.as_str()))
    {
        return true;
    }

    // Dynamic initialism check: e.g. "CNN" <-> "Convolutional Neural Network"
    let clean_a: String = low_a
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let clean_b: String = low_b
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let clean_a_singular = clean_a.strip_suffix('s').unwrap_or(&clean_a);
    let clean_b_singular = clean_b.strip_suffix('s').unwrap_or(&clean_b);
    if label_initialism(label_a).is_some_and(|init| init == clean_b || init == clean_b_singular)
        || label_initialism(label_b).is_some_and(|init| init == clean_a || init == clean_a_singular)
    {
        return true;
    }

    // High stemmed-token Jaccard similarity (e.g. "Scaled Dot-Product Attention" vs "Dot-Product Attention"?)
    // Require >= 0.78 so genuinely distinct concepts like "Light Reactions" vs "Dark Reactions" NEVER merge!
    let set_a: HashSet<&str> = key_a.split_whitespace().collect();
    let set_b: HashSet<&str> = key_b.split_whitespace().collect();
    if set_a.len() >= 2 && set_b.len() >= 2 {
        let inter = set_a.intersection(&set_b).count() as f64;
        let union = set_a.union(&set_b).count().max(1) as f64;
        if inter / union >= 0.78 {
            return true;
        }
    }

    false
}

/// Detect whether a bullet or line is a supporting explanation / minor detail / ordinary example
/// that belongs folded into its parent node's description rather than spawning an independent node.
pub fn is_supporting_detail_for_parent(raw: &str) -> bool {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let words = trimmed.split_whitespace().count();

    // Never fold explicit `Term: Definition` lines — those define distinct concepts.
    if let Some((left, right)) = trimmed.split_once(": ") {
        let lw = left.split_whitespace().count();
        if (1..=5).contains(&lw) && right.trim().len() >= 8 {
            return false;
        }
    }

    // Explanatory / supporting lead-ins belong inside the parent's description!
    const DETAIL_LEADS: &[&str] = &[
        "this means ",
        "this allows ",
        "this enables ",
        "this helps ",
        "this reduces ",
        "this improves ",
        "this makes ",
        "this ensures ",
        "it allows ",
        "it enables ",
        "it helps ",
        "it reduces ",
        "it improves ",
        "it uses ",
        "it works ",
        "it takes ",
        "it requires ",
        "it provides ",
        "they allow ",
        "they enable ",
        "they use ",
        "because ",
        "since ",
        "therefore ",
        "however,",
        "in particular,",
        "specifically,",
        "for example,",
        "for instance,",
        "note that ",
        "notice that ",
        "remember that ",
        "which ",
    ];
    if DETAIL_LEADS.iter().any(|lead| lower.starts_with(lead)) {
        return true;
    }

    // Long narrative bullet (>= 10 words) without a `Term: Def` separator is usually an explanation.
    words >= 10 && !trimmed.contains(" — ") && !trimmed.contains(" – ")
}

/// Clean redundant title repetition from the start of a node's description
/// (e.g. label="Backpropagation", summary="Backpropagation: adjusts weights" -> "Adjusts weights").
pub fn clean_description_prefix(label: &str, summary: &str) -> String {
    let trimmed = summary.trim();
    let low_sum = trimmed.to_ascii_lowercase();
    let low_lbl = label.trim().to_ascii_lowercase();
    for sep in [": ", " — ", " – ", " - "] {
        let prefix = format!("{low_lbl}{sep}");
        if low_sum.starts_with(&prefix) && trimmed.len() > prefix.len() + 3 {
            let rest = trimmed[prefix.len()..].trim();
            let mut chars = rest.chars();
            if let Some(first) = chars.next() {
                return format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
            }
        }
    }
    trimmed.to_string()
}

/// Synthesize a grounded, non-redundant 1–2 sentence description for a concept directly
/// from the source sentences (zero hallucination, skips sentences already in parent summary).
pub fn synthesize_grounded_description(
    label: &str,
    parent_summary: Option<&str>,
    sentences: &[String],
) -> Option<String> {
    let label_lower = label.trim().to_ascii_lowercase();
    let label_stems: HashSet<String> = stemmed_token_set(label);
    if label_stems.is_empty() {
        return None;
    }
    let parent_lower = parent_summary.unwrap_or("").to_ascii_lowercase();

    let mut scored: Vec<(f64, usize, &str)> = Vec::new();
    for (idx, sent) in sentences.iter().enumerate() {
        let st = sent.trim();
        if st.len() < 16 || st.split_whitespace().count() < 4 {
            continue;
        }
        let sl = st.to_ascii_lowercase();
        // Avoid repeating the parent node's description verbatim.
        if !parent_lower.is_empty() && parent_lower.contains(&sl) {
            continue;
        }
        let exact_hit = label_lower.len() >= 3 && sl.contains(&label_lower);
        let sent_stems = stemmed_token_set(st);
        let overlap = label_stems.intersection(&sent_stems).count();
        if !exact_hit && overlap < label_stems.len().min(2) {
            continue;
        }

        let mut score = if exact_hit { 4.0 } else { 1.5 };
        score += overlap as f64;
        // Prefer definitional / explanatory / factual sentences!
        if sl.contains(" is a ")
            || sl.contains(" is an ")
            || sl.contains(" is the ")
            || sl.contains(" refers to ")
            || sl.contains(" means ")
            || sl.contains(" defines ")
        {
            score += 3.0;
        }
        if detect_relation_cue(st).is_some() {
            score += 1.5;
        }
        if st.chars().any(|c| c.is_ascii_digit()) || st.contains('%') {
            score += 1.0;
        }
        scored.push((score, idx, st));
    }

    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });

    let picked: Vec<&str> = scored.into_iter().take(2).map(|(_, _, s)| s).collect();
    if picked.is_empty() {
        return None;
    }
    let joined = clean_description_prefix(label, &picked.join(" "));
    Some(truncate_sentence(&joined, limits::NODE_SUMMARY_MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_concepts_and_typed_relations_from_dense_prose() {
        let prose = "\
Transformers use self-attention to capture long-range dependencies across sequences. \
Unlike RNNs, Transformers process tokens in parallel, which accelerates training on GPUs. \
Self-attention computes query, key, and value vectors for every token. \
Vanishing gradients are a major limitation that causes slow convergence in RNNs. \
Positional encoding provides token order information and enables sequence awareness.";

        let sentences = split_sentences_smart(prose);
        assert_eq!(sentences.len(), 5);

        let concepts = extract_prose_concepts(
            &sentences,
            Some("Transformer Architecture"),
            &HashSet::new(),
            12,
        );
        let labels: Vec<&str> = concepts.iter().map(|c| c.label.as_str()).collect();
        assert!(
            labels
                .iter()
                .any(|l| l.to_ascii_lowercase().contains("transformer")),
            "expected Transformers in {labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|l| l.to_ascii_lowercase().contains("self-attention")),
            "expected Self-Attention in {labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|l| l.to_ascii_lowercase().contains("rnn")),
            "expected RNNs in {labels:?}"
        );

        let rels = extract_semantic_relations(&sentences, &concepts);
        assert!(
            !rels.is_empty(),
            "expected semantic relation triples to be extracted from prose"
        );
        assert!(
            rels.iter().any(|r| r.relation == "supports"
                || r.relation == "contradicts"
                || r.relation == "derived_from"),
            "expected typed semantic relations, got: {rels:?}"
        );
    }

    #[test]
    fn stemmer_unifies_plurals_and_suffixes() {
        assert_eq!(
            stem_phrase_key("Neural Networks"),
            stem_phrase_key("neural network")
        );
        assert_eq!(stem_phrase_key("Caches"), stem_phrase_key("cache"));
        assert_eq!(
            stem_phrase_key("Technologies"),
            stem_phrase_key("technology")
        );
    }

    #[test]
    fn resolves_abbreviations_and_detects_supporting_details() {
        let text = "Convolutional Neural Network (CNN) extracts spatial features from images.";
        let abbr = extract_abbreviation_map(text);
        assert!(are_equivalent_concepts(
            "Convolutional Neural Network",
            "CNN",
            &abbr
        ));
        assert!(are_equivalent_concepts(
            "Natural Language Processing",
            "NLP",
            &HashMap::new()
        ));
        assert!(!are_equivalent_concepts(
            "Light Reactions",
            "Dark Reactions",
            &HashMap::new()
        ));

        assert!(is_supporting_detail_for_parent(
            "This allows the model to process all tokens simultaneously without recurrence."
        ));
        assert!(is_supporting_detail_for_parent(
            "For example, a 3x3 filter slides across the input feature map."
        ));
        assert!(!is_supporting_detail_for_parent(
            "Backpropagation: Computes gradients via the chain rule."
        ));
    }
}
