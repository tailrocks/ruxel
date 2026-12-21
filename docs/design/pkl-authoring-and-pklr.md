# Pkl authoring and pklr

Ruxel evaluates Pkl with [pklr](https://github.com/jdx/pklr), a Rust
implementation of Pkl, not with the official `pkl` CLI. Pklr accepts some
input that the official evaluator rejects and rejects some input that the
official evaluator accepts. This page lists the faults that remain, the rules
that follow for schema and recipe authors and, for each, the evidence on
`main`. A fault that the pinned fork has fixed has no entry here; a test under
`crates/ruxel-config/tests` asserts the result of the official evaluator
instead.

Evidence has three grades:

- **Defect pinned.** A test under `crates/ruxel-config/tests` fails when pklr
  stops behaving this way.
- **Workaround pinned.** A test fails when the workaround drifts, but no test
  isolates the pklr behavior.
- **Recorded.** A schema author follows the rule and no test isolates the pklr
  behavior. Each recorded rule was probed against the pinned revision; probe it
  again after a pklr change.

## Evaluator version and policy

- Ruxel uses [jdx/pklr](https://github.com/jdx/pklr) v7.0.1 plus the changes of
  `donbeave/pklr`, pinned by revision in `crates/ruxel-config/Cargo.toml` and
  `Cargo.lock`:
  - `Evaluator::eval_file_json_blocking` is public. Without it, a host with its
    own `EvalCapabilities` cannot get the JSON that `pkl eval -f json` renders.
  - `new` on a union type alias without a `*` default is refused, as Pkl
    refuses it.
  - Checks as Pkl does, each with a test whose expected result is what the
    official `pkl` printed: a `local` member reads the value of an
    amendment; an amending module's override of an inherited property is
    checked against its type and constraint; a constraint calls the function
    it names in the module that declares it, so a function of that name in
    the caller or in the amended object takes no place; `new {}` as an
    argument takes the parameter's type; an imported class keeps its parent
    and an import that only a parent class names is loaded; a `local`
    function that calls itself resolves.
  - The open gaps are listed under "Open gaps of the fork".
- The evaluator reads only `file:` and `modulepath:` resources. It receives no
  environment variables, no external properties and no network. `https:` and
  `package://` imports, `env:` reads and `import*` and `read*` globs are
  refused, as are paths outside `--root-dir` and the `--module-path`
  directories. Source: `apply_policy` in `crates/ruxel-config/src/eval.rs` and
  the refusal list in `crates/ruxel-config/src/eval/templates/tests.rs`.
- Evaluation runs on a thread with a 64 MiB stack and a depth limit of 1024
  (`MAX_DEPTH`). A recursive recipe or a long chain of steps that react to each
  other can hit the limit.
- The dual-evaluator tests evaluate the listed workflow examples with the
  official `pkl` CLI as well and require the same result. A workflow must
  evaluate under both.

## Rules and their evidence

| Rule | Why | Evidence |
|---|---|---|
| Do not reach a constrained typealias through a dotted import (`core.Static`). Each layer module keeps a local, byte-identical copy of the aliases it uses. | Pklr refuses a `= new {}` default of a constrained `Listing` alias reached so, which Pkl accepts as an empty listing. It enforces the constraints of such an alias on a property, a parameter and a return type. | Defect pinned: `pklr_faults.rs`. Copies pinned: `schema_layers.rs`, `core_sysctl_file.rs` |
| Do not declare a name that a constraint of the served modules calls: `matches`, `contains`, `startsWith`, `toList`, `isHttpsUrl`, `isBetween` and the rest of the list in `src/eval/reserved.rs`. Ruxel refuses a module that declares one: after `function`, `as` or `class`, before `=` or `:`, or as a bare parameter or `for` variable (`(name) -> …`, `for (name in …)`); a backtick name is the same identifier. A data key, such as a property of an inventory module, is a declaration too. `List` and `Regex` are not reserved: pklr resolves them before it looks at the scope, so no declaration replaces them (pinned). A name that binds a module or a type, an `import` without an alias or a `local typealias`, makes the constraint's call fail with an error, so it fails closed. A byte-identical copy of a served module is exempt: it declares only the schema's own helpers. | The fork checks a constraint where it is declared, as official Pkl does, so a function of that name in a workflow, an amended object, a recipe class or a generated entry takes no place (tests: `a_property_constraint_cannot_be_replaced`, `a_generated_entry_cannot_replace_a_constraint_method`). The refusal stays as a second line, because the fork still resolves a `local` member and a lambda differently from Pkl (gaps 13 and 19 below), and the rule costs nothing under official Pkl. A test lists every name the schema's constraints call and fails when the list is short. | `reserved_names.rs`, and two tests in `src/eval/reserved.rs`: one lists every name the constraints call, through the functions they call, and one pins that the served modules import only by `modulepath:` and read nothing, which keeps the exemption sound |
| A served function whose arguments need a check that calls a helper takes `String` and checks in its body, as the 1Password functions of Core do. | The sentence of the check names the argument, and the check is a `const local` function of Core, which no declaration of a workflow replaces. | `secret_arguments.rs` |
| Do not give a `Mapping` whose value type is a union of a `String` type and a class an explicit `= new {}` default. | Pklr cannot amend such a default: `new C { m { ["a"] = "x" } }` fails with ``Cannot instantiate, or amend an instance of, external class `String` ``, and Pkl accepts it. | Recorded: `Core.pkl` (`Action.environment`); probed against the fork |
| Do not rely on `split` keeping a trailing empty piece. Write checks that tolerate its absence. | Both evaluators drop it, as Java does. | Recorded: `Core.pkl` (`isIpv6Address`) |
| Do not write two `local` functions that call each other. Use a class method. | A `local` function that calls itself resolves, but two that call each other fail with ``Cannot find property `even` ``, and Pkl accepts it (gap 7). | Recorded: probed against the fork |
| Write a constraint that reads a sibling property so that it forms no cycle. | The official evaluator evaluates the cycle eagerly and overflows the stack. Pklr tolerates it and hides the bug (gap 22). | Recorded: `Engine.pkl` (`Lookup.reference`); probed against the fork |

## Open gaps of the fork

These are the gaps that `donbeave/pklr` has not closed, from its sync review
against official Pkl 0.33.1. The fork keeps a case directory with the
official output for each in `tests/apple/cases/` and names it in its
`RUXEL.md`; ruxel holds no test for them, so each is recorded, not pinned.
"Accepts" and "refuses" name what pklr does where official Pkl does the
opposite.

| Gap | What differs | Direction |
|---|---|---|
| 1 | A `local` that reads a member of a nested object that itself reads the `local` (`obj { local c = inner.base; inner { base = 1; q = c } }`) fails with `undefined variable: inner`. Pklr builds an object member by member, Pkl evaluates each lazily. | Refuses |
| 1 (25) | A typed `local` whose constraint reads a member that reads the redeclared one is not checked again on an override. Only direct names are. | Accepts |
| 2 | One shape of a lambda's captures (`gap02_lambda_before_method`). | Refuses |
| 3 | An import that an inherited member reads is not bound in five shapes: `gap03_extends_method`, `gap03_local_not_override`, `gap03_super_amend`, `gap03_super_read` and `gap03_two_levels_override`. | Refuses |
| 7 | Two `local` functions that call each other. | Refuses |
| 8 | An untyped `new` as the argument of a parameter typed `Any`. | Differs |
| 13 | A `local` of a subclass and an inherited public member share one name slot. | Differs |
| 14 | A `= new {}` default of a constrained `Listing` alias reached through an import is refused with a `Dynamic` type error. This is the first row of the rules above. | Refuses |
| 15 | A class of another module as the annotation of a `local` is not checked. | Accepts |
| 16 | The constraint error of a `hidden` property is raised when the object is built, in Pkl when the property is read. | Refuses early |
| 17 | `is` on a `Listing` or `Mapping` with an outer constraint checks the elements, Pkl does not. | Differs |
| 18 | A constraint that fails inside an amended object drops members; a module-level `local` read from a member of an amended object. | Differs |
| 19 | A lambda or a method called from an amended object resolves `this` dynamically where Pkl resolves it lexically; `d["foo"]` on a `Dynamic`; a function property is left out of the JSON where Pkl refuses to render it. | Differs, accepts |
| 20 | `s: S(n <= 3) = new { n = 1 }` amended with `s { n = 2 }` (``expected value of type `S`, but got `Dynamic` ``); an amended `typealias Box<T> = Listing<T>(!isEmpty)`; `Mapping.every`, `Mapping.any` and `String.ifNonNull` are missing; `typealias Rep = Int(this <= module.lim)` is "not const". | Refuses |
| 21 | A constraint that reads its own property through `module` (`x: Int(this == module.x) = 3`, amended `x = 4`): Pkl overflows the stack. | Accepts |
| 22 | A cyclic constraint (`local d = v * 2` with `v: Int(d > 5)`): Pkl overflows the stack. This is the last row of the rules above. | Accepts |
| 23 | `extends` with a body override on a constrained class type (`x: Foo(a > 0)`, `x { a = 2 }`) fails with ``expected value of type `Foo`, but got `Dynamic` ``. | Refuses |
| 24 | A generic alias with an untyped `new` (`x: Box<T> = new { 1 }`). | Refuses |
| 27 | A member of an imported module that reads itself (`x = new Listing { k; x[0] + 1 }`, a `Mapping`, a body member) keeps its own elements when the amender changes what it reads: `(lib) { k = 5 }.x` is `[5, 2]`, Pkl gives `[5, 6]`. The member read through the plain import fails with `Cannot find property`. | Differs, refuses |
| 28 | A chain of imported modules that amend one another, where a member reads a `local` that reads a member declared later, or has a constrained type, or is read through `this`, `module` or a method, is evaluated again at each level (16 levels take 20 s or more, Pkl is instant). | Slow |

Gap 12, a `package://` import over HTTPS, panics in pklr's `http` feature.
Ruxel does not build that feature and refuses package imports on purpose, so
it is not affected.

`Duration` works in schema fields on `main`: `Retry.delay` in `Core.pkl` and
`SystemdTimer.onBoot` in `Systemd.pkl` use it. `Lowering.pkl` requires a retry
delay in whole seconds, at least one second.

## Writing a rule that both evaluators accept

1. Write the valid case under `tests/workflow/valid/` and the invalid case
   under `tests/workflow/invalid/`. `crates/ruxel-config/tests/workflow.rs`
   evaluates every file in both directories with pklr.
2. In an invalid file, put the expected message on a `// expect:` line. Use
   `// expect-pklr:` when pklr words the same rejection differently.
3. Add the file name to `EXAMPLES` in
   `crates/ruxel-config/tests/dual_evaluator.rs` and run
   `mise run dual-evaluator`. It fails if only one evaluator accepts or
   rejects the file.
4. If a rule only holds because of a pklr defect, add a test that pins the
   defect, so a pklr fix fails the test and the workaround can go. When the
   fix comes, turn the test into one that asserts what the official `pkl`
   prints for the same reduced case, and drop the rule from this page.
