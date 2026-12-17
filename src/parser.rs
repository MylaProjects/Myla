use std::collections::HashMap;

use crate::error_cheaker::{
    build_line_starts, check_braces_with_lines, line_from_offset, MylaError,
};

pub fn strip_comments(contents: &str) -> String {
    contents
        .lines()
        .map(|line| match line.find("//") {
            Some(idx) => &line[..idx],
            None => line,
        })
        .collect::<Vec<&str>>()
        .join("\n")
}

pub fn tokenize_with_lines<'a>(contents: &'a str) -> (Vec<&'a str>, Vec<usize>) {
    let line_starts = build_line_starts(contents);
    let mut tokens = Vec::new();
    let mut lines = Vec::new();
    let mut start: Option<usize> = None;
    let mut in_quotes = false;
    let bytes = contents.as_bytes();
    let mut idx = 0;

    let mut push_tok = |tok: &'a str, byte_pos: usize, out_toks: &mut Vec<&'a str>, out_lines: &mut Vec<usize>| {
        out_toks.push(tok);
        out_lines.push(line_from_offset(&line_starts, byte_pos));
    };

    while idx < contents.len() {
        let ch = contents[idx..].chars().next().unwrap();
        let ch_len = ch.len_utf8();

        if in_quotes {
            if ch == '"' {
                in_quotes = false;
                let s = start.take().unwrap();
                push_tok(&contents[s..idx + ch_len], s, &mut tokens, &mut lines);
            }
            idx += ch_len;
        } else if ch == '"' {
            if let Some(s) = start.take() {
                push_tok(&contents[s..idx], s, &mut tokens, &mut lines);
            }
            in_quotes = true;
            start = Some(idx);
            idx += ch_len;
        } else if ch.is_whitespace() {
            if let Some(s) = start.take() {
                push_tok(&contents[s..idx], s, &mut tokens, &mut lines);
            }
            idx += ch_len;
        } else if idx + 1 < bytes.len()
            && matches!(
                &contents[idx..idx + 2],
                "==" | "!=" | "<=" | ">=" | "=>" | "++" | "--" | "+=" | "-=" | "*=" | "/="
            )
        {
            if let Some(s) = start.take() {
                push_tok(&contents[s..idx], s, &mut tokens, &mut lines);
            }
            push_tok(&contents[idx..idx + 2], idx, &mut tokens, &mut lines);
            idx += 2;
        } else if ch == '.' {
            let is_decimal = start.map_or(false, |s| {
                contents[s..idx].chars().all(|c| c.is_ascii_digit())
            }) && contents[idx + 1..]
                .chars()
                .next()
                .map_or(false, |c| c.is_ascii_digit());

            if !is_decimal {
                if let Some(s) = start.take() {
                    push_tok(&contents[s..idx], s, &mut tokens, &mut lines);
                }
                push_tok(&contents[idx..idx + ch_len], idx, &mut tokens, &mut lines);
            }
            idx += ch_len;
        } else if matches!(
            ch,
            '(' | ')'
                | '{'
                | '}'
                | '['
                | ']'
                | ','
                | ':'
                | ';'
                | '='
                | '<'
                | '>'
                | '+'
                | '-'
                | '*'
                | '/'
                | '!'
        ) {
            if let Some(s) = start.take() {
                push_tok(&contents[s..idx], s, &mut tokens, &mut lines);
            }
            push_tok(&contents[idx..idx + ch_len], idx, &mut tokens, &mut lines);
            idx += ch_len;
        } else {
            if start.is_none() {
                start = Some(idx);
            }
            idx += ch_len;
        }
    }

    if let Some(s) = start {
        push_tok(&contents[s..], s, &mut tokens, &mut lines);
    }

    (tokens, lines)
}

pub fn tokenize<'a>(contents: &'a str) -> Vec<&'a str> {
    tokenize_with_lines(contents).0
}

pub fn find_matched_braces_detailed(
    tokens: &[&str],
    token_lines: &[usize],
    source: Option<&str>,
) -> Result<HashMap<usize, usize>, MylaError> {
    check_braces_with_lines(tokens, token_lines, source)?;

    let mut stack = Vec::new();
    let mut pairs = HashMap::new();

    for (i, &token) in tokens.iter().enumerate() {
        let line = token_lines.get(i).copied().unwrap_or(1);
        if token == "{" {
            stack.push(i);
        } else if token == "}" {
            let open_idx = stack
                .pop()
                .ok_or_else(|| MylaError::syntax(line, "Unmatched closing brace '}'"))?;
            pairs.insert(open_idx, i);
        }
    }

    if let Some(open_idx) = stack.pop() {
        let line = token_lines.get(open_idx).copied().unwrap_or(1);
        return Err(MylaError::syntax(line, "Unmatched opening brace '{'"));
    }

    Ok(pairs)
}

pub fn find_matched_braces(tokens: &[&str]) -> Result<HashMap<usize, usize>, &'static str> {
    let mut stack = Vec::new();
    let mut pairs = HashMap::new();

    for (i, &token) in tokens.iter().enumerate() {
        if token == "{" {
            stack.push(i);
        } else if token == "}" {
            let open_idx = stack.pop().ok_or("Unmatched closing brace '}'")?;
            pairs.insert(open_idx, i);
        }
    }

    if !stack.is_empty() {
        return Err("Unmatched opening brace '{'");
    }

    Ok(pairs)
}