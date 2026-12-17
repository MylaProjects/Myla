use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::process;

use crate::interpreter::{self, FunctionDef, Value};
use crate::parser;

pub struct CliConfig {
    pub file_path: Option<String>,
    pub show_tokens: bool,
}

pub fn print_help() {
    println!(" 
                    █   █ █   █ █      ███  
                    ██ ██  █ █  █     █   █ 
                    █ █ █   █   █     █████ 
                    █   █   █   █     █   █ 
                    █   █   █   █████ █   █ 
                    ");
    println!("Myla Programming Language v0.2.0");
    println!();
    println!("USAGE:");
    println!("    myla                  Start interactive REPL");
    println!("    myla <file.myla>      Run a .myla script file");
    println!();
    println!("OPTIONS:");
    println!("    -t, --tokens          Print parsed tokens before running");
    println!("    -h, --help            Show this help message");
    println!("    -v, --version         Show version information");
}

pub fn parse_args() -> CliConfig {
    let args: Vec<String> = env::args().skip(1).collect();

    let mut file_path: Option<String> = None;
    let mut show_tokens = false;

    for arg in &args {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                process::exit(0);
            }
            "-v" | "--version" => {
                println!(" 
                    █   █ █   █ █      ███  
                    ██ ██  █ █  █     █   █ 
                    █ █ █   █   █     █████ 
                    █   █   █   █     █   █ 
                    █   █   █   █████ █   █ 
                    ");
                println!("myla 0.2.0");
                process::exit(0);
            }
            "-t" | "--tokens" => {
                println!(" 
                    █   █ █   █ █      ███  
                    ██ ██  █ █  █     █   █ 
                    █ █ █   █   █     █████ 
                    █   █   █   █     █   █ 
                    █   █   █   █████ █   █ 
                    ");
                show_tokens = true;
            }
            other if other.starts_with('-') => {
                println!(" 
                    █   █ █   █ █      ███  
                    ██ ██  █ █  █     █   █ 
                    █ █ █   █   █     █████ 
                    █   █   █   █     █   █ 
                    █   █   █   █████ █   █ 
                    ");
                eprintln!("Error: Unknown option '{}'\n", other);
                print_help();
                process::exit(1);
            }
            path => {
                file_path = Some(path.to_string());
            }
        }
    }

    CliConfig {
        file_path,
        show_tokens,
    }
}

fn run_repl(show_tokens: bool) {
    println!(" 
                    █   █ █   █ █      ███  
                    ██ ██  █ █  █     █   █ 
                    █ █ █   █   █     █████ 
                    █   █   █   █     █   █ 
                    █   █   █   █████ █   █ 
         ");
    println!("Myla v0.3.0 Interactive REPL");
    println!("Type Myla code, or .help / .vars / .clear / .exit");
    println!();

    let mut variables: HashMap<&'static str, Value<'static>> = HashMap::new();
    let mut functions: HashMap<&'static str, FunctionDef<'static>> = HashMap::new();
    let mut buffer = String::new();
    let stdin = io::stdin();

    loop {
        if buffer.is_empty() {
            print!("myla> ");
        } else {
            print!("  ... ");
        }
        io::stdout().flush().unwrap();

        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) => {
                println!();
                break;
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("Input error: {}", e);
                break;
            }
        }

        let trimmed = line.trim();

        if buffer.is_empty() {
            match trimmed {
                "" => continue,
                ".exit" | "exit" | "quit" => break,
                ".help" => {
                    println!(" 
                    █   █ █   █ █      ███  
                    ██ ██  █ █  █     █   █ 
                    █ █ █   █   █     █████ 
                    █   █   █   █     █   █ 
                    █   █   █   █████ █   █ 
                    ");
                    println!("REPL Commands:");
                    println!("  .vars     Show all defined variables");
                    println!("  .clear    Clear all variables and functions");
                    println!("  .exit     Exit the REPL (or press Ctrl+D)");
                    continue;
                }
                ".vars" => {
                    if variables.is_empty() {
                        println!("(no variables defined)");
                    } else {
                        for (k, v) in &variables {
                            println!("  {} = {}", k, v);
                        }
                    }
                    continue;
                }
                ".clear" => {
                    variables.clear();
                    functions.clear();
                    println!("Cleared environment.");
                    continue;
                }
                _ => {}
            }
        }

        buffer.push_str(&line);

        let open_braces = buffer.matches('{').count();
        let close_braces = buffer.matches('}').count();
        if open_braces > close_braces {
            continue;
        }

        let mut ready_source = buffer.trim().to_string();
        if !ready_source.ends_with(';') && !ready_source.ends_with('}') {
            ready_source.push(';');
        }
        buffer.clear();

        let cleaned = parser::strip_comments(&ready_source);
        if cleaned.trim().is_empty() {
            continue;
        }

        let static_source: &'static str = Box::leak(cleaned.into_boxed_str());
        let (tok_vec, tok_lines) = parser::tokenize_with_lines(static_source);
        let tokens: &'static [&'static str] = Box::leak(tok_vec.into_boxed_slice());

        if show_tokens {
            println!("Tokens: {:?}", tokens);
        }

        let brace_pairs = match parser::find_matched_braces_detailed(
            tokens,
            &tok_lines,
            Some(static_source),
        ) {
            Ok(pairs) => pairs,
            Err(e) => {
                eprintln!("{}", e);
                continue;
            }
        };

        interpreter::interpret(tokens, &brace_pairs, &mut variables, &mut functions);
    }
}

pub fn run() {
    let config = parse_args();

    let path = match config.file_path {
        Some(p) => p,
        None => {
            run_repl(config.show_tokens);
            return;
        }
    };

    let raw_contents = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error reading '{}': {}", path, e);
            process::exit(1);
        }
    };

    let contents = parser::strip_comments(&raw_contents);
    let (tokens, token_lines) = parser::tokenize_with_lines(&contents);

    if config.show_tokens {
        println!("Tokens: {:?}", tokens);
    }

    let brace_pairs = match parser::find_matched_braces_detailed(
        &tokens,
        &token_lines,
        Some(&raw_contents),
    ) {
        Ok(pairs) => pairs,
        Err(e) => {
            eprintln!("In '{}': {}", path, e);
            process::exit(1);
        }
    };

    let mut variables = HashMap::new();
    let mut functions = HashMap::new();

    interpreter::interpret(&tokens, &brace_pairs, &mut variables, &mut functions);
}