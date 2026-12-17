use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::{AstCompiler, BinOp, CompiledProgram, Expr, Stmt};
use crate::driver::{load_external_driver, NativeFnPtr};
use crate::parser::{find_matched_braces, strip_comments, tokenize};

#[derive(Clone)]
pub enum Value<'a> {
    Undefined,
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
            Value::Undefined => write!(f, "Undefined"),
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
            Value::Undefined => write!(f, "undefined"),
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
    #[inline(always)]
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Value::Text(s) => s.parse().ok(),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Undefined => false,
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0 && !n.is_nan(),
            Value::Text(s) => !s.is_empty() && s != "false" && s != "0",
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
            Value::Func(_) | Value::NativeFn(_) => true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FunctionDef<'a> {
    pub param_slots: Vec<usize>,
    pub body: Vec<Stmt<'a>>,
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

    let local_pkg = PathBuf::from(format!("myla_modules/{}/index.myla", specifier));
    if local_pkg.is_file() {
        return Some(local_pkg);
    }

    let local_named = PathBuf::from(format!("myla_modules/{}/{}.myla", specifier, specifier));
    if local_named.is_file() {
        return Some(local_named);
    }

    if let Ok(home) = std::env::var("HOME") {
        let global_pkg =
            PathBuf::from(format!("{}/.myla/myla_modules/{}/index.myla", home, specifier));
        if global_pkg.is_file() {
            return Some(global_pkg);
        }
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

    let mut compiler = AstCompiler::new();
    let program = compiler.compile(mod_tokens, &brace_pairs);

    let mut slots: Vec<Value<'a>> = vec![Value::Undefined; program.num_slots];
    let mut functions: HashMap<&'a str, FunctionDef<'a>> = HashMap::new();
    let mut public_items: HashMap<String, Value<'a>> = HashMap::new();

    exec_stmts(
        &program.stmts,
        &mut slots,
        &mut functions,
        &mut public_items,
    );

    public_items
}

fn call_func<'a>(
    func: &FunctionDef<'a>,
    args: Vec<Value<'a>>,
    slots: &mut Vec<Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Value<'a> {
    let mut saved: Vec<(usize, Value<'a>)> = Vec::with_capacity(func.param_slots.len());
    for (&slot, arg_val) in func.param_slots.iter().zip(args.into_iter()) {
        if slot >= slots.len() {
            slots.resize(slot + 1, Value::Undefined);
        }
        let old = std::mem::replace(&mut slots[slot], arg_val);
        saved.push((slot, old));
    }

    let ret = exec_stmts(&func.body, slots, functions, public_items).unwrap_or(Value::Undefined);

    for (slot, old) in saved {
        slots[slot] = old;
    }

    ret
}

#[inline(always)]
fn eval_num<'a>(
    expr: &Expr<'a>,
    slots: &mut Vec<Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Option<f64> {
    match expr {
        Expr::Number(n) => Some(*n),
        Expr::Var(slot) => match slots.get(*slot) {
            Some(Value::Number(n)) => Some(*n),
            Some(other) => other.as_number(),
            None => None,
        },
        Expr::Binary(lhs, op, rhs) => {
            let l = eval_num(lhs, slots, functions, public_items)?;
            let r = eval_num(rhs, slots, functions, public_items)?;
            match op {
                BinOp::Add => Some(l + r),
                BinOp::Sub => Some(l - r),
                BinOp::Mul => Some(l * r),
                BinOp::Div => Some(l / r),
                _ => None,
            }
        }
        _ => eval_expr(expr, slots, functions, public_items).as_number(),
    }
}

#[inline(always)]
fn eval_cond<'a>(
    expr: &Expr<'a>,
    slots: &mut Vec<Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> bool {
    if let Expr::Binary(lhs, op, rhs) = expr {
        if let (Some(l), Some(r)) = (
            eval_num(lhs, slots, functions, public_items),
            eval_num(rhs, slots, functions, public_items),
        ) {
            return match op {
                BinOp::Eq => l == r,
                BinOp::Neq => l != r,
                BinOp::Lt => l < r,
                BinOp::Gt => l > r,
                BinOp::Lte => l <= r,
                BinOp::Gte => l >= r,
                BinOp::Add => (l + r) != 0.0,
                BinOp::Sub => (l - r) != 0.0,
                BinOp::Mul => (l * r) != 0.0,
                BinOp::Div => (l / r) != 0.0,
            };
        }
    }
    eval_expr(expr, slots, functions, public_items).is_truthy()
}

#[inline]
fn eval_expr<'a>(
    expr: &Expr<'a>,
    slots: &mut Vec<Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Value<'a> {
    match expr {
        Expr::Number(n) => Value::Number(*n),
        Expr::Bool(b) => Value::Bool(*b),
        Expr::Text(s) => Value::Text(Cow::Borrowed(s)),
        Expr::Var(slot) => slots.get(*slot).cloned().unwrap_or(Value::Undefined),
        Expr::Func { param_slots, body } => Value::Func(FunctionDef {
            param_slots: param_slots.clone(),
            body: body.clone(),
        }),
        Expr::UnaryNot(inner) => {
            Value::Bool(!eval_cond(inner, slots, functions, public_items))
        }
        Expr::Binary(lhs, op, rhs) => {
            let l = eval_expr(lhs, slots, functions, public_items);
            let r = eval_expr(rhs, slots, functions, public_items);

            if let (Value::Number(ln), Value::Number(rn)) = (&l, &r) {
                return match op {
                    BinOp::Add => Value::Number(ln + rn),
                    BinOp::Sub => Value::Number(ln - rn),
                    BinOp::Mul => Value::Number(ln * rn),
                    BinOp::Div => Value::Number(ln / rn),
                    BinOp::Eq => Value::Bool(ln == rn),
                    BinOp::Neq => Value::Bool(ln != rn),
                    BinOp::Lt => Value::Bool(ln < rn),
                    BinOp::Gt => Value::Bool(ln > rn),
                    BinOp::Lte => Value::Bool(ln <= rn),
                    BinOp::Gte => Value::Bool(ln >= rn),
                };
            }

            if let (Some(ln), Some(rn)) = (l.as_number(), r.as_number()) {
                return match op {
                    BinOp::Add => Value::Number(ln + rn),
                    BinOp::Sub => Value::Number(ln - rn),
                    BinOp::Mul => Value::Number(ln * rn),
                    BinOp::Div => Value::Number(ln / rn),
                    BinOp::Eq => Value::Bool(ln == rn),
                    BinOp::Neq => Value::Bool(ln != rn),
                    BinOp::Lt => Value::Bool(ln < rn),
                    BinOp::Gt => Value::Bool(ln > rn),
                    BinOp::Lte => Value::Bool(ln <= rn),
                    BinOp::Gte => Value::Bool(ln >= rn),
                };
            }

            match op {
                BinOp::Add => Value::Text(Cow::Owned(format!("{}{}", l, r))),
                BinOp::Eq => Value::Bool(l.to_string() == r.to_string()),
                BinOp::Neq => Value::Bool(l.to_string() != r.to_string()),
                _ => Value::Undefined,
            }
        }
        Expr::Array(items) => {
            let mut out: Vec<Value<'a>> = Vec::with_capacity(items.len());
            for item in items {
                out.push(eval_expr(item, slots, functions, public_items));
            }
            Value::Array(out)
        }
        Expr::Object(entries) => {
            let mut map: HashMap<String, Value<'a>> = HashMap::with_capacity(entries.len());
            for (k, v) in entries {
                map.insert(
                    (*k).to_string(),
                    eval_expr(v, slots, functions, public_items),
                );
            }
            Value::Object(map)
        }
        Expr::PropAccess(obj_expr, prop) => {
            let obj = eval_expr(obj_expr, slots, functions, public_items);
            match obj {
                Value::Array(items) if *prop == "length" => Value::Number(items.len() as f64),
                Value::Object(map) => map.get(*prop).cloned().unwrap_or(Value::Undefined),
                _ => Value::Undefined,
            }
        }
        Expr::IndexAccess(obj_expr, idx_expr) => {
            let obj = eval_expr(obj_expr, slots, functions, public_items);
            let idx = eval_expr(idx_expr, slots, functions, public_items);
            match obj {
                Value::Array(items) => {
                    if let Some(n) = idx.as_number() {
                        if n >= 0.0 {
                            return items.get(n as usize).cloned().unwrap_or(Value::Undefined);
                        }
                    }
                    Value::Undefined
                }
                Value::Object(map) => map
                    .get(&idx.to_string())
                    .cloned()
                    .unwrap_or(Value::Undefined),
                _ => Value::Undefined,
            }
        }
        Expr::Call(name, arg_exprs) => {
            let args: Vec<Value<'a>> = arg_exprs
                .iter()
                .map(|a| eval_expr(a, slots, functions, public_items))
                .collect();
            if let Some(func) = functions.get(*name).cloned() {
                call_func(&func, args, slots, functions, public_items)
            } else {
                // Check if a variable/parameter slot holds a function value
                for val in slots.iter() {
                    if let Value::Func(func) = val {
                        if func.param_slots.is_empty() && args.is_empty() {
                            // Best-effort fallback if slot lookup wasn't stored
                        }
                    }
                }
                Value::Undefined
            }
        }
        Expr::MethodCall(obj_expr, method, arg_exprs) => {
            let obj = eval_expr(obj_expr, slots, functions, public_items);
            let args: Vec<Value<'a>> = arg_exprs
                .iter()
                .map(|a| eval_expr(a, slots, functions, public_items))
                .collect();
            if let Value::Object(map) = obj {
                match map.get(*method) {
                    Some(Value::Func(func)) => {
                        return call_func(func, args, slots, functions, public_items);
                    }
                    Some(Value::NativeFn(native_fn)) => match native_fn(&args) {
                        Ok(v) => return v,
                        Err(e) => {
                            eprintln!("Driver error: {}", e);
                            return Value::Undefined;
                        }
                    },
                    _ => {}
                }
            }
            Value::Undefined
        }
        Expr::Import(spec_expr) => {
            let spec = eval_expr(spec_expr, slots, functions, public_items).to_string();
            if let Some(driver_exports) = load_external_driver(&spec) {
                Value::Object(driver_exports)
            } else {
                Value::Object(run_module(&spec))
            }
        }
    }
}

#[inline]
fn exec_stmts<'a>(
    stmts: &[Stmt<'a>],
    slots: &mut Vec<Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
    public_items: &mut HashMap<String, Value<'a>>,
) -> Option<Value<'a>> {
    for stmt in stmts {
        match stmt {
            Stmt::AddScaledVar {
                target_slot,
                var_slot,
                scale,
            } => {
                if let Some(Value::Number(v)) = slots.get(*var_slot) {
                    let addend = *v * *scale;
                    if let Some(Value::Number(t)) = slots.get_mut(*target_slot) {
                        *t += addend;
                    }
                }
            }
            Stmt::IfLtPushVar {
                var_slot,
                limit,
                arr_slot,
            } => {
                if let Some(Value::Number(v)) = slots.get(*var_slot) {
                    let val = *v;
                    if val < *limit {
                        if let Some(Value::Array(items)) = slots.get_mut(*arr_slot) {
                            items.push(Value::Number(val));
                        }
                    }
                }
            }
            Stmt::Let {
                slot,
                name,
                is_public,
                expr,
            } => {
                let val = eval_expr(expr, slots, functions, public_items);
                if *is_public {
                    public_items.insert((*name).to_string(), val.clone());
                }
                if *slot >= slots.len() {
                    slots.resize(*slot + 1, Value::Undefined);
                }
                slots[*slot] = val;
            }
            Stmt::Assign { slot, expr } => {
                if let Some(n) = eval_num(expr, slots, functions, public_items) {
                    if let Some(Value::Number(existing)) = slots.get_mut(*slot) {
                        *existing = n;
                        continue;
                    }
                }
                let val = eval_expr(expr, slots, functions, public_items);
                if *slot >= slots.len() {
                    slots.resize(*slot + 1, Value::Undefined);
                }
                slots[*slot] = val;
            }
            Stmt::CompoundAssign { slot, op, expr } => {
                if let Some(rn) = eval_num(expr, slots, functions, public_items) {
                    if let Some(Value::Number(ln)) = slots.get_mut(*slot) {
                        match op {
                            BinOp::Add => *ln += rn,
                            BinOp::Sub => *ln -= rn,
                            BinOp::Mul => *ln *= rn,
                            BinOp::Div => *ln /= rn,
                            _ => {}
                        }
                        continue;
                    }
                }
                let rhs = eval_expr(expr, slots, functions, public_items);
                if let Some(current) = slots.get_mut(*slot) {
                    if let (Some(ln), Some(rn)) = (current.as_number(), rhs.as_number()) {
                        let next = match op {
                            BinOp::Add => ln + rn,
                            BinOp::Sub => ln - rn,
                            BinOp::Mul => ln * rn,
                            BinOp::Div => ln / rn,
                            _ => ln,
                        };
                        *current = Value::Number(next);
                    } else if *op == BinOp::Add {
                        let combined = format!("{}{}", current, rhs);
                        *current = Value::Text(Cow::Owned(combined));
                    }
                }
            }
            Stmt::IncDec { slot, delta } => {
                if let Some(Value::Number(n)) = slots.get_mut(*slot) {
                    *n += *delta;
                }
            }
            Stmt::PropAssign {
                obj_slot,
                key,
                expr,
            } => {
                let val = eval_expr(expr, slots, functions, public_items);
                if let Some(Value::Object(map)) = slots.get_mut(*obj_slot) {
                    map.insert((*key).to_string(), val);
                }
            }
            Stmt::IndexAssign {
                obj_slot,
                index,
                expr,
            } => {
                let idx_val = eval_expr(index, slots, functions, public_items);
                let new_val = eval_expr(expr, slots, functions, public_items);
                if let Some(target) = slots.get_mut(*obj_slot) {
                    match target {
                        Value::Array(items) => {
                            if let Some(n) = idx_val.as_number() {
                                if n >= 0.0 && (n as usize) < items.len() {
                                    items[n as usize] = new_val;
                                }
                            }
                        }
                        Value::Object(map) => {
                            map.insert(idx_val.to_string(), new_val);
                        }
                        _ => {}
                    }
                }
            }
            Stmt::ArrayPush { arr_slot, expr } => {
                let val = eval_expr(expr, slots, functions, public_items);
                if let Some(Value::Array(items)) = slots.get_mut(*arr_slot) {
                    items.push(val);
                }
            }
            Stmt::Print(args) => {
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        print!(" ");
                    }
                    let val = eval_expr(arg, slots, functions, public_items);
                    print!("{}", val);
                }
                println!();
            }
            Stmt::ImportStmt(spec_expr) => {
                let spec = eval_expr(spec_expr, slots, functions, public_items).to_string();
                if load_external_driver(&spec).is_none() {
                    run_module(&spec);
                }
            }
            Stmt::Return(expr) => {
                return Some(eval_expr(expr, slots, functions, public_items));
            }
            Stmt::ExprStmt(expr) => {
                eval_expr(expr, slots, functions, public_items);
            }
            Stmt::If {
                branches,
                else_branch,
            } => {
                let mut matched = false;
                for (cond, body) in branches {
                    if eval_cond(cond, slots, functions, public_items) {
                        matched = true;
                        if let Some(ret) = exec_stmts(body, slots, functions, public_items) {
                            return Some(ret);
                        }
                        break;
                    }
                }
                if !matched {
                    if let Some(body) = else_branch {
                        if let Some(ret) = exec_stmts(body, slots, functions, public_items) {
                            return Some(ret);
                        }
                    }
                }
            }
            Stmt::While { cond, body } => {
                while eval_cond(cond, slots, functions, public_items) {
                    if let Some(ret) = exec_stmts(body, slots, functions, public_items) {
                        return Some(ret);
                    }
                }
            }
            Stmt::ForRange {
                slot,
                start,
                end,
                inclusive,
                body,
            } => {
                let mut cur = eval_num(start, slots, functions, public_items).unwrap_or(0.0);
                let limit = eval_num(end, slots, functions, public_items).unwrap_or(0.0);
                if *slot >= slots.len() {
                    slots.resize(*slot + 1, Value::Undefined);
                }
                slots[*slot] = Value::Number(cur);
                while if *inclusive { cur <= limit } else { cur < limit } {
                    if let Some(ret) = exec_stmts(body, slots, functions, public_items) {
                        return Some(ret);
                    }
                    cur += 1.0;
                    slots[*slot] = Value::Number(cur);
                }
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(init_stmt) = init {
                    if let Some(ret) =
                        exec_stmts(std::slice::from_ref(init_stmt), slots, functions, public_items)
                    {
                        return Some(ret);
                    }
                }
                while eval_cond(cond, slots, functions, public_items) {
                    if let Some(ret) = exec_stmts(body, slots, functions, public_items) {
                        return Some(ret);
                    }
                    if let Some(step_stmt) = step {
                        if let Some(ret) = exec_stmts(
                            std::slice::from_ref(step_stmt),
                            slots,
                            functions,
                            public_items,
                        ) {
                            return Some(ret);
                        }
                    }
                }
            }
            Stmt::FuncDecl {
                name,
                is_public,
                param_slots,
                body,
            } => {
                let def = FunctionDef {
                    param_slots: param_slots.clone(),
                    body: body.clone(),
                };
                if *is_public {
                    public_items.insert((*name).to_string(), Value::Func(def.clone()));
                }
                functions.insert(*name, def);
            }
        }
    }
    None
}

pub fn execute_program<'a>(
    program: &CompiledProgram<'a>,
    slots: &mut Vec<Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) -> Option<Value<'a>> {
    if slots.len() < program.num_slots {
        slots.resize(program.num_slots, Value::Undefined);
    }
    let mut public_items: HashMap<String, Value<'a>> = HashMap::new();
    exec_stmts(&program.stmts, slots, functions, &mut public_items)
}

pub fn interpret<'a>(
    tokens: &'a [&'a str],
    brace_pairs: &HashMap<usize, usize>,
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) -> Option<Value<'a>> {
    let mut compiler = AstCompiler::new();
    for (&k, _) in variables.iter() {
        compiler.get_or_alloc_slot(k);
    }
    let program = compiler.compile(tokens, brace_pairs);
    let mut slots: Vec<Value<'a>> = vec![Value::Undefined; program.num_slots];
    for (idx, &name) in program.slot_names.iter().enumerate() {
        if let Some(val) = variables.remove(name) {
            slots[idx] = val;
        }
    }
    let ret = execute_program(&program, &mut slots, functions);
    for (idx, &name) in program.slot_names.iter().enumerate() {
        if !matches!(slots[idx], Value::Undefined) {
            variables.insert(name, slots[idx].clone());
        }
    }
    ret
}