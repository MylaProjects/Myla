# Control Flow &amp; Loops


Control flow in Myla uses standard curly-brace blocks (`{}`), making it easy to read and write if you already know JavaScript, C, or Rust.

## Conditional Statements (`if` / `else`)

Use `if`, `else if`, and `else` to branch execution based on boolean expressions or comparisons (`==`, `!=`, `<`, `<=`, `>`, `>=`):



```javascript
let score = 85;

if (score >= 90) {
    print("Grade: A");
} else if (score >= 80) {
    print("Grade: B");
} else {
    print("Keep practicing!");
}
```

Use ! to invert a condition:

```javascript 
let isPaused = false;

if (!isPaused) {
    print("Running");
}

```
## Loops (for and while)
### for Loops

Use for loops for index- or range-driven iteration where initialization, condition, and step updates are explicit:
```javascript
let total = 0;

for (let i = 0; i < 5; i++) {
    total += i;
}

print(total); // 10
```

You can combine for loops with if conditions to filter or collect values:

```javascript
let numbers = [];

for (let i = 0; i < 10; i++) {
    if (i < 5) {
        numbers.push(i);
    }
}

print(numbers); // [0, 1, 2, 3, 4]
```

### While Loops

Use while loops when you want to keep running as long as a condition remains true:
```javascript
let remaining = 3;

while (remaining > 0) {
    print(remaining);
    remaining--;
}

print("Liftoff!");
```
## Compiler Loop Fusion

During compilation (ast.rs), Myla detects several common loop and branch patterns and fuses them into specialized AST instructions to cut per-iteration overhead:

Scaled accumulation: sum += i * scale → AddScaledVar
Conditional array push: if (x < limit) { arr.push(x); } → IfLtPushVar
Simple range loops: Standard index-based for loops → ForRange

## Matching Braces & Syntax Errors

Every opening { must have a matching closing }. If you forget a brace on an if, else, for, or while block, Myla's line-aware error checker (error_cheaker) reports the exact line number and source snippet where the mismatch occurred:
```error
Syntax error on line 4: Unmatched opening brace '{'
     4 | if (score > 10) {
```