# Language Guide

Welcome to the **Myla** Language Guide! Myla is a lightweight, JavaScript-inspired scripting language built in Rust with a zero-copy lexer, a slot-based AST compiler, and built-in native drivers.

Use this guide as a quick map of Myla's core features, or jump straight into the chapter you need.

## A Quick Taste of Myla

```javascript
// Variables and strings
let name = "Myla";
let version = 0.2;

// First-class arrow functions
let greet = (target) => {
    return "Hello, " + target + "!";
};

// Passing a function as a callback
let run = (cb, value) => {
    return cb(value);
};

print(run(greet, name));

// Inline anonymous arrow function
print(() => {
    return "Running inline!";
});
```
