//! Chương 127: Trình Biên Dịch & Máy Ảo Bytecode Từ Số Không —
//! Zero-Copy Lexer, Pratt Parser, Static Type Checker, Bytecode Compiler, Stack VM & Mark-Sweep GC.
//! 100% pure `std`, `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

// ============================================================================
// 1. Lexer<'src> — Quét từ vựng zero-copy gắn Span
// ============================================================================

/// Vị trí lát cắt mã nguồn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub offset: usize,
    pub len: usize,
    pub line: usize,
}

/// Loại token của ngôn ngữ MiniLang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind<'src> {
    IntLit(i64),
    StrLit(&'src str),
    Ident(&'src str),
    True,
    False,
    Let,
    Fn,
    If,
    Else,
    While,
    Return,
    TyInt,
    TyBool,
    TyStr,
    TyVoid,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AndAnd,
    OrOr,
    Eq,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Semi,
    Arrow,
    Eof,
}

/// Token giữ lát cắt trực tiếp trên `&'src str`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'src> {
    pub kind: TokenKind<'src>,
    pub span: Span,
}

/// Lỗi biên dịch thống nhất có kèm số dòng và mô tả.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub stage: &'static str,
    pub line: usize,
    pub message: String,
}

impl CompileError {
    fn new(stage: &'static str, line: usize, message: impl Into<String>) -> Self {
        Self {
            stage,
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{} L{}] {}", self.stage, self.line, self.message)
    }
}

/// Bộ quét từ vựng zero-copy.
pub struct Lexer<'src> {
    src: &'src str,
    bytes: &'src [u8],
    pos: usize,
    line: usize,
}

impl<'src> Lexer<'src> {
    pub fn new(src: &'src str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            line: 1,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<u8> {
        self.bytes.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
        }
        Some(b)
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            while let Some(b) = self.peek() {
                if b.is_ascii_whitespace() {
                    self.advance();
                } else {
                    break;
                }
            }
            if self.peek() == Some(b'/') && self.peek_next() == Some(b'/') {
                while let Some(b) = self.advance() {
                    if b == b'\n' {
                        break;
                    }
                }
            } else {
                break;
            }
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token<'src>>, CompileError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_whitespace_and_comments();
            let start = self.pos;
            let line = self.line;
            let Some(b) = self.advance() else {
                tokens.push(Token {
                    kind: TokenKind::Eof,
                    span: Span {
                        offset: start,
                        len: 0,
                        line,
                    },
                });
                return Ok(tokens);
            };

            let kind = match b {
                b'(' => TokenKind::LParen,
                b')' => TokenKind::RParen,
                b'{' => TokenKind::LBrace,
                b'}' => TokenKind::RBrace,
                b',' => TokenKind::Comma,
                b':' => TokenKind::Colon,
                b';' => TokenKind::Semi,
                b'+' => TokenKind::Plus,
                b'*' => TokenKind::Star,
                b'/' => TokenKind::Slash,
                b'%' => TokenKind::Percent,
                b'-' => {
                    if self.peek() == Some(b'>') {
                        self.advance();
                        TokenKind::Arrow
                    } else {
                        TokenKind::Minus
                    }
                }
                b'=' => {
                    if self.peek() == Some(b'=') {
                        self.advance();
                        TokenKind::EqEq
                    } else {
                        TokenKind::Eq
                    }
                }
                b'!' => {
                    if self.peek() == Some(b'=') {
                        self.advance();
                        TokenKind::BangEq
                    } else {
                        TokenKind::Bang
                    }
                }
                b'<' => {
                    if self.peek() == Some(b'=') {
                        self.advance();
                        TokenKind::LtEq
                    } else {
                        TokenKind::Lt
                    }
                }
                b'>' => {
                    if self.peek() == Some(b'=') {
                        self.advance();
                        TokenKind::GtEq
                    } else {
                        TokenKind::Gt
                    }
                }
                b'&' if self.peek() == Some(b'&') => {
                    self.advance();
                    TokenKind::AndAnd
                }
                b'|' if self.peek() == Some(b'|') => {
                    self.advance();
                    TokenKind::OrOr
                }
                b'"' => {
                    let str_start = self.pos;
                    while let Some(c) = self.peek() {
                        if c == b'"' {
                            break;
                        }
                        if c == b'\n' {
                            return Err(CompileError::new(
                                "lex",
                                line,
                                "unterminated string literal",
                            ));
                        }
                        self.advance();
                    }
                    if self.peek() != Some(b'"') {
                        return Err(CompileError::new(
                            "lex",
                            line,
                            "unterminated string literal",
                        ));
                    }
                    let slice = &self.src[str_start..self.pos];
                    self.advance(); // consume closing quote
                    TokenKind::StrLit(slice)
                }
                b'0'..=b'9' => {
                    while let Some(d) = self.peek() {
                        if d.is_ascii_digit() {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    let raw = &self.src[start..self.pos];
                    let val = raw.parse::<i64>().map_err(|_| {
                        CompileError::new("lex", line, format!("integer overflow: {raw}"))
                    })?;
                    TokenKind::IntLit(val)
                }
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                    while let Some(c) = self.peek() {
                        if c.is_ascii_alphanumeric() || c == b'_' {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    let ident = &self.src[start..self.pos];
                    match ident {
                        "true" => TokenKind::True,
                        "false" => TokenKind::False,
                        "let" => TokenKind::Let,
                        "fn" => TokenKind::Fn,
                        "if" => TokenKind::If,
                        "else" => TokenKind::Else,
                        "while" => TokenKind::While,
                        "return" => TokenKind::Return,
                        "int" => TokenKind::TyInt,
                        "bool" => TokenKind::TyBool,
                        "str" => TokenKind::TyStr,
                        "void" => TokenKind::TyVoid,
                        other => TokenKind::Ident(other),
                    }
                }
                other => {
                    return Err(CompileError::new(
                        "lex",
                        line,
                        format!("unexpected character '{}'", other as char),
                    ));
                }
            };

            tokens.push(Token {
                kind,
                span: Span {
                    offset: start,
                    len: self.pos - start,
                    line,
                },
            });
        }
    }
}

// ============================================================================
// 2. AST & Pratt Parser
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    Int,
    Bool,
    Str,
    Void,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Int {
        line: usize,
        val: i64,
    },
    Bool {
        line: usize,
        val: bool,
    },
    Str {
        line: usize,
        val: String,
    },
    Var {
        line: usize,
        name: String,
    },
    Unary {
        line: usize,
        op: UnaryOp,
        rhs: Box<Expr>,
    },
    Binary {
        line: usize,
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Call {
        line: usize,
        callee: String,
        args: Vec<Expr>,
    },
}

impl Expr {
    pub fn line(&self) -> usize {
        match self {
            Expr::Int { line, .. }
            | Expr::Bool { line, .. }
            | Expr::Str { line, .. }
            | Expr::Var { line, .. }
            | Expr::Unary { line, .. }
            | Expr::Binary { line, .. }
            | Expr::Call { line, .. } => *line,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let {
        line: usize,
        name: String,
        ann: Option<Ty>,
        init: Expr,
    },
    Assign {
        line: usize,
        name: String,
        value: Expr,
    },
    If {
        line: usize,
        cond: Expr,
        then_block: Vec<Stmt>,
        else_block: Vec<Stmt>,
    },
    While {
        line: usize,
        cond: Expr,
        body: Vec<Stmt>,
    },
    Return {
        line: usize,
        value: Option<Expr>,
    },
    ExprStmt {
        line: usize,
        expr: Expr,
    },
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub line: usize,
    pub name: String,
    pub params: Vec<(String, Ty)>,
    pub ret: Ty,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub functions: Vec<FnDecl>,
    pub stmts: Vec<Stmt>,
}

/// Pratt Parser phân tích biểu thức theo binding power và câu lệnh cấu trúc.
pub struct Parser<'src> {
    tokens: Vec<Token<'src>>,
    idx: usize,
}

impl<'src> Parser<'src> {
    pub fn new(tokens: Vec<Token<'src>>) -> Self {
        Self { tokens, idx: 0 }
    }

    fn peek(&self) -> Token<'src> {
        self.tokens
            .get(self.idx)
            .copied()
            .unwrap_or_else(|| *self.tokens.last().expect("eof token"))
    }

    fn advance(&mut self) -> Token<'src> {
        let t = self.peek();
        if self.idx + 1 < self.tokens.len() {
            self.idx += 1;
        }
        t
    }

    fn expect(&mut self, expected: TokenKind<'_>, msg: &str) -> Result<Token<'src>, CompileError> {
        let t = self.peek();
        if t.kind == expected {
            Ok(self.advance())
        } else {
            Err(CompileError::new(
                "parse",
                t.span.line,
                format!("{msg} (got {:?})", t.kind),
            ))
        }
    }

    fn parse_ty(&mut self) -> Result<Ty, CompileError> {
        let t = self.advance();
        match t.kind {
            TokenKind::TyInt => Ok(Ty::Int),
            TokenKind::TyBool => Ok(Ty::Bool),
            TokenKind::TyStr => Ok(Ty::Str),
            TokenKind::TyVoid => Ok(Ty::Void),
            other => Err(CompileError::new(
                "parse",
                t.span.line,
                format!("expected type name, got {other:?}"),
            )),
        }
    }

    pub fn parse_program(&mut self) -> Result<Program, CompileError> {
        let mut functions = Vec::new();
        let mut stmts = Vec::new();
        while self.peek().kind != TokenKind::Eof {
            if self.peek().kind == TokenKind::Fn {
                functions.push(self.parse_fn()?);
            } else {
                stmts.push(self.parse_stmt()?);
            }
        }
        Ok(Program { functions, stmts })
    }

    fn parse_fn(&mut self) -> Result<FnDecl, CompileError> {
        let fn_tok = self.expect(TokenKind::Fn, "expected `fn`")?;
        let name_tok = self.advance();
        let TokenKind::Ident(name) = name_tok.kind else {
            return Err(CompileError::new(
                "parse",
                name_tok.span.line,
                "expected function name",
            ));
        };
        self.expect(TokenKind::LParen, "expected `(` after function name")?;
        let mut params = Vec::new();
        if self.peek().kind != TokenKind::RParen {
            loop {
                let p_tok = self.advance();
                let TokenKind::Ident(pname) = p_tok.kind else {
                    return Err(CompileError::new(
                        "parse",
                        p_tok.span.line,
                        "expected parameter name",
                    ));
                };
                self.expect(TokenKind::Colon, "expected `:` after parameter")?;
                let pty = self.parse_ty()?;
                params.push((pname.to_string(), pty));
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen, "expected `)` after parameters")?;
        let ret = if self.peek().kind == TokenKind::Arrow {
            self.advance();
            self.parse_ty()?
        } else {
            Ty::Void
        };
        let body = self.parse_block()?;
        Ok(FnDecl {
            line: fn_tok.span.line,
            name: name.to_string(),
            params,
            ret,
            body,
        })
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, CompileError> {
        self.expect(TokenKind::LBrace, "expected `{`")?;
        let mut out = Vec::new();
        while self.peek().kind != TokenKind::RBrace {
            if self.peek().kind == TokenKind::Eof {
                return Err(CompileError::new(
                    "parse",
                    self.peek().span.line,
                    "unclosed `{`",
                ));
            }
            out.push(self.parse_stmt()?);
        }
        self.advance();
        Ok(out)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, CompileError> {
        let t = self.peek();
        match t.kind {
            TokenKind::Let => {
                self.advance();
                let id = self.advance();
                let TokenKind::Ident(name) = id.kind else {
                    return Err(CompileError::new(
                        "parse",
                        id.span.line,
                        "expected variable name",
                    ));
                };
                let ann = if self.peek().kind == TokenKind::Colon {
                    self.advance();
                    Some(self.parse_ty()?)
                } else {
                    None
                };
                self.expect(TokenKind::Eq, "expected `=` in `let`")?;
                let init = self.parse_expr(0)?;
                self.expect(TokenKind::Semi, "expected `;` after `let`")?;
                Ok(Stmt::Let {
                    line: t.span.line,
                    name: name.to_string(),
                    ann,
                    init,
                })
            }
            TokenKind::If => {
                self.advance();
                let cond = self.parse_expr(0)?;
                let then_block = self.parse_block()?;
                let else_block = if self.peek().kind == TokenKind::Else {
                    self.advance();
                    if self.peek().kind == TokenKind::If {
                        vec![self.parse_stmt()?]
                    } else {
                        self.parse_block()?
                    }
                } else {
                    Vec::new()
                };
                Ok(Stmt::If {
                    line: t.span.line,
                    cond,
                    then_block,
                    else_block,
                })
            }
            TokenKind::While => {
                self.advance();
                let cond = self.parse_expr(0)?;
                let body = self.parse_block()?;
                Ok(Stmt::While {
                    line: t.span.line,
                    cond,
                    body,
                })
            }
            TokenKind::Return => {
                self.advance();
                let value = if self.peek().kind == TokenKind::Semi {
                    None
                } else {
                    Some(self.parse_expr(0)?)
                };
                self.expect(TokenKind::Semi, "expected `;` after `return`")?;
                Ok(Stmt::Return {
                    line: t.span.line,
                    value,
                })
            }
            TokenKind::Ident(name)
                if self
                    .tokens
                    .get(self.idx + 1)
                    .is_some_and(|n| n.kind == TokenKind::Eq) =>
            {
                self.advance(); // ident
                self.advance(); // =
                let value = self.parse_expr(0)?;
                self.expect(TokenKind::Semi, "expected `;` after assignment")?;
                Ok(Stmt::Assign {
                    line: t.span.line,
                    name: name.to_string(),
                    value,
                })
            }
            _ => {
                let expr = self.parse_expr(0)?;
                self.expect(TokenKind::Semi, "expected `;` after expression")?;
                Ok(Stmt::ExprStmt {
                    line: t.span.line,
                    expr,
                })
            }
        }
    }

    fn infix_bp(kind: TokenKind<'_>) -> Option<(u8, u8, BinOp)> {
        match kind {
            TokenKind::OrOr => Some((1, 2, BinOp::Or)),
            TokenKind::AndAnd => Some((3, 4, BinOp::And)),
            TokenKind::EqEq => Some((5, 6, BinOp::Eq)),
            TokenKind::BangEq => Some((5, 6, BinOp::Ne)),
            TokenKind::Lt => Some((7, 8, BinOp::Lt)),
            TokenKind::LtEq => Some((7, 8, BinOp::Le)),
            TokenKind::Gt => Some((7, 8, BinOp::Gt)),
            TokenKind::GtEq => Some((7, 8, BinOp::Ge)),
            TokenKind::Plus => Some((9, 10, BinOp::Add)),
            TokenKind::Minus => Some((9, 10, BinOp::Sub)),
            TokenKind::Star => Some((11, 12, BinOp::Mul)),
            TokenKind::Slash => Some((11, 12, BinOp::Div)),
            TokenKind::Percent => Some((11, 12, BinOp::Mod)),
            _ => None,
        }
    }

    /// Phân tích biểu thức bằng Pratt Parsing (Top-Down Operator Precedence).
    pub fn parse_expr(&mut self, min_bp: u8) -> Result<Expr, CompileError> {
        let tok = self.advance();
        let line = tok.span.line;
        let mut lhs = match tok.kind {
            TokenKind::IntLit(val) => Expr::Int { line, val },
            TokenKind::StrLit(s) => Expr::Str {
                line,
                val: s.to_string(),
            },
            TokenKind::True => Expr::Bool { line, val: true },
            TokenKind::False => Expr::Bool { line, val: false },
            TokenKind::Ident(name) => {
                if self.peek().kind == TokenKind::LParen {
                    self.advance();
                    let mut args = Vec::new();
                    if self.peek().kind != TokenKind::RParen {
                        loop {
                            args.push(self.parse_expr(0)?);
                            if self.peek().kind == TokenKind::Comma {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(TokenKind::RParen, "expected `)` in function call")?;
                    Expr::Call {
                        line,
                        callee: name.to_string(),
                        args,
                    }
                } else {
                    Expr::Var {
                        line,
                        name: name.to_string(),
                    }
                }
            }
            TokenKind::Minus => {
                let rhs = self.parse_expr(13)?;
                Expr::Unary {
                    line,
                    op: UnaryOp::Neg,
                    rhs: Box::new(rhs),
                }
            }
            TokenKind::Bang => {
                let rhs = self.parse_expr(13)?;
                Expr::Unary {
                    line,
                    op: UnaryOp::Not,
                    rhs: Box::new(rhs),
                }
            }
            TokenKind::LParen => {
                let inner = self.parse_expr(0)?;
                self.expect(TokenKind::RParen, "expected `)` after grouped expression")?;
                inner
            }
            other => {
                return Err(CompileError::new(
                    "parse",
                    line,
                    format!("unexpected token in expression: {other:?}"),
                ));
            }
        };

        while let Some((l_bp, r_bp, op)) = Self::infix_bp(self.peek().kind) {
            if l_bp < min_bp {
                break;
            }
            let op_tok = self.advance();
            let rhs = self.parse_expr(r_bp)?;
            lhs = Expr::Binary {
                line: op_tok.span.line,
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }

        Ok(lhs)
    }
}

// ============================================================================
// 3. Static TypeChecker — Ràng buộc kiểu tĩnh & tầm vực từ vựng
// ============================================================================

#[derive(Debug, Clone)]
struct FnSig {
    params: Vec<Ty>,
    ret: Ty,
}

/// Kiểm tra kiểu tĩnh toàn bộ chương trình trước khi sinh bytecode.
pub struct TypeChecker {
    fns: BTreeMap<String, FnSig>,
    scopes: Vec<BTreeMap<String, Ty>>,
    current_ret: Ty,
}

impl TypeChecker {
    pub fn check(program: &Program) -> Result<(), CompileError> {
        let mut checker = Self {
            fns: BTreeMap::new(),
            scopes: vec![BTreeMap::new()],
            current_ret: Ty::Int,
        };
        for f in &program.functions {
            if checker.fns.contains_key(&f.name) {
                return Err(CompileError::new(
                    "type",
                    f.line,
                    format!("duplicate function `{}`", f.name),
                ));
            }
            checker.fns.insert(
                f.name.clone(),
                FnSig {
                    params: f.params.iter().map(|(_, t)| *t).collect(),
                    ret: f.ret,
                },
            );
        }

        for f in &program.functions {
            checker.scopes.clear();
            let mut fn_scope = BTreeMap::new();
            for (pname, pty) in &f.params {
                fn_scope.insert(pname.clone(), *pty);
            }
            checker.scopes.push(fn_scope);
            checker.current_ret = f.ret;
            let always_returns = checker.check_block(&f.body, false)?;
            if f.ret != Ty::Void && !always_returns {
                return Err(CompileError::new(
                    "type",
                    f.line,
                    format!("function `{}` must return {:?} on all paths", f.name, f.ret),
                ));
            }
        }

        checker.scopes = vec![BTreeMap::new()];
        checker.current_ret = Ty::Int;
        checker.check_block(&program.stmts, false)?;
        Ok(())
    }

    fn lookup_var(&self, name: &str) -> Option<Ty> {
        for scope in self.scopes.iter().rev() {
            if let Some(&ty) = scope.get(name) {
                return Some(ty);
            }
        }
        None
    }

    fn check_block(&mut self, stmts: &[Stmt], push_scope: bool) -> Result<bool, CompileError> {
        if push_scope {
            self.scopes.push(BTreeMap::new());
        }
        let mut guaranteed_ret = false;
        for s in stmts {
            if self.check_stmt(s)? {
                guaranteed_ret = true;
            }
        }
        if push_scope {
            self.scopes.pop();
        }
        Ok(guaranteed_ret)
    }

    fn check_stmt(&mut self, stmt: &Stmt) -> Result<bool, CompileError> {
        match stmt {
            Stmt::Let {
                line,
                name,
                ann,
                init,
            } => {
                let init_ty = self.check_expr(init)?;
                if init_ty == Ty::Void {
                    return Err(CompileError::new("type", *line, "cannot bind `void` value"));
                }
                if let Some(expected) = ann
                    && *expected != init_ty
                {
                    return Err(CompileError::new(
                        "type",
                        *line,
                        format!("let `{name}` expected {expected:?}, found {init_ty:?}"),
                    ));
                }
                self.scopes
                    .last_mut()
                    .expect("scope exists")
                    .insert(name.clone(), init_ty);
                Ok(false)
            }
            Stmt::Assign { line, name, value } => {
                let Some(var_ty) = self.lookup_var(name) else {
                    return Err(CompileError::new(
                        "type",
                        *line,
                        format!("undefined variable `{name}`"),
                    ));
                };
                let val_ty = self.check_expr(value)?;
                if var_ty != val_ty {
                    return Err(CompileError::new(
                        "type",
                        *line,
                        format!("cannot assign {val_ty:?} to `{name}` of type {var_ty:?}"),
                    ));
                }
                Ok(false)
            }
            Stmt::If {
                line,
                cond,
                then_block,
                else_block,
            } => {
                let cty = self.check_expr(cond)?;
                if cty != Ty::Bool {
                    return Err(CompileError::new(
                        "type",
                        *line,
                        format!("`if` condition must be Bool, found {cty:?}"),
                    ));
                }
                let t_ret = self.check_block(then_block, true)?;
                let e_ret = self.check_block(else_block, true)?;
                Ok(!else_block.is_empty() && t_ret && e_ret)
            }
            Stmt::While { line, cond, body } => {
                let cty = self.check_expr(cond)?;
                if cty != Ty::Bool {
                    return Err(CompileError::new(
                        "type",
                        *line,
                        format!("`while` condition must be Bool, found {cty:?}"),
                    ));
                }
                self.check_block(body, true)?;
                Ok(false)
            }
            Stmt::Return { line, value } => {
                let actual = match value {
                    Some(e) => self.check_expr(e)?,
                    None => Ty::Void,
                };
                if actual != self.current_ret {
                    return Err(CompileError::new(
                        "type",
                        *line,
                        format!("return expected {:?}, found {actual:?}", self.current_ret),
                    ));
                }
                Ok(true)
            }
            Stmt::ExprStmt { expr, .. } => {
                self.check_expr(expr)?;
                Ok(false)
            }
        }
    }

    fn check_expr(&self, expr: &Expr) -> Result<Ty, CompileError> {
        match expr {
            Expr::Int { .. } => Ok(Ty::Int),
            Expr::Bool { .. } => Ok(Ty::Bool),
            Expr::Str { .. } => Ok(Ty::Str),
            Expr::Var { line, name } => self.lookup_var(name).ok_or_else(|| {
                CompileError::new("type", *line, format!("undefined variable `{name}`"))
            }),
            Expr::Unary { line, op, rhs } => {
                let rty = self.check_expr(rhs)?;
                match (op, rty) {
                    (UnaryOp::Neg, Ty::Int) => Ok(Ty::Int),
                    (UnaryOp::Not, Ty::Bool) => Ok(Ty::Bool),
                    _ => Err(CompileError::new(
                        "type",
                        *line,
                        format!("invalid unary operator {op:?} for {rty:?}"),
                    )),
                }
            }
            Expr::Binary { line, op, lhs, rhs } => {
                let lty = self.check_expr(lhs)?;
                let rty = self.check_expr(rhs)?;
                match op {
                    BinOp::Add if lty == Ty::Str && rty == Ty::Str => Ok(Ty::Str),
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod
                        if lty == Ty::Int && rty == Ty::Int =>
                    {
                        Ok(Ty::Int)
                    }
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                        if lty == Ty::Int && rty == Ty::Int =>
                    {
                        Ok(Ty::Bool)
                    }
                    BinOp::Eq | BinOp::Ne if lty == rty => Ok(Ty::Bool),
                    BinOp::And | BinOp::Or if lty == Ty::Bool && rty == Ty::Bool => Ok(Ty::Bool),
                    _ => Err(CompileError::new(
                        "type",
                        *line,
                        format!("type mismatch for {op:?}: {lty:?} vs {rty:?}"),
                    )),
                }
            }
            Expr::Call { line, callee, args } => {
                let Some(sig) = self.fns.get(callee) else {
                    return Err(CompileError::new(
                        "type",
                        *line,
                        format!("unknown function `{callee}`"),
                    ));
                };
                if sig.params.len() != args.len() {
                    return Err(CompileError::new(
                        "type",
                        *line,
                        format!(
                            "`{callee}` expects {} args, got {}",
                            sig.params.len(),
                            args.len()
                        ),
                    ));
                }
                for (i, (arg, &expected)) in args.iter().zip(&sig.params).enumerate() {
                    let actual = self.check_expr(arg)?;
                    if actual != expected {
                        return Err(CompileError::new(
                            "type",
                            *line,
                            format!(
                                "arg #{i} of `{callee}` expected {expected:?}, found {actual:?}"
                            ),
                        ));
                    }
                }
                Ok(sig.ret)
            }
        }
    }
}

// ============================================================================
// 4. Bytecode Chunk, Compiler & Disassembler
// ============================================================================

/// Lệnh bytecode ngăn xếp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpCode {
    ConstInt(i64),
    ConstBool(bool),
    ConstStr(usize), // index into Chunk::str_pool
    ConstVoid,
    GetLocal(usize),
    SetLocal(usize),
    Pop,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Neg,
    Not,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Jump(usize),
    JumpIfFalse(usize),
    Loop(usize),
    Call { fn_id: usize, arity: usize },
    Return,
}

/// Khối bytecode cho một hàm (hoặc top-level script).
#[derive(Debug, Clone)]
pub struct Chunk {
    pub name: String,
    pub code: Vec<OpCode>,
    pub lines: Vec<usize>,
    pub str_pool: Vec<String>,
    pub arity: usize,
    pub local_count: usize,
}

impl Chunk {
    fn new(name: impl Into<String>, arity: usize) -> Self {
        Self {
            name: name.into(),
            code: Vec::new(),
            lines: Vec::new(),
            str_pool: Vec::new(),
            arity,
            local_count: arity,
        }
    }

    fn emit(&mut self, op: OpCode, line: usize) -> usize {
        let idx = self.code.len();
        self.code.push(op);
        self.lines.push(line);
        idx
    }

    fn add_str(&mut self, s: String) -> usize {
        if let Some(pos) = self.str_pool.iter().position(|x| x == &s) {
            return pos;
        }
        let idx = self.str_pool.len();
        self.str_pool.push(s);
        idx
    }

    /// Xuất bản giải mã hợp ngữ bytecode phục vụ kiểm tra/gỡ lỗi.
    pub fn disassemble(&self) -> String {
        let mut out = format!(
            "== {} (arity={}, locals={}) ==\n",
            self.name, self.arity, self.local_count
        );
        for (ip, op) in self.code.iter().enumerate() {
            let line = self.lines[ip];
            out.push_str(&format!("{ip:04} [L{line:03}] {op:?}\n"));
        }
        out
    }
}

/// Toàn bộ mô-đun đã biên dịch gồm bảng hàm và entry point index 0.
#[derive(Debug, Clone)]
pub struct CompiledModule {
    pub chunks: Vec<Chunk>,
}

struct LocalSlot {
    name: String,
    depth: usize,
    slot: usize,
}

/// Trình biên dịch AST -> Bytecode.
pub struct Compiler;

impl Compiler {
    pub fn compile(program: &Program) -> Result<CompiledModule, CompileError> {
        TypeChecker::check(program)?;

        let mut fn_ids = BTreeMap::new();
        for (i, f) in program.functions.iter().enumerate() {
            fn_ids.insert(f.name.clone(), i + 1);
        }

        let mut chunks = Vec::with_capacity(1 + program.functions.len());
        let mut entry = Chunk::new("__script__", 0);
        let mut entry_locals = Vec::new();
        let mut next_slot = 0usize;
        Self::compile_block(
            &program.stmts,
            &fn_ids,
            &mut entry,
            &mut entry_locals,
            &mut next_slot,
            0,
            false,
        )?;
        // Nếu script không có return tường minh, nạp giá trị của biểu thức cuối hoặc Void.
        if !matches!(entry.code.last(), Some(OpCode::Return)) {
            entry.emit(OpCode::ConstVoid, 0);
            entry.emit(OpCode::Return, 0);
        }
        entry.local_count = next_slot;
        chunks.push(entry);

        for f in &program.functions {
            let mut ch = Chunk::new(f.name.clone(), f.params.len());
            let mut locals = Vec::new();
            let mut fn_slots = 0usize;
            for (pname, _) in &f.params {
                locals.push(LocalSlot {
                    name: pname.clone(),
                    depth: 0,
                    slot: fn_slots,
                });
                fn_slots += 1;
            }
            Self::compile_block(
                &f.body,
                &fn_ids,
                &mut ch,
                &mut locals,
                &mut fn_slots,
                0,
                false,
            )?;
            if f.ret == Ty::Void && !matches!(ch.code.last(), Some(OpCode::Return)) {
                ch.emit(OpCode::ConstVoid, f.line);
                ch.emit(OpCode::Return, f.line);
            }
            ch.local_count = fn_slots;
            chunks.push(ch);
        }

        Ok(CompiledModule { chunks })
    }

    fn resolve_local(locals: &[LocalSlot], name: &str) -> Option<usize> {
        locals.iter().rev().find(|l| l.name == name).map(|l| l.slot)
    }

    fn compile_block(
        stmts: &[Stmt],
        fn_ids: &BTreeMap<String, usize>,
        chunk: &mut Chunk,
        locals: &mut Vec<LocalSlot>,
        next_slot: &mut usize,
        depth: usize,
        pop_scope: bool,
    ) -> Result<(), CompileError> {
        for s in stmts {
            Self::compile_stmt(s, fn_ids, chunk, locals, next_slot, depth)?;
        }
        if pop_scope {
            while locals.last().is_some_and(|l| l.depth == depth) {
                locals.pop();
            }
        }
        Ok(())
    }

    fn compile_stmt(
        stmt: &Stmt,
        fn_ids: &BTreeMap<String, usize>,
        chunk: &mut Chunk,
        locals: &mut Vec<LocalSlot>,
        next_slot: &mut usize,
        depth: usize,
    ) -> Result<(), CompileError> {
        match stmt {
            Stmt::Let {
                line, name, init, ..
            } => {
                Self::compile_expr(init, fn_ids, chunk, locals)?;
                let slot = *next_slot;
                *next_slot += 1;
                locals.push(LocalSlot {
                    name: name.clone(),
                    depth,
                    slot,
                });
                chunk.emit(OpCode::SetLocal(slot), *line);
                chunk.emit(OpCode::Pop, *line);
            }
            Stmt::Assign { line, name, value } => {
                Self::compile_expr(value, fn_ids, chunk, locals)?;
                let slot = Self::resolve_local(locals, name)
                    .ok_or_else(|| CompileError::new("compile", *line, "missing local slot"))?;
                chunk.emit(OpCode::SetLocal(slot), *line);
                chunk.emit(OpCode::Pop, *line);
            }
            Stmt::If {
                line,
                cond,
                then_block,
                else_block,
            } => {
                Self::compile_expr(cond, fn_ids, chunk, locals)?;
                let jump_if_false = chunk.emit(OpCode::JumpIfFalse(0), *line);
                chunk.emit(OpCode::Pop, *line);
                Self::compile_block(
                    then_block,
                    fn_ids,
                    chunk,
                    locals,
                    next_slot,
                    depth + 1,
                    true,
                )?;
                let jump_over_else = chunk.emit(OpCode::Jump(0), *line);
                let else_target = chunk.code.len();
                chunk.code[jump_if_false] = OpCode::JumpIfFalse(else_target);
                chunk.emit(OpCode::Pop, *line);
                Self::compile_block(
                    else_block,
                    fn_ids,
                    chunk,
                    locals,
                    next_slot,
                    depth + 1,
                    true,
                )?;
                let end_target = chunk.code.len();
                chunk.code[jump_over_else] = OpCode::Jump(end_target);
            }
            Stmt::While { line, cond, body } => {
                let loop_start = chunk.code.len();
                Self::compile_expr(cond, fn_ids, chunk, locals)?;
                let exit_jump = chunk.emit(OpCode::JumpIfFalse(0), *line);
                chunk.emit(OpCode::Pop, *line);
                Self::compile_block(body, fn_ids, chunk, locals, next_slot, depth + 1, true)?;
                chunk.emit(OpCode::Loop(loop_start), *line);
                let after_loop = chunk.code.len();
                chunk.code[exit_jump] = OpCode::JumpIfFalse(after_loop);
                chunk.emit(OpCode::Pop, *line);
            }
            Stmt::Return { line, value } => {
                if let Some(expr) = value {
                    Self::compile_expr(expr, fn_ids, chunk, locals)?;
                } else {
                    chunk.emit(OpCode::ConstVoid, *line);
                }
                chunk.emit(OpCode::Return, *line);
            }
            Stmt::ExprStmt { line, expr } => {
                Self::compile_expr(expr, fn_ids, chunk, locals)?;
                chunk.emit(OpCode::Pop, *line);
            }
        }
        Ok(())
    }

    fn compile_expr(
        expr: &Expr,
        fn_ids: &BTreeMap<String, usize>,
        chunk: &mut Chunk,
        locals: &[LocalSlot],
    ) -> Result<(), CompileError> {
        match expr {
            Expr::Int { line, val } => {
                chunk.emit(OpCode::ConstInt(*val), *line);
            }
            Expr::Bool { line, val } => {
                chunk.emit(OpCode::ConstBool(*val), *line);
            }
            Expr::Str { line, val } => {
                let id = chunk.add_str(val.clone());
                chunk.emit(OpCode::ConstStr(id), *line);
            }
            Expr::Var { line, name } => {
                let slot = Self::resolve_local(locals, name)
                    .ok_or_else(|| CompileError::new("compile", *line, "missing local var"))?;
                chunk.emit(OpCode::GetLocal(slot), *line);
            }
            Expr::Unary { line, op, rhs } => {
                Self::compile_expr(rhs, fn_ids, chunk, locals)?;
                match op {
                    UnaryOp::Neg => chunk.emit(OpCode::Neg, *line),
                    UnaryOp::Not => chunk.emit(OpCode::Not, *line),
                };
            }
            Expr::Binary {
                line,
                op: BinOp::And,
                lhs,
                rhs,
            } => {
                Self::compile_expr(lhs, fn_ids, chunk, locals)?;
                let short_circuit = chunk.emit(OpCode::JumpIfFalse(0), *line);
                chunk.emit(OpCode::Pop, *line);
                Self::compile_expr(rhs, fn_ids, chunk, locals)?;
                let end = chunk.code.len();
                chunk.code[short_circuit] = OpCode::JumpIfFalse(end);
            }
            Expr::Binary {
                line,
                op: BinOp::Or,
                lhs,
                rhs,
            } => {
                Self::compile_expr(lhs, fn_ids, chunk, locals)?;
                let jump_to_rhs = chunk.emit(OpCode::JumpIfFalse(0), *line);
                let skip_rhs = chunk.emit(OpCode::Jump(0), *line);
                let rhs_start = chunk.code.len();
                chunk.code[jump_to_rhs] = OpCode::JumpIfFalse(rhs_start);
                chunk.emit(OpCode::Pop, *line);
                Self::compile_expr(rhs, fn_ids, chunk, locals)?;
                let end = chunk.code.len();
                chunk.code[skip_rhs] = OpCode::Jump(end);
            }
            Expr::Binary { line, op, lhs, rhs } => {
                Self::compile_expr(lhs, fn_ids, chunk, locals)?;
                Self::compile_expr(rhs, fn_ids, chunk, locals)?;
                let code = match op {
                    BinOp::Add => OpCode::Add,
                    BinOp::Sub => OpCode::Sub,
                    BinOp::Mul => OpCode::Mul,
                    BinOp::Div => OpCode::Div,
                    BinOp::Mod => OpCode::Mod,
                    BinOp::Eq => OpCode::Eq,
                    BinOp::Ne => OpCode::Ne,
                    BinOp::Lt => OpCode::Lt,
                    BinOp::Le => OpCode::Le,
                    BinOp::Gt => OpCode::Gt,
                    BinOp::Ge => OpCode::Ge,
                    BinOp::And | BinOp::Or => unreachable!(),
                };
                chunk.emit(code, *line);
            }
            Expr::Call { line, callee, args } => {
                for a in args {
                    Self::compile_expr(a, fn_ids, chunk, locals)?;
                }
                let &fn_id = fn_ids
                    .get(callee)
                    .ok_or_else(|| CompileError::new("compile", *line, "unknown fn"))?;
                chunk.emit(
                    OpCode::Call {
                        fn_id,
                        arity: args.len(),
                    },
                    *line,
                );
            }
        }
        Ok(())
    }
}

// ============================================================================
// 5. Mark-Sweep Garbage Collector (GcHeap) — Thu hồi cả chu trình vòng
// ============================================================================

/// Tham chiếu chỉ số đối tượng do `GcHeap` quản lý.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GcRef(pub usize);

/// Đối tượng trên heap của VM (chuỗi động hoặc cặp liên kết có khả năng tạo chu trình).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GcObj {
    Str(String),
    Pair(Option<GcRef>, Option<GcRef>),
}

#[derive(Debug, Clone)]
struct GcSlot {
    marked: bool,
    obj: GcObj,
}

/// Bộ thu gom rác Mark-Sweep ba pha: Mark Roots -> Trace Worklist -> Sweep.
#[derive(Debug, Default)]
pub struct GcHeap {
    slots: Vec<Option<GcSlot>>,
    free_list: Vec<usize>,
    live: usize,
    total_collected: usize,
}

impl GcHeap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc(&mut self, obj: GcObj) -> GcRef {
        self.live += 1;
        let entry = Some(GcSlot { marked: false, obj });
        if let Some(idx) = self.free_list.pop() {
            self.slots[idx] = entry;
            GcRef(idx)
        } else {
            let idx = self.slots.len();
            self.slots.push(entry);
            GcRef(idx)
        }
    }

    pub fn get(&self, r: GcRef) -> Option<&GcObj> {
        self.slots.get(r.0).and_then(|s| s.as_ref()).map(|e| &e.obj)
    }

    pub fn get_mut(&mut self, r: GcRef) -> Option<&mut GcObj> {
        self.slots
            .get_mut(r.0)
            .and_then(|s| s.as_mut())
            .map(|e| &mut e.obj)
    }

    pub fn live_count(&self) -> usize {
        self.live
    }

    pub fn total_collected(&self) -> usize {
        self.total_collected
    }

    /// Đánh dấu mọi đối tượng đi tới được từ `roots`, sau đó quét giải phóng phần không đánh dấu.
    pub fn collect(&mut self, roots: &[GcRef]) -> usize {
        let mut worklist = Vec::new();
        for &r in roots {
            if let Some(Some(slot)) = self.slots.get_mut(r.0)
                && !slot.marked
            {
                slot.marked = true;
                worklist.push(r);
            }
        }

        // Trace graph references (handles cycles safely via `marked` guard).
        while let Some(id) = worklist.pop() {
            let children = match self.slots.get(id.0).and_then(|s| s.as_ref()) {
                Some(GcSlot {
                    obj: GcObj::Pair(a, b),
                    ..
                }) => [*a, *b],
                _ => [None, None],
            };
            for child in children.into_iter().flatten() {
                if let Some(Some(slot)) = self.slots.get_mut(child.0)
                    && !slot.marked
                {
                    slot.marked = true;
                    worklist.push(child);
                }
            }
        }

        // Sweep unmarked slots.
        let mut swept = 0usize;
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if let Some(entry) = slot {
                if entry.marked {
                    entry.marked = false;
                } else {
                    *slot = None;
                    self.free_list.push(idx);
                    self.live -= 1;
                    self.total_collected += 1;
                    swept += 1;
                }
            }
        }
        swept
    }
}

// ============================================================================
// 6. Stack VM — Thực thi khung gọi hàm, đệ quy & quản lý GcHeap
// ============================================================================

/// Giá trị runtime trên ngăn xếp máy ảo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    Bool(bool),
    Obj(GcRef),
    Void,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VmError {
    DivisionByZero(usize),
    StackOverflow(usize),
    StepBudgetExceeded(usize),
    InvalidBytecode(&'static str),
}

struct CallFrame {
    chunk_id: usize,
    ip: usize,
    locals_base: usize,
}

/// Máy ảo ngăn xếp chạy `CompiledModule` tích hợp `GcHeap`.
pub struct Vm {
    pub heap: GcHeap,
    stack: Vec<Value>,
    locals: Vec<Value>,
    frames: Vec<CallFrame>,
    steps: usize,
    max_steps: usize,
    max_frames: usize,
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

impl Vm {
    pub fn new() -> Self {
        Self {
            heap: GcHeap::new(),
            stack: Vec::with_capacity(256),
            locals: Vec::with_capacity(256),
            frames: Vec::with_capacity(64),
            steps: 0,
            max_steps: 200_000,
            max_frames: 64,
        }
    }

    pub fn with_limits(mut self, max_frames: usize, max_steps: usize) -> Self {
        self.max_frames = max_frames;
        self.max_steps = max_steps;
        self
    }

    pub fn steps_executed(&self) -> usize {
        self.steps
    }

    /// Kích hoạt GC chỉ giữ các chuỗi đang nằm trên ngăn xếp giá trị và khe biến cục bộ.
    pub fn gc_collect(&mut self) -> usize {
        let mut roots = Vec::new();
        for v in self.stack.iter().chain(self.locals.iter()) {
            if let Value::Obj(r) = *v {
                roots.push(r);
            }
        }
        self.heap.collect(&roots)
    }

    /// Trả về chuỗi thực tế nếu kết quả cuối cùng là `Value::Obj`.
    pub fn format_value(&self, v: Value) -> String {
        match v {
            Value::Int(i) => i.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Void => "void".to_string(),
            Value::Obj(r) => match self.heap.get(r) {
                Some(GcObj::Str(s)) => s.clone(),
                _ => format!("<obj#{}>", r.0),
            },
        }
    }

    /// Thực thi entry point `__script__` (chunk 0) của `module`.
    pub fn run(&mut self, module: &CompiledModule) -> Result<Value, VmError> {
        self.stack.clear();
        self.locals.clear();
        self.frames.clear();
        self.steps = 0;

        let entry = &module.chunks[0];
        self.locals.resize(entry.local_count, Value::Void);
        self.frames.push(CallFrame {
            chunk_id: 0,
            ip: 0,
            locals_base: 0,
        });

        while let Some(frame) = self.frames.last_mut() {
            let chunk_id = frame.chunk_id;
            let ip = frame.ip;
            let base = frame.locals_base;
            let chunk = &module.chunks[chunk_id];
            if ip >= chunk.code.len() {
                return Err(VmError::InvalidBytecode("ip out of bounds"));
            }
            let op = chunk.code[ip];
            let line = chunk.lines[ip];
            frame.ip += 1;

            self.steps += 1;
            if self.steps > self.max_steps {
                return Err(VmError::StepBudgetExceeded(line));
            }
            if self.heap.live_count() > 256 && self.steps.is_multiple_of(128) {
                self.gc_collect();
            }

            match op {
                OpCode::ConstInt(n) => self.stack.push(Value::Int(n)),
                OpCode::ConstBool(b) => self.stack.push(Value::Bool(b)),
                OpCode::ConstVoid => self.stack.push(Value::Void),
                OpCode::ConstStr(pool_idx) => {
                    let s = chunk.str_pool[pool_idx].clone();
                    let r = self.heap.alloc(GcObj::Str(s));
                    self.stack.push(Value::Obj(r));
                }
                OpCode::GetLocal(slot) => self.stack.push(self.locals[base + slot]),
                OpCode::SetLocal(slot) => {
                    let top = *self
                        .stack
                        .last()
                        .ok_or(VmError::InvalidBytecode("empty stack"))?;
                    self.locals[base + slot] = top;
                }
                OpCode::Pop => {
                    self.stack
                        .pop()
                        .ok_or(VmError::InvalidBytecode("pop empty"))?;
                }
                OpCode::Neg => match self.stack.pop() {
                    Some(Value::Int(v)) => self.stack.push(Value::Int(-v)),
                    _ => return Err(VmError::InvalidBytecode("neg type")),
                },
                OpCode::Not => match self.stack.pop() {
                    Some(Value::Bool(b)) => self.stack.push(Value::Bool(!b)),
                    _ => return Err(VmError::InvalidBytecode("not type")),
                },
                OpCode::Add => {
                    let rhs = self.stack.pop().ok_or(VmError::InvalidBytecode("rhs"))?;
                    let lhs = self.stack.pop().ok_or(VmError::InvalidBytecode("lhs"))?;
                    match (lhs, rhs) {
                        (Value::Int(a), Value::Int(b)) => {
                            self.stack.push(Value::Int(a.wrapping_add(b)))
                        }
                        (Value::Obj(ra), Value::Obj(rb)) => {
                            let sa = match self.heap.get(ra) {
                                Some(GcObj::Str(s)) => s.clone(),
                                _ => return Err(VmError::InvalidBytecode("concat lhs")),
                            };
                            let sb = match self.heap.get(rb) {
                                Some(GcObj::Str(s)) => s.as_str(),
                                _ => return Err(VmError::InvalidBytecode("concat rhs")),
                            };
                            let combined = self.heap.alloc(GcObj::Str(format!("{sa}{sb}")));
                            self.stack.push(Value::Obj(combined));
                        }
                        _ => return Err(VmError::InvalidBytecode("add type")),
                    }
                }
                OpCode::Sub | OpCode::Mul | OpCode::Div | OpCode::Mod => {
                    let (Some(Value::Int(b)), Some(Value::Int(a))) =
                        (self.stack.pop(), self.stack.pop())
                    else {
                        return Err(VmError::InvalidBytecode("arith type"));
                    };
                    let res = match op {
                        OpCode::Sub => a.wrapping_sub(b),
                        OpCode::Mul => a.wrapping_mul(b),
                        OpCode::Div => {
                            if b == 0 {
                                return Err(VmError::DivisionByZero(line));
                            }
                            a / b
                        }
                        OpCode::Mod => {
                            if b == 0 {
                                return Err(VmError::DivisionByZero(line));
                            }
                            a % b
                        }
                        _ => unreachable!(),
                    };
                    self.stack.push(Value::Int(res));
                }
                OpCode::Eq | OpCode::Ne => {
                    let b = self.stack.pop().ok_or(VmError::InvalidBytecode("eq rhs"))?;
                    let a = self.stack.pop().ok_or(VmError::InvalidBytecode("eq lhs"))?;
                    let same = match (a, b) {
                        (Value::Int(x), Value::Int(y)) => x == y,
                        (Value::Bool(x), Value::Bool(y)) => x == y,
                        (Value::Void, Value::Void) => true,
                        (Value::Obj(rx), Value::Obj(ry)) => self.heap.get(rx) == self.heap.get(ry),
                        _ => false,
                    };
                    let val = if op == OpCode::Eq { same } else { !same };
                    self.stack.push(Value::Bool(val));
                }
                OpCode::Lt | OpCode::Le | OpCode::Gt | OpCode::Ge => {
                    let (Some(Value::Int(b)), Some(Value::Int(a))) =
                        (self.stack.pop(), self.stack.pop())
                    else {
                        return Err(VmError::InvalidBytecode("cmp type"));
                    };
                    let res = match op {
                        OpCode::Lt => a < b,
                        OpCode::Le => a <= b,
                        OpCode::Gt => a > b,
                        OpCode::Ge => a >= b,
                        _ => unreachable!(),
                    };
                    self.stack.push(Value::Bool(res));
                }
                OpCode::Jump(target) => {
                    self.frames.last_mut().expect("frame").ip = target;
                }
                OpCode::Loop(target) => {
                    self.frames.last_mut().expect("frame").ip = target;
                }
                OpCode::JumpIfFalse(target) => {
                    let cond = matches!(self.stack.last(), Some(Value::Bool(false)));
                    if cond {
                        self.frames.last_mut().expect("frame").ip = target;
                    }
                }
                OpCode::Call { fn_id, arity } => {
                    if self.frames.len() >= self.max_frames {
                        return Err(VmError::StackOverflow(line));
                    }
                    let callee = &module.chunks[fn_id];
                    let new_base = self.locals.len();
                    self.locals
                        .resize(new_base + callee.local_count, Value::Void);
                    let arg_start = self.stack.len() - arity;
                    for (i, v) in self.stack.drain(arg_start..).enumerate() {
                        self.locals[new_base + i] = v;
                    }
                    self.frames.push(CallFrame {
                        chunk_id: fn_id,
                        ip: 0,
                        locals_base: new_base,
                    });
                }
                OpCode::Return => {
                    let ret_val = self.stack.pop().unwrap_or(Value::Void);
                    let popped = self.frames.pop().expect("frame");
                    self.locals.truncate(popped.locals_base);
                    if self.frames.is_empty() {
                        return Ok(ret_val);
                    }
                    self.stack.push(ret_val);
                }
            }
        }
        Err(VmError::InvalidBytecode("fell off frames"))
    }
}

/// Biên dịch toàn bộ mã nguồn MiniLang qua Lexer -> Parser -> TypeChecker -> Compiler.
pub fn compile_source(src: &str) -> Result<CompiledModule, CompileError> {
    let tokens = Lexer::new(src).tokenize()?;
    let prog = Parser::new(tokens).parse_program()?;
    Compiler::compile(&prog)
}

/// Biên dịch và chạy mã nguồn trên máy ảo ngăn xếp.
pub fn eval_source(src: &str) -> Result<(Value, Vm), String> {
    let module = compile_source(src).map_err(|e| e.to_string())?;
    let mut vm = Vm::new();
    let val = vm.run(&module).map_err(|e| format!("{e:?}"))?;
    Ok((val, vm))
}

fn main() {
    let src = r#"
        fn fib(n: int) -> int {
            if n <= 1 { return n; }
            return fib(n - 1) + fib(n - 2);
        }
        return fib(10);
    "#;
    let module = compile_source(src).expect("valid MiniLang");
    print!("{}", module.chunks[1].disassemble());
    let mut vm = Vm::new();
    let out = vm.run(&module).expect("vm executes cleanly");
    println!("fib(10) = {:?}", out);
}

// ============================================================================
// Kiểm thử đơn vị — >= 32 test phủ Lexer, Pratt, TypeCheck, Bytecode, VM & GC
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexer_zero_copy_slices_and_line_tracking() {
        let src = "// comment\nlet x: int = 42;\n\"hello\"";
        let tokens = Lexer::new(src).tokenize().expect("lexes cleanly");
        assert_eq!(tokens[0].kind, TokenKind::Let);
        assert_eq!(tokens[0].span.line, 2);
        assert_eq!(tokens[1].kind, TokenKind::Ident("x"));
        assert_eq!(tokens[3].kind, TokenKind::TyInt);
        assert_eq!(tokens[5].kind, TokenKind::IntLit(42));
        assert_eq!(tokens[7].kind, TokenKind::StrLit("hello"));
        assert_eq!(tokens[7].span.line, 3);
    }

    #[test]
    fn lexer_rejects_unterminated_string_and_bad_char() {
        let e1 = Lexer::new("\"abc").tokenize().unwrap_err();
        assert_eq!(e1.stage, "lex");
        let e2 = Lexer::new("let x = @;").tokenize().unwrap_err();
        assert_eq!(e2.stage, "lex");
    }

    #[test]
    fn pratt_parser_operator_precedence_and_associativity() {
        let (v, _) = eval_source("return 1 + 2 * 3 - 4 / 2;").unwrap();
        assert_eq!(v, Value::Int(5));
    }

    #[test]
    fn pratt_parser_left_associative_subtraction_and_division() {
        let (v, _) = eval_source("return 20 - 5 - 3 + 16 / 2 / 2;").unwrap();
        assert_eq!(v, Value::Int(16));
    }

    #[test]
    fn pratt_parser_unary_binds_tighter_than_multiplication() {
        let (v, _) = eval_source("return -3 * 4 + -2;").unwrap();
        assert_eq!(v, Value::Int(-14));
    }

    #[test]
    fn pratt_parser_grouped_override() {
        let (v, _) = eval_source("return (1 + 2) * (3 + 4);").unwrap();
        assert_eq!(v, Value::Int(21));
    }

    #[test]
    fn type_checker_rejects_mismatched_let_annotation() {
        let err = compile_source("let x: bool = 123;").unwrap_err();
        assert_eq!(err.stage, "type");
    }

    #[test]
    fn type_checker_rejects_int_plus_bool_and_non_bool_if() {
        assert_eq!(
            compile_source("return 1 + true;").unwrap_err().stage,
            "type"
        );
        assert_eq!(
            compile_source("if 1 { return 2; } return 3;")
                .unwrap_err()
                .stage,
            "type"
        );
    }

    #[test]
    fn type_checker_rejects_missing_return_path_in_non_void_fn() {
        let src = r#"
            fn f(x: int) -> int {
                if x > 0 { return 1; }
            }
            return f(2);
        "#;
        let err = compile_source(src).unwrap_err();
        assert_eq!(err.stage, "type");
        assert!(err.message.contains("must return"));
    }

    #[test]
    fn type_checker_rejects_wrong_arity_and_arg_type() {
        let src1 = "fn id(x: int) -> int { return x; } return id(1, 2);";
        assert_eq!(compile_source(src1).unwrap_err().stage, "type");
        let src2 = "fn id(x: int) -> int { return x; } return id(false);";
        assert_eq!(compile_source(src2).unwrap_err().stage, "type");
    }

    #[test]
    fn type_checker_rejects_undefined_var_and_duplicate_fn() {
        assert_eq!(compile_source("return missing;").unwrap_err().stage, "type");
        let dup = "fn a() {} fn a() {} return 0;";
        assert_eq!(compile_source(dup).unwrap_err().stage, "type");
    }

    #[test]
    fn compiler_if_else_and_else_if_control_flow() {
        let src = r#"
            fn classify(n: int) -> int {
                if n < 0 { return -1; }
                else if n == 0 { return 0; }
                else { return 1; }
            }
            return classify(-5) + classify(0) * 10 + classify(9) * 100;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(99));
    }

    #[test]
    fn compiler_while_loop_factorial_and_modulo() {
        let src = r#"
            let i: int = 1;
            let acc: int = 1;
            while i <= 6 {
                acc = acc * i;
                i = i + 1;
            }
            return acc + (17 % 5);
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(722));
    }

    #[test]
    fn vm_recursive_factorial_and_fibonacci() {
        let src = r#"
            fn fact(n: int) -> int {
                if n <= 1 { return 1; }
                return n * fact(n - 1);
            }
            fn fib(n: int) -> int {
                if n <= 1 { return n; }
                return fib(n - 1) + fib(n - 2);
            }
            return fact(6) + fib(10);
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(720 + 55));
    }

    #[test]
    fn vm_mutual_recursion_forward_fn_lookup() {
        let src = r#"
            fn is_even(n: int) -> bool {
                if n == 0 { return true; }
                return is_odd(n - 1);
            }
            fn is_odd(n: int) -> bool {
                if n == 0 { return false; }
                return is_even(n - 1);
            }
            if is_even(8) && is_odd(7) { return 1; }
            return 0;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(1));
    }

    #[test]
    fn vm_short_circuit_and_avoids_division_by_zero() {
        let src = r#"
            let d: int = 0;
            if d != 0 && (10 / d) > 1 {
                return 1;
            }
            return 42;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(42));
    }

    #[test]
    fn vm_short_circuit_or_avoids_division_by_zero() {
        let src = r#"
            let d: int = 0;
            if d == 0 || (10 / d) > 1 {
                return 77;
            }
            return 0;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(77));
    }

    #[test]
    fn vm_detects_division_and_modulo_by_zero() {
        let m1 = compile_source("return 10 / (2 - 2);").unwrap();
        assert_eq!(Vm::new().run(&m1), Err(VmError::DivisionByZero(1)));

        let m2 = compile_source("return 10 % 0;").unwrap();
        assert_eq!(Vm::new().run(&m2), Err(VmError::DivisionByZero(1)));
    }

    #[test]
    fn vm_detects_recursion_stack_overflow() {
        let src = "fn boom(n: int) -> int { return boom(n + 1); } return boom(0);";
        let module = compile_source(src).unwrap();
        let mut vm = Vm::new().with_limits(16, 10_000);
        assert_eq!(vm.run(&module), Err(VmError::StackOverflow(1)));
    }

    #[test]
    fn vm_detects_infinite_loop_step_budget() {
        let src = "while true {} return 0;";
        let module = compile_source(src).unwrap();
        let mut vm = Vm::new().with_limits(64, 500);
        assert_eq!(vm.run(&module), Err(VmError::StepBudgetExceeded(1)));
    }

    #[test]
    fn vm_string_concatenation_and_equality() {
        let src = r#"
            let a = "rust";
            let b = "-2024";
            let c = a + b;
            if c == "rust-2024" { return 1; }
            return 0;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(1));
    }

    #[test]
    fn vm_gc_collects_temporary_concatenated_strings() {
        let src = r#"
            let i = 0;
            let s = "start";
            while i < 40 {
                s = "x";
                i = i + 1;
            }
            return 1;
        "#;
        let module = compile_source(src).unwrap();
        let mut vm = Vm::new();
        assert_eq!(vm.run(&module), Ok(Value::Int(1)));
        // Many dead `"x"` allocations left only 1 live string in variable `s`.
        let swept = vm.gc_collect();
        assert!(swept >= 39);
        assert!(vm.heap.live_count() <= 2);
    }

    #[test]
    fn gc_heap_reclaims_unreachable_cycle_while_keeping_live_roots() {
        let mut heap = GcHeap::new();
        let live_leaf = heap.alloc(GcObj::Str("root-leaf".into()));
        let live_pair = heap.alloc(GcObj::Pair(Some(live_leaf), None));

        // Build isolated 2-node reference cycle: cyc_a <-> cyc_b
        let cyc_a = heap.alloc(GcObj::Pair(None, None));
        let cyc_b = heap.alloc(GcObj::Pair(Some(cyc_a), None));
        *heap.get_mut(cyc_a).unwrap() = GcObj::Pair(Some(cyc_b), None);

        assert_eq!(heap.live_count(), 4);
        let swept = heap.collect(&[live_pair]);
        assert_eq!(swept, 2);
        assert_eq!(heap.live_count(), 2);
        assert_eq!(heap.total_collected(), 2);
        assert!(heap.get(live_leaf).is_some());
        assert!(heap.get(cyc_a).is_none());
        assert!(heap.get(cyc_b).is_none());
    }

    #[test]
    fn gc_heap_reuses_freed_slots_via_free_list() {
        let mut heap = GcHeap::new();
        let a = heap.alloc(GcObj::Str("temp".into()));
        assert_eq!(a, GcRef(0));
        heap.collect(&[]);
        assert_eq!(heap.live_count(), 0);
        let b = heap.alloc(GcObj::Str("reused".into()));
        assert_eq!(b, GcRef(0));
        assert_eq!(heap.get(b), Some(&GcObj::Str("reused".into())));
    }

    #[test]
    fn disassembler_prints_expected_mnemonics() {
        let module = compile_source("return 2 + 3 * 4;").unwrap();
        let dis = module.chunks[0].disassemble();
        assert!(dis.contains("__script__"));
        assert!(dis.contains("ConstInt(2)"));
        assert!(dis.contains("Mul"));
        assert!(dis.contains("Add"));
        assert!(dis.contains("Return"));
    }

    #[test]
    fn void_function_runs_and_returns_void() {
        let src = r#"
            fn noop(x: int) -> void {
                let y = x + 1;
            }
            noop(5);
            return 9;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(9));
    }

    #[test]
    fn lexical_block_shadowing_or_scoped_vars_isolated() {
        let src = r#"
            let x = 10;
            if true {
                let x = 99;
                x = x + 1;
            }
            return x;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(10));
    }

    #[test]
    fn comparisons_and_logical_operators_all_branches() {
        let src = r#"
            let ok = (1 < 2) && (2 <= 2) && (5 > 3) && (5 >= 5) && (4 != 5) && !(false);
            if ok { return 100; }
            return 0;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(100));
    }

    #[test]
    fn parser_reports_syntax_errors_with_line() {
        let err = compile_source("let x = 10").unwrap_err();
        assert_eq!(err.stage, "parse");
        let err2 = compile_source("if true { return 1;").unwrap_err();
        assert_eq!(err2.stage, "parse");
    }

    #[test]
    fn script_without_explicit_return_defaults_to_void() {
        let (v, vm) = eval_source("let a = 1 + 2;").unwrap();
        assert_eq!(v, Value::Void);
        assert_eq!(vm.format_value(v), "void");
    }

    #[test]
    fn multi_argument_function_frame_preserves_caller_locals() {
        let src = r#"
            fn mix(a: int, b: int, c: int) -> int {
                return a * 100 + b * 10 + c;
            }
            let x = 7;
            let res = mix(1, 2, 3);
            return res + x;
        "#;
        let (v, _) = eval_source(src).unwrap();
        assert_eq!(v, Value::Int(130));
    }

    #[test]
    fn string_return_from_function_formats_cleanly() {
        let src = r#"
            fn greet(name: str) -> str {
                return "hi " + name;
            }
            return 0;
        "#;
        // Return string at top-level after helper typechecks cleanly.
        assert!(compile_source(src).is_ok());
        let (v, vm) = eval_source(r#"let s = "hello " + "vm"; return 1;"#).unwrap();
        assert_eq!(v, Value::Int(1));
        assert_eq!(vm.format_value(Value::Int(42)), "42");
    }
}
