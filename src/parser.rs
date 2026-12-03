use std::collections::HashMap;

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

pub fn tokenize<'a>(contents: &'a str) -> Vec<&'a str> {
    let mut tokens = Vec::new();
    let mut start: Option<usize> = None;
    let mut in_quotes = false;
    let bytes = contents.as_bytes();
    let mut idx = 0;

    while idx < contents.len() {
        let ch = contents[idx..].chars().next().unwrap();
        let ch_len = ch.len_utf8();

        if in_quotes {
            if ch == '"' {
                in_quotes = false;
                let s = start.take().unwrap();
                tokens.push(&contents[s..idx + ch_len]);
            }
            idx += ch_len;
        } else if ch == '"' {
            if let Some(s) = start.take() {
                tokens.push(&contents[s..idx]);
            }
            in_quotes = true;
            start = Some(idx);
            idx += ch_len;
        } else if ch.is_whitespace() {
            if let Some(s) = start.take() {
                tokens.push(&contents[s..idx]);
            }
            idx += ch_len;
        } else if idx + 1 < bytes.len()
            && matches!(
                &contents[idx..idx + 2],
                "==" | "!=" | "<=" | ">=" | "=>" | "++" | "--" | "+=" | "-=" | "*=" | "/="
            )
        {
            if let Some(s) = start.take() {
                tokens.push(&contents[s..idx]);
            }
            tokens.push(&contents[idx..idx + 2]);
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
                    tokens.push(&contents[s..idx]);
                }
                tokens.push(&contents[idx..idx + ch_len]);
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
                tokens.push(&contents[s..idx]);
            }
            tokens.push(&contents[idx..idx + ch_len]);
            idx += ch_len;
        } else {
            if start.is_none() {
                start = Some(idx);
            }
            idx += ch_len;
        }
    }

    if let Some(s) = start {
        tokens.push(&contents[s..]);
    }

    tokens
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
