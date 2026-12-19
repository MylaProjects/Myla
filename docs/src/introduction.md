# Introduction


**Myla** (`.myla`) is a lightweight, JavaScript-inspired scripting language built in Rust for fast startup, low memory overhead, and straightforward scripting. It combines familiar syntax—such as `let`/`const` bindings, control flow, arrays, objects, and arrow functions (`() => {}`)—with Rust's memory safety and high-efficiency execution model.

## Core Design & Architecture

* **Zero-copy tokenization & low-overhead execution:** Lexing slices directly from source text where possible, while a slot-based AST compiler maps variable names to numeric slots (`usize`) and fuses common patterns to avoid repetitive lookup overhead during execution.
* **Built-in drivers out of the box:** Comes with native Rust drivers—including `math`, `fs`, `sys`, `json`, and `http`—so scripts can handle file I/O, JSON parsing, math helpers, and web requests without heavy external runtimes.
* **Interactive REPL and CLI:** Runs `.myla` script files from the command line or opens an interactive REPL with session commands (`.help`, `.vars`, `.clear`, `.exit`) and optional token inspection (`-t` / `--tokens`).
* **Line-aware error reporting:** Tracks source lines through `error_cheaker.rs` and parser checks so syntax and brace errors point to where problems occur rather than failing silently or vaguely.

## Where It Fits Best

Myla is well suited for quick automation scripts, tooling experiments, learning how interpreters and compilers work in Rust, and embedding lightweight scripting into Rust applications. Whether you are testing an idea in the REPL, running a `.myla` script from the terminal, or trying snippets in the browser playground, it aims to stay approachable while giving you native Rust power underneath.
