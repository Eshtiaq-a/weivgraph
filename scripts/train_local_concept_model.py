#!/usr/bin/env python3
"""
Train WeivGraph's 32-feature offline Logistic Regression concept-salience classifier
(`weivgraph-local-ml-v4`) using 5-fold stratified cross-validation.

Predicts P(keep_as_graph_node | candidate_text, context_features) so Instant Local Mode
knows precisely what belongs on a Mind Map / Tree / Knowledge Graph / Concept Cards
and what should be dropped (code syntax, citations, generic headers, video/web chrome,
vague filler, dangling clauses, math fragments, OCR junk).

Feature extraction MUST stay 1:1 identical with `src-tauri/src/ai/local_model.rs`.
"""

import math
import random
import re
from typing import Dict, List, Tuple

STOPWORDS = {
    "a", "an", "the", "and", "or", "but", "if", "then", "else", "for", "of", "in", "on", "at",
    "to", "from", "by", "with", "about", "as", "into", "like", "through", "after", "over",
    "between", "out", "against", "during", "without", "before", "under", "around", "among",
    "is", "are", "was", "were", "be", "been", "being", "have", "has", "had", "do", "does", "did",
    "this", "that", "these", "those", "it", "its", "they", "them", "their", "we", "our", "you",
    "your", "he", "she", "his", "her", "i", "me", "my", "not", "no", "so", "very", "just",
    "also", "only", "more", "most", "some", "such", "all", "any", "each", "other", "than",
    "when", "where", "which", "who", "what", "how", "why", "will", "would", "could", "should",
    "can", "may", "might", "must", "there", "here", "now", "well", "way", "thing", "things",
    "example", "note", "page", "section", "figure", "table", "video", "slide", "chapter",
}

CODE_KEYWORDS = {
    "int", "void", "char", "float", "double", "long", "short", "unsigned", "signed", "bool",
    "struct", "typedef", "enum", "union", "sizeof", "malloc", "calloc", "realloc", "free",
    "printf", "scanf", "fprintf", "sprintf", "puts", "gets", "main", "return", "break",
    "continue", "switch", "case", "default", "while", "for", "do", "if", "else", "elif",
    "nullptr", "null", "none", "true", "false", "const", "let", "var", "function", "def",
    "class", "import", "from", "export", "public", "private", "protected", "static", "final",
    "async", "await", "console", "system", "cout", "cin", "endl", "std", "include", "define",
    "ifdef", "endif", "stdio", "stdlib", "string", "iostream", "vector", "println", "fn",
    "mut", "impl", "pub", "lambda", "self", "try", "catch", "except", "finally", "throw",
}

SHORT_VAR_NAMES = {
    "ptr", "tmp", "temp", "val", "var", "num", "str", "arr", "vec", "idx", "cnt", "len", "buf",
    "res", "ret", "cur", "curr", "prev", "nxt", "obj", "arg", "args", "err", "msg", "src", "dst",
    "foo", "bar", "baz", "i", "j", "k", "n", "m", "x", "y", "z", "a", "b", "c", "p", "q",
}

VALID_ACRONYMS = {
    "AI", "ML", "DL", "NLP", "LLM", "CNN", "RNN", "GAN", "GPU", "CPU", "TPU", "RAM", "ROM",
    "SSD", "HDD", "OS", "API", "REST", "RPC", "GRPC", "HTTP", "HTTPS", "TCP", "UDP", "IP",
    "DNS", "TLS", "SSL", "SSH", "SQL", "NOSQL", "ACID", "CRUD", "DOM", "HTML", "CSS", "JSON",
    "XML", "YAML", "BFS", "DFS", "BST", "AVL", "DAG", "DP", "OOP", "FP", "MVC", "MVVM", "CI",
    "CD", "JWT", "OAUTH", "DNA", "RNA", "ATP", "ADP", "NADPH", "CO2", "H2O", "O2", "MRI",
    "ECG", "GDP", "CPI", "ROI", "KPI", "SLA", "UX", "UI", "OCR", "IPC", "PDF", "SVG", "PNG",
    "SIMD", "HBM", "LSTM", "VAE", "RLHF", "LORA", "RAG", "HNSW", "CAP", "TLB", "JIT", "BPE",
}

GENERIC_META_HEADERS = {
    "overview", "introduction", "intro", "conclusion", "summary", "references", "bibliography",
    "table of contents", "contents", "agenda", "outline", "objectives", "goals", "key takeaways",
    "takeaways", "recap", "review", "appendix", "acknowledgments", "acknowledgements", "abstract",
    "background", "homework", "exercise", "exercises", "quiz", "practice", "practice problem",
    "questions", "any questions", "thank you", "thanks", "next slide", "welcome", "welcome back",
    "getting started", "let's get started", "lets get started", "prerequisites", "further reading",
    "resources", "links", "notes", "misc", "other", "details", "more info", "faq", "q&a",
    "related work", "future work", "experimental setup", "limitations", "broader impact",
    "ethics statement", "reproducibility statement", "supplementary material", "proof", "q.e.d",
    "corresponding author", "equal contribution",
    "other information", "general concepts", "important points", "additional notes",
    "key concepts", "basic principles", "main ideas", "final thoughts", "discussion",
    "motivation", "results summary", "pros and cons", "advantages", "disadvantages",
}

VAGUE_FILLER_PHRASES = {
    "good idea", "better way", "best way", "many people", "some people", "some cases", "most cases",
    "different types", "many types", "other hand", "on the other hand", "real world", "first step",
    "next step", "last step", "final step", "last time", "next time", "new version", "main reason",
    "big problem", "simple method", "basic concept", "important point", "various factors",
    "certain conditions", "high level", "low level", "best practice", "best practices",
    "common mistake", "common mistakes", "in this video", "in this lecture", "in this article",
    "as shown above", "as shown below", "as we saw", "as mentioned", "let us see", "let's see",
    "for more details", "here is how", "something like this", "very important thing",
    "the beginning", "the end", "the start", "the top", "the bottom", "the rest", "the first",
    "the second", "the third", "the last", "a way", "this part", "that part", "this section",
    "in daily life", "for better performance", "to save memory", "which is faster",
    "in most scenarios", "at the same time", "for this reason", "on average",
    "easy to implement", "widely used today", "a common approach", "several key benefits",
    "many real applications", "this helps users", "it reduces errors", "makes it simpler",
    "allows faster access", "improves overall speed", "requires more space", "works in practice",
    "handles edge cases", "scales well", "runs in parallel", "very small overhead",
}

UI_WEB_CHROME = {
    "click here", "read more", "learn more", "see more", "show more", "show less", "sign in",
    "log in", "sign up", "subscribe", "unsubscribe", "share", "save", "report", "search",
    "cookie settings", "accept all", "reject all", "privacy policy", "terms of service",
    "terms of use", "autoplay", "1080p", "1080p hd", "720p", "4k", "cc", "captions", "skip ad",
    "loading", "menu", "home", "back", "next", "previous", "edit", "delete", "cancel", "submit",
    "close", "done", "ok", "download", "upload", "copy link", "bookmark", "like", "comment",
    "follow", "mute", "unmute", "fullscreen", "settings", "help", "support", "contact us",
}

DANGLING_STARTS = {
    "used to", "works by", "allows us", "is called", "are called", "can be", "will be", "must be",
    "depends on", "leads to", "based on", "compared to", "in order to", "such as", "according to",
    "due to", "because of", "as well as", "instead of", "rather than", "in addition", "for example",
    "for instance", "note that", "remember that", "means that", "shows that", "refers to",
}

DANGLING_ENDS = {
    "of", "to", "in", "on", "at", "by", "for", "with", "from", "into", "about", "that", "which",
    "who", "where", "when", "and", "or", "but", "as", "is", "are", "was", "were", "be", "being",
}

CONCEPT_SUFFIXES = (
    "tion", "sion", "ment", "ity", "ism", "ology", "graphy", "ics", "ing", "izer", "iser",
    "ator", "itor", "er", "or", "ance", "ence", "ware", "base", "graph", "tree", "list",
    "sort", "search", "cache", "lock", "index", "model", "layer", "space", "flow", "rate",
    "cost", "law", "rule", "cycle", "chain", "policy", "theory", "effect", "load", "memory",
)

SHELL_SQL_PREFIXES = (
    "pip install", "pip3 install", "npm ", "pnpm ", "yarn ", "cargo ", "brew ", "apt ", "sudo ",
    "git ", "curl ", "wget ", "docker ", "kubectl ", "cd ", "ls ", "mkdir ", "rm ", "chmod ",
    "select ", "insert into", "update ", "delete from", "create table", "alter table", "drop table",
)

FEATURE_NAMES = [
    "bias",
    "word_count_ideal",
    "char_len_ideal",
    "alpha_ratio",
    "code_syntax_density",
    "unbalanced_brackets",
    "starts_with_syntax",
    "ends_with_open_syntax",
    "code_keyword_ratio",
    "stopword_ratio",
    "article_fragment",
    "proper_or_title_ratio",
    "is_valid_acronym",
    "raw_identifier_like",
    "short_var_name",
    "ocr_broken_token",
    "has_definition",
    "is_heading",
    "rake_norm",
    "tfidf_norm",
    "mention_spread",
    "in_relation",
    "focus_match",
    "numeric_chrome_noise",
    "is_generic_meta_header",
    "is_vague_filler_phrase",
    "is_citation_or_ref",
    "is_ui_or_web_chrome",
    "is_dangling_clause",
    "is_math_equation_frag",
    "has_domain_concept_suffix",
    "is_shell_or_sql_cmd",
]


def has_unbalanced_brackets(text: str) -> bool:
    pairs = {"(": ")", "{": "}", "[": "]", "<": ">"}
    closes = set(pairs.values())
    stack = []
    for ch in text:
        if ch in pairs:
            stack.append(pairs[ch])
        elif ch in closes:
            if not stack or stack[-1] != ch:
                return True
            stack.pop()
    return len(stack) > 0


def extract_features(
    text: str,
    has_definition: float = 0.0,
    is_heading: float = 0.0,
    rake_norm: float = 0.40,
    tfidf_norm: float = 0.40,
    mention_spread: float = 0.25,
    in_relation: float = 0.0,
    focus_match: float = 0.0,
) -> List[float]:
    t = text.strip()
    lower = t.lower()
    lower_clean = lower.strip(" .,:;!?-–—")
    words = t.split()
    wc = len(words)
    clen = len(t)

    # 1. word_count_ideal
    if 1 <= wc <= 4:
        word_count_ideal = 1.0
    elif wc == 5:
        word_count_ideal = 0.4
    elif wc == 6:
        word_count_ideal = -0.3
    else:
        word_count_ideal = -1.0

    # 2. char_len_ideal
    if 4 <= clen <= 36:
        char_len_ideal = 1.0
    elif 2 <= clen <= 52:
        char_len_ideal = 0.3
    else:
        char_len_ideal = -1.0

    # 3. alpha_ratio
    alpha_space = sum(1 for c in t if c.isalpha() or c.isspace() or c in "-/'")
    alpha_ratio = alpha_space / max(clen, 1)

    # 4. code_syntax_density
    syntax_chars = sum(1 for c in t if c in "{};=*<>()[]\\|`~$@#%")
    syntax_tokens = 0
    for pat in ("->", "!=", "==", "<=", ">=", "&&", "||", "::", "//", "#include", "sizeof(", "malloc(", "printf(", "__"):
        if pat in lower:
            syntax_tokens += 2
    code_syntax_density = min(1.0, (syntax_chars + syntax_tokens) / max(clen * 0.25, 1.0))

    # 5. unbalanced_brackets
    unbalanced = 1.0 if has_unbalanced_brackets(t) else 0.0

    # 6. starts_with_syntax
    starts_with_syntax = 1.0 if t.startswith(("=", "{", "}", "(", ")", "[", "]", ";", "*", "&", ".", "//", "#", "->", "!=", "==")) else 0.0

    # 7. ends_with_open_syntax
    ends_with_open_syntax = 1.0 if t.endswith(("{", "(", "[", "=", "+", "-", "*", "/", ",", ";", "&&", "||", "->")) else 0.0

    # 8. code_keyword_ratio
    raw_tokens = [re.sub(r"[^a-zA-Z0-9_]", "", w).lower() for w in words]
    raw_tokens = [w for w in raw_tokens if w]
    code_kw_hits = sum(1 for tok in raw_tokens if tok in CODE_KEYWORDS)
    code_keyword_ratio = code_kw_hits / max(len(raw_tokens), 1)

    # 9. stopword_ratio
    stop_hits = sum(1 for tok in raw_tokens if tok in STOPWORDS)
    stopword_ratio = stop_hits / max(len(raw_tokens), 1)

    # 10. article_fragment
    article_fragment = 1.0 if (
        wc <= 2 and raw_tokens and raw_tokens[0] in {"the", "a", "an", "this", "that", "these", "those"}
    ) else 0.0

    # 11. proper_or_title_ratio
    content_words = [w for w in words if re.sub(r"[^a-zA-Z0-9]", "", w).lower() not in STOPWORDS]
    cap_hits = sum(1 for w in content_words if w and w[0].isupper())
    proper_or_title_ratio = cap_hits / max(len(content_words), 1)

    # 12. is_valid_acronym
    clean_upper = re.sub(r"[^A-Za-z0-9/]", "", t).upper()
    is_valid_acronym = 1.0 if (t.isupper() or clean_upper in VALID_ACRONYMS) and clean_upper in VALID_ACRONYMS else 0.0

    # 13. raw_identifier_like
    raw_ident = 0.0
    if wc <= 2:
        for w in words:
            if "_" in w or w.startswith("*"):
                raw_ident = 1.0
            elif len(w) >= 4 and w[0].islower() and any(c.isupper() for c in w[1:]):
                raw_ident = 1.0

    # 14. short_var_name
    short_var = 1.0 if (wc == 1 and raw_tokens and raw_tokens[0] in SHORT_VAR_NAMES) else 0.0

    # 15. ocr_broken_token
    ocr_broken = 0.0
    for w in words:
        letters = [c for c in w if c.isalpha()]
        if len(letters) >= 4 and letters[0].islower() and any(c.isupper() for c in letters[1:]) and wc >= 2:
            ocr_broken = 1.0
    if wc >= 2 and any(len(w) == 2 and w.islower() and w not in STOPWORDS and w not in {"io", "os", "ui", "ux", "ai", "ml", "db", "ip"} for w in words):
        ocr_broken = max(ocr_broken, 0.8)

    # 23. numeric_chrome_noise
    digits = sum(1 for c in t if c.isdigit())
    numeric_chrome = 1.0 if (
        (digits / max(clen, 1) >= 0.38 and clen <= 18)
        or lower.endswith((" am", " pm", "%", "°c", "°f", " ms", " gb", " mb", " kb"))
        or lower.startswith(("http://", "https://", "www.", "page ", "slide ", "0x", "$"))
    ) else 0.0

    # 24. is_generic_meta_header
    is_meta_header = 1.0 if (
        lower_clean in GENERIC_META_HEADERS
        or (
            wc <= 3
            and any(lower_clean.startswith(p) for p in ("step ", "part ", "chapter ", "section ", "lecture ", "unit ", "module ", "week ", "lesson ", "slide ", "appendix "))
            and any(c.isdigit() for c in t)
        )
    ) else 0.0

    # 25. is_vague_filler_phrase
    is_vague_filler = 1.0 if (
        lower_clean in VAGUE_FILLER_PHRASES
        or any(lower_clean.startswith(p) for p in ("in this video", "in this lecture", "as we saw", "let's ", "lets ", "here is ", "we can "))
    ) else 0.0

    # 26. is_citation_or_ref
    is_citation = 1.0 if (
        "et al" in lower
        or "@" in t
        or lower_clean.startswith(("fig.", "fig ", "figure ", "table ", "eq.", "eq ", "equation ", "doi:", "arxiv:", "isbn", "issn", "vol.", "pp.", "algorithm ", "theorem ", "lemma ", "published as ", "preprint", "proceedings of ", "copyright", "nsf grant", "journal of ", "ieee transactions", "mit press", "springer"))
        or (wc <= 5 and ("university of " in lower or "department of " in lower))
    ) else 0.0

    # 27. is_ui_or_web_chrome
    is_ui_chrome = 1.0 if (
        lower_clean in UI_WEB_CHROME
        or (":" in t and "/" in t and any(c.isdigit() for c in t) and clen <= 18)
    ) else 0.0

    # 28. is_dangling_clause
    is_dangling = 1.0 if (
        any(lower_clean.startswith(p) for p in DANGLING_STARTS)
        or (wc >= 2 and raw_tokens and raw_tokens[-1] in DANGLING_ENDS)
    ) else 0.0

    # 29. is_math_equation_frag
    math_ops = sum(1 for c in t if c in "+=*/^<>")
    is_math_eq = 1.0 if (
        math_ops >= 2
        or (" = " in t and clen <= 28)
        or (lower.startswith("f(") and "=" in t)
    ) else 0.0

    # 30. has_domain_concept_suffix (suppressed for citations, UI chrome, and meta headers)
    has_concept_suffix = 1.0 if (
        is_ui_chrome == 0.0
        and is_citation == 0.0
        and is_meta_header == 0.0
        and any(len(tok) >= 5 and tok.endswith(CONCEPT_SUFFIXES) and tok not in CODE_KEYWORDS and tok not in STOPWORDS for tok in raw_tokens)
    ) else 0.0

    # 31. is_shell_or_sql_cmd
    is_shell_sql = 1.0 if any(lower_clean.startswith(p) for p in SHELL_SQL_PREFIXES) else 0.0

    return [
        1.0,                    # 0 bias
        word_count_ideal,       # 1
        char_len_ideal,         # 2
        alpha_ratio,            # 3
        code_syntax_density,    # 4
        unbalanced,             # 5
        starts_with_syntax,     # 6
        ends_with_open_syntax,  # 7
        code_keyword_ratio,     # 8
        stopword_ratio,         # 9
        article_fragment,       # 10
        proper_or_title_ratio,  # 11
        is_valid_acronym,       # 12
        raw_ident,              # 13
        short_var,              # 14
        ocr_broken,             # 15
        has_definition,         # 16
        is_heading,             # 17
        rake_norm,              # 18
        tfidf_norm,             # 19
        mention_spread,         # 20
        in_relation,            # 21
        focus_match,            # 22
        numeric_chrome,         # 23
        is_meta_header,         # 24
        is_vague_filler,        # 25
        is_citation,            # 26
        is_ui_chrome,           # 27
        is_dangling,            # 28
        is_math_eq,             # 29
        has_concept_suffix,     # 30
        is_shell_sql,           # 31
    ]


# ---------------------------------------------------------------------------
# 420+ Multi-Domain Curated Supervised Training Corpus
# ---------------------------------------------------------------------------
def build_dataset() -> List[Tuple[str, int, Dict[str, float]]]:
    pos_cs = [
        ("Linked List", {"is_heading": 1.0, "mention_spread": 0.9, "tfidf_norm": 0.85}),
        ("Doubly Linked List", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Circular Linked List", {"rake_norm": 0.8}),
        ("Insertion", {"is_heading": 1.0, "rake_norm": 0.65}),
        ("Deletion", {"is_heading": 1.0, "rake_norm": 0.65}),
        ("Traversal", {"rake_norm": 0.65, "in_relation": 1.0}),
        ("Searching", {"rake_norm": 0.6}),
        ("Sorting", {"is_heading": 1.0, "rake_norm": 0.65}),
        ("Node Structure", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("Dynamic Memory Allocation", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Memory Deallocation", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("List Traversal", {"rake_norm": 0.75, "in_relation": 1.0}),
        ("Head Pointer", {"has_definition": 1.0, "rake_norm": 0.65}),
        ("Insert at Beginning", {"rake_norm": 0.75}),
        ("Insert at End", {"rake_norm": 0.75}),
        ("Binary Search Tree", {"is_heading": 1.0, "rake_norm": 0.9}),
        ("Red-Black Tree", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("B-Tree Index", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Priority Queue", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Hash Table", {"has_definition": 1.0, "mention_spread": 0.8}),
        ("Collision Resolution", {"rake_norm": 0.8, "in_relation": 1.0}),
        ("Bloom Filter", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("Dijkstra's Algorithm", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Topological Sort", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Dynamic Programming", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Memoization", {"has_definition": 1.0, "in_relation": 1.0}),
        ("Greedy Algorithms", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Divide and Conquer", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Backtracking", {"rake_norm": 0.7}),
        ("Amortized Analysis", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Time Complexity", {"rake_norm": 0.75, "mention_spread": 0.6}),
        ("Space Complexity", {"rake_norm": 0.75}),
        ("Virtual Memory", {"has_definition": 1.0, "is_heading": 1.0}),
        ("Page Table", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("TLB Cache", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("Deadlock Prevention", {"rake_norm": 0.8}),
        ("Mutex Lock", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("Semaphore", {"has_definition": 1.0, "rake_norm": 0.65}),
        ("Race Condition", {"in_relation": 1.0, "rake_norm": 0.75}),
        ("Context Switching", {"rake_norm": 0.8, "in_relation": 1.0}),
        ("Thread Pool", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("Event Loop", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("TCP Handshake", {"rake_norm": 0.8}),
        ("DNS Resolution", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("TLS Handshake", {"rake_norm": 0.8}),
        ("Load Balancing", {"rake_norm": 0.8}),
        ("Reverse Proxy", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("Database Sharding", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("CAP Theorem", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Raft Consensus", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("ACID Transactions", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Write-Ahead Log", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Garbage Collection", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("JIT Compilation", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Abstract Syntax Tree", {"has_definition": 1.0, "rake_norm": 0.9}),
        ("Lexical Analysis", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Microservices", {"is_heading": 1.0, "mention_spread": 0.7}),
        ("Event-Driven Architecture", {"rake_norm": 0.85}),
        ("REST API", {"rake_norm": 0.7}),
        ("GraphQL", {"has_definition": 1.0, "rake_norm": 0.65}),
        ("OAuth Authentication", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Caching", {"is_heading": 1.0, "rake_norm": 0.65}),
        ("Indexing", {"is_heading": 1.0, "rake_norm": 0.65}),
        ("Encryption", {"has_definition": 1.0, "rake_norm": 0.65}),
        ("Compression", {"rake_norm": 0.65}),
        ("HTTP", {"mention_spread": 0.7}),
        ("SQL", {"mention_spread": 0.7}),
        ("BFS", {"in_relation": 1.0}),
        ("DFS", {"in_relation": 1.0}),
        ("Pointers", {"mention_spread": 0.65, "rake_norm": 0.6}),
    ]

    pos_ai = [
        ("Transformers", {"is_heading": 1.0, "mention_spread": 0.9}),
        ("Self-Attention", {"has_definition": 1.0, "mention_spread": 0.85, "in_relation": 1.0}),
        ("Multi-Head Attention", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Cross-Attention", {"rake_norm": 0.8}),
        ("Positional Encoding", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Residual Connections", {"rake_norm": 0.8, "in_relation": 1.0}),
        ("Layer Normalization", {"rake_norm": 0.8, "in_relation": 1.0}),
        ("Batch Normalization", {"rake_norm": 0.8}),
        ("Backpropagation", {"is_heading": 1.0, "in_relation": 1.0}),
        ("Gradient Descent", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Adam Optimizer", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Vanishing Gradients", {"in_relation": 1.0, "rake_norm": 0.8}),
        ("FlashAttention", {"rake_norm": 0.8, "in_relation": 1.0}),
        ("Cross-Entropy Loss", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Dropout Regularization", {"rake_norm": 0.85}),
        ("Overfitting", {"mention_spread": 0.75, "in_relation": 1.0}),
        ("Bias-Variance Tradeoff", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Activation Functions", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("ReLU", {"has_definition": 1.0}),
        ("RNNs", {"mention_spread": 0.7, "in_relation": 1.0}),
        ("LSTM", {"has_definition": 1.0}),
        ("Diffusion Models", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Latent Space", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("Reinforcement Learning", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Policy Gradient", {"rake_norm": 0.8}),
        ("RLHF", {"has_definition": 1.0}),
        ("LoRA Fine-Tuning", {"rake_norm": 0.8}),
        ("Quantization", {"has_definition": 1.0, "rake_norm": 0.7}),
        ("KV Cache", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("RAG Pipeline", {"rake_norm": 0.8}),
        ("Vector Embeddings", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Cosine Similarity", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Tokenization", {"has_definition": 1.0, "rake_norm": 0.7}),
        ("Beam Search", {"rake_norm": 0.75}),
    ]

    pos_science_humanities = [
        ("Photosynthesis", {"is_heading": 1.0, "mention_spread": 0.9}),
        ("Light Reactions", {"is_heading": 1.0}),
        ("Calvin Cycle", {"is_heading": 1.0, "mention_spread": 0.7}),
        ("Chlorophyll", {"has_definition": 1.0}),
        ("Carbon Fixation", {"has_definition": 1.0}),
        ("ATP Synthesis", {"has_definition": 1.0}),
        ("Cellular Respiration", {"is_heading": 1.0}),
        ("Glycolysis", {"has_definition": 1.0}),
        ("Krebs Cycle", {"has_definition": 1.0}),
        ("Mitochondria", {"has_definition": 1.0}),
        ("DNA Replication", {"is_heading": 1.0}),
        ("RNA Translation", {"has_definition": 1.0}),
        ("CRISPR-Cas9", {"has_definition": 1.0}),
        ("Natural Selection", {"has_definition": 1.0, "mention_spread": 0.8}),
        ("Synaptic Plasticity", {"has_definition": 1.0}),
        ("Action Potential", {"has_definition": 1.0}),
        ("Homeostasis", {"has_definition": 1.0}),
        ("Thermodynamics", {"is_heading": 1.0}),
        ("Entropy", {"has_definition": 1.0}),
        ("Quantum Entanglement", {"has_definition": 1.0}),
        ("Special Relativity", {"is_heading": 1.0}),
        ("Electromagnetic Induction", {"has_definition": 1.0}),
        ("Bayes' Theorem", {"has_definition": 1.0}),
        ("Central Limit Theorem", {"has_definition": 1.0}),
        ("Fourier Transform", {"has_definition": 1.0}),
        ("Markov Chain", {"has_definition": 1.0}),
        ("Eigenvalues", {"has_definition": 1.0}),
        ("Linear Regression", {"is_heading": 1.0}),
        ("Supply and Demand", {"is_heading": 1.0}),
        ("Price Elasticity", {"has_definition": 1.0}),
        ("Comparative Advantage", {"has_definition": 1.0}),
        ("Monetary Policy", {"has_definition": 1.0}),
        ("Fiscal Policy", {"has_definition": 1.0}),
        ("Inflation Rate", {"rake_norm": 0.75}),
        ("Opportunity Cost", {"has_definition": 1.0}),
        ("Network Effects", {"has_definition": 1.0}),
        ("Economies of Scale", {"has_definition": 1.0}),
        ("Product-Market Fit", {"has_definition": 1.0}),
        ("Unit Economics", {"rake_norm": 0.75}),
        ("Churn Rate", {"rake_norm": 0.7}),
        ("Design Systems", {"is_heading": 1.0}),
        ("Visual Hierarchy", {"rake_norm": 0.8}),
        ("Information Architecture", {"has_definition": 1.0}),
        ("Cognitive Load", {"has_definition": 1.0, "in_relation": 1.0}),
        ("Working Memory", {"rake_norm": 0.75}),
        ("Spaced Repetition", {"has_definition": 1.0}),
        ("Active Recall", {"has_definition": 1.0}),
        ("Confirmation Bias", {"has_definition": 1.0}),
        ("Sunk Cost Fallacy", {"has_definition": 1.0}),
        ("Industrial Revolution", {"is_heading": 1.0}),
        ("Scientific Method", {"has_definition": 1.0}),
        ("Printing Press", {"in_relation": 1.0}),
        # Lowercase prose concepts (high RAKE / suffix / spread)
        ("memory management", {"rake_norm": 0.8, "mention_spread": 0.65}),
        ("cache coherence", {"rake_norm": 0.8, "in_relation": 1.0}),
        ("gradient clipping", {"rake_norm": 0.75, "in_relation": 1.0}),
        ("semantic search", {"rake_norm": 0.8, "mention_spread": 0.6}),
        ("vector database", {"rake_norm": 0.8, "has_definition": 1.0}),
        ("pointer arithmetic", {"rake_norm": 0.75}),
        ("linked lists", {"mention_spread": 0.75, "rake_norm": 0.7}),
        ("sorting algorithms", {"rake_norm": 0.8, "mention_spread": 0.55}),
        ("hash collisions", {"rake_norm": 0.75, "in_relation": 1.0}),
        ("query optimization", {"rake_norm": 0.8}),
        ("error handling", {"rake_norm": 0.75}),
        ("state management", {"rake_norm": 0.75}),
        ("data normalization", {"rake_norm": 0.8}),
        ("rate limiting", {"rake_norm": 0.75, "in_relation": 1.0}),
        ("circuit breaker", {"rake_norm": 0.75, "has_definition": 1.0}),
        ("dependency injection", {"rake_norm": 0.8, "has_definition": 1.0}),
        ("attention mechanism", {"rake_norm": 0.8, "mention_spread": 0.7}),
        ("feature extraction", {"rake_norm": 0.8}),
        ("loss minimization", {"rake_norm": 0.75}),
        ("carbon capture", {"rake_norm": 0.75, "focus_match": 1.0}),
        ("renewable energy", {"rake_norm": 0.8, "focus_match": 1.0}),
        ("supply chain", {"rake_norm": 0.75, "mention_spread": 0.6}),
        # Real academic textbook & paper concepts across Medicine, Law, Physics, Math, CS
        ("Scaled Dot-Product Attention", {"is_heading": 1.0, "rake_norm": 0.9}),
        ("Feed-Forward Network", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Encoder-Decoder Architecture", {"is_heading": 1.0, "rake_norm": 0.9}),
        ("Gradient Clipping", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Label Smoothing", {"has_definition": 1.0, "rake_norm": 0.75}),
        ("Beam Search Decoding", {"rake_norm": 0.8}),
        ("Knowledge Distillation", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Contrastive Learning", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Graph Neural Networks", {"is_heading": 1.0, "rake_norm": 0.9}),
        ("Message Passing", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Markov Decision Process", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Bellman Equation", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Maximum Likelihood Estimation", {"has_definition": 1.0, "rake_norm": 0.9}),
        ("Kullback-Leibler Divergence", {"has_definition": 1.0, "rake_norm": 0.9}),
        ("Principal Component Analysis", {"is_heading": 1.0, "rake_norm": 0.9}),
        ("Singular Value Decomposition", {"has_definition": 1.0, "rake_norm": 0.9}),
        ("Convex Optimization", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Lagrange Multipliers", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Asymptotic Complexity", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("NP-Completeness", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Turing Machine", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Finite Automaton", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Context-Free Grammar", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Operating System Kernel", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Interrupt Handling", {"rake_norm": 0.8}),
        ("Memory Hierarchy", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Branch Prediction", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Instruction Pipelining", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Adaptive Immunity", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Antibody Binding", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Gene Expression", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Epigenetic Regulation", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Neural Plasticity", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Oxidative Stress", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Maxwell's Equations", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Schrodinger Equation", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Photoelectric Effect", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Chemical Equilibrium", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Covalent Bonding", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Activation Energy", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Nash Equilibrium", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Game Theory", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Asymmetric Information", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Moral Hazard", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Constitutional Review", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Separation of Powers", {"is_heading": 1.0, "rake_norm": 0.85}),
        # Additional real multi-domain research concepts (Distributed Systems, Crypto, Bio, Climate, Finance, Neuro, Physics)
        ("Consensus Protocol", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Byzantine Fault Tolerance", {"has_definition": 1.0, "rake_norm": 0.9}),
        ("Eventual Consistency", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Linearizability", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Vector Clocks", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Two-Phase Commit", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Consistent Hashing", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Merkle Tree", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Zero-Knowledge Proof", {"has_definition": 1.0, "rake_norm": 0.9}),
        ("Public-Key Cryptography", {"is_heading": 1.0, "rake_norm": 0.9}),
        ("Diffie-Hellman Key Exchange", {"has_definition": 1.0, "rake_norm": 0.9}),
        ("Speculative Execution", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Copy-on-Write", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Memory-Mapped Files", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Congestion Control", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Sliding Window Protocol", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Content Delivery Network", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("CRISPR Gene Editing", {"is_heading": 1.0, "rake_norm": 0.85}),
        ("Monoclonal Antibodies", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Herd Immunity", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Hippocampal Consolidation", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Dopamine Reward Pathway", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Circadian Rhythm", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Carbon Sequestration", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Albedo Effect", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Ocean Acidification", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Quantitative Easing", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Liquidity Trap", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Black-Scholes Model", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Portfolio Diversification", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Efficient Market Hypothesis", {"is_heading": 1.0, "rake_norm": 0.9}),
        ("Prospect Theory", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Loss Aversion", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Anchoring Bias", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Due Process", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Antitrust Law", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Fiduciary Duty", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Superconductivity", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Hawking Radiation", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Gravitational Lensing", {"has_definition": 1.0, "rake_norm": 0.85}),
        ("Plate Tectonics", {"is_heading": 1.0, "rake_norm": 0.8}),
        ("Photosystem II", {"has_definition": 1.0, "rake_norm": 0.8}),
        ("Electron Transport Chain", {"has_definition": 1.0, "rake_norm": 0.85}),
    ]

    # --- NEGATIVES ---
    neg_code = [
        ("#include <stdio.h>", {"rake_norm": 0.4, "is_heading": 1.0}),
        ("#include <stdlib.h>", {"rake_norm": 0.4, "is_heading": 1.0}),
        ("#include <iostream>", {"rake_norm": 0.4}),
        ("#define MAX_SIZE 100", {"rake_norm": 0.35}),
        ("int main() {", {"rake_norm": 0.3, "is_heading": 1.0}),
        ("struct node {", {"rake_norm": 0.3}),
        ("int data", {"rake_norm": 0.3}),
        ("int data;", {"rake_norm": 0.3}),
        ("struct node *next", {"rake_norm": 0.4}),
        ("struct node *next;", {"rake_norm": 0.4}),
        ("struct node *head = malloc(sizeof(struct node));", {"rake_norm": 0.5}),
        ("struct node *ptr = malloc(sizeof(struct node));", {"rake_norm": 0.5}),
        ("struct node *newNode = malloc(sizeof(struct node));", {"rake_norm": 0.5}),
        ("ptr = head", {"rake_norm": 0.3}),
        ("ptr = ptr", {"rake_norm": 0.2}),
        ("ptr = ptr->next;", {"rake_norm": 0.3}),
        ("head = newNode;", {"rake_norm": 0.3}),
        ("head = newNo de", {"rake_norm": 0.3}),
        ("while (ptr != NULL) {", {"rake_norm": 0.35, "is_heading": 1.0}),
        ("while (ptr", {"rake_norm": 0.2}),
        ("= NULL) {", {"rake_norm": 0.1}),
        ("printf(\"%d \", ptr", {"rake_norm": 0.25}),
        ("printf(\"%d\", ptr->data);", {"rake_norm": 0.35}),
        ("return 0;", {"rake_norm": 0.15}),
        ("free(ptr);", {"rake_norm": 0.25}),
        ("for (int i = 0; i < n; i++) {", {"rake_norm": 0.3}),
        ("if (head == NULL) return;", {"rake_norm": 0.3}),
        ("def train_model(x, y):", {"rake_norm": 0.4}),
        ("def __init__(self, x):", {"rake_norm": 0.35}),
        ("if __name__ == \"__main__\":", {"rake_norm": 0.3}),
        ("for i in range(len(arr)):", {"rake_norm": 0.3}),
        ("import numpy as np", {"rake_norm": 0.4}),
        ("from typing import List", {"rake_norm": 0.35}),
        ("return None", {"rake_norm": 0.2}),
        ("const res = await fetch(url);", {"rake_norm": 0.4}),
        ("let count = 0;", {"rake_norm": 0.2}),
        ("console.log(result);", {"rake_norm": 0.25}),
        ("try {", {"rake_norm": 0.1}),
        ("catch (err) {", {"rake_norm": 0.2}),
        ("public static void main(String[] args) {", {"rake_norm": 0.4}),
        ("System.out.println(x);", {"rake_norm": 0.3}),
        ("std::cout << x << std::endl;", {"rake_norm": 0.3}),
        ("fn main() {", {"rake_norm": 0.25}),
        ("impl Iterator for Node {", {"rake_norm": 0.35}),
        ("};", {"rake_norm": 0.0}),
        ("}", {"rake_norm": 0.0}),
        ("x = x + 1", {"rake_norm": 0.1}),
        ("arr[i] = val;", {"rake_norm": 0.2}),
        ("newNode->next = head;", {"rake_norm": 0.35}),
        ("newNode->data = 42;", {"rake_norm": 0.3}),
        ("pip install torch transformers", {"rake_norm": 0.4}),
        ("npm run build", {"rake_norm": 0.3}),
        ("git commit -m fix", {"rake_norm": 0.3}),
        ("SELECT * FROM users WHERE id = 1;", {"rake_norm": 0.4}),
        ("CREATE TABLE nodes (id INT);", {"rake_norm": 0.4}),
        ("sudo rm -rf /tmp/cache", {"rake_norm": 0.3}),
        ("curl -s https://api.example.com", {"rake_norm": 0.3}),
    ]

    neg_vars_and_math = [
        ("ptr", {"mention_spread": 0.8, "rake_norm": 0.4}),
        ("newNode", {"mention_spread": 0.6, "rake_norm": 0.4}),
        ("tmp", {"rake_norm": 0.2}),
        ("curr", {"rake_norm": 0.2}),
        ("idx", {"rake_norm": 0.2}),
        ("val", {"rake_norm": 0.2}),
        ("arr", {"rake_norm": 0.2}),
        ("head_ptr", {"rake_norm": 0.3}),
        ("node_cnt", {"rake_norm": 0.3}),
        ("*head", {"rake_norm": 0.3}),
        ("myList", {"rake_norm": 0.3}),
        ("str", {"rake_norm": 0.2}),
        ("len", {"rake_norm": 0.2}),
        ("buf", {"rake_norm": 0.2}),
        ("NULL", {"rake_norm": 0.3}),
        ("sizeof", {"rake_norm": 0.3}),
        ("x + y = z", {"rake_norm": 0.2}),
        ("f(x) = ax + b", {"rake_norm": 0.25}),
        ("y = mx + c", {"rake_norm": 0.2}),
        ("a^2 + b^2 = c^2", {"rake_norm": 0.25}),
        ("i < n", {"rake_norm": 0.1}),
        ("100 ms", {"rake_norm": 0.1}),
        ("2.5 GB", {"rake_norm": 0.1}),
        ("$19.99", {"rake_norm": 0.1}),
        ("3.14159", {"rake_norm": 0.1}),
    ]

    neg_meta_and_citations = [
        ("Overview", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Introduction", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Conclusion", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Summary", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("References", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Bibliography", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Table of Contents", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Agenda", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Key Takeaways", {"is_heading": 1.0, "rake_norm": 0.4}),
        ("Any Questions?", {"is_heading": 1.0, "rake_norm": 0.2}),
        ("Thank You", {"is_heading": 1.0, "rake_norm": 0.2}),
        ("Welcome Back", {"is_heading": 1.0, "rake_norm": 0.2}),
        ("Next Slide", {"rake_norm": 0.2}),
        ("Let's Get Started", {"is_heading": 1.0, "rake_norm": 0.25}),
        ("Step 1", {"is_heading": 1.0, "rake_norm": 0.25}),
        ("Part 2", {"is_heading": 1.0, "rake_norm": 0.25}),
        ("Chapter 4", {"is_heading": 1.0, "rake_norm": 0.25}),
        ("Lecture 5", {"is_heading": 1.0, "rake_norm": 0.25}),
        ("Appendix A", {"is_heading": 1.0, "rake_norm": 0.25}),
        ("Week 3", {"is_heading": 1.0, "rake_norm": 0.2}),
        ("Vaswani et al. 2017", {"rake_norm": 0.4}),
        ("Brown et al.", {"rake_norm": 0.35}),
        ("Fig. 3.2", {"rake_norm": 0.2}),
        ("Figure 4", {"rake_norm": 0.2}),
        ("Table 2", {"rake_norm": 0.2}),
        ("Equation 12", {"rake_norm": 0.2}),
        ("doi: 10.1145/3292500", {"rake_norm": 0.2}),
        ("arXiv:2305.10403", {"rake_norm": 0.2}),
        ("pp. 45-67", {"rake_norm": 0.1}),
        ("Vol. 12, No. 3", {"rake_norm": 0.15}),
        ("University of Stanford", {"rake_norm": 0.35}),
        ("Department of Computer Science", {"rake_norm": 0.35}),
        # Real academic PDF paper boilerplate, grants, stats, captions, proof markers
        ("Published as a conference paper at ICLR 2024", {"rake_norm": 0.3}),
        ("Preprint. Under review.", {"rake_norm": 0.2}),
        ("Proceedings of NeurIPS 2023", {"rake_norm": 0.3}),
        ("Copyright © 2024 IEEE", {"rake_norm": 0.15}),
        ("NSF Grant #1234567", {"rake_norm": 0.2}),
        ("author@stanford.edu", {"rake_norm": 0.2}),
        ("Corresponding author", {"rake_norm": 0.25}),
        ("Equal contribution", {"rake_norm": 0.25}),
        ("Table 1: Comparison of baselines", {"rake_norm": 0.35}),
        ("Figure 2: Overview of the architecture", {"rake_norm": 0.35}),
        ("Algorithm 1", {"is_heading": 1.0, "rake_norm": 0.25}),
        ("Theorem 2", {"is_heading": 1.0, "rake_norm": 0.25}),
        ("Lemma 3.1", {"is_heading": 1.0, "rake_norm": 0.2}),
        ("Proof.", {"rake_norm": 0.15}),
        ("Q.E.D.", {"rake_norm": 0.1}),
        ("p < 0.001", {"rake_norm": 0.15}),
        ("± 0.04", {"rake_norm": 0.05}),
        ("Experimental Setup", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Related Work", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Future Work", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Limitations", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Broader Impact", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Ethics Statement", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Reproducibility Statement", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Supplementary Material", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Section 3.2", {"rake_norm": 0.2}),
        ("Appendix B.1", {"rake_norm": 0.2}),
        ("MIT Press, 2022", {"rake_norm": 0.2}),
        ("Springer-Verlag, Berlin", {"rake_norm": 0.2}),
        ("ISSN 1532-4435", {"rake_norm": 0.1}),
        ("ISBN 978-0-262-03561-3", {"rake_norm": 0.1}),
        ("Journal of Machine Learning Research", {"rake_norm": 0.35}),
        ("IEEE Transactions on Pattern Analysis", {"rake_norm": 0.35}),
    ]

    neg_filler_dangling_chrome = [
        ("the beginning", {"rake_norm": 0.25, "is_heading": 1.0}),
        ("the End", {"rake_norm": 0.25, "is_heading": 1.0}),
        ("the Start", {"rake_norm": 0.25}),
        ("the Top", {"rake_norm": 0.25}),
        ("the Bottom", {"rake_norm": 0.25}),
        ("the Rest", {"rake_norm": 0.25}),
        ("the first", {"rake_norm": 0.1}),
        ("a way", {"rake_norm": 0.1}),
        ("this part", {"rake_norm": 0.1}),
        ("good idea", {"rake_norm": 0.25}),
        ("better way", {"rake_norm": 0.25}),
        ("many people", {"rake_norm": 0.25}),
        ("some cases", {"rake_norm": 0.2}),
        ("different types", {"rake_norm": 0.3}),
        ("other hand", {"rake_norm": 0.2}),
        ("real world", {"rake_norm": 0.3}),
        ("first step", {"rake_norm": 0.25}),
        ("main reason", {"rake_norm": 0.25}),
        ("big problem", {"rake_norm": 0.25}),
        ("simple method", {"rake_norm": 0.3}),
        ("important point", {"rake_norm": 0.3}),
        ("various factors", {"rake_norm": 0.3}),
        ("common mistake", {"rake_norm": 0.3}),
        ("in this video", {"rake_norm": 0.15}),
        ("in this lecture", {"rake_norm": 0.15}),
        ("as shown above", {"rake_norm": 0.15}),
        ("let us see", {"rake_norm": 0.1}),
        ("for more details", {"rake_norm": 0.15}),
        ("used to", {"rake_norm": 0.1}),
        ("works by", {"rake_norm": 0.15}),
        ("allows us to", {"rake_norm": 0.15}),
        ("depends on", {"rake_norm": 0.15}),
        ("based on", {"rake_norm": 0.15}),
        ("in order to", {"rake_norm": 0.1}),
        ("according to", {"rake_norm": 0.15}),
        ("memory of", {"rake_norm": 0.2}),
        ("process for", {"rake_norm": 0.2}),
        ("Click Here", {"rake_norm": 0.2}),
        ("Read More", {"rake_norm": 0.2}),
        ("Sign In", {"rake_norm": 0.2}),
        ("Log In", {"rake_norm": 0.2}),
        ("Subscribe", {"rake_norm": 0.2}),
        ("Share", {"rake_norm": 0.15}),
        ("Privacy Policy", {"rake_norm": 0.3}),
        ("Terms of Service", {"rake_norm": 0.3}),
        ("Cookie Settings", {"rake_norm": 0.3}),
        ("Accept All", {"rake_norm": 0.2}),
        ("1080p HD", {"rake_norm": 0.1}),
        ("0:45 / 12:30", {"rake_norm": 0.1}),
        ("12:32 PM", {"rake_norm": 0.1}),
        ("Wed 9 Dec 12:32 PM", {"rake_norm": 0.1}),
        ("72%", {"rake_norm": 0.05}),
        ("25°C", {"rake_norm": 0.05}),
        ("3 / 15", {"rake_norm": 0.05}),
        ("Page 12", {"rake_norm": 0.1}),
        ("Slide 4", {"rake_norm": 0.1}),
        ("https://example.com/docs", {"rake_norm": 0.1}),
        ("0x7ffee4b2", {"rake_norm": 0.1}),
        ("newNo de", {"rake_norm": 0.2}),
        ("st ruct no de", {"rake_norm": 0.2}),
        ("p tr -> ne xt", {"rake_norm": 0.2}),
        ("© 2026 All Rights Reserved", {"rake_norm": 0.15}),
        ("let us see how this works in practice today", {"rake_norm": 0.2}),
        ("we can also do this very easily by just", {"rake_norm": 0.15}),
        ("here is a simple example of what happens when", {"rake_norm": 0.2}),
        # Supporting details, ordinary examples, generic headers, and full-sentence titles (MUST DROP!)
        ("Other Information", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("General Concepts", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Important Points", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Additional Notes", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Key Concepts", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Basic Principles", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Main Ideas", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Final Thoughts", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Discussion", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Motivation", {"is_heading": 1.0, "rake_norm": 0.35}),
        ("Pros and Cons", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Advantages", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("Disadvantages", {"is_heading": 1.0, "rake_norm": 0.3}),
        ("for better performance", {"rake_norm": 0.3}),
        ("to save memory", {"rake_norm": 0.25}),
        ("which is faster", {"rake_norm": 0.2}),
        ("in most scenarios", {"rake_norm": 0.2}),
        ("at the same time", {"rake_norm": 0.15}),
        ("for this reason", {"rake_norm": 0.15}),
        ("on average", {"rake_norm": 0.15}),
        ("easy to implement", {"rake_norm": 0.25}),
        ("widely used today", {"rake_norm": 0.25}),
        ("a common approach", {"rake_norm": 0.25}),
        ("several key benefits", {"rake_norm": 0.3}),
        ("many real applications", {"rake_norm": 0.3}),
        ("this helps users", {"rake_norm": 0.2}),
        ("it reduces errors", {"rake_norm": 0.2}),
        ("makes it simpler", {"rake_norm": 0.2}),
        ("allows faster access", {"rake_norm": 0.3}),
        ("improves overall speed", {"rake_norm": 0.3}),
        ("requires more space", {"rake_norm": 0.25}),
        ("works in practice", {"rake_norm": 0.25}),
        ("handles edge cases", {"rake_norm": 0.3}),
        ("scales well", {"rake_norm": 0.2}),
        ("runs in parallel", {"rake_norm": 0.25}),
        ("very small overhead", {"rake_norm": 0.25}),
        ("in daily life", {"rake_norm": 0.2}),
        ("Transformers process all tokens in parallel across the sequence", {"rake_norm": 0.4}),
        ("This algorithm runs in linear time for most inputs", {"rake_norm": 0.35}),
        ("Cells convert sunlight into chemical energy during the day", {"rake_norm": 0.35}),
        ("Inflation reduces purchasing power over time in an economy", {"rake_norm": 0.35}),
        ("Pointers store memory addresses of variables in memory", {"rake_norm": 0.35}),
    ]

    data: List[Tuple[str, int, Dict[str, float]]] = []
    for text, kw in pos_cs + pos_ai + pos_science_humanities:
        data.append((text, 1, kw))
    for text, kw in neg_code + neg_vars_and_math + neg_meta_and_citations + neg_filler_dangling_chrome:
        data.append((text, 0, kw))
    return data


def sigmoid(z: float) -> float:
    if z >= 0:
        return 1.0 / (1.0 + math.exp(-z))
    ez = math.exp(z)
    return ez / (1.0 + ez)


def dot(w: List[float], x: List[float]) -> float:
    return sum(a * b for a, b in zip(w, x))


def train_logistic_regression(
    samples: List[Tuple[List[float], int]],
    lr: float = 0.28,
    l2: float = 0.005,
    epochs: int = 1600,
) -> List[float]:
    dim = len(samples[0][0])
    w = [0.0] * dim
    n = len(samples)
    for _ in range(epochs):
        grad = [0.0] * dim
        for x, y in samples:
            p = sigmoid(dot(w, x))
            err = p - y
            for j in range(dim):
                grad[j] += err * x[j]
        for j in range(dim):
            reg = l2 * w[j] if j > 0 else 0.0
            w[j] -= lr * (grad[j] / n + reg)
    return w


def metrics(preds: List[Tuple[float, int]], threshold: float) -> Tuple[float, float, float, float]:
    tp = fp = tn = fn = 0
    for p, y in preds:
        pred = 1 if p >= threshold else 0
        if pred == 1 and y == 1:
            tp += 1
        elif pred == 1 and y == 0:
            fp += 1
        elif pred == 0 and y == 0:
            tn += 1
        else:
            fn += 1
    acc = (tp + tn) / max(len(preds), 1)
    prec = tp / max(tp + fp, 1)
    rec = tp / max(tp + fn, 1)
    f1 = 2 * prec * rec / max(prec + rec, 1e-9)
    return acc, prec, rec, f1


def main() -> None:
    rng = random.Random(42)
    raw = build_dataset()
    pos = [(extract_features(t, **kw), 1, t) for t, y, kw in raw if y == 1]
    neg = [(extract_features(t, **kw), 0, t) for t, y, kw in raw if y == 0]
    rng.shuffle(pos)
    rng.shuffle(neg)

    # 5-fold stratified cross-validation
    k = 5
    oof_preds: List[Tuple[float, int, str]] = []
    for fold in range(k):
        val = [item for i, item in enumerate(pos) if i % k == fold] + [
            item for i, item in enumerate(neg) if i % k == fold
        ]
        train = [item for i, item in enumerate(pos) if i % k != fold] + [
            item for i, item in enumerate(neg) if i % k != fold
        ]
        w = train_logistic_regression([(x, y) for x, y, _ in train])
        for x, y, text in val:
            oof_preds.append((sigmoid(dot(w, x)), y, text))

    print(f"Dataset size: {len(raw)} ({len(pos)} pos / {len(neg)} neg), Features: {len(FEATURE_NAMES)}")
    # Prefer threshold >= 0.50 to keep precision high (prevent junk from leaking onto the map).
    best_thr = 0.50
    best_f1 = -1.0
    for thr in [0.46, 0.50, 0.54, 0.58]:
        acc, prec, rec, f1 = metrics([(p, y) for p, y, _ in oof_preds], thr)
        print(f"  5-Fold OOF @ thr={thr:.2f}: acc={acc:.4f} prec={prec:.4f} rec={rec:.4f} F1={f1:.4f}")
        if f1 > best_f1 or (abs(f1 - best_f1) < 1e-4 and thr == 0.50):
            best_f1 = f1
            best_thr = thr

    misses = [(p, y, t) for p, y, t in oof_preds if (p >= best_thr) != bool(y)]
    print(f"OOF misses @ thr={best_thr:.2f}: {len(misses)}")
    for p, y, t in misses[:12]:
        print(f"  [OOF MISS] y={y} p={p:.3f} text={t!r}")

    # Refit on 100% of dataset for production embedded Rust weights
    full = [(x, y) for x, y, _ in pos + neg]
    w_full = train_logistic_regression(full)
    f_acc, f_p, f_r, f_f1 = metrics([(sigmoid(dot(w_full, x)), y) for x, y in full], best_thr)
    print(f"Full (100%) @ thr={best_thr:.2f}: acc={f_acc:.4f} prec={f_p:.4f} rec={f_r:.4f} F1={f_f1:.4f}")

    print(f"\npub const KEEP_THRESHOLD: f64 = {best_thr:.2f};")
    print(f"pub const WEIGHTS: [f64; {len(FEATURE_NAMES)}] = [")
    for idx, (name, val) in enumerate(zip(FEATURE_NAMES, w_full)):
        print(f"    {val:+.6}, // {idx}: {name}")
    print("];")


if __name__ == "__main__":
    main()
