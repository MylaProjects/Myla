<img width="200" height="200" alt="Rectangle 1" src="https://github.com/user-attachments/assets/3711e436-0cf5-44dc-adea-633ed79154b7" />

# Myla
Myla (.myla) is a lightweight, JavaScript-inspired scripting language with a zero-copy interpreter written in Rust. Designed for simplicity, fast startup, and minimal memory overhead, Myla pairs familiar modern JS syntax—such as let/const bindings and arrow functions—with Rust's memory-safe, zero-allocation execution model.
# Install 
```shell
(command -v cargo >/dev/null 2>&1 || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y) && ([ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env" || true) && cargo install --git https://github.com/MylaProjects/Myla && cargo install --git https://github.com/MylaProjects/Calvin
```

this will install rust and cargo, plus myla & calvin as calvin needs cargo to complies drivers and to complie myla's binaries.
# Hello World 
`print("Hello World Maya");`

