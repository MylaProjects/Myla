use std::borrow::Cow;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};


use crate::interpreter::Value;

/// Signature every native Rust driver function must match.
pub type NativeFnPtr = for<'a> fn(&[Value<'a>]) -> Result<Value<'a>, String>;

/// Trait developers implement to build a built-in safe Myla driver.
pub trait MylaDriver {
    fn name(&self) -> &'static str;
    fn register(&self, module: &mut HashMap<String, Value<'static>>);
}

// ==========================================
// 1. Built-in `math` Driver
// ==========================================
fn math_sqrt<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let n = args
        .first()
        .and_then(|v| v.as_number())
        .ok_or("math.sqrt expects a number")?;
    Ok(Value::Number(n.sqrt()))
}

fn math_pow<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let base = args
        .first()
        .and_then(|v| v.as_number())
        .ok_or("math.pow expects (base, exp)")?;
    let exp = args
        .get(1)
        .and_then(|v| v.as_number())
        .ok_or("math.pow expects (base, exp)")?;
    Ok(Value::Number(base.powf(exp)))
}

fn math_abs<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let n = args
        .first()
        .and_then(|v| v.as_number())
        .ok_or("math.abs expects a number")?;
    Ok(Value::Number(n.abs()))
}

fn math_floor<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let n = args
        .first()
        .and_then(|v| v.as_number())
        .ok_or("math.floor expects a number")?;
    Ok(Value::Number(n.floor()))
}

fn math_ceil<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let n = args
        .first()
        .and_then(|v| v.as_number())
        .ok_or("math.ceil expects a number")?;
    Ok(Value::Number(n.ceil()))
}

fn build_math_driver<'a>() -> HashMap<String, Value<'a>> {
    let mut m = HashMap::new();
    m.insert("PI".to_string(), Value::Number(std::f64::consts::PI));
    m.insert("E".to_string(), Value::Number(std::f64::consts::E));
    m.insert("sqrt".to_string(), Value::NativeFn(math_sqrt));
    m.insert("pow".to_string(), Value::NativeFn(math_pow));
    m.insert("abs".to_string(), Value::NativeFn(math_abs));
    m.insert("floor".to_string(), Value::NativeFn(math_floor));
    m.insert("ceil".to_string(), Value::NativeFn(math_ceil));
    m
}

// ==========================================
// 2. Built-in `fs` (File System) Driver
// ==========================================
fn fs_read<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args
        .first()
        .ok_or("fs.read expects a file path")?
        .to_string();
    let content =
        fs::read_to_string(&path).map_err(|e| format!("Failed to read '{}': {}", path, e))?;
    Ok(Value::Text(Cow::Owned(content)))
}

fn fs_write<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args
        .first()
        .ok_or("fs.write expects (path, content)")?
        .to_string();
    let content = args
        .get(1)
        .ok_or("fs.write expects (path, content)")?
        .to_string();
    fs::write(&path, content).map_err(|e| format!("Failed to write '{}': {}", path, e))?;
    Ok(Value::Bool(true))
}

fn fs_exists<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args
        .first()
        .ok_or("fs.exists expects a path")?
        .to_string();
    Ok(Value::Bool(std::path::Path::new(&path).exists()))
}

fn fs_remove<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args
        .first()
        .ok_or("fs.remove expects a file path")?
        .to_string();
    fs::remove_file(&path).map_err(|e| format!("Failed to remove '{}': {}", path, e))?;
    Ok(Value::Bool(true))
}

fn build_fs_driver<'a>() -> HashMap<String, Value<'a>> {
    let mut m = HashMap::new();
    m.insert("read".to_string(), Value::NativeFn(fs_read));
    m.insert("write".to_string(), Value::NativeFn(fs_write));
    m.insert("exists".to_string(), Value::NativeFn(fs_exists));
    m.insert("remove".to_string(), Value::NativeFn(fs_remove));
    m
}

// ==========================================
// 3. Built-in `sys` (System & Env) Driver
// ==========================================
fn sys_env<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let key = args
        .first()
        .ok_or("sys.env expects a variable name")?
        .to_string();
    Ok(Value::Text(Cow::Owned(env::var(&key).unwrap_or_default())))
}

fn sys_cwd<'a>(_args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let dir = env::current_dir()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .into_owned();
    Ok(Value::Text(Cow::Owned(dir)))
}

fn sys_now<'a>(_args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs_f64();
    Ok(Value::Number(secs))
}

fn build_sys_driver<'a>() -> HashMap<String, Value<'a>> {
    let mut m = HashMap::new();
    m.insert("os".to_string(), Value::Text(Cow::Borrowed(env::consts::OS)));
    m.insert(
        "arch".to_string(),
        Value::Text(Cow::Borrowed(env::consts::ARCH)),
    );
    m.insert("env".to_string(), Value::NativeFn(sys_env));
    m.insert("cwd".to_string(), Value::NativeFn(sys_cwd));
    m.insert("now".to_string(), Value::NativeFn(sys_now));
    m
}

// ==========================================
// 4. Built-in `json` Driver
// ==========================================
fn value_to_json<'a>(val: &Value<'a>) -> String {
    match val {
        Value::Undefined => "null".to_string(),
        Value::Number(n) => {
            if n.fract() == 0.0 {
                format!("{}", *n as i64)
            } else {
                format!("{}", n)
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Text(s) => {
            let escaped = s
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
                .replace('\t', "\\t");
            format!("\"{}\"", escaped)
        }
        Value::Array(items) => {
            let inner: Vec<String> = items.iter().map(value_to_json).collect();
            format!("[{}]", inner.join(","))
        }
        Value::Object(map) => {
            let inner: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("\"{}\":{}", k.replace('"', "\\\""), value_to_json(v)))
                .collect();
            format!("{{{}}}", inner.join(","))
        }
        Value::Func(_) | Value::NativeFn(_) => "\"[Function]\"".to_string(),
    }
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn new(input: &str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_value<'a>(&mut self) -> Result<Value<'a>, String> {
        self.skip_ws();
        let ch = *self.chars.get(self.pos).ok_or("Unexpected end of JSON")?;
        match ch {
            '"' => Ok(Value::Text(Cow::Owned(self.parse_string()?))),
            '{' => self.parse_object(),
            '[' => self.parse_array(),
            't' => {
                self.expect_literal("true")?;
                Ok(Value::Bool(true))
            }
            'f' => {
                self.expect_literal("false")?;
                Ok(Value::Bool(false))
            }
            'n' => {
                self.expect_literal("null")?;
                Ok(Value::Text(Cow::Borrowed("null")))
            }
            c if c.is_ascii_digit() || c == '-' => self.parse_number(),
            other => Err(format!("Unexpected JSON token '{}'", other)),
        }
    }

    fn expect_literal(&mut self, lit: &str) -> Result<(), String> {
        for expected in lit.chars() {
            if self.chars.get(self.pos) != Some(&expected) {
                return Err(format!("Expected '{}'", lit));
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            self.pos += 1;
            if ch == '"' {
                return Ok(out);
            }
            if ch == '\\' {
                let esc = *self.chars.get(self.pos).ok_or("Unterminated escape")?;
                self.pos += 1;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            } else {
                out.push(ch);
            }
        }
        Err("Unterminated JSON string".to_string())
    }

    fn parse_number<'a>(&mut self) -> Result<Value<'a>, String> {
        let start = self.pos;
        while self.pos < self.chars.len()
            && (self.chars[self.pos].is_ascii_digit()
                || matches!(self.chars[self.pos], '-' | '+' | '.' | 'e' | 'E'))
        {
            self.pos += 1;
        }
        let num_str: String = self.chars[start..self.pos].iter().collect();
        let num: f64 = num_str
            .parse()
            .map_err(|_| format!("Invalid JSON number '{}'", num_str))?;
        Ok(Value::Number(num))
    }

    fn parse_array<'a>(&mut self) -> Result<Value<'a>, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.chars.get(self.pos) == Some(&']') {

self.pos += 1;
return Ok(Value::Array(items));
}
loop {
items.push(self.parse_value()?);
self.skip_ws();
match self.chars.get(self.pos) {
Some(&',') => self.pos += 1,
Some(&']') => {
self.pos += 1;
return Ok(Value::Array(items));
}
_ => return Err("Expected ',' or ']' in JSON array".to_string()),
}
}
}
fn parse_object<'a>(&mut self) -> Result<Value<'a>, String> {
self.pos += 1;
let mut map = HashMap::new();
self.skip_ws();
if self.chars.get(self.pos) == Some(&'}') {
self.pos += 1;
return Ok(Value::Object(map));
}
loop {
self.skip_ws();
if self.chars.get(self.pos) != Some(&'"') {
return Err("Expected string key in JSON object".to_string());
}
let key = self.parse_string()?;
self.skip_ws();
if self.chars.get(self.pos) != Some(&':') {
return Err("Expected ':' after JSON key".to_string());
}
self.pos += 1;
let val = self.parse_value()?;
map.insert(key, val);
self.skip_ws();
match self.chars.get(self.pos) {
Some(&',') => self.pos += 1,
Some(&'}') => {
self.pos += 1;
return Ok(Value::Object(map));
}
_ => return Err("Expected ',' or '}' in JSON object".to_string()),
}
}
}
}
fn json_stringify<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
let val = args.first().ok_or("json.stringify expects a value")?;
Ok(Value::Text(Cow::Owned(value_to_json(val))))
}
fn json_parse<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
let raw = args
.first()
.ok_or("json.parse expects a JSON string")?
.to_string();
let mut parser = JsonParser::new(&raw);
parser.parse_value()
}
fn build_json_driver<'a>() -> HashMap<String, Value<'a>> {
let mut m = HashMap::new();
m.insert("stringify".to_string(), Value::NativeFn(json_stringify));
m.insert("parse".to_string(), Value::NativeFn(json_parse));
m
}
// ==========================================
// Built-in `http` Driver (HTTP & HTTPS via ureq)
// ==========================================
fn build_http_response<'a>(
    mut response: ureq::http::Response<ureq::Body>,
) -> Result<Value<'a>, String> {
    let status_code = response.status().as_u16() as f64;
    let body_text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Failed to read HTTP body: {}", e))?;

    let mut result: HashMap<String, Value<'a>> = HashMap::new();
    result.insert("status".to_string(), Value::Number(status_code));
    result.insert("body".to_string(), Value::Text(Cow::Owned(body_text)));
    Ok(Value::Object(result))
}

fn http_get<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let url = args.first().ok_or("http.get expects a URL")?.to_string();
    let response = ureq::get(&url)
        .header("User-Agent", "Myla/0.4.0")
        .call()
        .map_err(|e| format!("HTTP GET failed: {}", e))?;

    build_http_response(response)
}

fn http_post<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let url = args
        .first()
        .ok_or("http.post expects (url, body)")?
        .to_string();
    let payload = args.get(1).map(|v| v.to_string()).unwrap_or_default();

    let response = ureq::post(&url)
        .header("User-Agent", "Myla/0.4.0")
        .header("Content-Type", "application/json")
        .send(payload.as_bytes())
        .map_err(|e| format!("HTTP POST failed: {}", e))?;

    build_http_response(response)
}

fn build_http_driver<'a>() -> HashMap<String, Value<'a>> {
    let mut m: HashMap<String, Value<'a>> = HashMap::new();
    m.insert("get".to_string(), Value::NativeFn(http_get));
    m.insert("post".to_string(), Value::NativeFn(http_post));
    m
}

/// Safe driver loader: resolves built-in safe drivers by name.
pub fn load_external_driver<'a>(name: &str) -> Option<HashMap<String, Value<'a>>> {
match name {
"math" => Some(build_math_driver()),
"fs" => Some(build_fs_driver()),
"sys" => Some(build_sys_driver()),
"json" => Some(build_json_driver()),
"http" => Some(build_http_driver()),
_ => None,
}
}