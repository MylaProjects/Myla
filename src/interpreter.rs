use std::borrow::Cow;
use std::collections::HashMap;

use crate::parser::find_matched_braces;

#[derive(Clone, Debug)]
pub enum Value<'a> {
    Scalar(Cow<'a, str>),
    Array(Vec<Value<'a>>),
}
impl<'a> Value<'a> {
    pub fn as_str(&self) -> Cow<'a, str> {
        match self {
            Value::Scalar(s) => s.clone(),
            Value::Array(items) => {
                let inner: Vec<String> = items.iter().map(|v| v.as_str().into_owned()).collect();
                Cow::Owned(format!("[{}]", inner.join(", ")))
            }
        }
    }
}
#[derive(Clone, Copy)]
pub struct FunctionDef<'a> {
    pub params: &'a [&'a str],
    pub body: &'a [&'a str],
}
fn split_by_top_level_comma<'a>(slice: &'a [&'a str]) -> Vec<&'a [&'a str]> {
    let mut parts = Vec::new();
    let mut depth_paren = 0;
    let mut depth_bracket = 0;
    let mut start = 0;
    for (i, &tok) in slice.iter().enumerate() {
        match tok {
            "(" => depth_paren += 1,
            ")" => depth_paren -= 1,
            "[" => depth_bracket += 1,
            "]" => depth_bracket -= 1,
            "," if depth_paren == 0 && depth_bracket == 0 => {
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
fn resolve_atom<'a>(token: &'a str, variables: &HashMap<&'a str, Value<'a>>) -> Value<'a> {
    if let Some(val) = variables.get(token) {
        val.clone()
    } else {
        Value::Scalar(Cow::Borrowed(token.trim_matches('"')))
    }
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
            // If the opening '(' closes before the very last token (e.g. `(1 + 2) + (3 + 4)`),
            // the whole expression is NOT wrapped in a single pair of outer parentheses.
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
    // Scan right-to-left so left-associative operations (like `10 - 3 - 2`) evaluate `(10 - 3) - 2`
    for i in (0..expr.len()).rev() {
        match expr[i] {
            ")" => depth_paren += 1,
            "(" => depth_paren -= 1,
            "]" => depth_bracket += 1,
            "[" => depth_bracket -= 1,
            tok if depth_paren == 0 && depth_bracket == 0 && ops.contains(&tok) => {
                return Some(i);
            }
            _ => {}
        }
    }
    None
}

fn eval_expr<'a>(
    expr: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) -> Value<'a> {
    if expr.is_empty() {
        return Value::Scalar(Cow::Borrowed(""));
    }

    // 1. Unwrap outer parentheses like `(a + b)` in `return(a + b);`
    if is_wrapped_in_parens(expr) {
        return eval_expr(&expr[1..expr.len() - 1], variables, functions);
    }

    // 2. Binary operations with proper operator precedence (`+`/`-` before `*`/`/`)
    if let Some(op_idx) = find_top_level_op(expr, &["+", "-"])
        .or_else(|| find_top_level_op(expr, &["*", "/"]))
    {
        if op_idx > 0 && op_idx + 1 < expr.len() {
            let left = eval_expr(&expr[..op_idx], variables, functions).as_str();
            let op = expr[op_idx];
            let right = eval_expr(&expr[op_idx + 1..], variables, functions).as_str();

            if let (Ok(l_num), Ok(r_num)) = (left.parse::<f64>(), right.parse::<f64>()) {
                let res = match op {
                    "+" => l_num + r_num,
                    "-" => l_num - r_num,
                    "*" => l_num * r_num,
                    "/" => l_num / r_num,
                    _ => return Value::Scalar(Cow::Owned(format!("{}{}{}", left, op, right))),
                };
                return if res.fract() == 0.0 {
                    Value::Scalar(Cow::Owned((res as i64).to_string()))
                } else {
                    Value::Scalar(Cow::Owned(res.to_string()))
                };
            } else if op == "+" {
                return Value::Scalar(Cow::Owned(format!("{}{}", left, right)));
            }
        }
    }

    // 3. Array literal: `[1, 2, "three"]`
    if expr.first() == Some(&"[") && expr.last() == Some(&"]") {
        let inner = &expr[1..expr.len() - 1];
        let items = split_by_top_level_comma(inner)
            .into_iter()
            .map(|item_slice| eval_expr(item_slice, variables, functions))
            .collect();
        return Value::Array(items);
    }

    // 4. Array length property: `arr.length`
    if expr.len() == 3 && expr[1] == "." && expr[2] == "length" {
        if let Some(Value::Array(items)) = variables.get(expr[0]) {
            return Value::Scalar(Cow::Owned(items.len().to_string()));
        }
    }

    // 5. Array indexing: `arr[0]` or `arr[i]`
    if expr.len() >= 4 && expr[1] == "[" && expr.last() == Some(&"]") {
        let idx_slice = &expr[2..expr.len() - 1];
        let idx_val = eval_expr(idx_slice, variables, functions);
        if let Ok(index) = idx_val.as_str().parse::<usize>() {
            if let Some(Value::Array(items)) = variables.get(expr[0]) {
                return items
                    .get(index)
                    .cloned()
                    .unwrap_or(Value::Scalar(Cow::Borrowed("undefined")));
            }
        }
    }

    // 6. Function call returning a value: `add(2, 3)`
    if expr.len() >= 3 && expr[1] == "(" && expr.last() == Some(&")") {
        if let Some(ret_val) = call_function(
            expr[0],
            extract_delimited_slice(expr, "(", ")"),
            variables,
            functions,
        ) {
            return ret_val;
        }
        return Value::Scalar(Cow::Borrowed("undefined"));
    }

    // 7. Single atom
    if expr.len() == 1 {
        return resolve_atom(expr[0], variables);
    }

    resolve_atom(expr[0], variables)
}

fn eval_bool<'a>(
    cond: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) -> bool {
    if cond.is_empty() {
        return false;
    }

    if cond.len() == 1 {
        let val = resolve_atom(cond[0], variables).as_str();
        return match val.as_ref() {
            "true" => true,
            "false" | "0" | "" => false,
            _ => true,
        };
    }

    if cond.len() == 2 && cond[0] == "!" {
        return !eval_bool(&cond[1..], variables, functions);
    }

    if let Some(op_idx) = cond
        .iter()
        .position(|&t| matches!(t, "==" | "!=" | "<" | ">" | "<=" | ">="))
    {
        let left = eval_expr(&cond[..op_idx], variables, functions).as_str();
        let op = cond[op_idx];
        let right = eval_expr(&cond[op_idx + 1..], variables, functions).as_str();

        if let (Ok(l_num), Ok(r_num)) = (left.parse::<f64>(), right.parse::<f64>()) {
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
            return match op {
                "==" => left == right,
                "!=" => left != right,
                _ => false,
            };
        }
    }

    false
}
fn call_function<'a>(
    func_name: &'a str,
    raw_args_slice: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) -> Option<Value<'a>> {
    let &func = functions.get(func_name)?;
    let arg_slices = split_by_top_level_comma(raw_args_slice);

    let mut previous_bindings = Vec::with_capacity(func.params.len());
    for (&param, arg_slice) in func.params.iter().zip(arg_slices.iter()) {
        let resolved = eval_expr(arg_slice, variables, functions);
        let old_val = variables.insert(param, resolved);
        previous_bindings.push((param, old_val));
    }

    let inner_braces = find_matched_braces(func.body).unwrap();
    let return_val = interpret(func.body, &inner_braces, variables, functions);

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
fn execute_statement<'a>(
    stmt: &'a [&'a str],
    variables: &mut HashMap<&'a str, Value<'a>>,
    functions: &mut HashMap<&'a str, FunctionDef<'a>>,
) -> Option<Value<'a>> {
    if stmt.is_empty() {
        return None;
    }

    match stmt[0] {
        "return" => {
            return Some(eval_expr(&stmt[1..], variables, functions));
        }
        "let" | "const" => {
            if stmt.len() >= 4 && stmt[2] == "=" {
                let name = stmt[1];
                let value = eval_expr(&stmt[3..], variables, functions);
                variables.insert(name, value);
            }
        }
        "print" => {
            let inside = extract_delimited_slice(stmt, "(", ")");
            let arg_slices = split_by_top_level_comma(inside);
            for (idx, arg_slice) in arg_slices.iter().enumerate() {
                if idx > 0 {
                    print!(" ");
                }
                let val = eval_expr(arg_slice, variables, functions);
                print!("{}", val.as_str());
            }
            println!();
        }
        first => {
            if stmt.len() >= 6 && stmt[1] == "[" {
                if let Some(close_bracket) = stmt.iter().position(|&t| t == "]") {
                    if stmt.get(close_bracket + 1) == Some(&"=") {
                        let idx_val = eval_expr(&stmt[2..close_bracket], variables, functions);
                        let new_val = eval_expr(&stmt[close_bracket + 2..], variables, functions);
                        if let Ok(index) = idx_val.as_str().parse::<usize>() {
                            if let Some(Value::Array(items)) = variables.get_mut(first) {
                                if index < items.len() {
                                    items[index] = new_val;
                                }
                            }
                        }
                        return None;
                    }
                }
            }

            if stmt.len() >= 5 && stmt[1] == "." && stmt[2] == "push" && stmt[3] == "(" {
                let inside = extract_delimited_slice(stmt, "(", ")");
                let new_val = eval_expr(inside, variables, functions);
                if let Some(Value::Array(items)) = variables.get_mut(first) {
                    items.push(new_val);
                }
                return None;
            }

            if stmt.len() >= 3 && stmt[1] == "=" {
                let value = eval_expr(&stmt[2..], variables, functions);

variables.insert(first, value);
return None;
}
if stmt.len() == 2 && (stmt[1] == "++" || stmt[1] == "--") {
if let Some(Value::Scalar(val)) = variables.get(first) {
if let Ok(num) = val.parse::<i64>() {
let next = if stmt[1] == "++" { num + 1 } else { num - 1 };
variables.insert(first, Value::Scalar(Cow::Owned(next.to_string())));
}
}
return None;
}
if stmt.len() >= 3 && stmt[1] == "(" {
if functions.contains_key(first) {
let inside = extract_delimited_slice(stmt, "(", ")");
call_function(first, inside, variables, functions);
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
) -> Option<Value<'a>> {
if header.is_empty() {
return None;
}
match header[0] {
"while" => {
let cond = extract_delimited_slice(header, "(", ")");
let inner_braces = find_matched_braces(body).unwrap();
while eval_bool(cond, variables, functions) {
if let Some(ret) = interpret(body, &inner_braces, variables, functions) {
return Some(ret);
}
}
}
"for" => {
let inside = extract_delimited_slice(header, "(", ")");
let parts: Vec<&[&'a str]> = inside.split(|&t| t == ";").collect();
if parts.len() == 3 {
execute_statement(parts[0], variables, functions);
let inner_braces = find_matched_braces(body).unwrap();
while eval_bool(parts[1], variables, functions) {
if let Some(ret) = interpret(body, &inner_braces, variables, functions) {
return Some(ret);
}
execute_statement(parts[2], variables, functions);
}
} else {
println!("Syntax error in 'for' header: expected 3 parts separated by ';'");
}
}
"const" | "let" => {
if header.len() >= 4 && header[2] == "=" && header.last() == Some(&"=>") {
let inside = extract_delimited_slice(header, "(", ")");
let params: Vec<&'a str> = split_by_top_level_comma(inside)
.into_iter()
.filter_map(|p| p.first().copied())
.collect();
let params_slice: &'a [&'a str] = Box::leak(params.into_boxed_slice());
functions.insert(
header[1],
FunctionDef {
params: params_slice,
body,
},
);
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
pub fn interpret<'a>(
tokens: &'a [&'a str],
brace_pairs: &HashMap<usize, usize>,
variables: &mut HashMap<&'a str, Value<'a>>,
functions: &mut HashMap<&'a str, FunctionDef<'a>>,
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
if let Some(ret) = execute_statement(stmt, variables, functions) {
return Some(ret);
}
i += 1;
start = i;
} else if tokens[i] == "{" {
let close_idx = brace_pairs[&i];
let header = &tokens[start..i];
let body = &tokens[i + 1..close_idx];
if header.first() == Some(&"if") {
let mut executed = false;
let cond = extract_delimited_slice(header, "(", ")");
if eval_bool(cond, variables, functions) {
executed = true;
let inner_braces = find_matched_braces(body).unwrap();
if let Some(ret) = interpret(body, &inner_braces, variables, functions) {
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
if eval_bool(elif_cond, variables, functions) {
executed = true;
let elif_body = &tokens[next_brace + 1..next_close];
let inner_braces = find_matched_braces(elif_body).unwrap();
if let Some(ret) =
interpret(elif_body, &inner_braces, variables, functions)
{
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
if let Some(ret) =
interpret(else_body, &inner_braces, variables, functions)
{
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
if let Some(ret) = execute_block(header, body, variables, functions) {
return Some(ret);
}
i = close_idx + 1;
if i < tokens.len() && tokens[i] == ";" {
i += 1;
}
start = i;
}
} else {
i += 1;
}
}
None
}
