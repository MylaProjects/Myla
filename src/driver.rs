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
    let n = args.first().and_then(|v| v.as_number()).ok_or("math.sqrt expects a number")?;
    Ok(Value::Number(n.sqrt()))
}

fn math_pow<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let base = args.first().and_then(|v| v.as_number()).ok_or("math.pow expects (base, exp)")?;
    let exp = args.get(1).and_then(|v| v.as_number()).ok_or("math.pow expects (base, exp)")?;
    Ok(Value::Number(base.powf(exp)))
}

fn math_abs<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let n = args.first().and_then(|v| v.as_number()).ok_or("math.abs expects a number")?;
    Ok(Value::Number(n.abs()))
}

fn math_floor<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let n = args.first().and_then(|v| v.as_number()).ok_or("math.floor expects a number")?;
    Ok(Value::Number(n.floor()))
}

fn math_ceil<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let n = args.first().and_then(|v| v.as_number()).ok_or("math.ceil expects a number")?;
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
    let path = args.first().ok_or("fs.read expects a file path")?.to_string();
    let content = fs::read_to_string(&path).map_err(|e| format!("Failed to read '{}': {}", path, e))?;
    Ok(Value::Text(Cow::Owned(content)))
}

fn fs_write<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args.first().ok_or("fs.write expects (path, content)")?.to_string();
    let content = args.get(1).ok_or("fs.write expects (path, content)")?.to_string();
    fs::write(&path, content).map_err(|e| format!("Failed to write '{}': {}", path, e))?;
    Ok(Value::Bool(true))
}

fn fs_exists<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args.first().ok_or("fs.exists expects a path")?.to_string();
    Ok(Value::Bool(std::path::Path::new(&path).exists()))
}

fn fs_remove<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args.first().ok_or("fs.remove expects a file path")?.to_string();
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
    let key = args.first().ok_or("sys.env expects a variable name")?.to_string();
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
    m.insert("arch".to_string(), Value::Text(Cow::Borrowed(env::consts::ARCH)));
    m.insert("env".to_string(), Value::NativeFn(sys_env));
    m.insert("cwd".to_string(), Value::NativeFn(sys_cwd));
    m.insert("now".to_string(), Value::NativeFn(sys_now));
    m
}

/// Safe driver loader: resolves built-in safe drivers by name.
pub fn load_external_driver<'a>(name: &str) -> Option<HashMap<String, Value<'a>>> {
    match name {
        "math" => Some(build_math_driver()),
        "fs" => Some(build_fs_driver()),
        "sys" => Some(build_sys_driver()),
        _ => None,
    }
}
