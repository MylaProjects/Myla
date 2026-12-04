use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;

use crate::interpreter::Value;

/// Signature every native Rust driver function must match.
pub type NativeFnPtr = for<'a> fn(&[Value<'a>]) -> Result<Value<'a>, String>;

/// Trait for building pluggable Myla drivers (e.g. `fs`, `sqlite`, `http`, `json`).
pub trait MylaDriver {
    /// Module name used in `import("<name>")`
    fn name(&self) -> &'static str;

    /// Populate the module's exported functions and constants
    fn register(&self, module: &mut HashMap<String, Value<'static>>);
}

/// Registry holding all installed native drivers
pub struct DriverRegistry {
    drivers: HashMap<String, HashMap<String, Value<'static>>>,
}

impl DriverRegistry {
    pub fn new() -> Self {
        Self {
            drivers: HashMap::new(),
        }
    }

    pub fn register_driver<D: MylaDriver>(&mut self, driver: D) {
        let mut exports = HashMap::new();
        driver.register(&mut exports);
        self.drivers.insert(driver.name().to_string(), exports);
    }

    pub fn get_module<'a>(&self, name: &str) -> Option<HashMap<String, Value<'a>>> {
        self.drivers.get(name).map(|static_map| {
            static_map
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
    }
}

// =========================================================
// EXAMPLE DRIVER: `fs` (File System API for Myla)
// =========================================================

pub struct FsDriver;

impl MylaDriver for FsDriver {
    fn name(&self) -> &'static str {
        "fs"
    }

    fn register(&self, module: &mut HashMap<String, Value<'static>>) {
        module.insert("read".to_string(), Value::NativeFn(fs_read));
        module.insert("write".to_string(), Value::NativeFn(fs_write));
        module.insert("exists".to_string(), Value::NativeFn(fs_exists));
        module.insert("remove".to_string(), Value::NativeFn(fs_remove));
    }
}

fn fs_read<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args
        .first()
        .ok_or("fs.read(path) expects 1 argument")?
        .to_string();
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("fs.read('{}') failed: {}", path, e))?;
    Ok(Value::Text(Cow::Owned(content)))
}

fn fs_write<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    if args.len() < 2 {
        return Err("fs.write(path, data) expects 2 arguments".to_string());
    }
    let path = args[0].to_string();
    let data = args[1].to_string();
    fs::write(&path, data)
        .map_err(|e| format!("fs.write('{}') failed: {}", path, e))?;
    Ok(Value::Bool(true))
}

fn fs_exists<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args
        .first()
        .ok_or("fs.exists(path) expects 1 argument")?
        .to_string();
    Ok(Value::Bool(std::path::Path::new(&path).exists()))
}

fn fs_remove<'a>(args: &[Value<'a>]) -> Result<Value<'a>, String> {
    let path = args
        .first()
        .ok_or("fs.remove(path) expects 1 argument")?
        .to_string();
    fs::remove_file(&path)
        .map_err(|e| format!("fs.remove('{}') failed: {}", path, e))?;
    Ok(Value::Bool(true))
}
