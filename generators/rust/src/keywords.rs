//! Names that need care in Rust.

/// Whether `r#` can be put in front of the name.
pub fn is_legal_raw_identifier(name: &str) -> bool {
    // `new` is not a keyword, but would collide with the method.
    !matches!(name, "crate" | "self" | "super" | "Self" | "_" | "new")
}

const KEYWORDS: [&str; 53] = [
    "as",
    "break",
    "const",
    "continue",
    "else",
    "enum",
    "extern",
    "false",
    "fn",
    "for",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "pub",
    "ref",
    "return",
    "static",
    "struct",
    "super",
    "trait",
    "true",
    "type",
    "unsafe",
    "use",
    "where",
    "while",
    "async",
    "await",
    "dyn",
    "abstract",
    "become",
    "box",
    "do",
    "final",
    "macro",
    "override",
    "priv",
    "typeof",
    "unsized",
    "virtual",
    "yield",
    "try",
    "gen",
    "macro_rules",
    "union",
    "safe",
    "raw",
];

pub fn is_keyword(name: &str) -> bool {
    KEYWORDS.contains(&name)
}
