//! Phần đọc cú pháp của KPIL: từ tố, bộ tách từ, cây cú pháp, bộ phân tích và bộ in
//! (tương ứng gói Go `kpil/syntax`).

pub mod ast;
pub mod lexer;
pub mod parser;
pub mod printer;
pub mod token;

pub use ast::*;
pub use lexer::{tokenize, Error, Lexer};
pub use parser::{parse, parse_expr};
pub use printer::{expr_string, format};
pub use token::{Kind, Pos, Token};
