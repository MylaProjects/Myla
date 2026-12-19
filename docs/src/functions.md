# Functions &amp; Arrow Functions
Defining Arrow Functions

Myla uses => syntax to define functions, which you can bind to variables with let or const:
```javascript
let greet = (name) => {
    return "Hello, " + name + "!";
};

print(greet("World")); // Hello, World!

Functions can accept zero, one, or multiple parameters:

let add = (a, b) => {
    return a + b;
};

let ping = () => {
    return "pong";
};

print(add(4, 6)); // 10
print(ping());    // pong
```
### Return Values

Use return to send a computed result back to the caller:

```javascript
let square = (n) => {
    return n * n;
};

let area = square(5);
print(area); // 25
```

### First-Class Functions & Callbacks

Arrow functions are first-class values in Myla, so you can store them in variables, pass them as arguments into other functions, or write them inline:

```javascript
let apply = (fn, value) => {
    return fn(value);
};

let double = (x) => {
    return x * 2;
};

print(apply(double, 7)); // 14

print(apply((x) => {
    return x + 1;
}, 7)); // 8
```

### Practical Notes
Keep functions focused on one clear task and return early when possible.
When passing callbacks into helper functions, test small inputs first in the REPL or with myla -t if you want to verify how parameters and braces tokenize.
