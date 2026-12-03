use std::borrow::Cow;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::process;

// ==========================================
// 1. ZERO-COPY TOKENIZER
// ==========================================

fn tokenize<'a>(contents: &'a str) -> Vec<&'a str> {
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
        } else if ch.is_whitespace() || ch == ',' {
            if let Some(s) = start.take() {
                tokens.push(&contents[s..idx]);
            }
            idx += ch_len;
        } else if idx + 1 < bytes.len()
            && matches!(
                &contents[idx..idx + 2],
                "==" | "!=" | "<=" | ">=" | "=>" | "++" | "--"
            )
        {
            if let Some(s) = start.take() {
                tokens.push(&contents[s..idx]);
            }
            tokens.push(&contents[idx..idx + 2]);
            idx += 2;
        } else if matches!(
            ch,
            '(' | ')' | '{' | '}' | ';' | '=' | '<' | '>' | '+' | '-' | '*' | '/' | '!'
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

fn find_matched_braces(tokens: &[&str]) -> Result<HashMap<usize, usize>, &'static str> {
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

// ==========================================
// 2. EXPRESSION & BOOLEAN EVALUATOR
// ==========================================

#[derive(Clone, Copy)]
struct FunctionDef<'a> {
    params: &'a [&'a str],
    body: &'a [&'a str],
}

// `Cow<'a, str>` keeps literals/existing variables zero-copy (`Borrowed`),
// and only allocates a `String` (`Owned`) when math/concatenation computes a new value.
fn resolve_atom<'a>(token: &'a str, variables: &HashMap<&'a str, Cow<'a, str>>) -> Cow<'a, str> {
    if let Some(val) = variables.get(token) {
        val.clone()
    } else {
        Cow::Borrowed(token.trim_matches('"'))
    }
}

fn eval_expr<'a>(expr: &[&'a str], variables: &HashMap<&'a str, Cow<'a, str>>) -> Cow<'a, str> {
    if expr.is_empty() {
        return Cow::Borrowed("");
    }
    if expr.len() == 1 {
        return resolve_atom(expr[0], variables);
    }

    // Handle binary operations like `a + b`, `x * 2`, `"Hi " + name`
    if expr.len() == 3 {
        let left = resolve_atom(expr[0], variables);
        let op = expr[1];
        let right = resolve_atom(expr[2], variables);

        if let (Ok(l_num), Ok(r_num)) = (left.parse::<f64>(), right.parse::<f64>()) {
            let res = match op {
                "+" => l_num + r_num,
                "-" => l_num - r_num,
                "*" => l_num * r_num,
                "/" => l_num / r_num,
                _ => return Cow::Owned(format!("{}{}{}", left, op, right)),
            };
            // Print clean integers when there's no decimal part (e.g. `5` instead of `5.0`)
            return if res.fract() == 0.0 {
                Cow::Owned((res as i64).to_string())
            } else {
                Cow::Owned(res.to_string())
            };
        } else if op == "+" {
            return Cow::Owned(format!("{}{}", left, right));
        }
    }

    resolve_atom(expr[0], variables)
}

fn eval_bool<'a>(cond: &[&'a str], variables: &HashMap<&'a str, Cow<'a, str>>) -> bool {
    if cond.is_empty() {
        return false;
    }

    // Single boolean variable or literal: `if (true)`, `if (isReady)`
    if cond.len() == 1 {
        let val = resolve_atom(cond[0], variables);
        return match val.as_ref() {
            "true" => true,
            "false" | "0" | "" => false,
            _ => true,
        };
    }

    // Negation: `if (!done)`
    if cond.len() == 2 && cond[0] == "!" {
        return !eval_bool(&cond[1..], variables);
    }

    // Comparisons: `x < 5`, `a == b`, `count >= 10`
    if cond.len() == 3 {
        let left = resolve_atom(cond[0], variables);
        let op = cond[1];
        let right = resolve_atom(cond[2], variables);

        if let (Ok(l_num), Ok(r_num)) = (left.parse::<f64>(), right.parse::<f64>()) {
            return match op {
                "==" => l_num == r_num,
                "!=" => l_num != r_num,
                "<" => l_num < r_num,
                ">" => l_num > r_num,
                "<=" => l_num <= r_num,
                ">=" => l_num >= r_num,
                _ => false,
            };
        } else {
            return match op {
                "==" => left == right,
                "!=" => left != right,
                _ => false,
            };
        }
    }

    false
}

// ==========================================
// 3. INTERPRETER
// ==========================================

fn extract_paren_slice<'a>(slice: &'a [&'a str]) -> &'a [&'a str] {
    let open = slice.iter().position(|&t| t == "(");
    let close = slice.iter().rposition(|&t| t == ")");
    match (open, close) {
        (Some(o), Some(c)) if o < c => &slice[o + 1..c],
        _ => &[],
    }
}

fn execute_statement<'a>(
    stmt: &'a [&'a str],
    variables: &mut HashMap<&'a str, Cow<'a, str>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) {
    if stmt.is_empty() {
        return;
    }

    match stmt[0] {
        // Variable declaration: `let x = 5;` or `let x = a + b;`
        "let" | "const" => {
            if stmt.len() >= 4 && stmt[2] == "=" {
                let name = stmt[1];
                let value = eval_expr(&stmt[3..], variables);
                variables.insert(name, value);
            }
        }
        // Print built-in: `print("Count:", i);`
        "print" => {
            let args = extract_paren_slice(stmt);
            for (idx, &arg) in args.iter().enumerate() {
                if idx > 0 {
                    print!(" ");
                }
                print!("{}", resolve_atom(arg, variables));
            }
            println!();
        }
        first => {
            // Reassignment: `x = x + 1;`
            if stmt.len() >= 3 && stmt[1] == "=" {
                let value = eval_expr(&stmt[2..], variables);
                variables.insert(first, value);
                return;
            }
            // Increment / Decrement shorthand: `i++;` or `i--;`
            if stmt.len() == 2 && (stmt[1] == "++" || stmt[1] == "--") {
                if let Some(val) = variables.get(first) {
                    if let Ok(num) = val.parse::<i64>() {
                        let next = if stmt[1] == "++" { num + 1 } else { num - 1 };
                        variables.insert(first, Cow::Owned(next.to_string()));
                    }
                }
                return;
            }
            // Function call: `greet("Myla");`
            if stmt.len() >= 3 && stmt[1] == "(" {
                let call_args = extract_paren_slice(stmt);
                if let Some(&func) = functions.get(first) {
                    let mut previous_bindings = Vec::with_capacity(func.params.len());

                    for (&param, &arg) in func.params.iter().zip(call_args.iter()) {
                        let resolved = resolve_atom(arg, variables);
                        let old_val = variables.insert(param, resolved);
                        previous_bindings.push((param, old_val));
                    }

                    let inner_braces = find_matched_braces(func.body).unwrap();
                    interpret(func.body, &inner_braces, variables, functions);

                    for (param, old_val) in previous_bindings {
                        match old_val {
                            Some(v) => {
                                variables.insert(param, v);
                            }
                            None => {
                                variables.remove(param);
                            }
                        }
                    }
                    return;
                }
            }
            println!("Unknown command or function call: {}", first);
        }
    }
}

fn execute_block<'a>(
    header: &'a [&'a str],
    body: &'a [&'a str],
    variables: &mut HashMap<&'a str, Cow<'a, str>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) {
    if header.is_empty() {
        return;
    }

    match header[0] {
        // if (boolean_expr) { ... }
        "if" => {
            let cond = extract_paren_slice(header);
            if eval_bool(cond, variables) {
                let inner_braces = find_matched_braces(body).unwrap();
                interpret(body, &inner_braces, variables, functions);
            }
        }
        // while (boolean_expr) { ... }
        "while" => {
            let cond = extract_paren_slice(header);
            let inner_braces = find_matched_braces(body).unwrap();
            while eval_bool(cond, variables) {
                interpret(body, &inner_braces, variables, functions);
            }
        }
        // for (let i = 0; i < 5; i++) { ... }
        "for" => {
            let inside = extract_paren_slice(header);
            let parts: Vec<&[&'a str]> = inside.split(|&t| t == ";").collect();
            if parts.len() == 3 {
                let init = parts[0];
                let cond = parts[1];
                let step = parts[2];

                execute_statement(init, variables, functions);

                let inner_braces = find_matched_braces(body).unwrap();
                while eval_bool(cond, variables) {
                    interpret(body, &inner_braces, variables, functions);
                    execute_statement(step, variables, functions);
                }
            } else {
                println!("Syntax error in 'for' header: expected 3 parts separated by ';'");
            }
        }
        // Arrow functions only: `const foo = (a, b) => { ... }` or `let foo = () => { ... }`
        "const" | "let" => {
            if header.len() >= 4 && header[2] == "=" && header.last() == Some(&"=>") {
                let params = extract_paren_slice(header);
                functions.insert(header[1], FunctionDef { params, body });
            } else {
                println!("Unknown block: {:?}", header);
            }
        }
        other => {
            println!("Unknown block: {}", other);
        }
    }
}

fn interpret<'a>(
tokens: &'a [&'a str],
brace_pairs: &HashMap<usize, usize>,
variables: &mut HashMap<&'a str, Cow<'a, str>>,
functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) {
let mut i = 0;
let mut start = 0;
while i < tokens.len() {
// Skip everything inside (...) when scanning top-level tokens so ; inside for (...; ...; ...) doesn't split early!
if tokens[i] == "(" {
let mut depth = 1;
i += 1;
while i < tokens.len() && depth > 0 {
if tokens[i] == "(" {
depth += 1;
} else if tokens[i] == ")" {
depth -= 1;
}
i += 1;
}
} else if tokens[i] == ";" {
let stmt = &tokens[start..i];
execute_statement(stmt, variables, functions);
i += 1;
start = i;
} else if tokens[i] == "{" {
let close_idx = brace_pairs[&i];
let header = &tokens[start..i];
let body = &tokens[i + 1..close_idx];
execute_block(header, body, variables, functions);
i = close_idx + 1;
if i < tokens.len() && tokens[i] == ";" {
i += 1;
}
start = i;
} else {
i += 1;
}
}
}
// ==========================================
// 4. CLI ENTRY POINT
// ==========================================
fn print_help() {
println!("Myla Programming Language v0.1.0");
println!();
println!("USAGE:");
println!("    myla <file.myla> [OPTIONS]");
println!();
println!("OPTIONS:");
println!("    -t, --tokens     Print parsed tokens before running");
println!("    -h, --help       Show this help message");
println!("    -v, --version    Show version information");
}
fn main() {
let args: Vec<String> = env::args().skip(1).collect();

if args.is_empty() {
print_help();
process::exit(1);
}
let mut file_path: Option<String> = None;

let mut show_tokens = false;
for arg in &args {
match arg.as_str() {
"-h" | "--help" => {
print_help();
return;
}
"-v" | "--version" => {
println!("myla 0.1.0");
return;
}
"-t" | "--tokens" => {
show_tokens = true;
}
other if other.starts_with('-') => {
eprintln!("Error: Unknown option '{}'\n", other);
print_help();
process::exit(1);
}
path => {
file_path = Some(path.to_string());
}
}
}
let path = match file_path {
Some(p) => p,
None => {
eprintln!("Error: No .myla file provided.\n");
print_help();
process::exit(1);
}
};
let contents = match fs::read_to_string(&path) {
Ok(c) => c,
Err(e) => {
eprintln!("Error reading '{}': {}", path, e);
process::exit(1);
}
};
let tokens = tokenize(&contents);
if show_tokens {
println!("Tokens: {:?}", tokens);
}
let brace_pairs = match find_matched_braces(&tokens) {
Ok(pairs) => pairs,
Err(e) => {
eprintln!("Syntax error in '{}': {}", path, e);
process::exit(1);
}
};
let mut variables = HashMap::new();
let mut functions = HashMap::new();
interpret(&tokens, &brace_pairs, &mut variables, &mut functions);
}