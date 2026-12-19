//! Bộ phân tích cú pháp viết tay — tương ứng `syntax/parser.go`.

use super::ast::*;
use super::lexer::{Error, Lexer};
use super::token::{soft_keyword, Kind, Pos, Token};

const MAX_ERRORS: usize = 50;

/// Độ sâu lồng tối đa của biểu thức (ngoặc, dấu một ngôi). Bản Go không giới hạn; ở đây có giới
/// hạn để đầu vào bệnh hoạn không làm tràn ngăn xếp (Rust không tự nới ngăn xếp như Go).
const MAX_DEPTH: usize = 400;

/// Phân tích một tệp. Luôn trả về `File` (có thể dở dang) cùng danh sách lỗi cú pháp.
pub fn parse(file: &str, src: &[u8]) -> (File, Vec<Error>) {
    let mut p = Parser::new(file, src);
    p.advance();
    let f = p.parse_file();
    let mut errs = p.lx.errors;
    errs.extend(p.errs);
    (f, errs)
}

/// Phân tích một biểu thức đơn lẻ (dùng cho tham số truyền từ ngoài vào, test…).
pub fn parse_expr(file: &str, src: &str) -> (Expr, Vec<Error>) {
    let mut p = Parser::new(file, src.as_bytes());
    p.advance();
    let x = p.parse_expr();
    if p.tok.kind == Kind::Semi && p.tok.auto {
        p.advance();
    }
    if p.tok.kind != Kind::Eof {
        let t = p.tok.clone();
        p.errorf(t.pos.clone(), format!("thừa {} sau biểu thức", t));
    }
    let mut errs = p.lx.errors;
    errs.extend(p.errs);
    (x, errs)
}

struct Parser<'a> {
    prev: Pos,
    lx: Lexer<'a>,
    file: String,
    tok: Token,
    errs: Vec<Error>,
    /// không cho số nhận đơn vị theo sau (trong limit … of …)
    no_unit: bool,
    /// đã gặp quá nhiều lỗi: dừng (như panic(bailout{}) của bản Go)
    stopped: bool,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(file: &str, src: &'a [u8]) -> Self {
        Parser {
            prev: Pos::default(),
            lx: Lexer::new(file, src),
            file: file.to_string(),
            tok: Token::default(),
            errs: Vec::new(),
            no_unit: false,
            stopped: false,
            depth: 0,
        }
    }

    fn advance(&mut self) {
        if self.stopped {
            return;
        }
        if self.tok.end.is_valid() {
            self.prev = self.tok.end.clone();
        }
        self.tok = self.lx.next_token();
    }

    /// Vị trí để báo lỗi "cần …": nếu dòng đã hết thì chỉ vào cuối dòng trước.
    fn here(&self) -> Pos {
        if self.prev.is_valid() && (self.tok.pos.line > self.prev.line || (self.tok.kind == Kind::Semi && self.tok.auto)) {
            return self.prev.clone();
        }
        self.tok.pos.clone()
    }

    fn errorf(&mut self, pos: Pos, msg: String) {
        if self.stopped {
            return;
        }
        if let Some(last) = self.errs.last() {
            if last.pos == pos {
                return;
            }
        }
        if self.tok.kind == Kind::Illegal {
            return;
        }
        self.errs.push(Error { code: "SYN02", pos, msg });
        if self.errs.len() >= MAX_ERRORS {
            // dừng hẳn: mọi vòng lặp sẽ gặp EOF và kết thúc
            self.stopped = true;
            let p = self.tok.pos.clone();
            self.tok = Token { kind: Kind::Eof, lit: String::new(), pos: p.clone(), auto: false, end: p };
        }
    }

    fn expect(&mut self, k: Kind, where_: &str) -> Token {
        let t = self.tok.clone();
        if t.kind != k {
            let h = self.here();
            self.errorf(h, format!("cần '{}' {}, nhưng gặp {}", k, where_, t));
            return Token { kind: k, lit: String::new(), pos: t.pos, auto: false, end: Pos::default() };
        }
        self.advance();
        t
    }

    fn got(&mut self, k: Kind) -> bool {
        if self.tok.kind == k {
            self.advance();
            return true;
        }
        false
    }

    fn is_word(&self, w: &str) -> bool {
        self.tok.kind == Kind::Ident && self.tok.lit == w
    }

    /// Từ tố ngay sau từ tố hiện tại (không tiêu thụ).
    fn peek(&self) -> Token {
        if self.stopped {
            return self.tok.clone();
        }
        let mut save = self.lx.clone();
        save.next_token()
    }

    /// Loại từ khóa mềm nếu từ tố hiện tại mở đầu một khai báo, ngược lại Illegal.
    fn soft(&self) -> Kind {
        if self.tok.kind != Kind::Ident {
            return Kind::Illegal;
        }
        let k = match soft_keyword(&self.tok.lit) {
            Some(k) => k,
            None => return Kind::Illegal,
        };
        match self.peek().kind {
            Kind::Assign | Kind::Colon => Kind::Illegal,
            _ => k,
        }
    }

    /// Bỏ qua tới hết dòng/khối hiện tại để tiếp tục tìm lỗi khác.
    fn sync(&mut self) {
        let mut depth = 0;
        loop {
            match self.tok.kind {
                Kind::Eof => return,
                Kind::Lbrace | Kind::Lparen | Kind::Lbrack => depth += 1,
                Kind::Rbrace | Kind::Rparen | Kind::Rbrack => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                }
                Kind::Semi => {
                    if depth == 0 {
                        self.advance();
                        return;
                    }
                }
                _ => {}
            }
            self.advance();
        }
    }

    fn end_of_item(&mut self, where_: &str) {
        match self.tok.kind {
            Kind::Semi => self.advance(),
            Kind::Rbrace | Kind::Eof => {}
            _ => {
                let t = self.tok.clone();
                self.errorf(t.pos.clone(), format!("cần xuống dòng hoặc ';' sau {}, nhưng gặp {}", where_, t));
                self.sync();
            }
        }
    }

    fn cur_ident(&self) -> Ident {
        Ident { pos: self.tok.pos.clone(), name: self.tok.lit.clone() }
    }

    // ───────────────────────── tệp ─────────────────────────

    fn parse_file(&mut self) -> File {
        let mut f = File { path: self.file.clone(), ..Default::default() };
        while self.tok.kind == Kind::Semi {
            self.advance();
        }
        if self.tok.kind != Kind::Package {
            let t = self.tok.clone();
            self.errorf(t.pos.clone(), format!("tệp KPIL phải bắt đầu bằng 'package <tên>', nhưng gặp {}", t));
        } else {
            self.advance();
            if self.tok.kind == Kind::Ident {
                f.package = Some(self.cur_ident());
                self.advance();
            } else {
                let (h, t) = (self.here(), self.tok.clone());
                self.errorf(h, format!("cần tên gói sau 'package', nhưng gặp {}", t));
            }
            self.end_of_item("khai báo package");
        }
        while self.tok.kind == Kind::Semi {
            self.advance();
        }
        while self.tok.kind == Kind::Import {
            let mut imp = Import { pos: self.tok.pos.clone(), name: None, path: String::new() };
            self.advance();
            if self.tok.kind == Kind::Ident && self.peek().kind == Kind::String {
                imp.name = Some(self.cur_ident());
                self.advance();
            }
            if self.tok.kind == Kind::String {
                imp.path = self.tok.lit.clone();
                self.advance();
            } else {
                let h = self.here();
                self.errorf(h, "cần đường dẫn trong ngoặc kép sau 'import', vd import \"nd335\"".into());
            }
            f.imports.push(imp);
            self.end_of_item("import");
            while self.tok.kind == Kind::Semi {
                self.advance();
            }
        }
        while self.tok.kind != Kind::Eof {
            if self.tok.kind == Kind::Semi {
                self.advance();
                continue;
            }
            let start = self.tok.pos.clone();
            if let Some(d) = self.parse_top_decl() {
                if !self.stopped {
                    f.decls.push(d);
                }
            }
            if self.tok.pos == start && self.tok.kind != Kind::Eof {
                self.advance();
            }
        }
        f
    }

    fn parse_top_decl(&mut self) -> Option<Decl> {
        let k = self.soft();
        if k != Kind::Illegal {
            self.tok.kind = k;
        }
        match self.tok.kind {
            Kind::Unit => {
                let d = self.parse_unit_decl();
                self.end_of_item("khai báo unit");
                return Some(Decl::Unit(d));
            }
            Kind::Param => {
                let d = self.parse_param_decl();
                self.end_of_item("khai báo param");
                return Some(Decl::Param(d));
            }
            Kind::Measure | Kind::Kpi | Kind::Scale | Kind::Grading | Kind::Org | Kind::Template | Kind::Policy | Kind::Doc | Kind::Subject => {
                let d = self.parse_block_decl();
                let w = format!("khối {}", d.kind);
                self.end_of_item(&w);
                return Some(Decl::Block(d));
            }
            Kind::Part => {
                let p = self.tok.pos.clone();
                self.errorf(p, "'part' chỉ được khai báo bên trong 'org' hoặc 'template'".into());
                self.parse_block_decl();
                self.end_of_item("khối part");
                return None;
            }
            Kind::Import => {
                let p = self.tok.pos.clone();
                self.errorf(p, "mọi 'import' phải đứng ngay sau dòng 'package', trước các khai báo khác".into());
                self.sync();
                return None;
            }
            Kind::Package => {
                let p = self.tok.pos.clone();
                self.errorf(p, "mỗi tệp chỉ có một dòng 'package'".into());
                self.sync();
                return None;
            }
            Kind::Ident => {
                let (p, lit) = (self.tok.pos.clone(), self.tok.lit.clone());
                if self.peek().kind == Kind::Assign {
                    self.errorf(p, format!("không được gán '{} = …' ở cấp tệp; khai báo tham số dùng 'param {} = …'", lit, lit));
                } else {
                    self.errorf(
                        p,
                        format!("không hiểu '{}' ở cấp tệp; cần một khai báo: unit, param, measure, kpi, scale, grading, org, template, policy, doc, subject", lit),
                    );
                }
                self.sync();
                return None;
            }
            _ => {}
        }
        let t = self.tok.clone();
        if matches!(t.kind, Kind::Rbrace | Kind::Rparen | Kind::Rbrack) {
            self.errorf(t.pos.clone(), format!("thừa {}: không có gì đang mở để đóng", t));
            self.advance();
        } else {
            self.errorf(
                t.pos.clone(),
                format!("cần một khai báo (unit, param, measure, kpi, scale, grading, org, template, policy, doc, subject), nhưng gặp {}", t),
            );
        }
        self.sync();
        None
    }

    fn parse_unit_decl(&mut self) -> UnitDecl {
        let mut d = UnitDecl { pos: self.tok.pos.clone(), items: Vec::new() };
        self.advance();
        loop {
            if self.tok.kind != Kind::Ident {
                let (h, t) = (self.here(), self.tok.clone());
                self.errorf(h, format!("cần tên đơn vị sau 'unit', nhưng gặp {}", t));
                self.sync();
                return d;
            }
            let name = self.cur_ident();
            self.advance();
            let mut title = None;
            if self.tok.kind == Kind::String {
                title = Some(StringLit { pos: self.tok.pos.clone(), value: self.tok.lit.clone() });
                self.advance();
            }
            let mut value = None;
            if self.got(Kind::Assign) {
                value = Some(self.parse_add());
            }
            d.items.push(UnitItem { name, title, value });
            if !self.got(Kind::Comma) {
                return d;
            }
        }
    }

    fn parse_param_decl(&mut self) -> ParamDecl {
        let mut d = ParamDecl { pos: self.tok.pos.clone(), name: None, default: None, range: None, title: None, body: None };
        self.advance();
        if self.tok.kind != Kind::Ident {
            let (h, t) = (self.here(), self.tok.clone());
            self.errorf(h, format!("cần tên tham số sau 'param', nhưng gặp {}", t));
            self.sync();
            return d;
        }
        d.name = Some(self.cur_ident());
        self.advance();
        if self.tok.kind == Kind::String {
            d.title = Some(StringLit { pos: self.tok.pos.clone(), value: self.tok.lit.clone() });
            self.advance();
        }
        self.expect(Kind::Assign, "sau tên tham số (param ten = giá-trị-mặc-định)");
        d.default = Some(self.parse_add());
        if self.got(Kind::In) {
            d.range = Some(self.parse_range("khoảng hợp lệ của param"));
        }
        if self.tok.kind == Kind::Lbrace {
            d.body = Some(self.parse_block(Kind::Param));
        }
        d
    }

    fn parse_range(&mut self, where_: &str) -> RangeExpr {
        let lo = self.parse_add();
        self.expect(Kind::Range, &format!("trong {} (viết dạng thấp..cao)", where_));
        let hi = self.parse_add();
        RangeExpr { lo, hi }
    }

    fn parse_block_decl(&mut self) -> BlockDecl {
        let kw = self.tok.kind;
        let mut d = BlockDecl {
            pos: self.tok.pos.clone(),
            kind: kw,
            name: None,
            title: None,
            unit: None,
            weight: None,
            selector: None,
            body: None,
        };
        self.advance();
        if kw != Kind::Policy {
            if self.tok.kind == Kind::Ident {
                d.name = Some(self.cur_ident());
                self.advance();
            } else {
                let (h, t) = (self.here(), self.tok.clone());
                self.errorf(h, format!("cần tên sau '{}', nhưng gặp {}", kw, t));
            }
            if matches!(kw, Kind::Measure | Kind::Kpi | Kind::Org | Kind::Template | Kind::Part | Kind::Scale | Kind::Grading | Kind::Doc | Kind::Subject)
                && self.tok.kind == Kind::String
            {
                d.title = Some(StringLit { pos: self.tok.pos.clone(), value: self.tok.lit.clone() });
                self.advance();
            }
        }
        match kw {
            Kind::Measure => {
                if self.tok.kind == Kind::Lbrace {
                    let p = self.tok.pos.clone();
                    self.errorf(p, "measure phải ghi đơn vị trước '{', vd: measure doanhThu \"Doanh thu\" VND { … }".into());
                } else {
                    d.unit = Some(self.parse_unit_expr());
                }
            }
            Kind::Kpi => {
                if self.is_word("weight") {
                    self.advance();
                    d.weight = Some(self.parse_add());
                }
            }
            Kind::Part => {
                if self.tok.kind == Kind::Lbrace {
                    let p = self.tok.pos.clone();
                    self.errorf(p, "part phải có trọng số trước '{', vd: part chung \"Tiêu chí chung\" 30% { … }".into());
                } else {
                    d.weight = Some(self.parse_add());
                }
            }
            Kind::Template => {
                if self.tok.kind != Kind::For {
                    let p = self.tok.pos.clone();
                    self.errorf(p, "template phải có điều kiện áp dụng: template Ten \"…\" for title in [\"CV\"] { … }".into());
                } else {
                    self.advance();
                    d.selector = Some(self.parse_expr());
                }
            }
            _ => {}
        }
        if matches!(kw, Kind::Doc | Kind::Subject) && self.tok.kind != Kind::Lbrace {
            return d; // doc, subject không bắt buộc có thân
        }
        if self.tok.kind != Kind::Lbrace {
            let (h, t) = (self.here(), self.tok.clone());
            self.errorf(h, format!("cần '{{' để mở thân {}, nhưng gặp {}", kw, t));
            self.sync();
            return d;
        }
        d.body = Some(self.parse_block(kw));
        d
    }

    fn parse_block(&mut self, owner: Kind) -> Block {
        let mut b = Block { lbrace: self.tok.pos.clone(), rbrace: Pos::default(), items: Vec::new() };
        self.advance();
        loop {
            while self.tok.kind == Kind::Semi {
                self.advance();
            }
            if self.tok.kind == Kind::Rbrace {
                b.rbrace = self.tok.pos.clone();
                self.advance();
                return b;
            }
            if self.tok.kind == Kind::Eof {
                let p = b.lbrace.clone();
                self.errorf(p, format!("khối {} mở ở đây chưa được đóng bằng '}}'", owner));
                return b;
            }
            let start = self.tok.pos.clone();
            if let Some(it) = self.parse_item(owner) {
                b.items.push(it);
            }
            if self.tok.pos == start && self.tok.kind != Kind::Rbrace && self.tok.kind != Kind::Eof {
                self.advance();
            }
        }
    }

    fn parse_item(&mut self, owner: Kind) -> Option<Item> {
        let k = self.soft();
        if k != Kind::Illegal {
            self.tok.kind = k;
        }
        match self.tok.kind {
            Kind::Kpi | Kind::Part => {
                let d = self.parse_block_decl();
                let w = format!("khối {}", d.kind);
                self.end_of_item(&w);
                return Some(Item::Block(d));
            }
            Kind::Measure
            | Kind::Scale
            | Kind::Grading
            | Kind::Org
            | Kind::Template
            | Kind::Policy
            | Kind::Doc
            | Kind::Subject
            | Kind::Unit
            | Kind::Param
            | Kind::Import
            | Kind::Package => {
                let (p, k) = (self.tok.pos.clone(), self.tok.kind);
                self.errorf(p, format!("'{}' chỉ được khai báo ở cấp tệp, không đặt trong khối {}", k, owner));
                self.sync();
                return None;
            }
            Kind::Use => {
                let pos = self.tok.pos.clone();
                self.advance();
                let r = self.parse_qual_ident("sau 'use'");
                let mut weight = None;
                if self.is_word("weight") {
                    self.advance();
                    weight = Some(self.parse_add());
                }
                self.end_of_item("use");
                return Some(Item::Use(UseStmt { pos, reference: r, weight }));
            }
            Kind::String => {
                let title = StringLit { pos: self.tok.pos.clone(), value: self.tok.lit.clone() };
                self.advance();
                let (op, op_pos) = match self.tok.kind {
                    Kind::Geq | Kind::Gtr | Kind::Lss | Kind::Leq => {
                        let r = (self.tok.kind, self.tok.pos.clone());
                        self.advance();
                        r
                    }
                    _ => {
                        let t = self.tok.clone();
                        self.errorf(t.pos.clone(), format!("dòng xếp loại cần dạng \"Tên loại\" >= 70%, nhưng gặp {}", t));
                        self.sync();
                        return None;
                    }
                };
                let value = self.parse_add();
                self.end_of_item("dòng xếp loại");
                return Some(Item::Grade(GradeStmt { title, op_pos, op, value }));
            }
            Kind::Ident => {
                let name = self.cur_ident();
                let n = self.peek().kind;
                if (name.name == "level" || name.name == "limit") && n != Kind::Assign && n != Kind::Colon {
                    self.advance();
                    if name.name == "level" {
                        return self.parse_level(name.pos);
                    }
                    return self.parse_limit(name.pos);
                }
                self.advance();
                if self.tok.kind != Kind::Assign {
                    if self.tok.kind == Kind::Colon {
                        let p = self.tok.pos.clone();
                        self.errorf(p, format!("thuộc tính viết bằng '=', không dùng ':' (vd {} = …)", name.name));
                    } else {
                        let (h, t) = (self.here(), self.tok.clone());
                        self.errorf(h, format!("cần '=' sau '{}' (thuộc tính viết dạng ten = giá-trị), nhưng gặp {}", name.name, t));
                    }
                    self.sync();
                    return None;
                }
                self.advance();
                let value = self.parse_expr();
                let w = format!("thuộc tính {}", name.name);
                let s = Setting { name, value };
                self.end_of_item(&w);
                return Some(Item::Setting(s));
            }
            _ => {}
        }
        let t = self.tok.clone();
        self.errorf(t.pos.clone(), format!("không hiểu {} trong khối {}", t, owner));
        self.sync();
        None
    }

    fn parse_level(&mut self, pos: Pos) -> Option<Item> {
        let title = StringLit { pos: self.tok.pos.clone(), value: self.tok.lit.clone() };
        self.advance();
        let range = self.parse_range("mức điểm");
        let mut target = false;
        if self.is_word("target") {
            target = true;
            self.advance();
        }
        self.end_of_item("level");
        Some(Item::Level(LevelStmt { pos, title, range, target }))
    }

    fn parse_limit(&mut self, pos: Pos) -> Option<Item> {
        let grade = StringLit { pos: self.tok.pos.clone(), value: self.tok.lit.clone() };
        self.advance();
        self.expect(Kind::Leq, "trong limit (limit \"Loại A\" <= 20% of \"Loại B\")");
        self.no_unit = true;
        let ratio = self.parse_add();
        self.no_unit = false;
        if !self.is_word("of") {
            let (h, t) = (self.here(), self.tok.clone());
            self.errorf(h, format!("cần 'of' trong limit (limit \"Loại A\" <= 20% of \"Loại B\"), nhưng gặp {}", t));
            self.sync();
            return None;
        }
        self.advance();
        if self.tok.kind != Kind::String {
            let h = self.here();
            self.errorf(h, "cần tên loại trong ngoặc kép sau 'of'".into());
            self.sync();
            return None;
        }
        let of = StringLit { pos: self.tok.pos.clone(), value: self.tok.lit.clone() };
        self.advance();
        self.end_of_item("limit");
        Some(Item::Limit(LimitStmt { pos, grade, ratio, of }))
    }

    fn parse_qual_ident(&mut self, where_: &str) -> Expr {
        if self.tok.kind != Kind::Ident {
            let (h, t) = (self.here(), self.tok.clone());
            self.errorf(h, format!("cần tên {}, nhưng gặp {}", where_, t));
            return Expr::ident(self.tok.pos.clone(), "_");
        }
        let mut x = Expr::Ident(self.cur_ident());
        self.advance();
        while self.tok.kind == Kind::Dot {
            self.advance();
            if self.tok.kind != Kind::Ident {
                let h = self.here();
                self.errorf(h, "cần tên sau '.'".into());
                return x;
            }
            x = Expr::Selector(Box::new(SelectorExpr { x, sel: self.cur_ident() }));
            self.advance();
        }
        x
    }

    // ───────────────────────── đơn vị ─────────────────────────

    fn parse_unit_atom(&mut self, e: &mut UnitExpr, sign: i64) {
        let mut t = UnitTerm { pos: self.tok.pos.clone(), name: String::new(), pow: sign };
        match self.tok.kind {
            Kind::Ident => {
                t.name = self.tok.lit.clone();
                self.advance();
            }
            Kind::Number => {
                if self.tok.lit != "1" {
                    let (p, l) = (self.tok.pos.clone(), self.tok.lit.clone());
                    self.errorf(p, format!("trong đơn vị chỉ được dùng số 1 (không thứ nguyên), gặp {}", l));
                }
                t.name = "1".into();
                self.advance();
            }
            _ => {
                let (h, tk) = (self.here(), self.tok.clone());
                self.errorf(h, format!("cần tên đơn vị (vd VND, hour, vong), nhưng gặp {}", tk));
                return;
            }
        }
        if self.tok.kind == Kind::Caret {
            self.advance();
            let neg = self.got(Kind::Sub);
            if self.tok.kind != Kind::Number {
                let h = self.here();
                self.errorf(h, "cần số mũ nguyên sau '^'".into());
                return;
            }
            let mut n: i64 = match go_atoi(&self.tok.lit) {
                Some(v) if v != 0 => v,
                _ => {
                    let p = self.tok.pos.clone();
                    self.errorf(p, "số mũ phải là số nguyên khác 0".into());
                    0
                }
            };
            if neg {
                n = -n;
            }
            t.pow = t.pow.saturating_mul(n);
            self.advance();
        }
        e.terms.push(t);
    }

    fn parse_unit_expr(&mut self) -> UnitExpr {
        if self.tok.kind == Kind::Lparen {
            self.advance();
            if self.depth >= MAX_DEPTH {
                return self.too_deep_unit();
            }
            self.depth += 1;
            let e = self.parse_unit_expr();
            self.depth -= 1;
            self.expect(Kind::Rparen, "để đóng đơn vị");
            return e;
        }
        let mut e = UnitExpr { pos: self.tok.pos.clone(), terms: Vec::new() };
        self.parse_unit_atom(&mut e, 1);
        while self.tok.kind == Kind::Quo || self.tok.kind == Kind::Mul {
            let sign = if self.tok.kind == Kind::Quo { -1 } else { 1 };
            self.advance();
            self.parse_unit_atom(&mut e, sign);
        }
        e
    }

    fn too_deep_unit(&mut self) -> UnitExpr {
        let p = self.tok.pos.clone();
        self.errorf(p.clone(), format!("biểu thức lồng quá sâu (quá {} tầng)", MAX_DEPTH));
        self.stop_all();
        UnitExpr { pos: p, terms: Vec::new() }
    }

    fn stop_all(&mut self) {
        self.stopped = true;
        let p = self.tok.pos.clone();
        self.tok = Token { kind: Kind::Eof, lit: String::new(), pos: p.clone(), auto: false, end: p };
    }

    // ───────────────────────── biểu thức ─────────────────────────

    fn parse_expr(&mut self) -> Expr {
        self.parse_binary(1)
    }

    /// Biểu thức không có so sánh/logic (giá trị, trọng số, khoảng).
    fn parse_add(&mut self) -> Expr {
        self.parse_binary(4)
    }

    fn parse_binary(&mut self, min: i32) -> Expr {
        let mut x = self.parse_unary();
        loop {
            let prec = precedence(self.tok.kind);
            if prec < min || prec == 0 {
                return x;
            }
            let op = self.tok.clone();
            self.advance();
            let y = self.parse_binary(prec + 1);
            if prec == 3 {
                if let Expr::Binary(b) = &x {
                    if precedence(b.op) == 3 {
                        self.errorf(op.pos.clone(), "không nối liền hai phép so sánh; dùng && để ghép (vd a < b && b < c)".into());
                    }
                }
            }
            x = Expr::Binary(Box::new(BinaryExpr { x, op_pos: op.pos, op: op.kind, y }));
        }
    }

    fn parse_unary(&mut self) -> Expr {
        if self.depth >= MAX_DEPTH {
            let p = self.tok.pos.clone();
            self.errorf(p.clone(), format!("biểu thức lồng quá sâu (quá {} tầng)", MAX_DEPTH));
            self.stop_all();
            return Expr::ident(p, "_");
        }
        self.depth += 1;
        let x = self.parse_unary_inner();
        self.depth -= 1;
        x
    }

    fn parse_unary_inner(&mut self) -> Expr {
        match self.tok.kind {
            Kind::Sub | Kind::Not => {
                let op = self.tok.clone();
                self.advance();
                let x = self.parse_unary();
                return Expr::Unary(Box::new(UnaryExpr { op_pos: op.pos, op: op.kind, x }));
            }
            Kind::Add => {
                let p = self.tok.pos.clone();
                self.errorf(p, "không dùng dấu '+' đứng trước một số".into());
                self.advance();
                return self.parse_unary();
            }
            _ => {}
        }
        let x = self.parse_primary();
        self.parse_postfix(x)
    }

    fn parse_postfix(&mut self, mut x: Expr) -> Expr {
        loop {
            match self.tok.kind {
                Kind::Dot => {
                    self.advance();
                    if self.tok.kind != Kind::Ident {
                        let (h, t) = (self.here(), self.tok.clone());
                        self.errorf(h, format!("cần tên sau '.', nhưng gặp {}", t));
                        return x;
                    }
                    x = Expr::Selector(Box::new(SelectorExpr { x, sel: self.cur_ident() }));
                    self.advance();
                }
                Kind::Lparen => {
                    let lparen = self.tok.pos.clone();
                    self.advance();
                    let args = self.parse_list(Kind::Rparen, "đối số");
                    x = Expr::Call(Box::new(CallExpr { fun: x, lparen, args }));
                }
                _ => return x,
            }
        }
    }

    /// Đọc các phần tử cách nhau bằng ',' cho tới dấu đóng; cho phép dấu phẩy cuối.
    fn parse_list(&mut self, close: Kind, what: &str) -> Vec<Expr> {
        let mut out = Vec::new();
        loop {
            while self.tok.kind == Kind::Semi && self.tok.auto {
                self.advance();
            }
            if self.tok.kind == close {
                self.advance();
                return out;
            }
            if self.tok.kind == Kind::Eof {
                let h = self.here();
                self.errorf(h, format!("thiếu '{}' để đóng danh sách {}", close, what));
                return out;
            }
            out.push(self.parse_expr());
            if self.tok.kind == Kind::Semi && self.tok.auto {
                let at = self.tok.pos.clone();
                while self.tok.kind == Kind::Semi && self.tok.auto {
                    self.advance();
                }
                if self.tok.kind == Kind::Eof {
                    self.errorf(at, format!("thiếu '{}' để đóng danh sách {}", close, what));
                    return out;
                }
                if self.tok.kind != close && self.tok.kind != Kind::Comma {
                    self.errorf(at, format!("thiếu ',' giữa các {} (khi xuống dòng, đặt ',' ở cuối dòng trước)", what));
                    continue;
                }
            }
            if self.tok.kind == Kind::Comma {
                self.advance();
                continue;
            }
            if self.tok.kind == close {
                self.advance();
                return out;
            }
            let (h, t) = (self.here(), self.tok.clone());
            self.errorf(h, format!("cần ',' hoặc '{}' trong danh sách {}, nhưng gặp {}", close, what, t));
            self.sync_list(close);
            return out;
        }
    }

    fn sync_list(&mut self, close: Kind) {
        let mut depth = 0;
        while self.tok.kind != Kind::Eof {
            match self.tok.kind {
                Kind::Lparen | Kind::Lbrack | Kind::Lbrace => depth += 1,
                Kind::Rparen | Kind::Rbrack | Kind::Rbrace => {
                    if depth == 0 {
                        if self.tok.kind == close {
                            self.advance();
                        }
                        return;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            self.advance();
        }
    }

    fn parse_primary(&mut self) -> Expr {
        let t = self.tok.clone();
        match t.kind {
            Kind::Ident => {
                self.advance();
                return Expr::Ident(Ident { pos: t.pos, name: t.lit });
            }
            Kind::True | Kind::False => {
                self.advance();
                return Expr::Bool(BoolLit { pos: t.pos, value: t.kind == Kind::True });
            }
            Kind::String => {
                self.advance();
                return Expr::Str(StringLit { pos: t.pos, value: t.lit });
            }
            Kind::Percent => {
                self.advance();
                let v = match go_parse_float(&t.lit) {
                    Ok(v) => v,
                    Err(v) => {
                        self.errorf(t.pos.clone(), format!("số không hợp lệ {}", crate::gofmt::quote(&t.lit)));
                        v
                    }
                };
                return Expr::Number(NumberLit { pos: t.pos, raw: format!("{}%", t.lit), value: v, percent: true, unit: None });
            }
            Kind::Number => {
                self.advance();
                let v = match go_parse_float(&t.lit) {
                    Ok(v) => v,
                    Err(v) => {
                        self.errorf(t.pos.clone(), format!("số không hợp lệ {}", crate::gofmt::quote(&t.lit)));
                        v
                    }
                };
                let mut n = NumberLit { pos: t.pos, raw: t.lit, value: v, percent: false, unit: None };
                if !self.no_unit {
                    match self.tok.kind {
                        Kind::Ident => {
                            let mut e = UnitExpr { pos: self.tok.pos.clone(), terms: Vec::new() };
                            self.parse_unit_atom(&mut e, 1);
                            n.unit = Some(e);
                        }
                        Kind::Lparen => {
                            self.advance();
                            n.unit = Some(self.parse_unit_expr());
                            self.expect(Kind::Rparen, "để đóng đơn vị, vd 80000 (VND/employee)");
                        }
                        _ => {}
                    }
                }
                return Expr::Number(n);
            }
            Kind::Lparen => {
                self.advance();
                let x = self.parse_expr();
                self.expect(Kind::Rparen, "để đóng ngoặc");
                return Expr::Paren(Box::new(ParenExpr { lparen: t.pos, x }));
            }
            Kind::Lbrack => {
                self.advance();
                let elems = self.parse_list(Kind::Rbrack, "phần tử");
                return Expr::List(ListLit { lbrack: t.pos, elems });
            }
            Kind::Lbrace => return self.parse_map(),
            _ => {}
        }
        let h = self.here();
        if (t.kind == Kind::Semi && t.auto) || h != t.pos {
            self.errorf(h, "biểu thức bị bỏ dở ở cuối dòng".into());
        } else {
            self.errorf(h, format!("cần một biểu thức, nhưng gặp {}", t));
        }
        if !matches!(t.kind, Kind::Semi | Kind::Rbrace | Kind::Eof | Kind::Rparen | Kind::Rbrack) {
            self.advance();
        }
        Expr::ident(t.pos, "_")
    }

    fn parse_map(&mut self) -> Expr {
        let mut m = MapLit { lbrace: self.tok.pos.clone(), entries: Vec::new() };
        self.advance();
        loop {
            while self.tok.kind == Kind::Semi && self.tok.auto {
                self.advance();
            }
            if self.tok.kind == Kind::Rbrace {
                self.advance();
                return Expr::Map(m);
            }
            if self.tok.kind != Kind::Ident {
                let (h, t) = (self.here(), self.tok.clone());
                self.errorf(h, format!("cần tên khóa trong {{ khóa: giá-trị }}, nhưng gặp {}", t));
                self.sync_list(Kind::Rbrace);
                return Expr::Map(m);
            }
            let key = self.cur_ident();
            self.advance();
            if self.tok.kind == Kind::Assign {
                let p = self.tok.pos.clone();
                self.errorf(p, "trong { … } viết khóa: giá-trị (dùng ':' không dùng '=')".into());
                self.advance();
            } else {
                let w = format!("sau khóa '{}'", key.name);
                self.expect(Kind::Colon, &w);
            }
            let value = self.parse_expr();
            m.entries.push(MapEntry { key, value });
            while self.tok.kind == Kind::Semi && self.tok.auto {
                self.advance();
                if self.tok.kind != Kind::Rbrace {
                    let p = self.tok.pos.clone();
                    self.errorf(p, "thiếu ',' giữa các cặp khóa: giá-trị".into());
                }
            }
            if self.got(Kind::Comma) {
                continue;
            }
            if self.tok.kind == Kind::Rbrace {
                self.advance();
                return Expr::Map(m);
            }
            let (h, t) = (self.here(), self.tok.clone());
            self.errorf(h, format!("cần ',' hoặc '}}' trong {{ … }}, nhưng gặp {}", t));
            self.sync_list(Kind::Rbrace);
            return Expr::Map(m);
        }
    }
}

fn precedence(k: Kind) -> i32 {
    match k {
        Kind::Lor => 1,
        Kind::Land => 2,
        Kind::Eql | Kind::Neq | Kind::Lss | Kind::Leq | Kind::Gtr | Kind::Geq | Kind::In => 3,
        Kind::Add | Kind::Sub => 4,
        Kind::Mul | Kind::Quo => 5,
        _ => 0,
    }
}

/// `strconv.Atoi` (chỉ phần cần: số nguyên thập phân có dấu).
fn go_atoi(s: &str) -> Option<i64> {
    s.parse::<i64>().ok()
}

/// `strconv.ParseFloat(s, 64)`: Err(giá trị) khi tràn số (Go trả ±Inf kèm lỗi).
pub(crate) fn go_parse_float(s: &str) -> Result<f64, f64> {
    match s.parse::<f64>() {
        Ok(v) if v.is_infinite() => Err(v),
        Ok(v) => Ok(v),
        Err(_) => Err(0.0),
    }
}
