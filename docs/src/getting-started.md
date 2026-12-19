# Getting Started

Myla is a lightweight scripting language written in Rust with a slot-based AST compiler, an interactive REPL, file execution, module imports, and built-in drivers (`math`, `fs`, `sys`, `json`, and `http`).

## Installing Myla

### From a Local Clone
Open a terminal in your Myla project folder and install the `myla` binary with Cargo:

```bash
(command -v cargo >/dev/null 2>&1 || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y) && ([ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env" || true) && cargo install --git https://github.com/MylaProjects/Myla && cargo install --git https://github.com
```

##