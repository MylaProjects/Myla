# Modules &amp; Drivers

Myla includes built-in native Rust drivers so scripts can handle math, file system access, system interaction, JSON data, and HTTP requests without external runtimes.

## Importing Modules

Use `import` to bring in modules or other `.myla` files:

```text
import "math";
import "json";
```
## Built-in Drivers
| Driver | Purpose | Typical Use Cases |
| --- | --- | --- |
| `math` | Math helpers and constants | Calculations, rounding, numeric helpers |
| `fs` | File system operations | Reading and writing files from scripts |
| `sys` | System and runtime helpers | Environment/CLI arguments (`args`), console input (`input`), system info |
| `json` | JSON parsing and serialization | Reading config files or API payloads |
| `http` | Outbound HTTP requests | Fetching data from web endpoints or APIs |

## `math`

Use math for numeric operations inside scripts:
```javascript
import "math";

let radius = 5;
print(radius);
```
fs

Use fs when a script needs to interact with files on disk:
```javascript
import "fs";

// Read or write files depending on your fs driver methods
```

## `sys`

Use sys for system-level helpers such as reading arguments (args) or prompting for console input (input):
```javascript
import "sys";

let name = sys.input("Enter your name: ");
print("Hello, " + name + "!");

if (sys.args.len() > 0) {
    print("First argument: " + sys.args[0]);
}

```
## `json` and `http`

Combine the `http` and `json` drivers when working with web endpoints and structured data payloads.

### Fetching and Parsing JSON

Use `http` to send a request and `json` to decode the response body into a Myla object or array:

```text
import "http";
import "json";

let res = http.get("[https://example.com/api/status](https://example.com/api/status)");

if (res.status == 200) {
    let data = json.parse(res.body);
    print("Service: " + data.service);
    print("Healthy: " + data.ok);
} else {
    print("Request failed with status: " + res.status);
}


