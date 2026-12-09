#!/usr/bin/env python3
"""
Train WeivGraph's lightweight offline Logistic Regression concept-salience classifier.

Predicts P(keep_as_graph_node | candidate_text, context_features) so the Instant Local Engine
keeps genuine conceptual knowledge (topics, mechanisms, definitions, operations, entities)
and rejects code syntax lines, OCR fragments, raw variable names, UI chrome, and prose filler.

Feature extraction here MUST stay 1:1 identical with `src-tauri/src/ai/local_model.rs`.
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
    "continue", "switch", "case", "default", "while", "for", "do", "if", "else", "nullptr",
    "null", "true", "false", "const", "let", "var", "function", "def", "class", "import",
    "from", "export", "public", "private", "protected", "static", "final", "async", "await",
    "console", "system", "cout", "cin", "endl", "std", "include", "define", "ifdef", "endif",
    "stdio", "stdlib", "string", "iostream", "vector", "println", "fn", "mut", "impl", "pub",
}

SHORT_VAR_NAMES = {
    "ptr", "tmp", "temp", "val", "var", "num", "str", "arr", "vec", "idx", "cnt", "len", "buf",
    "res", "ret", "cur", "curr", "prev", "nxt", "obj", "arg", "args", "err", "msg", "src", "dst",
    "foo", "bar", "baz", "i", "j", "k", "n", "m", "x", "y", "z", "a", "b", "c", "p", "q",
}

VALID_ACRONYMS = {
    "AI", "ML", "DL", "NLP", "LLM", "CNN", "RNN", "GAN", "GPU", "CPU", "TPU", "RAM", "ROM",
    "SSD", "HDD", "OS", "API", "REST", "RPC", "HTTP", "HTTPS", "TCP", "UDP", "IP", "DNS", "TLS",
    "SSL", "SSH", "SQL", "NOSQL", "ACID", "CRUD", "DOM", "HTML", "CSS", "JSON", "XML", "YAML",
    "BFS", "DFS", "BST", "AVL", "DAG", "DP", "OOP", "FP", "MVC", "MVVM", "CI", "CD", "JWT",
    "OAUTH", "DNA", "RNA", "ATP", "ADP", "NADPH", "CO2", "H2O", "O2", "MRI", "ECG", "GDP",
    "CPI", "ROI", "KPI", "SLA", "UX", "UI", "OCR", "IPC", "PDF", "SVG", "PNG", "SIMD", "HBM",
}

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
    rake_norm: float = 0.35,
    tfidf_norm: float = 0.35,
    mention_spread: float = 0.25,
    in_relation: float = 0.0,
    focus_match: float = 0.0,
) -> List[float]:
    t = text.strip()
    lower = t.lower()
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
    alpha_space = sum(1 for c in t if c.isalpha() or c.isspace() or c == "-")
    alpha_ratio = alpha_space / max(clen, 1)

    # 4. code_syntax_density
    syntax_chars = sum(1 for c in t if c in "{};=*<>()[]\\|`~$@#%")
    syntax_tokens = 0
    for pat in ("->", "!=", "==", "<=", ">=", "&&", "||", "::", "//", "#include", "sizeof(", "malloc(", "printf("):
        if pat in lower:
            syntax_tokens += 2
    code_syntax_density = min(1.0, (syntax_chars + syntax_tokens) / max(clen * 0.25, 1.0))

    # 5. unbalanced_brackets
    unbalanced = 1.0 if has_unbalanced_brackets(t) else 0.0

    # 6. starts_with_syntax
    starts_with_syntax = 1.0 if (
        t.startswith(("=", "{", "}", "(", ")", "[", "]", ";", "*", "&", ".", "//", "#", "->", "!=", "=="))
    ) else 0.0

    # 7. ends_with_open_syntax
    ends_with_open_syntax = 1.0 if (
        t.endswith(("{", "(", "[", "=", "+", "-", "*", "/", ",", ";", "&&", "||", "->"))
    ) else 0.0

    # 8. code_keyword_ratio
    raw_tokens = [re.sub(r"[^a-zA-Z0-9_]", "", w).lower() for w in words]
    raw_tokens = [w for w in raw_tokens if w]
    code_kw_hits = sum(1 for tok in raw_tokens if tok in CODE_KEYWORDS)
    code_keyword_ratio = code_kw_hits / max(len(raw_tokens), 1)

    # 9. stopword_ratio
    stop_hits = sum(1 for tok in raw_tokens if tok in STOPWORDS)
    stopword_ratio = stop_hits / max(len(raw_tokens), 1)

    # 10. article_fragment ("the beginning", "the End", "a way")
    article_fragment = 1.0 if (
        wc <= 2 and raw_tokens and raw_tokens[0] in {"the", "a", "an", "this", "that", "these", "those"}
    ) else 0.0

    # 11. proper_or_title_ratio
    content_words = [w for w in words if re.sub(r"[^a-zA-Z0-9]", "", w).lower() not in STOPWORDS]
    cap_hits = sum(1 for w in content_words if w and w[0].isupper())
    proper_or_title_ratio = cap_hits / max(len(content_words), 1)

    # 12. is_valid_acronym
    clean_upper = re.sub(r"[^A-Za-z0-9/]", "", t)
    is_valid_acronym = 1.0 if clean_upper in VALID_ACRONYMS else 0.0

    # 13. raw_identifier_like (camelCase, snake_case, pointer *head)
    raw_ident = 0.0
    if wc <= 2:
        for w in words:
            if "_" in w or w.startswith("*"):
                raw_ident = 1.0
            elif len(w) >= 4 and w[0].islower() and any(c.isupper() for c in w[1:]):
                raw_ident = 1.0

    # 14. short_var_name
    short_var = 1.0 if (wc == 1 and raw_tokens and raw_tokens[0] in SHORT_VAR_NAMES) else 0.0

    # 15. ocr_broken_token (e.g. "newNo de", "st ruct", random internal uppercase)
    ocr_broken = 0.0
    for w in words:
        letters = [c for c in w if c.isalpha()]
        if len(letters) >= 4 and letters[0].islower() and any(c.isupper() for c in letters[1:]):
            if wc >= 2:
                ocr_broken = 1.0
    if wc >= 2 and any(len(w) == 2 and w.islower() and w not in STOPWORDS and w not in {"io", "os", "ui", "ux", "ai", "ml", "db", "ip"} for w in words):
        ocr_broken = max(ocr_broken, 0.8)

    # 23. numeric_chrome_noise
    digits = sum(1 for c in t if c.isdigit())
    numeric_chrome = 1.0 if (
        (digits / max(clen, 1) >= 0.4 and clen <= 16)
        or lower.endswith((" am", " pm", "%", "°c", "°f"))
        or lower.startswith(("http://", "https://", "www.", "page ", "slide "))
    ) else 0.0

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
    ]


# Curated, multi-domain supervised training corpus: (text, label, context_kwargs)
# label = 1 (KEEP as graph concept node), label = 0 (DROP as code/noise/fragment/filler)
DATASET: List[Tuple[str, int, Dict[str, float]]] = [
    # --- POSITIVES: CS / DSA / Systems ---
    ("Linked List", 1, {"is_heading": 1.0, "mention_spread": 0.8, "tfidf_norm": 0.85, "focus_match": 1.0}),
    ("Insertion", 1, {"is_heading": 1.0, "rake_norm": 0.6, "tfidf_norm": 0.75, "focus_match": 1.0}),
    ("Node Structure", 1, {"has_definition": 1.0, "rake_norm": 0.7, "tfidf_norm": 0.8}),
    ("Dynamic Memory Allocation", 1, {"has_definition": 1.0, "rake_norm": 0.8, "tfidf_norm": 0.85}),
    ("List Traversal", 1, {"rake_norm": 0.7, "in_relation": 1.0, "tfidf_norm": 0.8, "focus_match": 1.0}),
    ("Insert at Beginning", 1, {"rake_norm": 0.7}),
    ("Insert at End", 1, {"rake_norm": 0.7}),
    ("Head Pointer", 1, {"has_definition": 1.0, "rake_norm": 0.6}),
    ("Binary Search Tree", 1, {"is_heading": 1.0, "rake_norm": 0.9}),
    ("Hash Table", 1, {"has_definition": 1.0, "mention_spread": 0.7}),
    ("Collision Resolution", 1, {"rake_norm": 0.75, "in_relation": 1.0}),
    ("Time Complexity", 1, {"rake_norm": 0.7, "mention_spread": 0.6}),
    ("Space Complexity", 1, {"rake_norm": 0.7}),
    ("Virtual Memory", 1, {"has_definition": 1.0, "is_heading": 1.0}),
    ("Page Table", 1, {"has_definition": 1.0, "rake_norm": 0.7}),
    ("Deadlock Prevention", 1, {"rake_norm": 0.8}),
    ("Context Switching", 1, {"rake_norm": 0.75, "in_relation": 1.0}),
    ("TCP Handshake", 1, {"rake_norm": 0.75}),
    ("HTTP", 1, {"mention_spread": 0.6}),
    ("SQL", 1, {"mention_spread": 0.6}),
    ("ACID Transactions", 1, {"has_definition": 1.0, "rake_norm": 0.85}),
    ("Garbage Collection", 1, {"has_definition": 1.0, "rake_norm": 0.8}),
    ("Stack Overflow", 1, {"rake_norm": 0.65}),
    ("Recursion", 1, {"is_heading": 1.0, "mention_spread": 0.7}),
    ("Dynamic Programming", 1, {"is_heading": 1.0, "rake_norm": 0.85}),
    ("Memoization", 1, {"has_definition": 1.0, "in_relation": 1.0}),
    ("Graph Traversal", 1, {"rake_norm": 0.75}),
    ("BFS", 1, {"in_relation": 1.0}),
    ("DFS", 1, {"in_relation": 1.0}),
    ("Pointers", 1, {"mention_spread": 0.6, "rake_norm": 0.55}),
    ("Memory Leak", 1, {"in_relation": 1.0, "rake_norm": 0.7}),
    ("Cache Locality", 1, {"rake_norm": 0.75}),
    ("Compiler Pipeline", 1, {"is_heading": 1.0}),
    ("Lexical Analysis", 1, {"has_definition": 1.0}),
    ("Abstract Syntax Tree", 1, {"has_definition": 1.0, "rake_norm": 0.9}),
    ("Load Balancing", 1, {"rake_norm": 0.75}),
    ("Microservices", 1, {"is_heading": 1.0, "mention_spread": 0.7}),
    ("Event-Driven Architecture", 1, {"rake_norm": 0.85}),
    ("REST API", 1, {"rake_norm": 0.7}),
    ("Database Indexing", 1, {"has_definition": 1.0, "rake_norm": 0.8}),

    # --- POSITIVES: AI / ML ---
    ("Transformers", 1, {"is_heading": 1.0, "mention_spread": 0.9}),
    ("Self-Attention", 1, {"has_definition": 1.0, "mention_spread": 0.85, "in_relation": 1.0}),
    ("Positional Encoding", 1, {"has_definition": 1.0, "rake_norm": 0.8}),
    ("Gradient Descent", 1, {"has_definition": 1.0, "rake_norm": 0.8}),
    ("Backpropagation", 1, {"is_heading": 1.0, "in_relation": 1.0}),
    ("Vanishing Gradients", 1, {"in_relation": 1.0, "rake_norm": 0.8}),
    ("Layer Normalization", 1, {"rake_norm": 0.8, "in_relation": 1.0}),
    ("FlashAttention", 1, {"rake_norm": 0.75, "in_relation": 1.0}),
    ("RNNs", 1, {"mention_spread": 0.7, "in_relation": 1.0}),
    ("Activation Functions", 1, {"is_heading": 1.0}),
    ("ReLU", 1, {"has_definition": 1.0}),
    ("Dropout Regularization", 1, {"rake_norm": 0.85}),
    ("Overfitting", 1, {"mention_spread": 0.7, "in_relation": 1.0}),
    ("Loss Function", 1, {"has_definition": 1.0}),
    ("Token Embeddings", 1, {"rake_norm": 0.75}),
    ("Fine-Tuning", 1, {"rake_norm": 0.65}),
    ("Reinforcement Learning", 1, {"is_heading": 1.0}),
    ("Reward Shaping", 1, {"rake_norm": 0.75}),
    ("Diffusion Models", 1, {"is_heading": 1.0}),
    ("Latent Space", 1, {"has_definition": 1.0}),

    # --- POSITIVES: Biology / Science / Economics / History ---
    ("Photosynthesis", 1, {"is_heading": 1.0, "mention_spread": 0.9}),
    ("Light Reactions", 1, {"is_heading": 1.0}),
    ("Calvin Cycle", 1, {"is_heading": 1.0, "mention_spread": 0.7}),
    ("Chlorophyll", 1, {"has_definition": 1.0}),
    ("Carbon Fixation", 1, {"has_definition": 1.0}),
    ("ATP Synthesis", 1, {"has_definition": 1.0}),
    ("Mitochondria", 1, {"has_definition": 1.0}),
    ("Cellular Respiration", 1, {"is_heading": 1.0}),
    ("DNA Replication", 1, {"is_heading": 1.0}),
    ("Natural Selection", 1, {"has_definition": 1.0, "mention_spread": 0.8}),
    ("Quantum Entanglement", 1, {"has_definition": 1.0}),
    ("Thermodynamics", 1, {"is_heading": 1.0}),
    ("Entropy", 1, {"has_definition": 1.0}),
    ("Supply and Demand", 1, {"is_heading": 1.0}),
    ("Monetary Policy", 1, {"has_definition": 1.0}),
    ("Inflation Rate", 1, {"rake_norm": 0.7}),
    ("Opportunity Cost", 1, {"has_definition": 1.0}),
    ("Industrial Revolution", 1, {"is_heading": 1.0}),
    ("Printing Press", 1, {"in_relation": 1.0}),
    ("Design Systems", 1, {"is_heading": 1.0}),
    ("Visual Hierarchy", 1, {"rake_norm": 0.75}),
    ("User Onboarding", 1, {"rake_norm": 0.7}),
    ("Product-Market Fit", 1, {"has_definition": 1.0}),
    ("Compound Interest", 1, {"has_definition": 1.0}),
    ("Cognitive Load", 1, {"has_definition": 1.0, "in_relation": 1.0}),
    ("Spaced Repetition", 1, {"has_definition": 1.0}),
    ("Active Recall", 1, {"has_definition": 1.0}),
    ("Working Memory", 1, {"rake_norm": 0.75}),
    ("Long-Term Potentiation", 1, {"rake_norm": 0.85}),
    ("Neuroplasticity", 1, {"has_definition": 1.0}),
    # Lowercase valid concepts (from prose)
    ("memory management", 1, {"rake_norm": 0.75, "mention_spread": 0.6}),
    ("cache coherence", 1, {"rake_norm": 0.75, "in_relation": 1.0}),
    ("gradient clipping", 1, {"rake_norm": 0.7, "in_relation": 1.0}),
    ("semantic search", 1, {"rake_norm": 0.75, "mention_spread": 0.5}),
    ("vector database", 1, {"rake_norm": 0.75, "has_definition": 1.0}),
    ("pointer arithmetic", 1, {"rake_norm": 0.7}),
    ("linked lists", 1, {"mention_spread": 0.7, "rake_norm": 0.65}),
    ("sorting algorithms", 1, {"rake_norm": 0.75, "mention_spread": 0.5}),
    ("hash collisions", 1, {"rake_norm": 0.7, "in_relation": 1.0}),
    ("query optimization", 1, {"rake_norm": 0.75}),

    # --- NEGATIVES: Raw C/C++/Python/JS/Java Code Lines (Exact screenshot failures!) ---
    ("#include <stdio.h>", 0, {"rake_norm": 0.4}),
    ("#include <stdlib.h>", 0, {"rake_norm": 0.4}),
    ("#include <iostream>", 0, {"rake_norm": 0.4}),
    ("int main() {", 0, {"rake_norm": 0.3}),
    ("struct node {", 0, {"rake_norm": 0.3}),
    ("int data", 0, {"rake_norm": 0.3}),
    ("int data;", 0, {"rake_norm": 0.3}),
    ("struct node *next", 0, {"rake_norm": 0.4}),
    ("struct node *next;", 0, {"rake_norm": 0.4}),
    ("struct node *head = malloc(sizeof(struct node));", 0, {"rake_norm": 0.5}),
    ("struct node *ptr = malloc(sizeof(struct node));", 0, {"rake_norm": 0.5}),
    ("struct node *newNode = malloc(sizeof(struct node));", 0, {"rake_norm": 0.5}),
    ("ptr = head", 0, {"rake_norm": 0.3}),
    ("ptr = ptr", 0, {"rake_norm": 0.2}),
    ("ptr = ptr->next;", 0, {"rake_norm": 0.3}),
    ("head = newNode;", 0, {"rake_norm": 0.3}),
    ("head = newNo de", 0, {"rake_norm": 0.3}),
    ("while (ptr != NULL) {", 0, {"rake_norm": 0.35}),
    ("while (ptr", 0, {"rake_norm": 0.2}),
    ("= NULL) {", 0, {"rake_norm": 0.1}),
    ("printf(\"%d \", ptr", 0, {"rake_norm": 0.25}),
    ("printf(\"%d\", ptr->data);", 0, {"rake_norm": 0.35}),
    ("return 0;", 0, {"rake_norm": 0.15}),
    ("free(ptr);", 0, {"rake_norm": 0.25}),
    ("for (int i = 0; i < n; i++) {", 0, {"rake_norm": 0.3}),
    ("if (head == NULL) return;", 0, {"rake_norm": 0.3}),
    ("def train_model(x, y):", 0, {"rake_norm": 0.4}),
    ("import numpy as np", 0, {"rake_norm": 0.4}),
    ("from typing import List", 0, {"rake_norm": 0.35}),
    ("const res = await fetch(url);", 0, {"rake_norm": 0.4}),
    ("let count = 0;", 0, {"rake_norm": 0.2}),
    ("console.log(result);", 0, {"rake_norm": 0.25}),
    ("public static void main(String[] args) {", 0, {"rake_norm": 0.4}),
    ("System.out.println(x);", 0, {"rake_norm": 0.3}),
    ("std::cout << x << std::endl;", 0, {"rake_norm": 0.3}),
    ("};", 0, {"rake_norm": 0.0}),
    ("}", 0, {"rake_norm": 0.0}),
    ("x = x + 1", 0, {"rake_norm": 0.1}),
    ("arr[i] = val;", 0, {"rake_norm": 0.2}),
    ("newNode->next = head;", 0, {"rake_norm": 0.35}),
    ("newNode->data = 42;", 0, {"rake_norm": 0.3}),

    # --- NEGATIVES: Raw Variable Names & Identifiers ---
    ("ptr", 0, {"mention_spread": 0.8, "rake_norm": 0.4}),
    ("newNode", 0, {"mention_spread": 0.6, "rake_norm": 0.4}),
    ("tmp", 0, {"rake_norm": 0.2}),
    ("curr", 0, {"rake_norm": 0.2}),
    ("idx", 0, {"rake_norm": 0.2}),
    ("val", 0, {"rake_norm": 0.2}),
    ("arr", 0, {"rake_norm": 0.2}),
    ("head_ptr", 0, {"rake_norm": 0.3}),
    ("node_cnt", 0, {"rake_norm": 0.3}),
    ("*head", 0, {"rake_norm": 0.3}),
    ("myList", 0, {"rake_norm": 0.3}),
    ("str", 0, {"rake_norm": 0.2}),
    ("len", 0, {"rake_norm": 0.2}),
    ("buf", 0, {"rake_norm": 0.2}),
    ("NULL", 0, {"rake_norm": 0.3}),
    ("sizeof", 0, {"rake_norm": 0.3}),

    # --- NEGATIVES: Vague Fragments, Filler, Truncated Sentences ---
    ("the beginning", 0, {"rake_norm": 0.25}),
    ("the End", 0, {"rake_norm": 0.25}),
    ("the Start", 0, {"rake_norm": 0.25}),
    ("the Top", 0, {"rake_norm": 0.25}),
    ("the Bottom", 0, {"rake_norm": 0.25}),
    ("the Rest", 0, {"rake_norm": 0.25}),
    ("the first", 0, {"rake_norm": 0.1}),
    ("a way", 0, {"rake_norm": 0.1}),
    ("this part", 0, {"rake_norm": 0.1}),
    ("in this video", 0, {"rake_norm": 0.15}),
    ("as shown above", 0, {"rake_norm": 0.15}),
    ("note that", 0, {"rake_norm": 0.1}),
    ("for example", 0, {"rake_norm": 0.1}),
    ("on the other hand", 0, {"rake_norm": 0.1}),
    ("in conclusion", 0, {"rake_norm": 0.1}),
    ("let us see how this works in practice today", 0, {"rake_norm": 0.2}),
    ("we can also do this very easily by just", 0, {"rake_norm": 0.15}),
    ("here is a simple example of what happens when", 0, {"rake_norm": 0.2}),
    ("it is important to remember that you should always", 0, {"rake_norm": 0.2}),
    ("something like this", 0, {"rake_norm": 0.1}),
    ("very important thing", 0, {"rake_norm": 0.15}),
    ("next step is", 0, {"rake_norm": 0.15}),
    ("see figure 2", 0, {"rake_norm": 0.15}),
    ("chapter 4", 0, {"rake_norm": 0.2}),

    # --- NEGATIVES: UI Chrome, Timestamps, OCR Garbage ---
    ("12:32 PM", 0, {"rake_norm": 0.1}),
    ("Wed 9 Dec 12:32 PM", 0, {"rake_norm": 0.1}),
    ("72%", 0, {"rake_norm": 0.05}),
    ("25°C", 0, {"rake_norm": 0.05}),
    ("3 / 15", 0, {"rake_norm": 0.05}),
    ("Page 12", 0, {"rake_norm": 0.1}),
    ("Slide 4", 0, {"rake_norm": 0.1}),
    ("https://example.com/docs", 0, {"rake_norm": 0.1}),
    ("0x7ffee4b2", 0, {"rake_norm": 0.1}),
    ("2026-12-09", 0, {"rake_norm": 0.1}),
    ("newNo de", 0, {"rake_norm": 0.2}),
    ("st ruct no de", 0, {"rake_norm": 0.2}),
    ("p tr -> ne xt", 0, {"rake_norm": 0.2}),
    ("12345", 0, {"rake_norm": 0.05}),
    # Hard negatives: code / fragments even if OCR promoted them to headings!
    ("#include <stdio.h>", 0, {"rake_norm": 0.4, "is_heading": 1.0, "tfidf_norm": 0.1}),
    ("#include <stdlib.h>", 0, {"rake_norm": 0.4, "is_heading": 1.0, "tfidf_norm": 0.1}),
    ("int main() {", 0, {"rake_norm": 0.3, "is_heading": 1.0, "tfidf_norm": 0.1}),
    ("while (ptr != NULL) {", 0, {"rake_norm": 0.35, "is_heading": 1.0, "tfidf_norm": 0.1}),
    ("the End", 0, {"rake_norm": 0.2, "is_heading": 1.0, "tfidf_norm": 0.1}),
    ("the beginning", 0, {"rake_norm": 0.2, "is_heading": 1.0, "tfidf_norm": 0.1}),
    ("© 2026 All Rights Reserved", 0, {"rake_norm": 0.15, "tfidf_norm": 0.05}),
]


def sigmoid(z: float) -> float:
    if z >= 0:
        return 1.0 / (1.0 + math.exp(-z))
    ez = math.exp(z)
    return ez / (1.0 + ez)


def dot(w: List[float], x: List[float]) -> float:
    return sum(a * b for a, b in zip(w, x))


def train_logistic_regression(
    samples: List[Tuple[List[float], int]],
    lr: float = 0.25,
    l2: float = 0.008,
    epochs: int = 1200,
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


def evaluate(w: List[float], samples: List[Tuple[List[float], int]], threshold: float = 0.5) -> Tuple[float, float, float, float]:
    tp = fp = tn = fn = 0
    for x, y in samples:
        pred = 1 if sigmoid(dot(w, x)) >= threshold else 0
        if pred == 1 and y == 1:
            tp += 1
        elif pred == 1 and y == 0:
            fp += 1
        elif pred == 0 and y == 0:
            tn += 1
        else:
            fn += 1
    acc = (tp + tn) / max(len(samples), 1)
    prec = tp / max(tp + fp, 1)
    rec = tp / max(tp + fn, 1)
    f1 = 2 * prec * rec / max(prec + rec, 1e-9)
    return acc, prec, rec, f1


def main() -> None:
    rng = random.Random(42)
    featurized = [(extract_features(text, **kw), label, text) for text, label, kw in DATASET]
    rng.shuffle(featurized)

    split = int(len(featurized) * 0.8)
    train_set = [(x, y) for x, y, _ in featurized[:split]]
    val_set = [(x, y) for x, y, _ in featurized[split:]]

    w_val = train_logistic_regression(train_set)
    tr_acc, tr_p, tr_r, tr_f1 = evaluate(w_val, train_set)
    va_acc, va_p, va_r, va_f1 = evaluate(w_val, val_set)
    print(f"Dataset size: {len(featurized)} ({sum(y for _, y, _ in featurized)} pos / {sum(1 - y for _, y, _ in featurized)} neg)")
    print(f"Train (80%): acc={tr_acc:.4f} prec={tr_p:.4f} rec={tr_r:.4f} F1={tr_f1:.4f}")
    print(f"Val   (20%): acc={va_acc:.4f} prec={va_p:.4f} rec={va_r:.4f} F1={va_f1:.4f}")

    # Inspect any validation mistakes
    for x, y, text in featurized[split:]:
        p = sigmoid(dot(w_val, x))
        if (p >= 0.5) != bool(y):
            print(f"  [VAL MISS] y={y} p={p:.3f} text={text!r}")

    # Refit on 100% of dataset for production embedded Rust weights
    full_set = [(x, y) for x, y, _ in featurized]
    w_full = train_logistic_regression(full_set)
    f_acc, f_p, f_r, f_f1 = evaluate(w_full, full_set)
    print(f"Full (100%): acc={f_acc:.4f} prec={f_p:.4f} rec={f_r:.4f} F1={f_f1:.4f}")

    print("\n// Trained Logistic Regression weights for src-tauri/src/ai/local_model.rs")
    print("pub const WEIGHTS: [f64; 24] = [")
    for name, val in zip(FEATURE_NAMES, w_full):
        print(f"    {val:+.6}, // {name}")
    print("];")


if __name__ == "__main__":
    main()
