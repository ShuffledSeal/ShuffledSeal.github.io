use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreError {
    pub message: String,
}

impl CoreError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl Display for CoreError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CoreError {}

impl From<serde_json::Error> for CoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::new(format!("invalid JSON: {value}"))
    }
}

impl From<csv::Error> for CoreError {
    fn from(value: csv::Error) -> Self {
        Self::new(format!("invalid CSV: {value}"))
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;
