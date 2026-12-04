use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::driver::{DriverRegistry, FsDriver, NativeFnPtr};
use crate::parser::{find_matched_braces, strip_comments, tokenize};

#[derive(Clone)]
pub enum Value<'a> {
    Number(f64),
    Bool(bool),
    Text(Cow<'a, str>),
    Array(Vec<Value<'a>>),
    Object(HashMap<String, Value<'a>>),
    Func(FunctionDef<'a>),
    NativeFn(NativeFnPtr),
}

impl<'a> fmt::Debug for Value<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(n) => write!(f, "Number({})", n),
            Value::Bool(b) => write!(f, "Bool({})", b),
            Value::Text(s) => write!(f, "Text({:?})", s),
            Value::Array(a) => write!(f, "Array({:?})", a),
            Value::Object(o) => write!(f, "Object({:?})", o),
            Value::Func(_) => write!(f, "Func"),
            Value::NativeFn(_) => write!(f, "NativeFn"),
        }
    }
}

impl<'a> fmt::Display for Value<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(n) => {
                if n.fract() == 0.0 {
                    write!(f, "{}", *n as i64)
                } else {
                    write!(f, "{}", n)
                }
            }
            Value::Bool(b) => write!(f, "{}", b),
            Value::Text(s) => write!(f, "{}", s),
            Value::Array(items) => {
                write!(f, "[")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", item)?;
                }
                write!(f, "]")
            }
            Value::Object(map) => {
                write!(f, "{{ ")?;
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}: {}", k, v)?;
                }
                write!(f, " }}")
            }
            Value::Func(_) => write!(f, "[Function]"),
            Value::NativeFn(_) => write!(f, "[NativeFunction]"),
        }
    }
}

impl<'a> Value<'a> {
    fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Value::Text(s) => s.parse::<f64>().ok(),
            Value::Array(_) | Value::Object(_) | Value::Func(_) | Value::NativeFn(_) => None,
        }
    }

    fn is_truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0 && !n.is_nan(),
            Value::Text(s) => !s.is_empty() && s != "false" && s != "0",
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
            Value::Func(_) | Value::NativeFn(_) => true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FunctionDef<'a> {
    pub params: &'a [&'a str],
    pub body: &'a [&'a str],
}

fn default_drivers() -> DriverRegistry {
    let mut registry = DriverRegistry::new();
    registry.register_driver(FsDriver);
    registry
}

fn resolve_import_path(specifier: &str) -> Option<PathBuf> {
    let direct = Path::new(specifier);
    if direct.is_file() {
        return Some(direct.to_path_buf());
    }

    let with_ext = PathBuf::from(format!("{}.myla", specifier));
    if with_ext.is_file() {
        return Some(with_ext);
    }

    let pkg_index = PathBuf::from(format!("myla_modules/{}/index.myla", specifier));
    if pkg_index.is_file() {
        return Some(pkg_index);
    }

    let pkg_named = PathBuf::from(format!("myla_modules/{}/{}.myla", specifier, specifier));
    if pkg_named.is_file() {
        return Some(pkg_named);
    }

    None
}

fn run_module<'a>(specifier: &str) -> HashMap<String, Value<'a>> {
    let path = match resolve_import_path(specifier) {
        Some(p) => p,
        None => {
            eprintln!("Import error: Cannot find module or package '{}'", specifier);
            return HashMap::new();
        }
    };

    let raw = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Import error reading '{}': {}", path.display(), e);
            return HashMap::new();
        }
    };

    let cleaned: &'a str = Box::leak(strip_comments(&raw).into_boxed_str());
    let mod_tokens: &'a [&'a str] = Box::leak(tokenize(cleaned).into_boxed_slice());
    let brace_pairs = match find_matched_braces(mod_tokens) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Syntax error in imported '{}': {}", path.display(), e);
            return HashMap::new();
        }
    };

    let mut mod_vars: HashMap<&'a str, Value<'a>> = HashMap::new();
    let mut mod_funcs: HashMap<&'a str, FunctionDef<'a>> = HashMap::new();
    let mut public_items: HashMap<String, Value<'a>> = HashMap::new();

    interpret_module(
        mod_tokens,
        &brace_pairs,
        &mut mod_vars,
        &mut mod_funcs,
        &mut public_items,
    );

    public_items
}

fn split_by_top_level_comma<'a>(slice: &'a [&'a str]) -> Vec<&'a [&'a str]> {
    let mut parts = Vec::new();
    let mut depth_paren = 0;
    let mut depth_bracket = 0;
    let mut depth_brace = 0;
    let mut start = 0;

    for (i, &tok) in slice.iter().enumerate() {
        match tok {
            "(" => depth_paren += 1,
            ")" => depth_paren -= 1,
            "[" => depth_bracket += 1,
            "]" => depth_bracket -= 1,
            "{" => depth_brace += 1,
            "}" => depth_brace -= 1,
            "," if depth_paren == 0 && depth_bracket == 0 && depth_brace == 0 => {
                if start < i {
                    parts.push(&slice[start..i]);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < slice.len() {
        parts.push(&slice[start..]);
    }
    parts
}

fn extract_delimited_slice<'a>(
    slice: &'a [&'a str],
    open_tok: &str,
    close_tok: &str,
) -> &'a [&'a str] {
    let mut depth = 0;
    let mut open_idx = None;
    for (i, &tok) in slice.iter().enumerate() {
        if tok == open_tok {
            if depth == 0 {
                open_idx = Some(i);
            }
            depth += 1;
        } else if tok == close_tok {
            depth -= 1;
            if depth == 0 {
                if let Some(o) = open_idx {
                    return &slice[o + 1..i];
                }
            }
        }
    }
    &[]
}

fn is_wrapped_in_parens(expr: &[&str]) -> bool {
    if expr.len() < 2 || expr.first() != Some(&"(") || expr.last() != Some(&")") {
        return false;
    }
    let mut depth = 0;
    for (i, &tok) in expr.iter().enumerate() {
        if tok == "(" {
            depth += 1;
        } else if tok == ")" {
            depth -= 1;
            if depth == 0 && i < expr.len() - 1 {
                return false;
            }
        }
    }
    depth == 0
}

fn find_top_level_op(expr: &[&str], ops: &[&str]) -> Option<usize> {
    let mut depth_paren = 0;
    let mut depth_bracket = 0;
    let mut depth_brace = 0;
    for i in (0..expr.len()).rev() {
        match expr[i] {
            ")" => depth_paren += 1,
            "(" => depth_paren -= 1,
            "]" => depth_bracket += 1,
            "[" => depth_bracket -= 1,
            "}" => depth_brace += 1,
            "{" => depth_brace -= 1,
            tok if depth_paren == 0
                && depth_bracket == 0
                && depth_brace == 0
                && ops.contains(&tok) =>
            {
                return Some(i);
            }
            _ => {}
        }
    }
    None
}

fn resolve_atom<'a>(token: &'a str, variables: &HashMap<&'a str, Value<'a>>) -> Value<'a> {
    if let Some(val) = variables.get(token) {
        return val.clone();
    }
    if token == "true" {
        return Value::Bool(true);
    }
    if token == "false" {
        return Value::Bool(false);
    }
    if token.starts_with('"') && token.ends_with('"') && token.len() >= 2 {
        return Value::Text(Cow::Borrowed(&token[1..token.len() - 1]));
    }
    if let Ok(num) = token.parse::<f64>() {
        return Value::Number(num);
    }
    Value::Text(Cow::Borrowed(token))
}

fn invoke_function_def<'a>(
    func: FunctionDef<'a>,
    raw_args_slice: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Option<Value<'a>> {
    let arg_slices = split_by_top_level_comma(raw_args_slice);

    let mut previous_bindings = Vec::with_capacity(func.params.len());
    for (&param, arg_slice) in func.params.iter().zip(arg_slices.iter()) {
        let resolved = eval_expr(arg_slice, variables, functions, public_items);
        let old_val = variables.insert(param, resolved);
        previous_bindings.push((param, old_val));
    }

    let inner_braces = find_matched_braces(func.body).unwrap();
    let return_val =
        interpret_module(func.body, &inner_braces, variables, functions, public_items);

    for (param, old_val) in previous_bindings {
        match old_val {
            Some(v) => {
                variables.insert(param, v);
            }
            None => {
                variables.remove(param);
            }
        }
    }

    return_val
}

fn invoke_native_fn<'a>(
    native_fn: NativeFnPtr,
    raw_args_slice: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Value<'a> {
    let evaluated_args: Vec<Value<'a>> = split_by_top_level_comma(raw_args_slice)
        .into_iter()
        .map(|arg_slice| eval_expr(arg_slice, variables, functions, public_items))
        .collect();

    match native_fn(&evaluated_args) {
        Ok(val) => val,
        Err(err) => {
            eprintln!("Driver error: {}", err);
            Value::Text(Cow::Borrowed("undefined"))
        }
    }
}

fn eval_expr<'a>(
    expr: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Value<'a> {
    if expr.is_empty() {
        return Value::Text(Cow::Borrowed(""));
    }

    if is_wrapped_in_parens(expr) {
        return eval_expr(&expr[1..expr.len() - 1], variables, functions, public_items);
    }

    if let Some(op_idx) = find_top_level_op(expr, &["+", "-"])
        .or_else(|| find_top_level_op(expr, &["*", "/"]))
    {
        if op_idx > 0 && op_idx + 1 < expr.len() {
            let left = eval_expr(&expr[..op_idx], variables, functions, public_items);
            let op = expr[op_idx];
            let right = eval_expr(&expr[op_idx + 1..], variables, functions, public_items);

            if let (Some(l_num), Some(r_num)) = (left.as_number(), right.as_number()) {
                let res = match op {
                    "+" => l_num + r_num,
                    "-" => l_num - r_num,
                    "*" => l_num * r_num,
                    "/" => l_num / r_num,
                    _ => 0.0,
                };
                return Value::Number(res);
            } else if op == "+" {
                return Value::Text(Cow::Owned(format!("{}{}", left, right)));
            }
        }
    }

    // `import("fs")`, `import("math.myla")`, or `import("pkg_name")`
    if expr.len() >= 3 && expr[0] == "import" && expr[1] == "(" && expr.last() == Some(&")") {
        let inside = extract_delimited_slice(expr, "(", ")");
        if !inside.is_empty() {
            let spec = eval_expr(inside, variables, functions, public_items).to_string();

            if let Some(driver_exports) = default_drivers().get_module(&spec) {
                return Value::Object(driver_exports);
            }

            let imported_map = run_module(&spec);
            return Value::Object(imported_map);
        }
    }

    // Object / Driver method call returning a value: `fs.read("a.txt")` or `math.add(2, 3)`
    if expr.len() >= 5 && expr[1] == "." && expr[3] == "(" && expr.last() == Some(&")") {
        let obj_name = expr[0];
        let method_name = expr[2];
        let member_opt = if let Some(Value::Object(map)) = variables.get(obj_name) {
            map.get(method_name).cloned()
        } else {
            None
        };

        let inside = extract_delimited_slice(expr, "(", ")");
        match member_opt {
            Some(Value::Func(func)) => {
                return invoke_function_def(func, inside, variables, functions, public_items)
                    .unwrap_or(Value::Text(Cow::Borrowed("undefined")));
            }
            Some(Value::NativeFn(native_fn)) => {
                return invoke_native_fn(native_fn, inside, variables, functions, public_items);
            }
            _ => {}
        }
    }

    // Object literal: `{ name: "Myla", age: 1 }`
    if expr.first() == Some(&"{") && expr.last() == Some(&"}") {
        let inner = &expr[1..expr.len() - 1];
        let mut map = HashMap::new();
        for entry in split_by_top_level_comma(inner) {
            if let Some(colon_idx) = entry.iter().position(|&t| t == ":") {
                if colon_idx > 0 && colon_idx + 1 < entry.len() {
                    let key = entry[0].trim_matches('"').to_string();
                    let val = eval_expr(&entry[colon_idx + 1..], variables, functions, public_items);
                    map.insert(key, val);
                }
            }
        }
        return Value::Object(map);
    }

    // Array literal: `[1, 2, "three"]`
    if expr.first() == Some(&"[") && expr.last() == Some(&"]") {
        let inner = &expr[1..expr.len() - 1];
        let items = split_by_top_level_comma(inner)
            .into_iter()
            .map(|item_slice| eval_expr(item_slice, variables, functions, public_items))
            .collect();
        return Value::Array(items);
    }

    // Dot property access: `arr.length` or `math.PI`
    if expr.len() == 3 && expr[1] == "." {
        match variables.get(expr[0]) {
            Some(Value::Array(items)) if expr[2] == "length" => {
                return Value::Number(items.len() as f64);
            }
            Some(Value::Object(map)) => {
                return map
                    .get(expr[2])
                    .cloned()
                    .unwrap_or(Value::Text(Cow::Borrowed("undefined")));
            }
            _ => {}
        }
    }

    // Bracket indexing: `arr[0]` or `user["name"]`
    if expr.len() >= 4 && expr[1] == "[" && expr.last() == Some(&"]") {
        let idx_slice = &expr[2..expr.len() - 1];
        let idx_val = eval_expr(idx_slice, variables, functions, public_items);
        match variables.get(expr[0]) {
            Some(Value::Array(items)) => {
                if let Some(n) = idx_val.as_number() {
                    if n >= 0.0 {
                        return items
                            .get(n as usize)
                            .cloned()
                            .unwrap_or(Value::Text(Cow::Borrowed("undefined")));
                    }
                }
            }
            Some(Value::Object(map)) => {
                let key = idx_val.to_string();
                return map
                    .get(&key)
                    .cloned()
                    .unwrap_or(Value::Text(Cow::Borrowed("undefined")));
            }
            _ => {}
        }
    }

    // Function call returning a value: `add(2, 3)`
    if expr.len() >= 3 && expr[1] == "(" && expr.last() == Some(&")") {
        if let Some(&func) = functions.get(expr[0]) {
            let inside = extract_delimited_slice(expr, "(", ")");
            return invoke_function_def(func, inside, variables, functions, public_items)
                .unwrap_or(Value::Text(Cow::Borrowed("undefined")));
        }
        return Value::Text(Cow::Borrowed("undefined"));
    }

    if expr.len() == 1 {
        return resolve_atom(expr[0], variables);
    }

    resolve_atom(expr[0], variables)
}

fn eval_bool<'a>(
    cond: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> bool {
    if cond.is_empty() {
        return false;
    }

    if cond.len() == 2 && cond[0] == "!" {
        return !eval_bool(&cond[1..], variables, functions, public_items);
    }

    if let Some(op_idx) = cond
        .iter()
        .position(|&t| matches!(t, "==" | "!=" | "<" | ">" | "<=" | ">="))
    {
        let left = eval_expr(&cond[..op_idx], variables, functions, public_items);
        let op = cond[op_idx];
        let right = eval_expr(&cond[op_idx + 1..], variables, functions, public_items);

        if let (Some(l_num), Some(r_num)) = (left.as_number(), right.as_number()) {
            return match op {
                "==" => l_num == r_num,
                "!=" => l_num != r_num,
                "<" => l_num < r_num,
                ">" => l_num > r_num,
                "<=" => l_num <= r_num,
                ">=" => l_num >= r_num,
                _ => false,
            };
        } else {
            let l_str = left.to_string();
            let r_str = right.to_string();
            return match op {
                "==" => l_str == r_str,
                "!=" => l_str != r_str,
                _ => false,
            };
        }
    }

    eval_expr(cond, variables, functions, public_items).is_truthy()
}

fn execute_statement<'a>(
    stmt: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Option<Value<'a>> {
    if stmt.is_empty() {
        return None;
    }

    let (is_public, decl) = match stmt[0] {
        "public" => (true, &stmt[1..]),
        "private" => (false, &stmt[1..]),
        _ => (false, stmt),
    };

    if decl.is_empty() {
        return None;
    }

    match decl[0] {
        "return" => {
            return Some(eval_expr(&decl[1..], variables, functions, public_items));
        }
        "let" | "const" => {
            if decl.len() >= 4 && decl[2] == "=" {
                let name = decl[1];
                let value = eval_expr(&decl[3..], variables, functions, public_items);
                if is_public {
                    public_items.insert(name.to_string(), value.clone());
                }
                variables.insert(name, value);
            }
        }
        "print" => {
            let inside = extract_delimited_slice(decl, "(", ")");
            let arg_slices = split_by_top_level_comma(inside);
            for (idx, arg_slice) in arg_slices.iter().enumerate() {
                if idx > 0 {
                    print!(" ");
                }
                let val = eval_expr(arg_slice, variables, functions, public_items);
                print!("{}", val);
            }
            println!();
        }
        first => {
            // Standalone Object / Driver method call: `fs.write("a.txt", "hi");`
            if decl.len() >= 5 && decl[1] == "." && decl[3] == "(" {
                let method_name = decl[2];
                let member_opt = if let Some(Value::Object(map)) = variables.get(first) {
                    map.get(method_name).cloned()
                } else {
                    None
                };

                let inside = extract_delimited_slice(decl, "(", ")");
                match member_opt {
                    Some(Value::Func(func)) => {
                        invoke_function_def(func, inside, variables, functions, public_items);
                        return None;
                    }
                    Some(Value::NativeFn(native_fn)) => {
                        invoke_native_fn(native_fn, inside, variables, functions, public_items);
                        return None;
                    }
                    _ => {}
                }
            }

            // Object dot assignment: `user.age = 2;`
            if decl.len() >= 5 && decl[1] == "." && decl[3] == "=" {
                let key = decl[2].to_string();
                let new_val = eval_expr(&decl[4..], variables, functions, public_items);
                if let Some(Value::Object(map)) = variables.get_mut(first) {
                    map.insert(key, new_val);
                }
                return None;
            }

            // Bracket assignment: `arr[0] = 99;` or `user["age"] = 2;`
            if decl.len() >= 6 && decl[1] == "[" {
                if let Some(close_bracket) = decl.iter().position(|&t| t == "]") {
                    if decl.get(close_bracket + 1) == Some(&"=") {
                        let idx_val =
                            eval_expr(&decl[2..close_bracket], variables, functions, public_items);
                        let new_val =
                            eval_expr(&decl[close_bracket + 2..], variables, functions, public_items);
                        match variables.get_mut(first) {
                            Some(Value::Array(items)) => {
                                if let Some(n) = idx_val.as_number() {
                                    if n >= 0.0 && (n as usize) < items.len() {
                                        items[n as usize] = new_val;
                                    }
                                }
                            }
                            Some(Value::Object(map)) => {
                                map.insert(idx_val.to_string(), new_val);
                            }
                            _ => {}
                        }
                        return None;
                    }
                }
            }

            // Array method: `arr.push(4);`
            if decl.len() >= 5 && decl[1] == "." && decl[2] == "push" && decl[3] == "(" {
                let inside = extract_delimited_slice(decl, "(", ")");
                let new_val = eval_expr(inside, variables, functions, public_items);
                if let Some(Value::Array(items)) = variables.get_mut(first) {
                    items.push(new_val);
                }
                return None;
            }

            // Compound assignment: `+=`, `-=`, `*=`, `/=`
            if decl.len() >= 3 && matches!(decl[1], "+=" | "-=" | "*=" | "/=") {
                let op = decl[1];
                let rhs = eval_expr(&decl[2..], variables, functions, public_items);

                if let Some(current) = variables.get_mut(first) {
                    if let (Some(l_num), Some(r_num)) = (current.as_number(), rhs.as_number()) {
                        let next = match op {
                            "+=" => l_num + r_num,
                            "-=" => l_num - r_num,
                            "*=" => l_num * r_num,
                            "/=" => l_num / r_num,
                            _ => l_num,
                        };
                        *current = Value::Number(next);
                    } else if op == "+=" {
                        let combined = format!("{}{}", current, rhs);
                        *current = Value::Text(Cow::Owned(combined));
                    }
                }
                return None;
            }

            // Variable reassignment: `x = x + 1;`
            if decl.len() >= 3 && decl[1] == "=" {
                let value = eval_expr(&decl[2..], variables, functions, public_items);
                variables.insert(first, value);
                return None;
            }

            // Increment / Decrement: `i++;` or `i--;`
            if decl.len() == 2 && (decl[1] == "++" || decl[1] == "--") {
                if let Some(Value::Number(num)) = variables.get_mut(first) {
                    if decl[1] == "++" {
                        *num += 1.0;
                    } else {
                        *num -= 1.0;
                    }
                }
                return None;
            }

            // Standalone arrow function call: `greet("Myla");`
            if decl.len() >= 3 && decl[1] == "(" {
                if let Some(&func) = functions.get(first) {
                    let inside = extract_delimited_slice(decl, "(", ")");
                    invoke_function_def(func, inside, variables, functions, public_items);
                    return None;
                }
            }

            println!("Unknown command or function call: {}", first);
        }
    }

    None
}

fn execute_block<'a>(
    header: &'a [&'a str],
    body: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Option<Value<'a>> {
    if header.is_empty() {
        return None;
    }

    let (is_public, decl) = match header[0] {
        "public" => (true, &header[1..]),
        "private" => (false, &header[1..]),
        _ => (false, header),
    };

    if decl.is_empty() {
        return None;
    }

    match decl[0] {
        "while" => {
            let cond = extract_delimited_slice(decl, "(", ")");
            let inner_braces = find_matched_braces(body).unwrap();
            while eval_bool(cond, variables, functions, public_items) {
                if let Some(ret) =
                    interpret_module(body, &inner_braces, variables, functions, public_items)
                {
                    return Some(ret);
                }
            }
        }
        "for" => {
            let inside = extract_delimited_slice(decl, "(", ")");
            let parts: Vec<&[&'a str]> = inside.split(|&t| t == ";").collect();
            if parts.len() == 3 {
                execute_statement(parts[0], variables, functions, public_items);
                let inner_braces = find_matched_braces(body).unwrap();
                while eval_bool(parts[1], variables, functions, public_items) {
                    if let Some(ret) =
                        interpret_module(body, &inner_braces, variables, functions, public_items)
                    {
                        return Some(ret);
                    }
                    execute_statement(parts[2], variables, functions, public_items);
                }
            } else {
                println!("Syntax error in 'for' header: expected 3 parts separated by ';'");
            }
        }
        "const" | "let" => {
            if decl.len() >= 4 && decl[2] == "=" && decl.last() == Some(&"=>") {
                let inside = extract_delimited_slice(decl, "(", ")");
                let params: Vec<&'a str> = split_by_top_level_comma(inside)
                    .into_iter()
                    .filter_map(|p| p.first().copied())
                    .collect();
                let params_slice: &'a [&'a str] = Box::leak(params.into_boxed_slice());
                let func_def = FunctionDef {
                    params: params_slice,
                    body,
                };
                if is_public {
                    public_items.insert(decl[1].to_string(), Value::Func(func_def));
                }
                functions.insert(decl[1], func_def);
            } else {
                println!("Unknown block: {:?}", header);
            }
        }
        other => {
            println!("Unknown block: {}", other);
        }
    }

    None
}

fn interpret_module<'a>(
    tokens: &'a [&'a str],
    brace_pairs: &HashMap<usize, usize>,
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Option<Value<'a>> {
    let mut i = 0;
    let mut start = 0;

    while i < tokens.len() {
        if tokens[i] == "(" || tokens[i] == "[" {
            let (open_tok, close_tok) = if tokens[i] == "(" { ("(", ")") } else { ("[", "]") };
            let mut depth = 1;
            i += 1;
            while i < tokens.len() && depth > 0 {
                if tokens[i] == open_tok {
                    depth += 1;
                } else if tokens[i] == close_tok {
                    depth -= 1;
                }
                i += 1;
            }
        } else if tokens[i] == ";" {
            let stmt = &tokens[start..i];
            if let Some(ret) = execute_statement(stmt, variables, functions, public_items) {
                return Some(ret);
            }
            i += 1;
            start = i;
        } else if tokens[i] == "{" {
            let close_idx = brace_pairs[&i];
            let header = &tokens[start..i];

            let is_object_literal = !matches!(header.first(), Some(&"for" | &"while" | &"if"))
                && header.contains(&"=")
                && header.last() != Some(&"=>");

            if is_object_literal {
                i = close_idx + 1;
            } else {
                let body = &tokens[i + 1..close_idx];

                if header.first() == Some(&"if") {
                    let mut executed = false;
                    let cond = extract_delimited_slice(header, "(", ")");

                    if eval_bool(cond, variables, functions, public_items) {
                        executed = true;
                        let inner_braces = find_matched_braces(body).unwrap();
                        if let Some(ret) = interpret_module(
                            body,
                            &inner_braces,
                            variables,
                            functions,
                            public_items,
                        ) {
                            return Some(ret);
                        }
                    }

                    let mut cursor = close_idx + 1;
                    while cursor < tokens.len() && tokens[cursor] == "else" {
                        if tokens.get(cursor + 1) == Some(&"if") {
                            let next_brace = tokens[cursor + 2..]
                                .iter()
                                .position(|&t| t == "{")
                                .map(|offset| cursor + 2 + offset)
                                .expect("Expected '{' after else if");
                            let next_close = brace_pairs[&next_brace];

                            if !executed {
                                let elif_header = &tokens[cursor + 1..next_brace];
                                let elif_cond = extract_delimited_slice(elif_header, "(", ")");
                                if eval_bool(elif_cond, variables, functions, public_items) {
                                    executed = true;
                                    let elif_body = &tokens[next_brace + 1..next_close];
                                    let inner_braces = find_matched_braces(elif_body).unwrap();
                                    if let Some(ret) = interpret_module(
                                        elif_body,
                                        &inner_braces,
                                        variables,
                                        functions,
                                        public_items,
                                    ) {
                                        return Some(ret);
                                    }
                                }
                            }
                            cursor = next_close + 1;
                        } else if tokens.get(cursor + 1) == Some(&"{") {
                            let else_brace = cursor + 1;
                            let else_close = brace_pairs[&else_brace];
                            if !executed {
                                let else_body = &tokens[else_brace + 1..else_close];
                                let inner_braces = find_matched_braces(else_body).unwrap();
                                if let Some(ret) = interpret_module(
                                    else_body,
                                    &inner_braces,
                                    variables,
                                    functions,
                                    public_items,
                                ) {
                                    return Some(ret);
                                }
                            }
                            cursor = else_close + 1;
                            break;
                        } else {
                            break;
                        }
                    }

                    i = cursor;
                    start = i;
                } else {
                    if let Some(ret) = execute_block(header, body, variables, functions, public_items) {
                        return Some(ret);
                    }

                    i = close_idx + 1;
                    if i < tokens.len() && tokens[i] == ";" {
                        i += 1;
                    }
                    start = i;
                }
            }
        } else {
            i += 1;
        }
    }

    None
}

pub fn interpret<'a>(
    tokens: &'a [&'a str],
    brace_pairs: &HashMap<usize, usize>,
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) -> Option<Value<'a>> {
    let mut public_items = HashMap::new();
    interpret_module(tokens, brace_pairs, variables, functions, &mut public_items)
}
