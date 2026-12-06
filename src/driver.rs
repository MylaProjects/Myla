use std::collections::HashMap;

use crate::interpreter::Value;

/// Signature every native Rust driver function must match.
pub type NativeFnPtr = for<'a> fn(&[Value<'a>]) -> Result<Value<'a>, String>;

/// Trait developers implement to build a built-in safe Myla driver.
pub trait MylaDriver {
    fn name(&self) -> &'static str;
    fn register(&self, module: &mut HashMap<String, Value<'static>>);
}

/// Safe driver loader (resolves registered safe drivers without `unsafe` FFI).
pub fn load_external_driver<'a>(_name: &str) -> Option<HashMap<String, Value<'a>>> {
    None
}
