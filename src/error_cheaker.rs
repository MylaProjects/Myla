use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Syntax,
    Compile,
    Runtime,
    Driver,
    Import,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::Syntax => write!(f, "Syntax error"),
            ErrorKind::Compile => write!(f, "Compile error"),
            ErrorKind::Runtime => write!(f, "Runtime error"),
            ErrorKind::Driver => write!(f, "Driver error"),
            ErrorKind::Import => write!(f, "Import error"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MylaError {
    pub kind: ErrorKind,
    pub line: usize,
    pub message: String,
    pub source_line: Option<String>,
}

impl MylaError {
    pub fn new(kind: ErrorKind, line: usize, message: impl Into<String>) -> Self {
        Self {
            kind,
            line: line.max(1),
            message: message.into(),
            source_line: None,
        }
    }

    pub fn with_source(mut self, source: &str) -> Self {
        if let Some(line_text) = source.lines().nth(self.line.saturating_sub(1)) {
            self.source_line = Some(line_text.to_string());
        }
        self
    }

    pub fn syntax(line: usize, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Syntax, line, message)
    }

    pub fn compile(line: usize, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Compile, line, message)
    }

    pub fn runtime(line: usize, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Runtime, line, message)
    }

    pub fn driver(line: usize, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Driver, line, message)
    }

    pub fn import(line: usize, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Import, line, message)
    }
}

impl fmt::Display for MylaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} on line {}: {}", self.kind, self.line, self.message)?;
        if let Some(ref src) = self.source_line {
            write!(f, "\n  {:>4} | {}", self.line, src.trim_end())?;
        }
        Ok(())
    }
}

impl std::error::Error for MylaError {}

/// Computes 0-based byte offsets where each 1-based line begins.
pub fn build_line_starts(source: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (idx, byte) in source.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(idx + 1);
        }
    }
    starts
}

/// Converts a byte offset in `source` to a 1-based line number.
pub fn line_from_offset(line_starts: &[usize], byte_offset: usize) -> usize {
    match line_starts.binary_search(&byte_offset) {
        Ok(line_idx) => line_idx + 1,
        Err(insert_idx) => insert_idx.max(1),
    }
}

/// Checks for common token/brace issues and returns a detailed `MylaError`.
pub fn check_braces_with_lines(
    tokens: &[&str],
    token_lines: &[usize],
    source: Option<&str>,
) -> Result<(), MylaError> {
    let mut stack: Vec<usize> = Vec::new();

    for (i, &tok) in tokens.iter().enumerate() {
        let line = token_lines.get(i).copied().unwrap_or(1);
        if tok == "{" {
            stack.push(line);
        } else if tok == "}" && stack.pop().is_none() {
            let mut err = MylaError::syntax(line, "Unmatched closing brace '}'");
            if let Some(src) = source {
                err = err.with_source(src);
            }
            return Err(err);
        }
    }

    if let Some(open_line) = stack.pop() {
        let mut err = MylaError::syntax(open_line, "Unmatched opening brace '{'");
        if let Some(src) = source {
            err = err.with_source(src);
        }
        return Err(err);
    }

    Ok(())
}