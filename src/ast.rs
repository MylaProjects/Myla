use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Neq,
    Lt,
    Gt,
    Lte,
    Gte,
}

#[derive(Clone, Debug)]
pub enum Expr<'a> {
    Number(f64),
    Bool(bool),
    Text(&'a str),
    Var(usize),
    Func {
        param_slots: Vec<usize>,
        body: Vec<Stmt<'a>>,
    },
    UnaryNot(Box<Expr<'a>>),
    Binary(Box<Expr<'a>>, BinOp, Box<Expr<'a>>),
    Array(Vec<Expr<'a>>),
    Object(Vec<(&'a str, Expr<'a>)>),
    PropAccess(Box<Expr<'a>>, &'a str),
    IndexAccess(Box<Expr<'a>>, Box<Expr<'a>>),
    Call(&'a str, Vec<Expr<'a>>),
    MethodCall(Box<Expr<'a>>, &'a str, Vec<Expr<'a>>),
    Import(Box<Expr<'a>>),
}

#[derive(Clone, Debug)]
pub enum Stmt<'a> {
    Let {
        slot: usize,
        name: &'a str,
        is_public: bool,
        expr: Expr<'a>,
    },
    Assign {
        slot: usize,
        expr: Expr<'a>,
    },
    CompoundAssign {
        slot: usize,
        op: BinOp,
        expr: Expr<'a>,
    },
    AddScaledVar {
        target_slot: usize,
        var_slot: usize,
        scale: f64,
    },
    IfLtPushVar {
        var_slot: usize,
        limit: f64,
        arr_slot: usize,
    },
    IncDec {
        slot: usize,
        delta: f64,
    },
    PropAssign {
        obj_slot: usize,
        key: &'a str,
        expr: Expr<'a>,
    },
    IndexAssign {
        obj_slot: usize,
        index: Expr<'a>,
        expr: Expr<'a>,
    },
    ArrayPush {
        arr_slot: usize,
        expr: Expr<'a>,
    },
    Print(Vec<Expr<'a>>),
    ImportStmt(Expr<'a>),
    Return(Expr<'a>),
    ExprStmt(Expr<'a>),
    If {
        branches: Vec<(Expr<'a>, Vec<Stmt<'a>>)>,
        else_branch: Option<Vec<Stmt<'a>>>,
    },
    While {
        cond: Expr<'a>,
        body: Vec<Stmt<'a>>,
    },
    For {
        init: Option<Box<Stmt<'a>>>,
        cond: Expr<'a>,
        step: Option<Box<Stmt<'a>>>,
        body: Vec<Stmt<'a>>,
    },
    ForRange {
        slot: usize,
        start: Expr<'a>,
        end: Expr<'a>,
        inclusive: bool,
        body: Vec<Stmt<'a>>,
    },
    FuncDecl {
        name: &'a str,
        is_public: bool,
        param_slots: Vec<usize>,
        body: Vec<Stmt<'a>>,
    },
}

pub struct CompiledProgram<'a> {
    pub stmts: Vec<Stmt<'a>>,
    pub num_slots: usize,
    pub slot_names: Vec<&'a str>,
}

pub struct AstCompiler<'a> {
    slot_map: HashMap<&'a str, usize>,
    slot_names: Vec<&'a str>,
}

impl<'a> Default for AstCompiler<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> AstCompiler<'a> {
    pub fn new() -> Self {
        Self {
            slot_map: HashMap::new(),
            slot_names: Vec::new(),
        }
    }

    pub fn get_or_alloc_slot(&mut self, name: &'a str) -> usize {
        if let Some(&slot) = self.slot_map.get(name) {
            slot
        } else {
            let slot = self.slot_names.len();
            self.slot_names.push(name);
            self.slot_map.insert(name, slot);
            slot
        }
    }

    pub fn lookup_slot(&self, name: &str) -> Option<usize> {
        self.slot_map.get(name).copied()
    }

    pub fn compile(
        &mut self,
        tokens: &'a [&'a str],
        brace_pairs: &HashMap<usize, usize>,
    ) -> CompiledProgram<'a> {
        let stmts = self.compile_slice(tokens, 0, brace_pairs);
        CompiledProgram {
            stmts,
            num_slots: self.slot_names.len(),
            slot_names: self.slot_names.clone(),
        }
    }

    fn compile_slice(
        &mut self,
        tokens: &'a [&'a str],
        base_offset: usize,
        brace_pairs: &HashMap<usize, usize>,
    ) -> Vec<Stmt<'a>> {
        let mut out: Vec<Stmt<'a>> = Vec::new();
        let mut i = 0;
        let mut start = 0;

        while i < tokens.len() {
            if tokens[i] == "(" || tokens[i] == "[" {
                let (open_tok, close_tok) =
                    if tokens[i] == "(" { ("(", ")") } else { ("[", "]") };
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
                let stmt_slice = &tokens[start..i];
                if let Some(stmt) = self.compile_statement(stmt_slice, base_offset + start, brace_pairs) {
                    out.push(stmt);
                }
                i += 1;
                start = i;
            } else if tokens[i] == "{" {
                let global_open = base_offset + i;
                let global_close = brace_pairs[&global_open];
                let close_idx = global_close - base_offset;
                let header = &tokens[start..i];

                let is_object_literal = !matches!(header.first(), Some(&"for" | &"while" | &"if"))
                    && header.contains(&"=")
                    && header.last() != Some(&"=>");

                if is_object_literal {
                    i = close_idx + 1;
                } else {
                    let body_slice = &tokens[i + 1..close_idx];
                    let body_offset = base_offset + i + 1;

                    if header.first() == Some(&"if") {
                        let mut branches: Vec<(Expr<'a>, Vec<Stmt<'a>>)> = Vec::new();
                        let cond = self.compile_expr(
                            extract_delimited_slice(header, "(", ")"),
                            base_offset + start,
                            brace_pairs,
                        );
                        let body = self.compile_slice(body_slice, body_offset, brace_pairs);
                        branches.push((cond, body));

                        let mut else_branch: Option<Vec<Stmt<'a>>> = None;
                        let mut cursor = close_idx + 1;

                        while cursor < tokens.len() && tokens[cursor] == "else" {
                            if tokens.get(cursor + 1) == Some(&"if") {
                                let next_brace = tokens[cursor + 2..]
                                    .iter()
                                    .position(|&t| t == "{")
                                    .map(|off| cursor + 2 + off)
                                    .expect("Expected '{' after else if");
                                let next_close =
                                    brace_pairs[&(base_offset + next_brace)] - base_offset;

                                let elif_header = &tokens[cursor + 1..next_brace];
                                let elif_cond = self.compile_expr(
                                    extract_delimited_slice(elif_header, "(", ")"),
                                    base_offset + cursor + 1,
                                    brace_pairs,
                                );
                                let elif_body = self.compile_slice(
                                    &tokens[next_brace + 1..next_close],
                                    base_offset + next_brace + 1,
                                    brace_pairs,
                                );
                                branches.push((elif_cond, elif_body));
                                cursor = next_close + 1;
                            } else if tokens.get(cursor + 1) == Some(&"{") {
                                let else_brace = cursor + 1;
                                let else_close =
                                    brace_pairs[&(base_offset + else_brace)] - base_offset;
                                let else_body = self.compile_slice(
                                    &tokens[else_brace + 1..else_close],
                                    base_offset + else_brace + 1,
                                    brace_pairs,
                                );
                                else_branch = Some(else_body);
                                cursor = else_close + 1;
                                break;
                            } else {
                                break;
                            }
                        }

                        // Super-instruction fusion: `if (var < limit) { arr.push(var); }`
                        let mut fused_push: Option<Stmt<'a>> = None;
                        if else_branch.is_none() && branches.len() == 1 {
                            if let (Expr::Binary(lhs, BinOp::Lt, rhs), single_body) =
                                (&branches[0].0, &branches[0].1)
                            {
                                if single_body.len() == 1 {
                                    if let (
                                        Expr::Var(var_slot),
                                        Expr::Number(limit),
                                        Stmt::ArrayPush {
                                            arr_slot,
                                            expr: Expr::Var(push_slot),
                                        },
                                    ) = (&**lhs, &**rhs, &single_body[0])
                                    {
                                        if var_slot == push_slot {
                                            fused_push = Some(Stmt::IfLtPushVar {
                                                var_slot: *var_slot,
                                                limit: *limit,
                                                arr_slot: *arr_slot,
                                            });
                                        }
                                    }
                                }
                            }
                        }

                        if let Some(fused) = fused_push {
                            out.push(fused);
                        } else {
                            out.push(Stmt::If {
                                branches,
                                else_branch,
                            });
                        }

                        i = cursor;
                        start = i;
                    } else {
                        if let Some(stmt) =
                            self.compile_block(header, body_slice, body_offset, brace_pairs)
                        {
                            out.push(stmt);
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
        out
    }

    fn compile_statement(
        &mut self,
        stmt: &'a [&'a str],
        base_offset: usize,
        brace_pairs: &HashMap<usize, usize>,
    ) -> Option<Stmt<'a>> {
        if stmt.is_empty() {
            return None;
        }
        let (is_public, decl_offset, decl) = match stmt.first().copied().unwrap_or("") {
            "public" => (true, base_offset + 1, &stmt[1..]),
            "private" => (false, base_offset + 1, &stmt[1..]),
            _ => (false, base_offset, stmt),
        };
        if decl.is_empty() {
            return None;
        }
        match decl.first().copied().unwrap_or("") {
            "return" => Some(Stmt::Return(self.compile_expr(
                &decl[1..],
                decl_offset + 1,
                brace_pairs,
            ))),
            "let" | "const" => {
                if decl.len() >= 4 && decl.get(2) == Some(&"=") {
                    let name = decl[1];
                    let slot = self.get_or_alloc_slot(name);
                    let expr = self.compile_expr(&decl[3..], decl_offset + 3, brace_pairs);
                    Some(Stmt::Let {
                        slot,
                        name,
                        is_public,
                        expr,
                    })
                } else {
                    None
                }
            }
            "print" => {
                let (inside, inside_offset) =
                    extract_delimited_with_offset(decl, decl_offset, "(", ")");
                let args = split_by_top_level_comma_with_offset(inside, inside_offset)
                    .into_iter()
                    .map(|(s, off)| self.compile_expr(s, off, brace_pairs))
                    .collect();
                Some(Stmt::Print(args))
            }
            "import" => {
                let (inside, inside_offset) =
                    extract_delimited_with_offset(decl, decl_offset, "(", ")");
                Some(Stmt::ImportStmt(self.compile_expr(
                    inside,
                    inside_offset,
                    brace_pairs,
                )))
            }
            first => {
                if decl.len() >= 5 && decl.get(1) == Some(&".") && decl.get(3) == Some(&"(") {
                    let method_name = decl[2];
                    let (inside, inside_offset) =
                        extract_delimited_with_offset(decl, decl_offset, "(", ")");
                    if method_name == "push" {
                        let arr_slot = self.get_or_alloc_slot(first);
                        let arg_expr =
                            self.compile_expr(inside, inside_offset, brace_pairs);
                        return Some(Stmt::ArrayPush {
                            arr_slot,
                            expr: arg_expr,
                        });
                    }
                    let obj_expr = self.compile_expr(&decl[..1], decl_offset, brace_pairs);
                    let args = split_by_top_level_comma_with_offset(inside, inside_offset)
                        .into_iter()
                        .map(|(s, off)| self.compile_expr(s, off, brace_pairs))
                        .collect();
                    return Some(Stmt::ExprStmt(Expr::MethodCall(
                        Box::new(obj_expr),
                        method_name,
                        args,
                    )));
                }
                if decl.len() >= 5 && decl.get(1) == Some(&".") && decl.get(3) == Some(&"=") {
                    let obj_slot = self.get_or_alloc_slot(first);
                    let key = decl[2];
                    let expr = self.compile_expr(&decl[4..], decl_offset + 4, brace_pairs);
                    return Some(Stmt::PropAssign {
                        obj_slot,
                        key,
                        expr,
                    });
                }
                if decl.len() >= 6 && decl.get(1) == Some(&"[") {
                    if let Some(close_bracket) = decl.iter().position(|&t| t == "]") {
                        if decl.get(close_bracket + 1) == Some(&"=") {
                            let obj_slot = self.get_or_alloc_slot(first);
                            let index = self.compile_expr(
                                &decl[2..close_bracket],
                                decl_offset + 2,
                                brace_pairs,
                            );
                            let expr = self.compile_expr(
                                &decl[close_bracket + 2..],
                                decl_offset + close_bracket + 2,
                                brace_pairs,
                            );
                            return Some(Stmt::IndexAssign {
                                obj_slot,
                                index,
                                expr,
                            });
                        }
                    }
                }
                if decl.len() >= 3
                    && matches!(
                        decl.get(1).copied().unwrap_or(""),
                        "+=" | "-=" | "*=" | "/="
                    )
                {
                    let slot = self.get_or_alloc_slot(first);
                    let op = match decl[1] {
                        "+=" => BinOp::Add,
                        "-=" => BinOp::Sub,
                        "*=" => BinOp::Mul,
                        "/=" => BinOp::Div,
                        _ => BinOp::Add,
                    };
                    let expr = self.compile_expr(&decl[2..], decl_offset + 2, brace_pairs);
                    // Super-instruction fusion: sum += i or sum += i * 2
                    if op == BinOp::Add {
                        match &expr {
                            Expr::Var(var_slot) => {
                                return Some(Stmt::AddScaledVar {
                                    target_slot: slot,
                                    var_slot: *var_slot,
                                    scale: 1.0,
                                });
                            }
                            Expr::Binary(lhs, BinOp::Mul, rhs) => {
                                if let (Expr::Var(var_slot), Expr::Number(scale)) =
                                    (&**lhs, &**rhs)
                                {
                                    return Some(Stmt::AddScaledVar {
                                        target_slot: slot,
                                        var_slot: *var_slot,
                                        scale: *scale,
                                    });
                                }
                                if let (Expr::Number(scale), Expr::Var(var_slot)) =
                                    (&**lhs, &**rhs)
                                {
                                    return Some(Stmt::AddScaledVar {
                                        target_slot: slot,
                                        var_slot: *var_slot,
                                        scale: *scale,
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                    return Some(Stmt::CompoundAssign { slot, op, expr });
                }
                if decl.len() >= 3 && decl.get(1) == Some(&"=") {
                    let slot = self.get_or_alloc_slot(first);
                    let expr = self.compile_expr(&decl[2..], decl_offset + 2, brace_pairs);
                    return Some(Stmt::Assign { slot, expr });
                }
                if decl.len() == 2 && matches!(decl.get(1).copied().unwrap_or(""), "++" | "--") {
                    let slot = self.get_or_alloc_slot(first);
                    let delta = if decl[1] == "++" { 1.0 } else { -1.0 };
                    return Some(Stmt::IncDec { slot, delta });
                }
                if decl.len() >= 3 && decl.get(1) == Some(&"(") {
                    let (inside, inside_offset) =
                        extract_delimited_with_offset(decl, decl_offset, "(", ")");
                    let args = split_by_top_level_comma_with_offset(inside, inside_offset)
                        .into_iter()
                        .map(|(s, off)| self.compile_expr(s, off, brace_pairs))
                        .collect();
                    return Some(Stmt::ExprStmt(Expr::Call(first, args)));
                }
                None
            }
        }
    }

    fn compile_block(
        &mut self,
        header: &'a [&'a str],
        body_slice: &'a [&'a str],
        body_offset: usize,
        brace_pairs: &HashMap<usize, usize>,
    ) -> Option<Stmt<'a>> {
        if header.is_empty() {
            return None;
        }
        let (is_public, decl_offset, decl) = match header.first().copied().unwrap_or("") {
            "public" => (true, 1, &header[1..]),
            "private" => (false, 1, &header[1..]),
            _ => (false, 0, header),
        };
        if decl.is_empty() {
            return None;
        }
        match decl.first().copied().unwrap_or("") {
            "while" => {
                let (inside, inside_offset) =
                    extract_delimited_with_offset(decl, decl_offset, "(", ")");
                let cond = self.compile_expr(inside, inside_offset, brace_pairs);
                let body = self.compile_slice(body_slice, body_offset, brace_pairs);
                Some(Stmt::While { cond, body })
            }
            "for" => {
                let inside = extract_delimited_slice(decl, "(", ")");
                let parts: Vec<&[&'a str]> = inside.split(|&t| t == ";").collect();
                if parts.len() == 3 {
                    let init_stmt = self.compile_statement(parts[0], decl_offset, brace_pairs);
                    let cond = self.compile_expr(parts[1], decl_offset, brace_pairs);
                    let step_stmt = self.compile_statement(parts[2], decl_offset, brace_pairs);
                    let body = self.compile_slice(body_slice, body_offset, brace_pairs);
                    if let (
                        Some(Stmt::Let {
                            slot: init_slot,
                            is_public: false,
                            expr: start_expr,
                            ..
                        }),
                        Expr::Binary(lhs, op @ (BinOp::Lt | BinOp::Lte), end_expr),
                        Some(Stmt::IncDec {
                            slot: step_slot,
                            delta,
                        }),
                    ) = (&init_stmt, &cond, &step_stmt)
                    {
                        if let Expr::Var(cond_slot) = **lhs {
                            if *init_slot == cond_slot
                                && *init_slot == *step_slot
                                && *delta == 1.0
                            {
                                return Some(Stmt::ForRange {
                                    slot: *init_slot,
                                    start: start_expr.clone(),
                                    end: (**end_expr).clone(),
                                    inclusive: *op == BinOp::Lte,
                                    body,
                                });
                            }
                        }
                    }
                    Some(Stmt::For {
                        init: init_stmt.map(Box::new),
                        cond,
                        step: step_stmt.map(Box::new),
                        body,
                    })
                } else {
                    None
                }
            }
            "const" | "let" => {
                if decl.len() >= 4 && decl.get(2) == Some(&"=") && decl.last() == Some(&"=>") {
                    let name = decl[1];
                    let inside = extract_delimited_slice(decl, "(", ")");
                    let mut param_slots: Vec<usize> = Vec::new();
                    for p in split_by_top_level_comma(inside) {
                        if let Some(&param_name) = p.first() {
                            param_slots.push(self.get_or_alloc_slot(param_name));
                        }
                    }
                    let body = self.compile_slice(body_slice, body_offset, brace_pairs);
                    Some(Stmt::FuncDecl {
                        name,
                        is_public,
                        param_slots,
                        body,
                    })
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn compile_expr(
        &mut self,
        expr: &'a [&'a str],
        base_offset: usize,
        brace_pairs: &HashMap<usize, usize>,
    ) -> Expr<'a> {
        if expr.is_empty() {
            return Expr::Text("");
        }
        if expr.len() == 1 {
            return self.compile_atom(expr[0]);
        }
        if let Some((params_slice, body_slice, body_offset)) =
            split_arrow_func_with_offset(expr, base_offset)
        {
            let param_slots = split_by_top_level_comma(params_slice)
                .into_iter()
                .filter_map(|p| p.first().copied())
                .map(|name| self.get_or_alloc_slot(name))
                .collect();
            let body = self.compile_slice(body_slice, body_offset, brace_pairs);
            return Expr::Func { param_slots, body };
        }
        if is_wrapped_in_parens(expr) {
            return self.compile_expr(&expr[1..expr.len() - 1], base_offset + 1, brace_pairs);
        }
        if expr.first() == Some(&"!") {
            return Expr::UnaryNot(Box::new(self.compile_expr(
                &expr[1..],
                base_offset + 1,
                brace_pairs,
            )));
        }
        if let Some(op_idx) = find_top_level_op(expr, &["==", "!=", "<", ">", "<=", ">="]) {
            if op_idx > 0 && op_idx + 1 < expr.len() {
                let op = match expr[op_idx] {
                    "==" => BinOp::Eq,
                    "!=" => BinOp::Neq,
                    "<" => BinOp::Lt,
                    ">" => BinOp::Gt,
                    "<=" => BinOp::Lte,
                    ">=" => BinOp::Gte,
                    _ => BinOp::Eq,
                };
                return Expr::Binary(
                    Box::new(self.compile_expr(&expr[..op_idx], base_offset, brace_pairs)),
                    op,
                    Box::new(self.compile_expr(
                        &expr[op_idx + 1..],
                        base_offset + op_idx + 1,
                        brace_pairs,
                    )),
                );
            }
        }
        if let Some(op_idx) = find_top_level_op(expr, &["+", "-"]) {
            if op_idx > 0 && op_idx + 1 < expr.len() {
                let op = if expr[op_idx] == "+" {
                    BinOp::Add
                } else {
                    BinOp::Sub
                };
                return Expr::Binary(
                    Box::new(self.compile_expr(&expr[..op_idx], base_offset, brace_pairs)),
                    op,
                    Box::new(self.compile_expr(
                        &expr[op_idx + 1..],
                        base_offset + op_idx + 1,
                        brace_pairs,
                    )),
                );
            }
        }
        if let Some(op_idx) = find_top_level_op(expr, &["*", "/"]) {
            if op_idx > 0 && op_idx + 1 < expr.len() {
                let op = if expr[op_idx] == "*" {
                    BinOp::Mul
                } else {
                    BinOp::Div
                };
                return Expr::Binary(
                    Box::new(self.compile_expr(&expr[..op_idx], base_offset, brace_pairs)),
                    op,
                    Box::new(self.compile_expr(
                        &expr[op_idx + 1..],
                        base_offset + op_idx + 1,
                        brace_pairs,
                    )),
                );
            }
        }
        if expr.len() >= 3
            && expr.first() == Some(&"import")
            && expr.get(1) == Some(&"(")
            && expr.last() == Some(&")")
        {
            let (inside, inside_offset) =
                extract_delimited_with_offset(expr, base_offset, "(", ")");
            return Expr::Import(Box::new(self.compile_expr(
                inside,
                inside_offset,
                brace_pairs,
            )));
        }
        if expr.len() >= 5
            && expr.get(1) == Some(&".")
            && expr.get(3) == Some(&"(")
            && expr.last() == Some(&")")
        {
            let obj = self.compile_expr(&expr[..1], base_offset, brace_pairs);
            let method = expr[2];
            let (inside, inside_offset) =
                extract_delimited_with_offset(expr, base_offset, "(", ")");
            let args = split_by_top_level_comma_with_offset(inside, inside_offset)
                .into_iter()
                .map(|(s, off)| self.compile_expr(s, off, brace_pairs))
                .collect();
            return Expr::MethodCall(Box::new(obj), method, args);
        }
        if expr.first() == Some(&"{") && expr.last() == Some(&"}") {
            let inner = &expr[1..expr.len() - 1];
            let mut entries: Vec<(&'a str, Expr<'a>)> = Vec::new();
            for (entry, entry_off) in split_by_top_level_comma_with_offset(inner, base_offset + 1) {
                if let Some(colon_idx) = entry.iter().position(|&t| t == ":") {
                    if colon_idx > 0 && colon_idx + 1 < entry.len() {
                        let key = entry[0].trim_matches('"');
                        let val = self.compile_expr(
                            &entry[colon_idx + 1..],
                            entry_off + colon_idx + 1,
                            brace_pairs,
                        );
                        entries.push((key, val));
                    }
                }
            }
            return Expr::Object(entries);
        }
        if expr.first() == Some(&"[") && expr.last() == Some(&"]") {
            let inner = &expr[1..expr.len() - 1];
            let items = split_by_top_level_comma_with_offset(inner, base_offset + 1)
                .into_iter()
                .map(|(s, off)| self.compile_expr(s, off, brace_pairs))
                .collect();
            return Expr::Array(items);
        }
        if expr.len() == 3 && expr.get(1) == Some(&".") {
            let obj = self.compile_expr(&expr[..1], base_offset, brace_pairs);
            return Expr::PropAccess(Box::new(obj), expr[2]);
        }
        if expr.len() >= 4 && expr.get(1) == Some(&"[") && expr.last() == Some(&"]") {
            let obj = self.compile_expr(&expr[..1], base_offset, brace_pairs);
            let idx = self.compile_expr(&expr[2..expr.len() - 1], base_offset + 2, brace_pairs);
            return Expr::IndexAccess(Box::new(obj), Box::new(idx));
        }
        if expr.len() >= 3 && expr.get(1) == Some(&"(") && expr.last() == Some(&")") {
            let (inside, inside_offset) =
                extract_delimited_with_offset(expr, base_offset, "(", ")");
            let args = split_by_top_level_comma_with_offset(inside, inside_offset)
                .into_iter()
                .map(|(s, off)| self.compile_expr(s, off, brace_pairs))
                .collect();
            return Expr::Call(expr[0], args);
        }
        self.compile_atom(expr[0])
    }

    fn compile_atom(&mut self, token: &'a str) -> Expr<'a> {
        if token == "true" {
            return Expr::Bool(true);
        }
        if token == "false" {
            return Expr::Bool(false);
        }
        if token.starts_with('"') && token.ends_with('"') && token.len() >= 2 {
            return Expr::Text(&token[1..token.len() - 1]);
        }
        let parsed_num: Result<f64, _> = token.parse();
        if let Ok(num) = parsed_num {
            return Expr::Number(num);
        }
        let slot = self.get_or_alloc_slot(token);
        Expr::Var(slot)
    }
}

fn split_arrow_func_with_offset<'a>(
    expr: &'a [&'a str],
    base_offset: usize,
) -> Option<(&'a [&'a str], &'a [&'a str], usize)> {
    if expr.first() != Some(&"(") {
        return None;
    }
    let mut depth = 0;
    let mut close_paren = None;
    for (i, &tok) in expr.iter().enumerate() {
        if tok == "(" {
            depth += 1;
        } else if tok == ")" {
            depth -= 1;
            if depth == 0 {
                close_paren = Some(i);
                break;
            }
        }
    }
    let cp = close_paren?;
    if expr.get(cp + 1) != Some(&"=>")
        || expr.get(cp + 2) != Some(&"{")
        || expr.last() != Some(&"}")
    {
        return None;
    }
    // Verify the opening `{` at `cp + 2` matches the final `}` at `expr.len() - 1`
    let mut brace_depth = 0;
    for (i, &tok) in expr[cp + 2..].iter().enumerate() {
        if tok == "{" {
            brace_depth += 1;
        } else if tok == "}" {
            brace_depth -= 1;
            if brace_depth == 0 && cp + 2 + i != expr.len() - 1 {
                return None;
            }
        }
    }
    let params_slice = &expr[1..cp];
    let body_slice = &expr[cp + 3..expr.len() - 1];
    Some((params_slice, body_slice, base_offset + cp + 3))
}

fn split_by_top_level_comma<'a>(slice: &'a [&'a str]) -> Vec<&'a [&'a str]> {
    split_by_top_level_comma_with_offset(slice, 0)
        .into_iter()
        .map(|(s, _)| s)
        .collect()
}

fn split_by_top_level_comma_with_offset<'a>(
    slice: &'a [&'a str],
    base_offset: usize,
) -> Vec<(&'a [&'a str], usize)> {
    let mut parts: Vec<(&'a [&'a str], usize)> = Vec::new();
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
                    parts.push((&slice[start..i], base_offset + start));
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < slice.len() {
        parts.push((&slice[start..], base_offset + start));
    }
    parts
}

fn extract_delimited_slice<'a>(
    slice: &'a [&'a str],
    open_tok: &str,
    close_tok: &str,
) -> &'a [&'a str] {
    extract_delimited_with_offset(slice, 0, open_tok, close_tok).0
}

fn extract_delimited_with_offset<'a>(
    slice: &'a [&'a str],
    base_offset: usize,
    open_tok: &str,
    close_tok: &str,
) -> (&'a [&'a str], usize) {
    let mut depth = 0;
    let mut open_idx: Option<usize> = None;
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
                    return (&slice[o + 1..i], base_offset + o + 1);
                }
            }
        }
    }
    (&[], base_offset)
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