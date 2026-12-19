# REPL &amp; Error Reporting

Myla includes an interactive Read-Eval-Print Loop (REPL), a token inspector, and line-numbered syntax diagnostics to help you test snippets and pinpoint issues quickly.

## Using the Interactive REPL

Start the REPL by running `myla` without a script path:

```bash
myla
```
## CLI Commands & Flags

| Command | Description |
| --- | --- |
| `myla` | Start the interactive REPL |
| `myla <file.myla>` | Run a Myla script file |
| `myla <file.myla> [args...]` | Run a script and pass arguments via `sys.args` |
| `myla -t` / `myla --tokens` | Start the REPL with token output enabled |
| `myla -t <file.myla>` | Print the token stream before executing the script |
| `myla --help` | Show CLI usage and available options |

## REPL Dot Commands

| Command | Description |
| --- | --- |
| `.help` | Show available REPL commands |
| `.vars` | List variables currently defined in the session |
| `.clear` | Clear session variables and state |
| `.exit` | Exit the REPL (`exit`, `quit`, or `Ctrl+D` also exit) |
