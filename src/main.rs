use std::collections::HashMap;
use std::env;
use std::fs;
use std::process;

// ==========================================
// 1. ZERO-COPY PARSER
// ==========================================

fn tokenize<'a>(contents: &'a str) -> Vec<&'a str> {
    let mut tokens = Vec::new();
    let mut start: Option<usize> = None;
    let mut in_quotes = false;

    for (idx, ch) in contents.char_indices() {
        if in_quotes {
            if ch == '"' {
                in_quotes = false;
                let s = start.take().unwrap();
                tokens.push(&contents[s..=idx]);
            }
        } else if ch == '"' {
            if let Some(s) = start.take() {
                tokens.push(&contents[s..idx]);
            }
            in_quotes = true;
            start = Some(idx);
        } else if ch.is_whitespace() || ch == ',' {
            if let Some(s) = start.take() {
                tokens.push(&contents[s..idx]);
            }
        } else if matches!(ch, '(' | ')' | '{' | '}' | ';') {
            if let Some(s) = start.take() {
                tokens.push(&contents[s..idx]);
            }
            tokens.push(&contents[idx..=idx]);
        } else if start.is_none() {
            start = Some(idx);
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
// 2. ZERO-COPY INTERPRETER
// ==========================================

#[derive(Clone, Copy)]
struct FunctionDef<'a> {
    params: &'a [&'a str],
    body: &'a [&'a str],
}

fn resolve_value<'a>(token: &'a str, variables: &HashMap<&'a str, &'a str>) -> &'a str {
    if let Some(&val) = variables.get(token) {
        val
    } else {
        token.trim_matches('"')
    }
}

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
    variables: &mut HashMap<&'a str, &'a str>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) {
    if stmt.is_empty() {
        return;
    }

    match stmt[0] {
        "let" | "const" => {
            if stmt.len() >= 4 && stmt[2] == "=" {
                let name = stmt[1];
                let value = resolve_value(stmt[3], variables);
                variables.insert(name, value);
            }
        }
        "print" => {
            let args = extract_paren_slice(stmt);
            for (idx, &arg) in args.iter().enumerate() {
                if idx > 0 {
                    print!(" ");
                }
                print!("{}", resolve_value(arg, variables));
            }
            println!();
        }
        func_name => {
            if stmt.len() >= 3 && stmt[1] == "(" {
                let call_args = extract_paren_slice(stmt);
                if let Some(&func) = functions.get(func_name) {
                    
                    let mut previous_bindings: Vec<(&'a str, Option<&'a str>)> =
                        Vec::with_capacity(func.params.len());

                    for (&param, &arg) in func.params.iter().zip(call_args.iter()) {
                        let resolved = resolve_value(arg, variables);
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
            println!("Unknown command or function call: {}", func_name);
        }
    }
}

fn execute_block<'a>(
    header: &'a [&'a str],
    body: &'a [&'a str],
    variables: &mut HashMap<&'a str, &'a str>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) {
    if header.is_empty() {
        return;
    }

    match header[0] {
        "if" => {
            if header.len() >= 3 && header[2] == "true" {
                let inner_braces = find_matched_braces(body).unwrap();
                interpret(body, &inner_braces, variables, functions);
            }
        }
        "function" => {
            if header.len() >= 2 {
                let params = extract_paren_slice(header);
                functions.insert(header[1], FunctionDef { params, body });
            }
        }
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
    variables: &mut HashMap<&'a str, &'a str>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) {
    let mut i = 0;
    let mut start = 0;

    while i < tokens.len() {
        if tokens[i] == ";" {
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
// 3. CLI 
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
