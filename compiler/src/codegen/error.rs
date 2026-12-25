#[derive(Debug)]
pub enum CodeGenError {
    MissingFieldName,
    MissingMessageName,
    MissingEnumName,
}

impl std::fmt::Display for CodeGenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingFieldName => write!(f, "missing field name in message"),
            Self::MissingMessageName => write!(f, "missing message name"),
            Self::MissingEnumName => write!(f, "missing enum name"),
        }
    }
}

impl std::error::Error for CodeGenError {}
