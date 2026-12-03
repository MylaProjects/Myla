use std::collections::HashMap;
use std::env;
use std::fs;
use std::process;

use crate::interpreter;
use crate::parser;

pub struct CliConfig {
    pub file_path: String,
    pub show_tokens: bool,
}

pub fn print_help() {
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

pub fn parse_args() -> CliConfig {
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
                process::exit(0);
            }
            "-v" | "--version" => {
                println!("myla 0.1.0");
                process::exit(0);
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

    let file_path = match file_path {
        Some(p) => p,
        None => {
            eprintln!("Error: No .myla file provided.\n");
            print_help();
            process::exit(1);
        }
    };

    CliConfig {
        file_path,
        show_tokens,
    }
}

pub fn run() {
    let config = parse_args();

    let raw_contents = match fs::read_to_string(&config.file_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error reading '{}': {}", config.file_path, e);
            process::exit(1);
        }
    };

    let contents = parser::strip_comments(&raw_contents);
    let tokens = parser::tokenize(&contents);

    if config.show_tokens {
        println!("Tokens: {:?}", tokens);
    }

    let brace_pairs = match parser::find_matched_braces(&tokens) {
        Ok(pairs) => pairs,
        Err(e) => {
            eprintln!("Syntax error in '{}': {}", config.file_path, e);
            process::exit(1);
        }
    };

    let mut variables = HashMap::new();
    let mut functions = HashMap::new();

    interpreter::interpret(&tokens, &brace_pairs, &mut variables, &mut functions);
}
