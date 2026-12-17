# kpil (Rust)

Rust implementation of KPIL, a language for KPIs and how they are scored. The Go implementation in
[`../go`](../go) is the **reference**; this one must produce identical results: the same diagnostics
(code, line:column counted in Unicode characters, message text), the same scores, and the same JSON as
`kpil check/score/ir --json`.

The `kpil` crate is a library plus the `kpil` binary. Stable Rust, edition 2021. Dependencies:
`serde`, `serde_json`, `yaml-rust2`.

## Usage

```toml
[dependencies]
kpil = { path = "../kpil/rust" }                       # by path
kpil = { git = "https://github.com/<owner>/kpil" }     # by git (cargo finds the crate in rust/)
```

```rust
use kpil::{build_ir, compile_files, compile_source, explain, goenc, load_data, load_data_file, score, Options, Severity};

// 1. Compile + check (parameters overridden from outside, like --param)
let opt = Options::with_params([("orgShare", "50%")]);
let (pkg, diags) = compile_files(&["a.kpil", "b.kpil"], &opt);
let (pkg2, diags2) = compile_source("x.kpil", "package x\n…", &Options::default());
if diags.count(Severity::Error) > 0 {
    diags.print(&mut std::io::stderr(), false)?;   // same output as the Go version
}

// 2. YAML data (SPEC §11, strict: unknown keys, duplicate keys and wrong types are errors)
let data = load_data_file("data.yaml")?;
let data = load_data("data.yaml", yaml_text)?;     // from a string or bytes

// 3. Scoring
let (report, issues) = score(&pkg, &data);
println!("{}", report.text(""));                 // text table, like `kpil score`
println!("{}", goenc::to_json(&report));          // JSON, like `kpil score --json`

// 3b. Which tasks a KPI counts, for the org or one person (same evaluator as score)
let ex = explain(&pkg, &data, "nd335.SoLuong", "cv-01")?;   // Err(String): unknown KPI / person
for s in &ex.sets { println!("{} → {:?}", s.expr, s.tasks); }
println!("{}", goenc::to_json(&ex));              // like `kpil explain --json`

// 4. IR (SPEC §12)
let ir = build_ir(&pkg);
println!("{}", goenc::to_json(&ir));              // like `kpil ir --json`
println!("{}", goenc::to_yaml(&ir));              // like `kpil ir`
```

Full runnable example: `cargo run --example score`.

### Main API

| Rust | Go | Notes |
|---|---|---|
| `compile_files(&paths, &opt) -> (Package, Diagnostics)` | `CompileFiles` | |
| `compile_source(name, src, &opt)` | `CompileSource` | |
| `compile_sources(&[(name, bytes)], &opt)` | — | several in-memory files |
| `compile(&[syntax::File], &opt)` | `Compile` | |
| `Options { params }`, `Options::with_params(..)` | `Options{Params}` | |
| `load_data_file(path)`, `load_data(name, text)` | `LoadData`, `ParseData` | `Result<Data, DataError>` |
| `score(&pkg, &data) -> (Report, Diagnostics)` | `Score` | |
| `explain(&pkg, &data, kpi, subject) -> Result<Explanation, String>` | `Explain` | task sets of a KPI formula |
| `build_ir(&pkg) -> Ir` | `BuildIR` | |
| `rules()`, `std_packages()`, `std_source(name)` | `Rules`, `StdPackages`, `StdSource` | |
| `scoring::score_value`, `scoring::verify_scoring` | `ScoreValue`, `VerifyScoring` | |
| `syntax::{parse, tokenize, format, parse_expr}` | `syntax.Parse`, … | |
| `goenc::to_json`, `goenc::to_yaml` | `json.MarshalIndent`, `yaml.v3` | byte-identical to Go |

## The `kpil` binary

```bash
cargo build --release          # → target/release/kpil
cargo install --path .         # install into ~/.cargo/bin
```

Same commands, flags, output and exit codes as the Go version: `check`, `score`, `ir`, `std`, `rules`;
flags `--param`, `--data`, `--person`, `--json`, `--full`.

## Rust module ↔ Go file

| Rust (`src/`) | Go (`../go/`) | Contents |
|---|---|---|
| `syntax/token.rs` | `syntax/token.go` | tokens, positions |
| `syntax/lexer.rs` | `syntax/lexer.go` | lexer, Go-style automatic `;` |
| `syntax/parser.rs` | `syntax/parser.go` | hand-written parser with error recovery |
| `syntax/ast.rs` | `syntax/ast.go` | syntax tree |
| `syntax/printer.rs` | `syntax/printer.go` | pretty-printer (`Format`) |
| `program.rs` | `program.go` | package model, `compile*`, standard library, `Options` |
| `check.rs` | `check.go` | checker (declarations, contexts, weights, policy…) |
| `types.rs` | `types.go` | types, constants, name suggestions |
| `units.rs` | `units.go` | units and dimensions |
| `diag.rs` | `diag.go` | diagnostics, the 49-rule table, severities |
| `scoring.rs` | `scoring.go` | threshold scoring, monotonicity check |
| `data.rs` | `data.go` | YAML data (SPEC §11) |
| `eval.rs` | `eval.go` | expression evaluation over the data |
| `report.rs` | `report.go` | scoring, aggregation, quotas, reports (terms, threshold, watch) |
| `words.rs` | `words.go` | formulas in plain Vietnamese (`formula_words`, term labels) |
| `ir.rs` | `ir.go` | IR (SPEC §12) |
| `bin/kpil.rs` | `cmd/kpil/main.go` | the `kpil` command |
| `yaml.rs` | (`yaml.v3`) | YAML decoding with exactly `yaml.v3`'s rules |
| `goenc.rs` | (`encoding/json`, `yaml.v3`) | JSON/YAML output byte-identical to Go |
| `gofmt.rs` | (`strconv`, `unicode`, `math`) | `Quote`, `FormatFloat`, `math.Max/Min`, character classes |
| `unicode_tables.rs` | (`unicode`) | tables generated from Go by `tools/gen_unicode.go` |

The packages in `../packages/<name>/<name>.kpil` are embedded by `build.rs` with `include_str!` — there is no second
copy.

## Tests

```bash
cargo test                                  # everything except the cross test
cargo test --test cross -- --ignored        # cross test against Go (needs `go`, or KPIL_GO=path/to/go-kpil)
KPIL_FUZZ_ITERS=100000 cargo test --test fuzz
```

| File | Contents | Go counterpart |
|---|---|---|
| `tests/syntax.rs` | tokens, positions, automatic `;`, precedence, errors + recovery, stable print → re-parse | `syntax/*_test.go` |
| `tests/fuzz.rs` | random/mutated input: no panics, no hangs, stable printing | `syntax/fuzz_test.go` |
| `tests/conformance.rs` | the 141 cases in `../tests/conformance` | `conformance_test.go` |
| `tests/library.rs` | examples, parameters, units, rules, policy, scoring, IR | `kpil_test.go` |
| `tests/cli.rs` | the `kpil` command | `cmd/kpil/main_test.go` |
| `tests/cross.rs` | runs both versions on every package in `../examples` plus the error examples; compares JSON field by field (numbers within 1e-6) and some outputs byte by byte | — |

## Known differences

- **Nesting depth**: the Rust parser stops at 400 nested levels (`SYN02`) to avoid a stack overflow;
  Go has no limit. Real code never gets near it.
- **YAML syntax errors**: when a data file is not valid YAML, the message wording differs
  (`yaml-rust2` vs `yaml.v3`); both fail with the same exit code. Decoding errors (unknown key, wrong
  type, duplicate key…) are identical.
- **Go's non-deterministic order**: a few places in the Go version iterate over maps, so their output
  can change between runs — name suggestions when two names tie (`types.go`), the title in the
  duplicate-template warning (`check.go`), the order of `DAT05` warnings and of quotas (`report.go`).
  Rust uses a fixed order; the cross test compares diagnostics as a set.

## Publishing to crates.io

The published package cannot see `../packages`, so copy the packages in before `cargo publish`:

```bash
cp -r ../packages . && rm packages/go.mod packages/packages.go && cargo publish
```

`build.rs` uses `../packages` when it exists and `rust/packages` otherwise (that directory is git-ignored).
Tests need `../tests` and `../examples`, so they only run inside the repository.
