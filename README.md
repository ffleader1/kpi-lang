# KPIL — a language for KPIs and how they are scored

KPIL lets you **write down** a set of KPIs together with the rules for scoring them, and then have a
machine **verify** the set (weights add up to 100%, units match, thresholds point the right way, every
KPI is measurable, scoring functions are monotonic…) and **score** it against one period's data.
The syntax is Go-like.

```kpil
package acme

param orgShare "Share of the company result in each individual score" = 60% in 0%..100%

scale Five {
	level "Missed"       0%..65%
	level "Needs work"  70%..80%
	level "Met"         85%..95%
	level "Strong"     100%..110% target
	level "Exceptional" 115%..120%
	step = 5%
}

grading Rating {
	"Outstanding"          >= 90%
	"Exceeds expectations" >= 75%
	"Meets expectations"   >= 55%
	"Below expectations"   <  55%
}

kpi CriticalOnTime "Critical work finished on time" {
	formula = tasks.where(key && done && onTime).count() / tasks.where(key && !cancelled).count()
	direction = up
	scale = Five
	levels = [60%, 75%, 85%, 95%]
}

org Acme "Acme Corp" {
	grading = Rating
	part delivery "Delivery" 70% {
		use CriticalOnTime
	}
	part culture "People & culture" 30% {
		review = { self: 40%, superior: 60% }
	}
}
```

The full example is in [`examples/acme/`](examples/acme): company KPIs, individual KPIs per job title,
and a year of fictional data.

## Two implementations

| | **Go** (reference) | **Rust** |
|---|---|---|
| Where | [`go/`](go) | [`rust/`](rust/README.md) |
| Role | defines the behaviour, together with `spec/SPEC.md` | re-implementation that must produce **identical** results |
| Bundled packages | `packages/<name>/<name>.kpil`, embedded via the `kpil/packages` module | the same files, via `include_str!` (no second copy) |

Both have the same API and the same `kpil` command-line tool (same commands, flags, output and exit
codes), and produce **the same JSON** for `check/score/ir --json`. A cross test runs both on every
example and compares the results field by field (numbers within 1e-6).

## Running all tests

Requires Go ≥ 1.24 and stable Rust.

```bat
:: Windows (cmd.exe)
test.bat
```

```bash
./test.sh        # Linux/macOS
```

Four steps: `go vet` → `go test` → `cargo test` → Go ↔ Rust cross test. The script stops at the first
failing step, names it, and exits non-zero.

## Command-line tool

Build from source:

```bash
cd go && go build -o kpil ./cmd/kpil                     # Go
cd rust && cargo build --release                         # Rust → rust/target/release/kpil
```

```bash
kpil check examples/acme/*.kpil                                            # check
kpil score examples/acme/*.kpil --data examples/acme/data_2026.yaml        # score
kpil score … --person lead-plt                                             # one person in detail
kpil score … --param orgShare=50%                                          # change 60/40 → 50/50 without editing files
kpil score … --at 2026-06-30                                                # the data as known at the end of that day (SPEC §19)
kpil explain … --kpi CriticalOnTime                                       # which tasks a KPI counts (org)
kpil explain … --kpi Output --person plt-3 --json                          # … for one person
kpil ir examples/acme/*.kpil --json                                        # intermediate form for other programs
kpil std nd335                                                             # show a bundled package
kpil rules                                                                 # list all checker rules
```

## Using it as a library

### From Go

```go
import "kpil"

pkg, diags := kpil.CompileFiles(files, kpil.Options{Params: map[string]string{"orgShare": "50%"}})
if diags.Count(kpil.Error) > 0 {
	diags.Print(os.Stderr, false)
	return
}
data, err := kpil.LoadData("examples/acme/data_2026.yaml")
if err != nil { … }
report, issues := kpil.Score(pkg, data)
ir := kpil.BuildIR(pkg)
```

The module path is `kpil` (not a URL), and the bundled packages are a separate module `kpil/packages`, so
another project uses it through `replace`:

```
require (
	kpil v0.0.0
	kpil/packages v0.0.0
)

replace (
	kpil => ../kpil/go
	kpil/packages => ../kpil/packages
)
```

### From Rust

```toml
[dependencies]
# by path
kpil = { path = "../kpil/rust" }
# or by git — cargo finds the crate in the rust/ subdirectory
kpil = { git = "https://github.com/<owner>/kpil" }
```

```rust
use kpil::{build_ir, compile_files, load_data_file, score, Options, Severity};

let opt = Options::with_params([("orgShare", "50%")]);
let (pkg, diags) = compile_files(&files, &opt);
if diags.count(Severity::Error) > 0 { /* report diags.list */ }
let data = load_data_file("examples/acme/data_2026.yaml")?;
let (report, issues) = score(&pkg, &data);
let ir = build_ir(&pkg);
println!("{}", kpil::goenc::to_json(&report));   // same JSON as the Go version
```

More in [`rust/README.md`](rust/README.md). Runnable example: `cargo run --example score` (inside `rust/`).

## Changing the language

One rule: **change `spec/SPEC.md` → regenerate the conformance suite → both implementations must pass.**

1. Edit `spec/SPEC.md` (and the error-code table if you add a rule).
2. Add or change cases in `tools/gen_conformance.py`, then run `python3 tools/gen_conformance.py` to
   regenerate `tests/conformance/` — **never edit that directory by hand**.
3. Update the Go implementation, then the Rust one, until `test.bat` / `test.sh` passes (including the
   cross test).

## Documentation

| File | Contents |
|---|---|
| [`spec/SPEC.md`](spec/SPEC.md) | **Full specification**: lexical rules, EBNF, units, declarations, types, contexts, scoring semantics, parameters, policy, data format, IR, error-code table, do/don't handbook. |
| [`tests/conformance/README.md`](tests/conformance/README.md) | Language-independent conformance suite (run by both Go and Rust) |
| [`rust/README.md`](rust/README.md) | Rust implementation: API, examples, Rust module ↔ Go file map, known differences |

The specification, checker messages and reports are currently written in Vietnamese.

## Layout

```
go/                Go implementation (reference)
  syntax/          lexer, parser, AST, printer (Format)
  *.go             checker (check, types, units), scoring (eval, scoring, report), IR, data
  cmd/kpil/        command-line tool
rust/              Rust implementation (crate `kpil`: library + `kpil` binary)
  src/             source (see the module map in rust/README.md)
  tests/           conformance, library, CLI, syntax, fuzz, Go ↔ Rust cross test
spec/              language specification
packages/          KPI content written in KPIL, not part of the language (+ a Go module that embeds it)
  nd335/           Decree 335/2025: import "nd335" and pass the file along with your own
examples/
  acme/            fictional company: company KPIs, individual templates, a year of data
  errors/          deliberately broken files, to see what the checker reports
tests/conformance/ 140+ conformance cases (language-independent)
tools/             conformance-suite generator
test.bat, test.sh  run every test of both implementations
```

## Tests

| Test | Where |
|---|---|
| Lexer: tokens, positions, automatic `;`, errors | `go/syntax/lexer_test.go`, `rust/tests/syntax.rs` |
| Parser: precedence, errors with positions, recovery, print → re-parse is stable | `go/syntax/parser_test.go`, `rust/tests/syntax.rs` |
| Fuzz (no panics, no hangs, stable printing) | `go/syntax/fuzz_test.go` (`go test ./syntax -run=^$ -fuzz=FuzzParse -fuzztime=60s`), `rust/tests/fuzz.rs` |
| Conformance: 140+ cases, every checker rule and scoring operation | `go/conformance_test.go`, `rust/tests/conformance.rs` |
| Threshold scoring properties (400 random scales) | `go/kpil_test.go`, `rust/src/scoring.rs` |
| Examples check clean and score; parameters overridden from outside | `go/kpil_test.go`, `rust/tests/library.rs` |
| Units, data, IR, rule table, policy | `go/kpil_test.go`, `rust/tests/library.rs` |
| Command-line tool | `go/cmd/kpil/main_test.go`, `rust/tests/cli.rs` |
| Go ↔ Rust cross test on every example (JSON field by field, numbers within 1e-6) | `rust/tests/cross.rs` |
