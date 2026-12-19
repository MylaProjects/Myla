# Variables &amp; Data Types

Myla uses familiar, JavaScript-inspired syntax for storing and working with data. Under the hood, Myla's slot-based AST compiler maps variable names to numeric slot indices (`usize`) at compile time, avoiding repeated hash map lookups while your script runs.

## Declaring Variables

Use `let` or `const` to declare variables:

```javascript
let name = "Myla";
let count = 10;
const pi = 3.14159;
```

You can update let bindings later in your script:

```javascript
let score = 0;
score = score + 10;
score += 5;
print(score); // 15
```

While const  binding can't be update later in your script:

```javascript
const score = 0;
```
```javascript
score = score + 10;
score += 5;
```
```javascript
print(score); // 15
```

## Primitive Data Types

Myla supports standard primitive values:

Numbers — Integers and floating-point values (42, 3.14, -7).<br>
Strings — Text enclosed in double quotes ("Hello, Myla!"). <br>
Booleans — true and false values used in conditions and loops.<br>

```javascript
let age = 20;
let price = 9.99;
let language = "Myla";
let isFast = true;

```
## Arrays

Store ordered collections of values inside square brackets ([]):

```javascript 
let items = ["rust", "myla", "scripts"];
print(items[0]); // rust

items.push("repl");
print(items.len()); // 4
```

## Objects

Group key-value pairs inside curly braces ({}):

```javascript
let project = {
    name: "Myla",
    extension: ".myla",
    fast: true
};

print(project.name);
```