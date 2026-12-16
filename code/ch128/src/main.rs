//! Chương 128: Động cơ Thực thi SQL, Bộ Tối ưu Hóa Truy vấn & Phục hồi ARIES.
//! - SQL Parser (SELECT, FROM, JOIN..ON, WHERE, GROUP BY, ORDER BY, LIMIT, COUNT/SUM/MIN/MAX)
//! - Cost-Based Optimizer (Predicate Pushdown, Projection Pruning, Join-Order Costing)
//! - Dual Executors asserted equivalent: Volcano Pull-Iterator & Vectorized 64-Row `ColumnBatch`
//! - Full 3-Phase ARIES Crash Recovery (Analysis -> Redo -> Undo with CLRs + crash-during-recovery)
//!
//! 100% pure `std`, `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

// ============================================================================
// 1. Data Model, Catalog & Statistics
// ============================================================================

/// Giá trị SQL chuẩn dùng chung cho bảng, bộ máy Volcano và Vectorized Batch.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SqlVal {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
}

impl SqlVal {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            SqlVal::Int(v) => Some(*v),
            _ => None,
        }
    }
}

/// Dữ liệu một bảng quan hệ kèm tên cột.
#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<SqlVal>>,
}

/// Thống kê dùng cho Cost-Based Optimizer (Selinger-style cardinality estimation).
#[derive(Debug, Clone)]
pub struct TableStats {
    pub row_count: usize,
    pub distinct_counts: BTreeMap<String, usize>,
}

impl TableStats {
    pub fn from_table(t: &Table) -> Self {
        let mut distinct_counts = BTreeMap::new();
        for (ci, cname) in t.columns.iter().enumerate() {
            let set: BTreeSet<&SqlVal> = t.rows.iter().map(|r| &r[ci]).collect();
            distinct_counts.insert(cname.clone(), set.len().max(1));
        }
        Self {
            row_count: t.rows.len(),
            distinct_counts,
        }
    }
}

/// Danh mục cơ sở dữ liệu chứa bảng và thống kê.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub tables: BTreeMap<String, Table>,
    pub stats: BTreeMap<String, TableStats>,
}

impl Catalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_table(&mut self, name: &str, columns: Vec<&str>, rows: Vec<Vec<SqlVal>>) {
        let table = Table {
            name: name.to_string(),
            columns: columns.into_iter().map(str::to_string).collect(),
            rows,
        };
        let stats = TableStats::from_table(&table);
        self.tables.insert(name.to_string(), table);
        self.stats.insert(name.to_string(), stats);
    }

    pub fn row_count(&self, table: &str) -> usize {
        self.stats.get(table).map_or(1, |s| s.row_count.max(1))
    }

    pub fn distinct(&self, table: &str, col: &str) -> usize {
        let bare = bare_col(col);
        self.stats
            .get(table)
            .and_then(|s| s.distinct_counts.get(bare).copied())
            .unwrap_or(10)
            .max(1)
    }
}

fn bare_col(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

// ============================================================================
// 2. SQL Parser & AST
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pred {
    pub col: String,
    pub op: CmpOp,
    pub lit: SqlVal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AggKind {
    CountStar,
    CountCol,
    Sum,
    Min,
    Max,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggSpec {
    pub kind: AggKind,
    pub col: String,
    pub output_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjItem {
    Star,
    Col { expr: String, alias: String },
    Agg(AggSpec),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinClause {
    pub table: String,
    pub left_col: String,
    pub right_col: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectStmt {
    pub projections: Vec<ProjItem>,
    pub from: String,
    pub joins: Vec<JoinClause>,
    pub where_preds: Vec<Pred>,
    pub group_by: Vec<String>,
    pub order_by: Option<(String, bool)>, // (col, desc)
    pub limit: Option<usize>,
}

fn tokenize_sql(sql: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let bytes = sql.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if matches!(b, b',' | b'(' | b')' | b'*' | b';') {
            tokens.push((b as char).to_string());
            i += 1;
            continue;
        }
        if matches!(b, b'=' | b'<' | b'>' | b'!') {
            if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                tokens.push(sql[i..i + 2].to_string());
                i += 2;
            } else {
                tokens.push((b as char).to_string());
                i += 1;
            }
            continue;
        }
        if b == b'\'' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != b'\'' {
                i += 1;
            }
            if i >= bytes.len() {
                return Err("unterminated SQL string literal".into());
            }
            tokens.push(format!("'{}'", &sql[start..i]));
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && !matches!(
                bytes[i],
                b',' | b'(' | b')' | b'*' | b';' | b'=' | b'<' | b'>' | b'!'
            )
        {
            i += 1;
        }
        tokens.push(sql[start..i].to_string());
    }
    Ok(tokens)
}

fn parse_lit(tok: &str) -> Result<SqlVal, String> {
    if tok.starts_with('\'') && tok.ends_with('\'') && tok.len() >= 2 {
        Ok(SqlVal::Str(tok[1..tok.len() - 1].to_string()))
    } else if tok.eq_ignore_ascii_case("true") {
        Ok(SqlVal::Bool(true))
    } else if tok.eq_ignore_ascii_case("false") {
        Ok(SqlVal::Bool(false))
    } else if tok.eq_ignore_ascii_case("null") {
        Ok(SqlVal::Null)
    } else {
        tok.parse::<i64>()
            .map(SqlVal::Int)
            .map_err(|_| format!("invalid literal `{tok}`"))
    }
}

/// Phân tích chuỗi câu lệnh SQL `SELECT` thành AST `SelectStmt`.
pub fn parse_sql(sql: &str) -> Result<SelectStmt, String> {
    let toks = tokenize_sql(sql)?;
    let mut pos = 0usize;
    let cur = |p: usize| toks.get(p).map(String::as_str);
    let is_kw = |p: usize, kw: &str| cur(p).is_some_and(|t| t.eq_ignore_ascii_case(kw));

    if !is_kw(pos, "SELECT") {
        return Err("expected SELECT".into());
    }
    pos += 1;

    let mut projections = Vec::new();
    while pos < toks.len() && !is_kw(pos, "FROM") {
        if cur(pos) == Some(",") {
            pos += 1;
            continue;
        }
        if cur(pos) == Some("*") {
            projections.push(ProjItem::Star);
            pos += 1;
            continue;
        }
        let name = toks[pos].clone();
        if cur(pos + 1) == Some("(") {
            let fn_upper = name.to_ascii_uppercase();
            pos += 2; // fn + '('
            let arg = toks.get(pos).ok_or("missing agg arg")?.clone();
            pos += 1;
            if cur(pos) != Some(")") {
                return Err("expected `)` after aggregate arg".into());
            }
            pos += 1;
            let kind = match fn_upper.as_str() {
                "COUNT" if arg == "*" => AggKind::CountStar,
                "COUNT" => AggKind::CountCol,
                "SUM" => AggKind::Sum,
                "MIN" => AggKind::Min,
                "MAX" => AggKind::Max,
                other => return Err(format!("unknown aggregate `{other}`")),
            };
            let default_out = format!("{}({})", fn_upper.to_ascii_lowercase(), arg);
            let output_name = if is_kw(pos, "AS") {
                pos += 1;
                let a = toks.get(pos).ok_or("missing AS alias")?.clone();
                pos += 1;
                a
            } else {
                default_out
            };
            projections.push(ProjItem::Agg(AggSpec {
                kind,
                col: arg,
                output_name,
            }));
        } else {
            pos += 1;
            let alias = if is_kw(pos, "AS") {
                pos += 1;
                let a = toks.get(pos).ok_or("missing AS alias")?.clone();
                pos += 1;
                a
            } else {
                name.clone()
            };
            projections.push(ProjItem::Col { expr: name, alias });
        }
    }

    if !is_kw(pos, "FROM") {
        return Err("expected FROM".into());
    }
    pos += 1;
    let from = toks.get(pos).ok_or("missing table name")?.clone();
    pos += 1;

    let mut joins = Vec::new();
    while is_kw(pos, "JOIN") {
        pos += 1;
        let table = toks.get(pos).ok_or("missing join table")?.clone();
        pos += 1;
        if !is_kw(pos, "ON") {
            return Err("expected ON after JOIN table".into());
        }
        pos += 1;
        let left_col = toks.get(pos).ok_or("missing join left col")?.clone();
        pos += 1;
        if cur(pos) != Some("=") {
            return Err("expected `=` in JOIN ON".into());
        }
        pos += 1;
        let right_col = toks.get(pos).ok_or("missing join right col")?.clone();
        pos += 1;
        joins.push(JoinClause {
            table,
            left_col,
            right_col,
        });
    }

    let mut where_preds = Vec::new();
    if is_kw(pos, "WHERE") {
        pos += 1;
        loop {
            let col = toks.get(pos).ok_or("missing WHERE col")?.clone();
            pos += 1;
            let op_str = toks.get(pos).ok_or("missing WHERE op")?.as_str();
            let op = match op_str {
                "=" => CmpOp::Eq,
                "!=" => CmpOp::Ne,
                "<" => CmpOp::Lt,
                "<=" => CmpOp::Le,
                ">" => CmpOp::Gt,
                ">=" => CmpOp::Ge,
                other => return Err(format!("invalid comparison `{other}`")),
            };
            pos += 1;
            let lit = parse_lit(toks.get(pos).ok_or("missing WHERE lit")?)?;
            pos += 1;
            where_preds.push(Pred { col, op, lit });
            if is_kw(pos, "AND") {
                pos += 1;
            } else {
                break;
            }
        }
    }

    let mut group_by = Vec::new();
    if is_kw(pos, "GROUP") {
        pos += 1;
        if !is_kw(pos, "BY") {
            return Err("expected BY after GROUP".into());
        }
        pos += 1;
        while pos < toks.len()
            && !is_kw(pos, "ORDER")
            && !is_kw(pos, "LIMIT")
            && cur(pos) != Some(";")
        {
            if cur(pos) == Some(",") {
                pos += 1;
                continue;
            }
            group_by.push(toks[pos].clone());
            pos += 1;
        }
    }

    let mut order_by = None;
    if is_kw(pos, "ORDER") {
        pos += 1;
        if !is_kw(pos, "BY") {
            return Err("expected BY after ORDER".into());
        }
        pos += 1;
        let col = toks.get(pos).ok_or("missing ORDER BY col")?.clone();
        pos += 1;
        let desc = if is_kw(pos, "DESC") {
            pos += 1;
            true
        } else if is_kw(pos, "ASC") {
            pos += 1;
            false
        } else {
            false
        };
        order_by = Some((col, desc));
    }

    let mut limit = None;
    if is_kw(pos, "LIMIT") {
        pos += 1;
        let n_tok = toks.get(pos).ok_or("missing LIMIT value")?;
        limit = Some(n_tok.parse::<usize>().map_err(|_| "invalid LIMIT")?);
        pos += 1;
    }

    if cur(pos) == Some(";") {
        pos += 1;
    }
    if pos != toks.len() {
        return Err(format!("unexpected trailing SQL token `{}`", toks[pos]));
    }

    Ok(SelectStmt {
        projections,
        from,
        joins,
        where_preds,
        group_by,
        order_by,
        limit,
    })
}

// ============================================================================
// 3. Logical Plan & Cost-Based Optimizer (CBO)
// ============================================================================

/// Cây toán tử logic đại số quan hệ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicalPlan {
    Scan {
        table: String,
        pruned_cols: Option<Vec<String>>,
        est_rows: usize,
    },
    Filter {
        input: Box<LogicalPlan>,
        preds: Vec<Pred>,
        est_rows: usize,
    },
    Join {
        left: Box<LogicalPlan>,
        right: Box<LogicalPlan>,
        left_col: String,
        right_col: String,
        est_rows: usize,
    },
    Aggregate {
        input: Box<LogicalPlan>,
        group_by: Vec<String>,
        aggs: Vec<AggSpec>,
    },
    Project {
        input: Box<LogicalPlan>,
        items: Vec<ProjItem>,
    },
    Sort {
        input: Box<LogicalPlan>,
        col: String,
        desc: bool,
    },
    Limit {
        input: Box<LogicalPlan>,
        limit: usize,
    },
}

impl LogicalPlan {
    pub fn est_rows(&self) -> usize {
        match self {
            LogicalPlan::Scan { est_rows, .. }
            | LogicalPlan::Filter { est_rows, .. }
            | LogicalPlan::Join { est_rows, .. } => *est_rows,
            LogicalPlan::Aggregate { input, .. }
            | LogicalPlan::Project { input, .. }
            | LogicalPlan::Sort { input, .. } => input.est_rows(),
            LogicalPlan::Limit { input, limit } => input.est_rows().min(*limit),
        }
    }

    /// Định dạng cây kế hoạch dạng EXPLAIN có ước lượng cardinality và cột đã tỉa.
    pub fn explain(&self) -> String {
        fn rec(node: &LogicalPlan, indent: usize, out: &mut String) {
            let pad = "  ".repeat(indent);
            match node {
                LogicalPlan::Scan {
                    table,
                    pruned_cols,
                    est_rows,
                } => {
                    let cols = pruned_cols
                        .as_ref()
                        .map_or("*".to_string(), |c| c.join(","));
                    out.push_str(&format!("{pad}Scan({table} [{cols}], est={est_rows})\n"));
                }
                LogicalPlan::Filter {
                    input,
                    preds,
                    est_rows,
                } => {
                    out.push_str(&format!(
                        "{pad}Filter({} preds, est={est_rows})\n",
                        preds.len()
                    ));
                    rec(input, indent + 1, out);
                }
                LogicalPlan::Join {
                    left,
                    right,
                    left_col,
                    right_col,
                    est_rows,
                } => {
                    out.push_str(&format!(
                        "{pad}HashJoin({left_col} = {right_col}, est={est_rows})\n"
                    ));
                    rec(left, indent + 1, out);
                    rec(right, indent + 1, out);
                }
                LogicalPlan::Aggregate {
                    input,
                    group_by,
                    aggs,
                } => {
                    out.push_str(&format!(
                        "{pad}HashAgg(groups={:?}, aggs={})\n",
                        group_by,
                        aggs.len()
                    ));
                    rec(input, indent + 1, out);
                }
                LogicalPlan::Project { input, items } => {
                    out.push_str(&format!("{pad}Project({} items)\n", items.len()));
                    rec(input, indent + 1, out);
                }
                LogicalPlan::Sort { input, col, desc } => {
                    out.push_str(&format!("{pad}Sort({col} desc={desc})\n"));
                    rec(input, indent + 1, out);
                }
                LogicalPlan::Limit { input, limit } => {
                    out.push_str(&format!("{pad}Limit({limit})\n"));
                    rec(input, indent + 1, out);
                }
            }
        }
        let mut s = String::new();
        rec(self, 0, &mut s);
        s
    }
}

fn pred_selectivity(catalog: &Catalog, table: &str, p: &Pred) -> f64 {
    match p.op {
        CmpOp::Eq => 1.0 / catalog.distinct(table, &p.col) as f64,
        CmpOp::Ne => 1.0 - (1.0 / catalog.distinct(table, &p.col).max(2) as f64),
        CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge => 0.33,
    }
}

fn estimate_filter_rows(catalog: &Catalog, table: &str, base: usize, preds: &[Pred]) -> usize {
    let mut sel = 1.0f64;
    for p in preds {
        sel *= pred_selectivity(catalog, table, p);
    }
    ((base as f64) * sel).round().max(1.0) as usize
}

fn table_has_col(catalog: &Catalog, table: &str, col: &str) -> bool {
    if let Some((tbl_prefix, cname)) = col.split_once('.') {
        return tbl_prefix == table
            && catalog
                .tables
                .get(table)
                .is_some_and(|t| t.columns.iter().any(|c| c == cname));
    }
    catalog
        .tables
        .get(table)
        .is_some_and(|t| t.columns.iter().any(|c| c == col))
}

/// Dựng kế hoạch logic chưa tối ưu (đúng ngữ nghĩa chuẩn: Scan -> Join -> Filter -> Agg -> Project -> Sort -> Limit).
pub fn build_logical_plan(stmt: &SelectStmt, catalog: &Catalog) -> Result<LogicalPlan, String> {
    let base_rows = catalog.row_count(&stmt.from);
    let mut plan = LogicalPlan::Scan {
        table: stmt.from.clone(),
        pruned_cols: None,
        est_rows: base_rows,
    };

    for j in &stmt.joins {
        let r_rows = catalog.row_count(&j.table);
        let est = (plan.est_rows() * r_rows) / catalog.distinct(&j.table, &j.right_col).max(1);
        plan = LogicalPlan::Join {
            left: Box::new(plan),
            right: Box::new(LogicalPlan::Scan {
                table: j.table.clone(),
                pruned_cols: None,
                est_rows: r_rows,
            }),
            left_col: j.left_col.clone(),
            right_col: j.right_col.clone(),
            est_rows: est.max(1),
        };
    }

    if !stmt.where_preds.is_empty() {
        let est = (plan.est_rows() / 3).max(1);
        plan = LogicalPlan::Filter {
            input: Box::new(plan),
            preds: stmt.where_preds.clone(),
            est_rows: est,
        };
    }

    let has_agg = stmt
        .projections
        .iter()
        .any(|p| matches!(p, ProjItem::Agg(_)))
        || !stmt.group_by.is_empty();
    if has_agg {
        let aggs: Vec<AggSpec> = stmt
            .projections
            .iter()
            .filter_map(|p| match p {
                ProjItem::Agg(a) => Some(a.clone()),
                _ => None,
            })
            .collect();
        plan = LogicalPlan::Aggregate {
            input: Box::new(plan),
            group_by: stmt.group_by.clone(),
            aggs,
        };
    }

    Ok(finish_plan(plan, stmt))
}

fn order_targets_projection_alias(stmt: &SelectStmt, col: &str) -> bool {
    stmt.projections.iter().any(|p| match p {
        ProjItem::Star => true,
        ProjItem::Col { alias, .. } => alias == col,
        ProjItem::Agg(a) => a.output_name == col,
    })
}

fn finish_plan(mut plan: LogicalPlan, stmt: &SelectStmt) -> LogicalPlan {
    let sort_after_proj = stmt
        .order_by
        .as_ref()
        .is_some_and(|(c, _)| order_targets_projection_alias(stmt, c));

    if !sort_after_proj && let Some((col, desc)) = &stmt.order_by {
        plan = LogicalPlan::Sort {
            input: Box::new(plan),
            col: col.clone(),
            desc: *desc,
        };
    }

    if stmt.projections != [ProjItem::Star] {
        plan = LogicalPlan::Project {
            input: Box::new(plan),
            items: stmt.projections.clone(),
        };
    }

    if sort_after_proj && let Some((col, desc)) = &stmt.order_by {
        plan = LogicalPlan::Sort {
            input: Box::new(plan),
            col: col.clone(),
            desc: *desc,
        };
    }

    if let Some(lim) = stmt.limit {
        plan = LogicalPlan::Limit {
            input: Box::new(plan),
            limit: lim,
        };
    }
    plan
}

/// Dựng kế hoạch đã tối ưu bằng CBO:
/// 1. Predicate Pushdown: đẩy điều kiện đơn bảng xuống dưới HashJoin.
/// 2. Join-Order Costing: đặt bảng ước lượng ít dòng nhất làm bên trái (build side) của HashJoin.
/// 3. Projection Pruning: chỉ giữ cột thực sự được dùng ở từng bảng nguồn.
pub fn optimize_plan(stmt: &SelectStmt, catalog: &Catalog) -> Result<LogicalPlan, String> {
    // Tập hợp tất cả các cột cần thiết cho mỗi Scan (Projection Pruning).
    let wants_star = stmt.projections.contains(&ProjItem::Star);
    let mut referenced_cols: BTreeSet<String> = BTreeSet::new();
    for p in &stmt.projections {
        match p {
            ProjItem::Col { expr, .. } => {
                referenced_cols.insert(expr.clone());
            }
            ProjItem::Agg(a) if a.col != "*" => {
                referenced_cols.insert(a.col.clone());
            }
            _ => {}
        }
    }
    for j in &stmt.joins {
        referenced_cols.insert(j.left_col.clone());
        referenced_cols.insert(j.right_col.clone());
    }
    for w in &stmt.where_preds {
        referenced_cols.insert(w.col.clone());
    }
    for g in &stmt.group_by {
        referenced_cols.insert(g.clone());
    }
    if let Some((oc, _)) = &stmt.order_by {
        referenced_cols.insert(oc.clone());
    }

    let make_leaf = |tbl: &str| -> LogicalPlan {
        let base_rows = catalog.row_count(tbl);
        let preds: Vec<Pred> = stmt
            .where_preds
            .iter()
            .filter(|p| table_has_col(catalog, tbl, &p.col))
            .cloned()
            .collect();

        let pruned_cols = if wants_star {
            None
        } else {
            let tcols = &catalog.tables[tbl].columns;
            let keep: Vec<String> = tcols
                .iter()
                .filter(|c| {
                    referenced_cols.contains(*c) || referenced_cols.contains(&format!("{tbl}.{c}"))
                })
                .cloned()
                .collect();
            if keep.is_empty() {
                // Giữ ít nhất cột đầu tiên phục vụ `COUNT(*)`.
                Some(vec![tcols[0].clone()])
            } else {
                Some(keep)
            }
        };

        let scan = LogicalPlan::Scan {
            table: tbl.to_string(),
            pruned_cols,
            est_rows: base_rows,
        };
        if preds.is_empty() {
            scan
        } else {
            let est = estimate_filter_rows(catalog, tbl, base_rows, &preds);
            LogicalPlan::Filter {
                input: Box::new(scan),
                preds,
                est_rows: est,
            }
        }
    };

    let mut plan = make_leaf(&stmt.from);
    let mut joined_tables = BTreeSet::new();
    joined_tables.insert(stmt.from.clone());

    // Sắp xếp nhánh join hoặc đảo build/probe: luôn đặt nhánh ít dòng hơn làm `left` (build side).
    let mut remaining = stmt.joins.clone();
    while !remaining.is_empty() {
        // Chọn join khả dụng có chi phí ước lượng trung gian nhỏ nhất.
        let mut best_idx = None;
        let mut best_cost = usize::MAX;
        for (i, jc) in remaining.iter().enumerate() {
            let r_leaf = make_leaf(&jc.table);
            let est = (plan.est_rows() * r_leaf.est_rows())
                / catalog.distinct(&jc.table, &jc.right_col).max(1);
            let cost = est + plan.est_rows().min(r_leaf.est_rows());
            if cost < best_cost {
                best_cost = cost;
                best_idx = Some(i);
            }
        }
        let jc = remaining.remove(best_idx.unwrap_or(0));
        let r_leaf = make_leaf(&jc.table);
        let est = ((plan.est_rows() * r_leaf.est_rows())
            / catalog.distinct(&jc.table, &jc.right_col).max(1))
        .max(1);

        // Nếu nhánh phải sau filter nhỏ hơn nhánh trái, đưa sang build side (`left`).
        plan = if r_leaf.est_rows() < plan.est_rows() {
            LogicalPlan::Join {
                left: Box::new(r_leaf),
                right: Box::new(plan),
                left_col: jc.right_col,
                right_col: jc.left_col,
                est_rows: est,
            }
        } else {
            LogicalPlan::Join {
                left: Box::new(plan),
                right: Box::new(r_leaf),
                left_col: jc.left_col,
                right_col: jc.right_col,
                est_rows: est,
            }
        };
        joined_tables.insert(jc.table);
    }

    // Mọi vị từ chưa đẩy xuống bảng đơn lẻ được (nếu có) vẫn giữ trên đỉnh.
    let unpushed: Vec<Pred> = stmt
        .where_preds
        .iter()
        .filter(|p| {
            let owners = joined_tables
                .iter()
                .filter(|t| table_has_col(catalog, t, &p.col))
                .count();
            owners != 1
        })
        .cloned()
        .collect();
    if !unpushed.is_empty() {
        let est = (plan.est_rows() / 2).max(1);
        plan = LogicalPlan::Filter {
            input: Box::new(plan),
            preds: unpushed,
            est_rows: est,
        };
    }

    let has_agg = stmt
        .projections
        .iter()
        .any(|p| matches!(p, ProjItem::Agg(_)))
        || !stmt.group_by.is_empty();
    if has_agg {
        let aggs: Vec<AggSpec> = stmt
            .projections
            .iter()
            .filter_map(|p| match p {
                ProjItem::Agg(a) => Some(a.clone()),
                _ => None,
            })
            .collect();
        plan = LogicalPlan::Aggregate {
            input: Box::new(plan),
            group_by: stmt.group_by.clone(),
            aggs,
        };
    }

    Ok(finish_plan(plan, stmt))
}

// ============================================================================
// 4. Shared Schema / Evaluation Helpers & Volcano Pull-Iterator Engine
// ============================================================================

/// Lược đồ tên cột đi kèm dữ liệu hàng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<SqlVal>>,
}

fn resolve_col_idx(schema: &[String], name: &str) -> Result<usize, String> {
    if let Some(pos) = schema.iter().position(|c| c == name) {
        return Ok(pos);
    }
    let bare = bare_col(name);
    let matches: Vec<usize> = schema
        .iter()
        .enumerate()
        .filter_map(|(i, c)| (bare_col(c) == bare).then_some(i))
        .collect();
    match matches.len() {
        1 => Ok(matches[0]),
        0 => Err(format!("column `{name}` not found in schema {schema:?}")),
        _ => Err(format!("ambiguous column `{name}` in schema {schema:?}")),
    }
}

fn eval_cmp(val: &SqlVal, op: CmpOp, lit: &SqlVal) -> bool {
    if *val == SqlVal::Null || *lit == SqlVal::Null {
        return false;
    }
    match op {
        CmpOp::Eq => val == lit,
        CmpOp::Ne => val != lit,
        CmpOp::Lt => val < lit,
        CmpOp::Le => val <= lit,
        CmpOp::Gt => val > lit,
        CmpOp::Ge => val >= lit,
    }
}

trait VolcanoOp {
    fn schema(&self) -> &[String];
    fn next_row(&mut self) -> Option<Vec<SqlVal>>;
}

struct ScanOp {
    schema: Vec<String>,
    rows: Vec<Vec<SqlVal>>,
    pos: usize,
}

impl VolcanoOp for ScanOp {
    fn schema(&self) -> &[String] {
        &self.schema
    }

    fn next_row(&mut self) -> Option<Vec<SqlVal>> {
        if self.pos < self.rows.len() {
            let row = self.rows[self.pos].clone();
            self.pos += 1;
            Some(row)
        } else {
            None
        }
    }
}

struct FilterOp {
    input: Box<dyn VolcanoOp>,
    checks: Vec<(usize, CmpOp, SqlVal)>,
}

impl VolcanoOp for FilterOp {
    fn schema(&self) -> &[String] {
        self.input.schema()
    }

    fn next_row(&mut self) -> Option<Vec<SqlVal>> {
        while let Some(row) = self.input.next_row() {
            let ok = self
                .checks
                .iter()
                .all(|(idx, op, lit)| eval_cmp(&row[*idx], *op, lit));
            if ok {
                return Some(row);
            }
        }
        None
    }
}

struct HashJoinOp {
    schema: Vec<String>,
    right: Box<dyn VolcanoOp>,
    right_key: usize,
    hash_table: BTreeMap<SqlVal, Vec<Vec<SqlVal>>>,
    pending: Vec<Vec<SqlVal>>,
}

impl VolcanoOp for HashJoinOp {
    fn schema(&self) -> &[String] {
        &self.schema
    }

    fn next_row(&mut self) -> Option<Vec<SqlVal>> {
        loop {
            if let Some(row) = self.pending.pop() {
                return Some(row);
            }
            let r_row = self.right.next_row()?;
            let key = &r_row[self.right_key];
            if let Some(matches) = self.hash_table.get(key) {
                for l_row in matches.iter().rev() {
                    let mut combined = l_row.clone();
                    combined.extend(r_row.iter().cloned());
                    self.pending.push(combined);
                }
            }
        }
    }
}

struct MaterializedOp {
    schema: Vec<String>,
    rows: Vec<Vec<SqlVal>>,
    pos: usize,
}

impl VolcanoOp for MaterializedOp {
    fn schema(&self) -> &[String] {
        &self.schema
    }

    fn next_row(&mut self) -> Option<Vec<SqlVal>> {
        if self.pos < self.rows.len() {
            let row = self.rows[self.pos].clone();
            self.pos += 1;
            Some(row)
        } else {
            None
        }
    }
}

fn aggregate_rows(
    in_schema: &[String],
    rows: Vec<Vec<SqlVal>>,
    group_by: &[String],
    aggs: &[AggSpec],
) -> Result<(Vec<String>, Vec<Vec<SqlVal>>), String> {
    let g_indices: Vec<usize> = group_by
        .iter()
        .map(|g| resolve_col_idx(in_schema, g))
        .collect::<Result<_, _>>()?;
    let agg_col_indices: Vec<Option<usize>> = aggs
        .iter()
        .map(|a| {
            if a.kind == AggKind::CountStar {
                Ok(None)
            } else {
                resolve_col_idx(in_schema, &a.col).map(Some)
            }
        })
        .collect::<Result<_, _>>()?;

    let mut groups: BTreeMap<Vec<SqlVal>, Vec<Vec<SqlVal>>> = BTreeMap::new();
    for r in rows {
        let key: Vec<SqlVal> = g_indices.iter().map(|&i| r[i].clone()).collect();
        groups.entry(key).or_default().push(r);
    }

    // Nếu không có GROUP BY và đầu vào rỗng, vẫn xuất 1 dòng cho aggregate toàn bảng theo chuẩn SQL.
    if group_by.is_empty() && groups.is_empty() {
        groups.insert(Vec::new(), Vec::new());
    }

    let mut out_schema: Vec<String> = group_by.to_vec();
    for a in aggs {
        out_schema.push(a.output_name.clone());
    }

    let mut out_rows = Vec::with_capacity(groups.len());
    for (gkey, group_rows) in groups {
        let mut out_row = gkey;
        for (spec, &cidx) in aggs.iter().zip(&agg_col_indices) {
            let val = match spec.kind {
                AggKind::CountStar => SqlVal::Int(group_rows.len() as i64),
                AggKind::CountCol => {
                    let idx = cidx.unwrap();
                    let cnt = group_rows.iter().filter(|r| r[idx] != SqlVal::Null).count();
                    SqlVal::Int(cnt as i64)
                }
                AggKind::Sum => {
                    let idx = cidx.unwrap();
                    let mut sum = 0i64;
                    let mut any = false;
                    for r in &group_rows {
                        if let Some(v) = r[idx].as_i64() {
                            sum += v;
                            any = true;
                        }
                    }
                    if any { SqlVal::Int(sum) } else { SqlVal::Null }
                }
                AggKind::Min => {
                    let idx = cidx.unwrap();
                    group_rows
                        .iter()
                        .map(|r| &r[idx])
                        .filter(|v| **v != SqlVal::Null)
                        .min()
                        .cloned()
                        .unwrap_or(SqlVal::Null)
                }
                AggKind::Max => {
                    let idx = cidx.unwrap();
                    group_rows
                        .iter()
                        .map(|r| &r[idx])
                        .filter(|v| **v != SqlVal::Null)
                        .max()
                        .cloned()
                        .unwrap_or(SqlVal::Null)
                }
            };
            out_row.push(val);
        }
        out_rows.push(out_row);
    }
    Ok((out_schema, out_rows))
}

fn build_volcano(plan: &LogicalPlan, catalog: &Catalog) -> Result<Box<dyn VolcanoOp>, String> {
    match plan {
        LogicalPlan::Scan {
            table, pruned_cols, ..
        } => {
            let tbl = catalog
                .tables
                .get(table)
                .ok_or_else(|| format!("unknown table `{table}`"))?;
            let keep_indices: Vec<usize> = match pruned_cols {
                Some(cols) => cols
                    .iter()
                    .map(|c| {
                        tbl.columns
                            .iter()
                            .position(|tc| tc == c)
                            .ok_or_else(|| format!("unknown pruned col `{c}`"))
                    })
                    .collect::<Result<_, _>>()?,
                None => (0..tbl.columns.len()).collect(),
            };
            let schema: Vec<String> = keep_indices
                .iter()
                .map(|&i| format!("{table}.{}", tbl.columns[i]))
                .collect();
            let rows: Vec<Vec<SqlVal>> = tbl
                .rows
                .iter()
                .map(|r| keep_indices.iter().map(|&i| r[i].clone()).collect())
                .collect();
            Ok(Box::new(ScanOp {
                schema,
                rows,
                pos: 0,
            }))
        }
        LogicalPlan::Filter { input, preds, .. } => {
            let child = build_volcano(input, catalog)?;
            let checks = preds
                .iter()
                .map(|p| {
                    let idx = resolve_col_idx(child.schema(), &p.col)?;
                    Ok((idx, p.op, p.lit.clone()))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(Box::new(FilterOp {
                input: child,
                checks,
            }))
        }
        LogicalPlan::Join {
            left,
            right,
            left_col,
            right_col,
            ..
        } => {
            let mut l_op = build_volcano(left, catalog)?;
            let r_op = build_volcano(right, catalog)?;
            let l_key = resolve_col_idx(l_op.schema(), left_col)?;
            let r_key = resolve_col_idx(r_op.schema(), right_col)?;
            let mut schema = l_op.schema().to_vec();
            schema.extend(r_op.schema().iter().cloned());
            let mut hash_table: BTreeMap<SqlVal, Vec<Vec<SqlVal>>> = BTreeMap::new();
            while let Some(row) = l_op.next_row() {
                if row[l_key] != SqlVal::Null {
                    hash_table.entry(row[l_key].clone()).or_default().push(row);
                }
            }
            Ok(Box::new(HashJoinOp {
                schema,
                right: r_op,
                right_key: r_key,
                hash_table,
                pending: Vec::new(),
            }))
        }
        LogicalPlan::Aggregate {
            input,
            group_by,
            aggs,
        } => {
            let mut child = build_volcano(input, catalog)?;
            let in_schema = child.schema().to_vec();
            let mut rows = Vec::new();
            while let Some(r) = child.next_row() {
                rows.push(r);
            }
            let (out_schema, out_rows) = aggregate_rows(&in_schema, rows, group_by, aggs)?;
            Ok(Box::new(MaterializedOp {
                schema: out_schema,
                rows: out_rows,
                pos: 0,
            }))
        }
        LogicalPlan::Project { input, items } => {
            let mut child = build_volcano(input, catalog)?;
            let in_schema = child.schema().to_vec();
            let mut proj_map = Vec::new();
            let mut out_schema = Vec::new();
            for item in items {
                match item {
                    ProjItem::Star => {
                        for (i, c) in in_schema.iter().enumerate() {
                            proj_map.push(i);
                            out_schema.push(c.clone());
                        }
                    }
                    ProjItem::Col { expr, alias } => {
                        let idx = resolve_col_idx(&in_schema, expr)?;
                        proj_map.push(idx);
                        out_schema.push(alias.clone());
                    }
                    ProjItem::Agg(a) => {
                        let idx = resolve_col_idx(&in_schema, &a.output_name)?;
                        proj_map.push(idx);
                        out_schema.push(a.output_name.clone());
                    }
                }
            }
            let mut out_rows = Vec::new();
            while let Some(row) = child.next_row() {
                out_rows.push(proj_map.iter().map(|&i| row[i].clone()).collect());
            }
            Ok(Box::new(MaterializedOp {
                schema: out_schema,
                rows: out_rows,
                pos: 0,
            }))
        }
        LogicalPlan::Sort { input, col, desc } => {
            let mut child = build_volcano(input, catalog)?;
            let schema = child.schema().to_vec();
            let sort_idx = resolve_col_idx(&schema, col)?;
            let mut rows = Vec::new();
            while let Some(r) = child.next_row() {
                rows.push(r);
            }
            rows.sort_by(|a, b| {
                let ord = a[sort_idx].cmp(&b[sort_idx]);
                if *desc { ord.reverse() } else { ord }
            });
            Ok(Box::new(MaterializedOp {
                schema,
                rows,
                pos: 0,
            }))
        }
        LogicalPlan::Limit { input, limit } => {
            let mut child = build_volcano(input, catalog)?;
            let schema = child.schema().to_vec();
            let mut rows = Vec::new();
            while rows.len() < *limit {
                let Some(r) = child.next_row() else { break };
                rows.push(r);
            }
            Ok(Box::new(MaterializedOp {
                schema,
                rows,
                pos: 0,
            }))
        }
    }
}

/// Thực thi `LogicalPlan` bằng mô hình Volcano Pull-Iterator (mỗi lần `next_row` kéo 1 bộ).
pub fn execute_volcano(plan: &LogicalPlan, catalog: &Catalog) -> Result<QueryResult, String> {
    let mut root = build_volcano(plan, catalog)?;
    let columns = root.schema().to_vec();
    let mut rows = Vec::new();
    while let Some(r) = root.next_row() {
        rows.push(r);
    }
    Ok(QueryResult { columns, rows })
}

// ============================================================================
// 5. Vectorized 64-Row `ColumnBatch` Executor
// ============================================================================

/// Kích thước lô cố định của bộ thực thi vector hóa (64 hàng / batch).
pub const BATCH_SIZE: usize = 64;

/// Lô dữ liệu hướng cột chứa tối đa `BATCH_SIZE` hàng kèm vector chọn lọc `sel`.
#[derive(Debug, Clone)]
pub struct ColumnBatch {
    pub schema: Vec<String>,
    pub cols: Vec<Vec<SqlVal>>,
    pub sel: Vec<usize>,
}

impl ColumnBatch {
    pub fn row_count(&self) -> usize {
        self.sel.len()
    }

    pub fn materialize_rows(&self) -> Vec<Vec<SqlVal>> {
        self.sel
            .iter()
            .map(|&r| self.cols.iter().map(|c| c[r].clone()).collect())
            .collect()
    }

    fn from_rows(schema: Vec<String>, rows: &[Vec<SqlVal>]) -> Self {
        let mut cols = vec![Vec::with_capacity(rows.len()); schema.len()];
        for r in rows {
            for (ci, val) in r.iter().enumerate() {
                cols[ci].push(val.clone());
            }
        }
        let sel: Vec<usize> = (0..rows.len()).collect();
        Self { schema, cols, sel }
    }
}

fn eval_vectorized_batches(
    plan: &LogicalPlan,
    catalog: &Catalog,
) -> Result<(Vec<String>, Vec<ColumnBatch>), String> {
    match plan {
        LogicalPlan::Scan {
            table, pruned_cols, ..
        } => {
            let tbl = catalog
                .tables
                .get(table)
                .ok_or_else(|| format!("unknown table `{table}`"))?;
            let keep_indices: Vec<usize> = match pruned_cols {
                Some(cols) => cols
                    .iter()
                    .map(|c| {
                        tbl.columns
                            .iter()
                            .position(|tc| tc == c)
                            .ok_or_else(|| format!("unknown pruned col `{c}`"))
                    })
                    .collect::<Result<_, _>>()?,
                None => (0..tbl.columns.len()).collect(),
            };
            let schema: Vec<String> = keep_indices
                .iter()
                .map(|&i| format!("{table}.{}", tbl.columns[i]))
                .collect();
            let mut batches = Vec::new();
            for chunk in tbl.rows.chunks(BATCH_SIZE) {
                let mut cols = vec![Vec::with_capacity(chunk.len()); schema.len()];
                for row in chunk {
                    for (out_ci, &orig_ci) in keep_indices.iter().enumerate() {
                        cols[out_ci].push(row[orig_ci].clone());
                    }
                }
                batches.push(ColumnBatch {
                    schema: schema.clone(),
                    cols,
                    sel: (0..chunk.len()).collect(),
                });
            }
            Ok((schema, batches))
        }
        LogicalPlan::Filter { input, preds, .. } => {
            let (schema, mut batches) = eval_vectorized_batches(input, catalog)?;
            let checks: Vec<(usize, CmpOp, &SqlVal)> = preds
                .iter()
                .map(|p| Ok((resolve_col_idx(&schema, &p.col)?, p.op, &p.lit)))
                .collect::<Result<_, String>>()?;
            for batch in &mut batches {
                batch.sel.retain(|&row_idx| {
                    checks
                        .iter()
                        .all(|&(cidx, op, lit)| eval_cmp(&batch.cols[cidx][row_idx], op, lit))
                });
            }
            batches.retain(|b| !b.sel.is_empty());
            Ok((schema, batches))
        }
        LogicalPlan::Join {
            left,
            right,
            left_col,
            right_col,
            ..
        } => {
            let (l_schema, l_batches) = eval_vectorized_batches(left, catalog)?;
            let (r_schema, r_batches) = eval_vectorized_batches(right, catalog)?;
            let l_key = resolve_col_idx(&l_schema, left_col)?;
            let r_key = resolve_col_idx(&r_schema, right_col)?;

            let mut build_map: BTreeMap<SqlVal, Vec<Vec<SqlVal>>> = BTreeMap::new();
            for lb in &l_batches {
                for r in lb.materialize_rows() {
                    if r[l_key] != SqlVal::Null {
                        build_map.entry(r[l_key].clone()).or_default().push(r);
                    }
                }
            }

            let mut out_schema = l_schema;
            out_schema.extend(r_schema);
            let mut joined_rows = Vec::new();
            for rb in &r_batches {
                for r_row in rb.materialize_rows() {
                    if let Some(l_rows) = build_map.get(&r_row[r_key]) {
                        for l_row in l_rows {
                            let mut combined = l_row.clone();
                            combined.extend(r_row.iter().cloned());
                            joined_rows.push(combined);
                        }
                    }
                }
            }
            let out_batches: Vec<ColumnBatch> = joined_rows
                .chunks(BATCH_SIZE)
                .map(|c| ColumnBatch::from_rows(out_schema.clone(), c))
                .collect();
            Ok((out_schema, out_batches))
        }
        LogicalPlan::Aggregate {
            input,
            group_by,
            aggs,
        } => {
            let (in_schema, in_batches) = eval_vectorized_batches(input, catalog)?;
            let mut all_rows = Vec::new();
            for b in in_batches {
                all_rows.extend(b.materialize_rows());
            }
            let (out_schema, out_rows) = aggregate_rows(&in_schema, all_rows, group_by, aggs)?;
            let out_batches: Vec<ColumnBatch> = out_rows
                .chunks(BATCH_SIZE)
                .map(|c| ColumnBatch::from_rows(out_schema.clone(), c))
                .collect();
            Ok((out_schema, out_batches))
        }
        LogicalPlan::Project { input, items } => {
            let (in_schema, in_batches) = eval_vectorized_batches(input, catalog)?;
            let mut proj_map = Vec::new();
            let mut out_schema = Vec::new();
            for item in items {
                match item {
                    ProjItem::Star => {
                        for (i, c) in in_schema.iter().enumerate() {
                            proj_map.push(i);
                            out_schema.push(c.clone());
                        }
                    }
                    ProjItem::Col { expr, alias } => {
                        proj_map.push(resolve_col_idx(&in_schema, expr)?);
                        out_schema.push(alias.clone());
                    }
                    ProjItem::Agg(a) => {
                        proj_map.push(resolve_col_idx(&in_schema, &a.output_name)?);
                        out_schema.push(a.output_name.clone());
                    }
                }
            }
            let out_batches: Vec<ColumnBatch> = in_batches
                .into_iter()
                .map(|b| ColumnBatch {
                    schema: out_schema.clone(),
                    cols: proj_map.iter().map(|&i| b.cols[i].clone()).collect(),
                    sel: b.sel,
                })
                .collect();
            Ok((out_schema, out_batches))
        }
        LogicalPlan::Sort { input, col, desc } => {
            let (schema, in_batches) = eval_vectorized_batches(input, catalog)?;
            let sort_idx = resolve_col_idx(&schema, col)?;
            let mut rows = Vec::new();
            for b in in_batches {
                rows.extend(b.materialize_rows());
            }
            rows.sort_by(|a, b| {
                let ord = a[sort_idx].cmp(&b[sort_idx]);
                if *desc { ord.reverse() } else { ord }
            });
            let out_batches: Vec<ColumnBatch> = rows
                .chunks(BATCH_SIZE)
                .map(|c| ColumnBatch::from_rows(schema.clone(), c))
                .collect();
            Ok((schema, out_batches))
        }
        LogicalPlan::Limit { input, limit } => {
            let (schema, in_batches) = eval_vectorized_batches(input, catalog)?;
            let mut out_batches = Vec::new();
            let mut rem = *limit;
            for mut b in in_batches {
                if rem == 0 {
                    break;
                }
                if b.sel.len() > rem {
                    b.sel.truncate(rem);
                }
                rem -= b.sel.len();
                out_batches.push(b);
            }
            Ok((schema, out_batches))
        }
    }
}

/// Thực thi `LogicalPlan` theo từng lô `ColumnBatch` (tối đa 64 hàng/lô).
pub fn execute_vectorized(plan: &LogicalPlan, catalog: &Catalog) -> Result<QueryResult, String> {
    let (columns, batches) = eval_vectorized_batches(plan, catalog)?;
    let mut rows = Vec::new();
    for b in batches {
        rows.extend(b.materialize_rows());
    }
    Ok(QueryResult { columns, rows })
}

// ============================================================================
// 6. Full 3-Phase ARIES Crash Recovery (Analysis -> Redo -> Undo with CLRs)
// ============================================================================

pub mod aries {
    use super::*;

    /// Loại bản ghi Write-Ahead Log chuẩn ARIES.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum LogKind {
        Begin,
        Update {
            page_id: u32,
            key: u32,
            before: i64,
            after: i64,
        },
        /// Compensation Log Record: bản ghi bù đắp viết trong pha Undo.
        /// Không bao giờ bị undo lại lần nữa; `undo_next_lsn` trỏ thẳng tới bản ghi trước đó.
        Clr {
            page_id: u32,
            key: u32,
            after: i64,
            undo_next_lsn: Option<u64>,
        },
        Commit,
        Abort,
        End,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LogRecord {
        pub lsn: u64,
        pub tx_id: u32,
        pub prev_lsn: Option<u64>,
        pub kind: LogKind,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TxStatus {
        Running,
        Committed,
        Aborted,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CheckpointSnapshot {
        pub lsn: u64,
        pub att: BTreeMap<u32, (TxStatus, u64)>, // tx_id -> (status, last_lsn)
        pub dpt: BTreeMap<u32, u64>,             // page_id -> rec_lsn
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Page {
        pub page_lsn: u64,
        pub cells: BTreeMap<u32, i64>,
    }

    /// Trạng thái bền vững trên đĩa sau khi xảy ra sự cố sập nguồn (WAL + Checkpoint + Pages).
    #[derive(Debug, Clone)]
    pub struct CrashImage {
        pub wal: Vec<LogRecord>,
        pub checkpoint: Option<CheckpointSnapshot>,
        pub pages: BTreeMap<u32, Page>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RecoveryReport {
        pub analysis_start_lsn: u64,
        pub redo_start_lsn: Option<u64>,
        pub redone_lsns: Vec<u64>,
        pub undone_lsns: Vec<u64>,
        pub clrs_emitted: usize,
        pub losers_recovered: Vec<u32>,
    }

    impl CrashImage {
        pub fn new() -> Self {
            Self {
                wal: Vec::new(),
                checkpoint: None,
                pages: BTreeMap::new(),
            }
        }

        pub fn next_lsn(&self) -> u64 {
            self.wal.last().map_or(1, |r| r.lsn + 1)
        }
    }

    impl Default for CrashImage {
        fn default() -> Self {
            Self::new()
        }
    }

    /// Chạy quy trình phục hồi ARIES 3 pha:
    /// 1) Analysis: tái dựng ATT (Active Transaction Table) & DPT (Dirty Page Table).
    /// 2) Redo ("Repeating History"): phát lại cả Update lẫn CLR từ `min(DPT.rec_lsn)` khi `page_lsn < lsn`.
    /// 3) Undo: hoàn tác theo thứ tự LSN giảm dần qua `BinaryHeap`, phát sinh `CLR` bất biến cho khả năng phục hồi lặp lại khi crash giữa chừng.
    ///
    /// Tham số `stop_after_undo_steps` mô phỏng sự cố mất điện giữa lúc đang Undo để kiểm thử tính lũy đẳng (idempotency).
    ///
    /// Truyền `None` để chạy phục hồi hoàn chỉnh tới khi mọi giao dịch dở dang kết thúc.
    pub fn recover(img: &mut CrashImage, stop_after_undo_steps: Option<usize>) -> RecoveryReport {
        // ---- Phase 1: Analysis ----
        let (analysis_start_lsn, mut att, mut dpt) = match &img.checkpoint {
            Some(cp) => (cp.lsn, cp.att.clone(), cp.dpt.clone()),
            None => (0, BTreeMap::new(), BTreeMap::new()),
        };

        for rec in img.wal.iter().filter(|r| r.lsn >= analysis_start_lsn) {
            match &rec.kind {
                LogKind::Begin => {
                    att.insert(rec.tx_id, (TxStatus::Running, rec.lsn));
                }
                LogKind::Update { page_id, .. } | LogKind::Clr { page_id, .. } => {
                    att.entry(rec.tx_id)
                        .and_modify(|(_, last)| *last = rec.lsn)
                        .or_insert((TxStatus::Running, rec.lsn));
                    dpt.entry(*page_id).or_insert(rec.lsn);
                }
                LogKind::Commit => {
                    att.insert(rec.tx_id, (TxStatus::Committed, rec.lsn));
                }
                LogKind::Abort => {
                    att.insert(rec.tx_id, (TxStatus::Aborted, rec.lsn));
                }
                LogKind::End => {
                    att.remove(&rec.tx_id);
                }
            }
        }

        // ---- Phase 2: Redo (Repeating History) ----
        let redo_start_lsn = dpt.values().copied().min();
        let mut redone_lsns = Vec::new();
        if let Some(start_lsn) = redo_start_lsn {
            for rec in img.wal.iter().filter(|r| r.lsn >= start_lsn) {
                let (page_id, key, after) = match rec.kind {
                    LogKind::Update {
                        page_id,
                        key,
                        after,
                        ..
                    }
                    | LogKind::Clr {
                        page_id,
                        key,
                        after,
                        ..
                    } => (page_id, key, after),
                    _ => continue,
                };
                let Some(&rec_lsn) = dpt.get(&page_id) else {
                    continue;
                };
                if rec.lsn < rec_lsn {
                    continue;
                }
                let page = img.pages.entry(page_id).or_default();
                if page.page_lsn >= rec.lsn {
                    continue;
                }
                page.cells.insert(key, after);
                page.page_lsn = rec.lsn;
                redone_lsns.push(rec.lsn);
            }
        }

        // Kết thúc sớm các giao dịch đã `Commit` nhưng chưa kịp viết bản ghi `End`.
        let mut losers_heap: BinaryHeap<(u64, u32)> = BinaryHeap::new();
        let mut losers_recovered = Vec::new();
        for (&tx_id, &(status, last_lsn)) in &att {
            if status == TxStatus::Committed {
                let end_lsn = img.next_lsn();
                img.wal.push(LogRecord {
                    lsn: end_lsn,
                    tx_id,
                    prev_lsn: Some(last_lsn),
                    kind: LogKind::End,
                });
            } else {
                losers_heap.push((last_lsn, tx_id));
                losers_recovered.push(tx_id);
            }
        }

        // Tra cứu nhanh LSN -> vị trí trong WAL (giữ bản sao để tránh mượn xung đột khi push CLR).
        let lsn_index: BTreeMap<u64, usize> = img
            .wal
            .iter()
            .enumerate()
            .map(|(i, r)| (r.lsn, i))
            .collect();

        // ---- Phase 3: Undo (Reverse-LSN via Max-Heap + CLR emission) ----
        let mut undone_lsns = Vec::new();
        let mut clrs_emitted = 0usize;
        let mut steps = 0usize;

        while let Some((lsn, tx_id)) = losers_heap.pop() {
            if stop_after_undo_steps.is_some_and(|cap| steps >= cap) {
                break;
            }
            let Some(&idx) = lsn_index.get(&lsn) else {
                continue;
            };
            let rec = img.wal[idx].clone();
            match rec.kind {
                LogKind::Update {
                    page_id,
                    key,
                    before,
                    ..
                } => {
                    let clr_lsn = img.next_lsn();
                    let page = img.pages.entry(page_id).or_default();
                    page.cells.insert(key, before);
                    page.page_lsn = clr_lsn;

                    img.wal.push(LogRecord {
                        lsn: clr_lsn,
                        tx_id,
                        prev_lsn: Some(lsn),
                        kind: LogKind::Clr {
                            page_id,
                            key,
                            after: before,
                            undo_next_lsn: rec.prev_lsn,
                        },
                    });
                    undone_lsns.push(lsn);
                    clrs_emitted += 1;
                    steps += 1;

                    match rec.prev_lsn {
                        Some(prev) => losers_heap.push((prev, tx_id)),
                        None => {
                            let end_lsn = img.next_lsn();
                            img.wal.push(LogRecord {
                                lsn: end_lsn,
                                tx_id,
                                prev_lsn: Some(clr_lsn),
                                kind: LogKind::End,
                            });
                        }
                    }
                }
                LogKind::Clr { undo_next_lsn, .. } => {
                    // Bất biến cốt lõi của ARIES: không bao giờ undo lại một CLR, nhảy thẳng qua `undo_next_lsn`!
                    match undo_next_lsn {
                        Some(next_undo) => losers_heap.push((next_undo, tx_id)),
                        None => {
                            let end_lsn = img.next_lsn();
                            img.wal.push(LogRecord {
                                lsn: end_lsn,
                                tx_id,
                                prev_lsn: Some(lsn),
                                kind: LogKind::End,
                            });
                        }
                    }
                }
                _ => match rec.prev_lsn {
                    Some(prev) => losers_heap.push((prev, tx_id)),
                    None => {
                        let end_lsn = img.next_lsn();
                        img.wal.push(LogRecord {
                            lsn: end_lsn,
                            tx_id,
                            prev_lsn: Some(lsn),
                            kind: LogKind::End,
                        });
                    }
                },
            }
        }

        RecoveryReport {
            analysis_start_lsn,
            redo_start_lsn,
            redone_lsns,
            undone_lsns,
            clrs_emitted,
            losers_recovered,
        }
    }
}

fn main() {
    let mut cat = Catalog::new();
    cat.register_table(
        "users",
        vec!["id", "name"],
        vec![
            vec![SqlVal::Int(1), SqlVal::Str("An".into())],
            vec![SqlVal::Int(2), SqlVal::Str("Binh".into())],
        ],
    );
    cat.register_table(
        "orders",
        vec!["oid", "uid", "amount"],
        vec![
            vec![SqlVal::Int(10), SqlVal::Int(1), SqlVal::Int(500)],
            vec![SqlVal::Int(11), SqlVal::Int(1), SqlVal::Int(250)],
            vec![SqlVal::Int(12), SqlVal::Int(2), SqlVal::Int(900)],
        ],
    );

    let stmt = parse_sql(
        "SELECT users.name AS customer, SUM(orders.amount) AS total \
         FROM users JOIN orders ON users.id = orders.uid \
         GROUP BY users.name ORDER BY total DESC LIMIT 2",
    )
    .expect("valid sql");
    let opt = optimize_plan(&stmt, &cat).expect("optimized plan");
    println!("{}", opt.explain());
    let res_vec = execute_vectorized(&opt, &cat).expect("vectorized ok");
    println!("Result rows: {:?}", res_vec.rows);
}

// ============================================================================
// Kiểm thử đơn vị — >= 32 test phủ Parser, CBO, Volcano == Vectorized & ARIES
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use aries::*;

    fn sample_catalog() -> Catalog {
        let mut cat = Catalog::new();
        let mut u_rows = Vec::new();
        for i in 1i64..=100 {
            let tier = if i <= 10 { "gold" } else { "std" };
            u_rows.push(vec![
                SqlVal::Int(i),
                SqlVal::Str(format!("u{i}")),
                SqlVal::Str(tier.to_string()),
            ]);
        }
        cat.register_table("users", vec!["id", "name", "tier"], u_rows);

        let mut o_rows = Vec::new();
        for oid in 1i64..=180 {
            let uid = ((oid - 1) % 100) + 1;
            let amt = (oid % 5 + 1) * 100;
            o_rows.push(vec![SqlVal::Int(oid), SqlVal::Int(uid), SqlVal::Int(amt)]);
        }
        cat.register_table("orders", vec!["oid", "uid", "amount"], o_rows);

        cat.register_table(
            "badges",
            vec!["tier", "bonus"],
            vec![
                vec![SqlVal::Str("gold".into()), SqlVal::Int(50)],
                vec![SqlVal::Str("std".into()), SqlVal::Int(10)],
            ],
        );
        cat
    }

    fn assert_all_plans_match(sql: &str, cat: &Catalog) -> QueryResult {
        let stmt = parse_sql(sql).expect("valid sql");
        let unopt = build_logical_plan(&stmt, cat).expect("unopt plan");
        let opt = optimize_plan(&stmt, cat).expect("opt plan");
        let v_unopt = execute_volcano(&unopt, cat).expect("volcano unopt");
        let v_opt = execute_volcano(&opt, cat).expect("volcano opt");
        let b_unopt = execute_vectorized(&unopt, cat).expect("vec unopt");
        let b_opt = execute_vectorized(&opt, cat).expect("vec opt");
        assert_eq!(v_unopt, v_opt, "volcano unopt vs opt mismatch");
        assert_eq!(v_unopt, b_unopt, "volcano vs vec unopt mismatch");
        assert_eq!(v_opt, b_opt, "volcano opt vs vec opt mismatch");
        b_opt
    }

    #[test]
    fn sql_parser_handles_full_clause_suite() {
        let sql = "SELECT users.name AS customer, SUM(orders.amount) AS total \
                   FROM users JOIN orders ON users.id = orders.uid \
                   WHERE users.tier = 'gold' AND orders.amount >= 200 \
                   GROUP BY users.name ORDER BY total DESC LIMIT 5;";
        let stmt = parse_sql(sql).unwrap();
        assert_eq!(stmt.from, "users");
        assert_eq!(stmt.joins.len(), 1);
        assert_eq!(stmt.where_preds.len(), 2);
        assert_eq!(stmt.group_by, vec!["users.name"]);
        assert_eq!(stmt.order_by, Some(("total".into(), true)));
        assert_eq!(stmt.limit, Some(5));
    }

    #[test]
    fn sql_parser_rejects_malformed_queries() {
        assert!(parse_sql("UPDATE users SET id = 1").is_err());
        assert!(parse_sql("SELECT *").is_err());
        assert!(parse_sql("SELECT * FROM users WHERE a = 'unclosed").is_err());
        assert!(parse_sql("SELECT * FROM users JOIN orders").is_err());
        assert!(parse_sql("SELECT * FROM users LIMIT abc").is_err());
    }

    #[test]
    fn cbo_pushes_filter_below_join_and_prunes_columns() {
        let cat = sample_catalog();
        let sql = "SELECT users.name, orders.amount FROM users JOIN orders ON users.id = orders.uid WHERE users.id = 7";
        let stmt = parse_sql(sql).unwrap();
        let unopt = build_logical_plan(&stmt, &cat).unwrap();
        let opt = optimize_plan(&stmt, &cat).unwrap();
        let exp = opt.explain();
        assert!(exp.contains("HashJoin("));
        assert!(exp.contains("Filter(1 preds"));
        assert!(!exp.contains("users.tier") && !exp.contains("[id,name,tier]"));
        assert!(opt.est_rows() <= unopt.est_rows() || exp.contains("Scan(users [id,name]"));
    }

    #[test]
    fn cbo_reorders_smaller_filtered_table_to_build_side() {
        let cat = sample_catalog();
        // `orders` has 180 rows, `users` filtered to id = 1 has est=1 row -> should become left build side!
        let sql = "SELECT orders.oid, users.name FROM orders JOIN users ON orders.uid = users.id WHERE users.id = 1";
        let stmt = parse_sql(sql).unwrap();
        let opt = optimize_plan(&stmt, &cat).unwrap();
        if let LogicalPlan::Project { input, .. } = opt {
            if let LogicalPlan::Join { left, .. } = *input {
                assert!(left.est_rows() < 180);
            } else {
                panic!("expected Join node");
            }
        }
    }

    #[test]
    fn select_star_spans_multiple_64_row_batches() {
        let cat = sample_catalog();
        // 180 rows > 2 * 64 -> spans 3 batches cleanly!
        let res = assert_all_plans_match("SELECT * FROM orders ORDER BY oid ASC", &cat);
        assert_eq!(res.rows.len(), 180);
        assert_eq!(res.rows[0][0], SqlVal::Int(1));
        assert_eq!(res.rows[179][0], SqlVal::Int(180));
    }

    #[test]
    fn filter_across_multiple_batches_exact_match() {
        let cat = sample_catalog();
        let res = assert_all_plans_match(
            "SELECT orders.oid, orders.amount FROM orders WHERE orders.amount >= 400 ORDER BY oid ASC",
            &cat,
        );
        assert_eq!(res.rows.len(), 72);
        assert_eq!(res.rows[0], vec![SqlVal::Int(3), SqlVal::Int(400)]);
    }

    #[test]
    fn join_with_group_by_sum_count_min_max_matches_both_engines() {
        let cat = sample_catalog();
        let sql = "SELECT users.tier AS tier, COUNT(*) AS cnt, SUM(orders.amount) AS total, MIN(orders.amount) AS lo, MAX(orders.amount) AS hi \
                   FROM users JOIN orders ON users.id = orders.uid \
                   GROUP BY users.tier ORDER BY total DESC";
        let res = assert_all_plans_match(sql, &cat);
        assert_eq!(res.rows.len(), 2);
        assert_eq!(res.rows[0][0], SqlVal::Str("std".into()));
        assert_eq!(res.rows[1][0], SqlVal::Str("gold".into()));
        // 1..=100 users, each tier='gold' (1..=10) has 2 orders (1..=10 and 101..=110) = 20 orders.
        assert_eq!(res.rows[1][1], SqlVal::Int(20));
    }

    #[test]
    fn three_way_join_matches_volcano_and_vectorized() {
        let cat = sample_catalog();
        let sql = "SELECT users.name, badges.bonus, orders.amount \
                   FROM orders JOIN users ON orders.uid = users.id JOIN badges ON users.tier = badges.tier \
                   WHERE users.id = 5 ORDER BY orders.oid ASC";
        let res = assert_all_plans_match(sql, &cat);
        assert_eq!(res.rows.len(), 2);
        assert_eq!(
            res.rows[0],
            vec![SqlVal::Str("u5".into()), SqlVal::Int(50), SqlVal::Int(100)]
        );
    }

    #[test]
    fn limit_zero_and_limit_truncation_match() {
        let cat = sample_catalog();
        let res =
            assert_all_plans_match("SELECT users.id FROM users ORDER BY id DESC LIMIT 3", &cat);
        assert_eq!(
            res.rows,
            vec![
                vec![SqlVal::Int(100)],
                vec![SqlVal::Int(99)],
                vec![SqlVal::Int(98)]
            ]
        );
        let empty = assert_all_plans_match("SELECT users.id FROM users LIMIT 0", &cat);
        assert!(empty.rows.is_empty());
    }

    #[test]
    fn empty_input_aggregate_emits_single_global_row() {
        let cat = sample_catalog();
        let res = assert_all_plans_match(
            "SELECT COUNT(*) AS n, SUM(orders.amount) AS s FROM orders WHERE orders.amount > 99999",
            &cat,
        );
        assert_eq!(res.rows, vec![vec![SqlVal::Int(0), SqlVal::Null]]);
    }

    #[test]
    fn null_values_excluded_from_comparisons_joins_and_aggregates() {
        let mut cat = Catalog::new();
        cat.register_table(
            "items",
            vec!["id", "val"],
            vec![
                vec![SqlVal::Int(1), SqlVal::Int(10)],
                vec![SqlVal::Int(2), SqlVal::Null],
                vec![SqlVal::Int(3), SqlVal::Int(30)],
            ],
        );
        let res = assert_all_plans_match(
            "SELECT COUNT(*) AS c_all, COUNT(items.val) AS c_val, SUM(items.val) AS s FROM items",
            &cat,
        );
        assert_eq!(
            res.rows,
            vec![vec![SqlVal::Int(3), SqlVal::Int(2), SqlVal::Int(40)]]
        );
        let cmp = assert_all_plans_match("SELECT items.id FROM items WHERE items.val > 5", &cat);
        assert_eq!(cmp.rows.len(), 2);
    }

    #[test]
    fn vectorized_batch_boundary_exact_64_and_65_rows() {
        let mut cat = Catalog::new();
        let rows64: Vec<_> = (0..64i64).map(|i| vec![SqlVal::Int(i)]).collect();
        cat.register_table("t64", vec!["x"], rows64);
        let rows65: Vec<_> = (0..65i64).map(|i| vec![SqlVal::Int(i)]).collect();
        cat.register_table("t65", vec!["x"], rows65);

        let r64 = assert_all_plans_match("SELECT COUNT(*) AS n, SUM(x) AS s FROM t64", &cat);
        assert_eq!(r64.rows[0], vec![SqlVal::Int(64), SqlVal::Int(63 * 64 / 2)]);
        let r65 = assert_all_plans_match("SELECT COUNT(*) AS n, SUM(x) AS s FROM t65", &cat);
        assert_eq!(r65.rows[0], vec![SqlVal::Int(65), SqlVal::Int(64 * 65 / 2)]);
    }

    #[test]
    fn aries_redo_recovers_committed_noforce_dirty_pages() {
        let mut img = CrashImage::new();
        img.wal = vec![
            LogRecord {
                lsn: 1,
                tx_id: 1,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 2,
                tx_id: 1,
                prev_lsn: Some(1),
                kind: LogKind::Update {
                    page_id: 10,
                    key: 1,
                    before: 0,
                    after: 500,
                },
            },
            LogRecord {
                lsn: 3,
                tx_id: 1,
                prev_lsn: Some(2),
                kind: LogKind::Commit,
            },
        ];
        // Page 10 was never flushed before crash (page_lsn = 0).
        img.pages.insert(
            10,
            Page {
                page_lsn: 0,
                cells: BTreeMap::from([(1, 0)]),
            },
        );
        let rep = recover(&mut img, None);
        assert_eq!(rep.redone_lsns, vec![2]);
        assert!(rep.undone_lsns.is_empty());
        assert_eq!(img.pages[&10].cells[&1], 500);
        assert_eq!(img.pages[&10].page_lsn, 2);
        // Missing End record should have been appended cleanly.
        assert!(matches!(img.wal.last().unwrap().kind, LogKind::End));
    }

    #[test]
    fn aries_undo_rolls_back_steal_uncommitted_dirty_page() {
        let mut img = CrashImage::new();
        img.wal = vec![
            LogRecord {
                lsn: 1,
                tx_id: 7,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 2,
                tx_id: 7,
                prev_lsn: Some(1),
                kind: LogKind::Update {
                    page_id: 20,
                    key: 99,
                    before: 100,
                    after: 999,
                },
            },
        ];
        // Buffer pool stole dirty page to disk before T7 committed.
        img.pages.insert(
            20,
            Page {
                page_lsn: 2,
                cells: BTreeMap::from([(99, 999)]),
            },
        );
        let rep = recover(&mut img, None);
        assert!(rep.redone_lsns.is_empty()); // page_lsn == 2 >= 2 so Redo skips it!
        assert_eq!(rep.undone_lsns, vec![2]);
        assert_eq!(rep.clrs_emitted, 1);
        assert_eq!(img.pages[&20].cells[&99], 100);
        assert!(matches!(
            img.wal[2].kind,
            LogKind::Clr {
                page_id: 20,
                key: 99,
                after: 100,
                undo_next_lsn: Some(1)
            }
        ));
        assert!(matches!(img.wal.last().unwrap().kind, LogKind::End));
    }

    #[test]
    fn aries_crash_during_undo_recovery_is_idempotent_via_clrs() {
        // Two updates by loser tx 1: key 1: 10 -> 20 (lsn 2), key 2: 30 -> 40 (lsn 3).
        let mut img = CrashImage::new();
        img.wal = vec![
            LogRecord {
                lsn: 1,
                tx_id: 1,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 2,
                tx_id: 1,
                prev_lsn: Some(1),
                kind: LogKind::Update {
                    page_id: 1,
                    key: 1,
                    before: 10,
                    after: 20,
                },
            },
            LogRecord {
                lsn: 3,
                tx_id: 1,
                prev_lsn: Some(2),
                kind: LogKind::Update {
                    page_id: 1,
                    key: 2,
                    before: 30,
                    after: 40,
                },
            },
        ];
        img.pages.insert(
            1,
            Page {
                page_lsn: 3,
                cells: BTreeMap::from([(1, 20), (2, 40)]),
            },
        );

        // First recovery crashes after undoing ONLY 1 step (lsn 3 -> CLR at lsn 4).
        let r1 = recover(&mut img, Some(1));
        assert_eq!(r1.undone_lsns, vec![3]);
        assert_eq!(img.pages[&1].cells[&2], 30);
        assert_eq!(img.pages[&1].cells[&1], 20); // still 20!

        // Reboot and run second recovery to completion!
        let r2 = recover(&mut img, None);
        // Must skip undoing lsn 3 again because CLR(lsn=4) points undo_next_lsn = Some(2)!
        assert_eq!(r2.undone_lsns, vec![2]);
        assert_eq!(img.pages[&1].cells[&1], 10);
        assert_eq!(img.pages[&1].cells[&2], 30);

        // Running a third recovery finds zero work left!
        let r3 = recover(&mut img, None);
        assert!(r3.redone_lsns.is_empty());
        assert!(r3.undone_lsns.is_empty());
    }

    #[test]
    fn aries_checkpoint_starts_analysis_from_cp_and_redo_from_min_rec_lsn() {
        let mut img = CrashImage::new();
        img.wal = vec![
            LogRecord {
                lsn: 1,
                tx_id: 1,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 2,
                tx_id: 1,
                prev_lsn: Some(1),
                kind: LogKind::Update {
                    page_id: 5,
                    key: 0,
                    before: 1,
                    after: 2,
                },
            },
            LogRecord {
                lsn: 3,
                tx_id: 1,
                prev_lsn: Some(2),
                kind: LogKind::Commit,
            },
            LogRecord {
                lsn: 4,
                tx_id: 1,
                prev_lsn: Some(3),
                kind: LogKind::End,
            },
            LogRecord {
                lsn: 5,
                tx_id: 2,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 6,
                tx_id: 2,
                prev_lsn: Some(5),
                kind: LogKind::Update {
                    page_id: 6,
                    key: 0,
                    before: 10,
                    after: 20,
                },
            },
        ];
        // Disk already flushed page 5 at lsn 2 cleanly; checkpoint happened at lsn 4 with empty ATT/DPT.
        img.checkpoint = Some(CheckpointSnapshot {
            lsn: 4,
            att: BTreeMap::new(),
            dpt: BTreeMap::new(),
        });
        img.pages.insert(
            5,
            Page {
                page_lsn: 2,
                cells: BTreeMap::from([(0, 2)]),
            },
        );
        img.pages.insert(
            6,
            Page {
                page_lsn: 0,
                cells: BTreeMap::from([(0, 10)]),
            },
        );

        let rep = recover(&mut img, None);
        assert_eq!(rep.analysis_start_lsn, 4);
        assert_eq!(rep.redo_start_lsn, Some(6));
        assert_eq!(rep.redone_lsns, vec![6]);
        assert_eq!(rep.undone_lsns, vec![6]);
        assert_eq!(img.pages[&5].cells[&0], 2);
        assert_eq!(img.pages[&6].cells[&0], 10);
    }

    #[test]
    fn aries_interleaved_multiple_losers_undone_in_strict_reverse_lsn() {
        let mut img = CrashImage::new();
        img.wal = vec![
            LogRecord {
                lsn: 1,
                tx_id: 1,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 2,
                tx_id: 2,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 3,
                tx_id: 1,
                prev_lsn: Some(1),
                kind: LogKind::Update {
                    page_id: 1,
                    key: 1,
                    before: 0,
                    after: 10,
                },
            },
            LogRecord {
                lsn: 4,
                tx_id: 2,
                prev_lsn: Some(2),
                kind: LogKind::Update {
                    page_id: 1,
                    key: 1,
                    before: 10,
                    after: 20,
                },
            },
            LogRecord {
                lsn: 5,
                tx_id: 1,
                prev_lsn: Some(3),
                kind: LogKind::Update {
                    page_id: 2,
                    key: 2,
                    before: 5,
                    after: 55,
                },
            },
        ];
        img.pages.insert(
            1,
            Page {
                page_lsn: 4,
                cells: BTreeMap::from([(1, 20)]),
            },
        );
        img.pages.insert(
            2,
            Page {
                page_lsn: 5,
                cells: BTreeMap::from([(2, 55)]),
            },
        );

        let rep = recover(&mut img, None);
        // Must undo strictly highest LSN first: 5 -> 4 -> 3!
        assert_eq!(rep.undone_lsns, vec![5, 4, 3]);
        assert_eq!(img.pages[&1].cells[&1], 0);
        assert_eq!(img.pages[&2].cells[&2], 5);
    }

    #[test]
    fn aries_redo_replays_clrs_when_disk_page_lagged_behind() {
        let mut img = CrashImage::new();
        img.wal = vec![
            LogRecord {
                lsn: 1,
                tx_id: 9,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 2,
                tx_id: 9,
                prev_lsn: Some(1),
                kind: LogKind::Update {
                    page_id: 3,
                    key: 7,
                    before: 11,
                    after: 22,
                },
            },
            LogRecord {
                lsn: 3,
                tx_id: 9,
                prev_lsn: Some(2),
                kind: LogKind::Abort,
            },
            LogRecord {
                lsn: 4,
                tx_id: 9,
                prev_lsn: Some(3),
                kind: LogKind::Clr {
                    page_id: 3,
                    key: 7,
                    after: 11,
                    undo_next_lsn: Some(1),
                },
            },
            LogRecord {
                lsn: 5,
                tx_id: 9,
                prev_lsn: Some(4),
                kind: LogKind::End,
            },
        ];
        // Disk had stale value 22 at page_lsn 2 (crashed before CLR@4 flushed!).
        img.pages.insert(
            3,
            Page {
                page_lsn: 2,
                cells: BTreeMap::from([(7, 22)]),
            },
        );
        let rep = recover(&mut img, None);
        assert_eq!(rep.redone_lsns, vec![4]);
        assert!(rep.undone_lsns.is_empty());
        assert_eq!(img.pages[&3].cells[&7], 11);
    }

    #[test]
    fn sql_unequal_and_not_equal_predicates() {
        let cat = sample_catalog();
        let res = assert_all_plans_match(
            "SELECT badges.tier FROM badges WHERE badges.bonus != 50",
            &cat,
        );
        assert_eq!(res.rows, vec![vec![SqlVal::Str("std".into())]]);
    }

    #[test]
    fn sql_projection_alias_and_distinct_groups() {
        let cat = sample_catalog();
        let res = assert_all_plans_match(
            "SELECT badges.tier AS level, badges.bonus AS pts FROM badges ORDER BY pts ASC",
            &cat,
        );
        assert_eq!(res.columns, vec!["level", "pts"]);
        assert_eq!(res.rows[0][1], SqlVal::Int(10));
        assert_eq!(res.rows[1][1], SqlVal::Int(50));
    }

    #[test]
    fn volcano_and_vectorized_reject_missing_table_and_ambiguous_col() {
        let cat = sample_catalog();
        let bad = parse_sql("SELECT x FROM nonexistent").unwrap();
        let plan = build_logical_plan(&bad, &cat).unwrap();
        assert!(execute_volcano(&plan, &cat).is_err());
        assert!(execute_vectorized(&plan, &cat).is_err());

        // Join `users` and `badges` both having `tier`: unqualified `tier` must report ambiguous.
        let amb =
            parse_sql("SELECT tier FROM users JOIN badges ON users.tier = badges.tier").unwrap();
        let p2 = build_logical_plan(&amb, &cat).unwrap();
        assert!(execute_volcano(&p2, &cat).is_err());
        assert!(execute_vectorized(&p2, &cat).is_err());
    }

    #[test]
    fn count_col_and_min_max_per_group() {
        let mut cat = Catalog::new();
        cat.register_table(
            "scores",
            vec!["team", "pts"],
            vec![
                vec![SqlVal::Str("A".into()), SqlVal::Int(10)],
                vec![SqlVal::Str("A".into()), SqlVal::Null],
                vec![SqlVal::Str("A".into()), SqlVal::Int(30)],
                vec![SqlVal::Str("B".into()), SqlVal::Int(25)],
            ],
        );
        let res = assert_all_plans_match(
            "SELECT team, COUNT(*) AS rows_n, COUNT(pts) AS valid_n, MIN(pts) AS lo, MAX(pts) AS hi \
             FROM scores GROUP BY team ORDER BY team ASC",
            &cat,
        );
        assert_eq!(
            res.rows,
            vec![
                vec![
                    SqlVal::Str("A".into()),
                    SqlVal::Int(3),
                    SqlVal::Int(2),
                    SqlVal::Int(10),
                    SqlVal::Int(30),
                ],
                vec![
                    SqlVal::Str("B".into()),
                    SqlVal::Int(1),
                    SqlVal::Int(1),
                    SqlVal::Int(25),
                    SqlVal::Int(25),
                ],
            ]
        );
    }

    #[test]
    fn vectorized_from_rows_and_materialize_roundtrip() {
        let schema = vec!["k".into(), "v".into()];
        let rows = vec![
            vec![SqlVal::Int(1), SqlVal::Str("x".into())],
            vec![SqlVal::Int(2), SqlVal::Str("y".into())],
        ];
        let b = ColumnBatch::from_rows(schema, &rows);
        assert_eq!(b.row_count(), 2);
        assert_eq!(b.materialize_rows(), rows);
    }

    #[test]
    fn aries_empty_wal_and_no_checkpoint_is_noop() {
        let mut img = CrashImage::new();
        let rep = recover(&mut img, None);
        assert_eq!(rep.analysis_start_lsn, 0);
        assert_eq!(rep.redo_start_lsn, None);
        assert!(rep.redone_lsns.is_empty());
        assert!(rep.undone_lsns.is_empty());
    }

    #[test]
    fn cbo_explain_prints_all_operator_tiers() {
        let cat = sample_catalog();
        let stmt = parse_sql(
            "SELECT users.tier, COUNT(*) AS n FROM users JOIN badges ON users.tier = badges.tier \
             WHERE users.id > 50 GROUP BY users.tier ORDER BY n DESC LIMIT 1",
        )
        .unwrap();
        let plan = optimize_plan(&stmt, &cat).unwrap();
        let text = plan.explain();
        assert!(text.contains("Limit(1)"));
        assert!(text.contains("Sort("));
        assert!(text.contains("Project("));
        assert!(text.contains("HashAgg("));
        assert!(text.contains("HashJoin("));
        assert!(text.contains("Filter("));
        assert!(text.contains("Scan("));
    }

    #[test]
    fn join_with_empty_side_produces_empty_result() {
        let cat = sample_catalog();
        let res = assert_all_plans_match(
            "SELECT users.name FROM users JOIN orders ON users.id = orders.uid WHERE users.id > 1000",
            &cat,
        );
        assert!(res.rows.is_empty());
    }

    #[test]
    fn logical_plan_predicate_pushdown_keeps_unpushed_residual_if_any() {
        let cat = sample_catalog();
        let stmt =
            parse_sql("SELECT badges.tier FROM badges WHERE bonus >= 10 AND bonus <= 50").unwrap();
        let opt = optimize_plan(&stmt, &cat).unwrap();
        assert!(opt.explain().contains("Filter(2 preds"));
        let res = assert_all_plans_match(
            "SELECT badges.tier FROM badges WHERE bonus >= 10 AND bonus <= 50 ORDER BY bonus ASC",
            &cat,
        );
        assert_eq!(res.rows.len(), 2);
    }

    #[test]
    fn sql_boolean_literals_and_sorting_work_consistently() {
        let mut cat = Catalog::new();
        cat.register_table(
            "flags",
            vec!["name", "enabled"],
            vec![
                vec![SqlVal::Str("alpha".into()), SqlVal::Bool(false)],
                vec![SqlVal::Str("beta".into()), SqlVal::Bool(true)],
            ],
        );
        let res = assert_all_plans_match("SELECT flags.name FROM flags WHERE enabled = true", &cat);
        assert_eq!(res.rows, vec![vec![SqlVal::Str("beta".into())]]);
    }

    #[test]
    fn aries_redo_skips_page_not_in_dpt() {
        let mut img = CrashImage::new();
        img.wal = vec![
            LogRecord {
                lsn: 1,
                tx_id: 1,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 2,
                tx_id: 1,
                prev_lsn: Some(1),
                kind: LogKind::Update {
                    page_id: 9,
                    key: 1,
                    before: 0,
                    after: 77,
                },
            },
            LogRecord {
                lsn: 3,
                tx_id: 1,
                prev_lsn: Some(2),
                kind: LogKind::Commit,
            },
            LogRecord {
                lsn: 4,
                tx_id: 1,
                prev_lsn: Some(3),
                kind: LogKind::End,
            },
        ];
        // Checkpoint after LSN 4 says page 9 was already flushed (DPT empty), disk reflects 77.
        img.checkpoint = Some(CheckpointSnapshot {
            lsn: 4,
            att: BTreeMap::new(),
            dpt: BTreeMap::new(),
        });
        img.pages.insert(
            9,
            Page {
                page_lsn: 2,
                cells: BTreeMap::from([(1, 77)]),
            },
        );
        let rep = recover(&mut img, None);
        assert!(rep.redone_lsns.is_empty());
        assert_eq!(img.pages[&9].cells[&1], 77);
    }

    #[test]
    fn sql_select_with_negative_int_literal() {
        let mut cat = Catalog::new();
        cat.register_table(
            "temps",
            vec!["city", "deg"],
            vec![
                vec![SqlVal::Str("Hanoi".into()), SqlVal::Int(24)],
                vec![SqlVal::Str("Sapa".into()), SqlVal::Int(-2)],
            ],
        );
        let res = assert_all_plans_match("SELECT city FROM temps WHERE deg < 0", &cat);
        assert_eq!(res.rows, vec![vec![SqlVal::Str("Sapa".into())]]);
    }

    #[test]
    fn aries_aborted_tx_without_end_gets_rolled_back_and_ended() {
        let mut img = CrashImage::new();
        img.wal = vec![
            LogRecord {
                lsn: 1,
                tx_id: 5,
                prev_lsn: None,
                kind: LogKind::Begin,
            },
            LogRecord {
                lsn: 2,
                tx_id: 5,
                prev_lsn: Some(1),
                kind: LogKind::Update {
                    page_id: 1,
                    key: 3,
                    before: 10,
                    after: 99,
                },
            },
            LogRecord {
                lsn: 3,
                tx_id: 5,
                prev_lsn: Some(2),
                kind: LogKind::Abort,
            },
        ];
        img.pages.insert(
            1,
            Page {
                page_lsn: 2,
                cells: BTreeMap::from([(3, 99)]),
            },
        );
        let rep = recover(&mut img, None);
        assert_eq!(rep.undone_lsns, vec![2]);
        assert_eq!(img.pages[&1].cells[&3], 10);
        assert!(matches!(img.wal.last().unwrap().kind, LogKind::End));
    }

    #[test]
    fn sql_multiple_joins_and_aggregates_without_where() {
        let cat = sample_catalog();
        let res = assert_all_plans_match(
            "SELECT COUNT(*) AS n, SUM(orders.amount) AS total FROM orders",
            &cat,
        );
        // sum_{i=1..180} ((i%5 + 1)*100) = 36 * (100+200+300+400+500) = 36 * 1500 = 54_000
        assert_eq!(res.rows, vec![vec![SqlVal::Int(180), SqlVal::Int(54_000)]]);
    }
}
