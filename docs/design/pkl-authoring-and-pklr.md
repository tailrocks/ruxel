# Pkl authoring and pklr

Ruxel evaluates Pkl with [pklr](https://github.com/jdx/pklr), a Rust
implementation of Pkl, not with the official `pkl` CLI. Pklr accepts some
input that the official evaluator rejects and rejects some input that the
official evaluator accepts. This page lists the rules that follow for schema
and recipe authors and, for each, the evidence on `main`.

Evidence has three grades:

- **Defect pinned.** A test under `crates/ruxel-config/tests` fails when pklr
  stops behaving this way.
- **Workaround pinned.** A test fails when the workaround drifts, but no test
  isolates the pklr behavior.
- **Recorded.** A schema author follows the rule and no test isolates the pklr
  behavior. Each recorded rule was probed against the pinned revision; probe it
  again after a pklr change.

## Evaluator version and policy

- Ruxel uses [jdx/pklr](https://github.com/jdx/pklr) v7.0.1 plus two changes,
  from a public fork, pinned by revision in `crates/ruxel-config/Cargo.toml`
  and `Cargo.lock`:
  - `Evaluator::eval_file_json_blocking` is public. Without it, a host with its
    own `EvalCapabilities` cannot get the JSON that `pkl eval -f json` renders.
  - `new` on a union type alias without a `*` default is refused, as Pkl
    refuses it.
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
| Do not reach a constrained typealias through a dotted import (`core.Static`). Each layer module keeps a local, byte-identical copy of the aliases it uses. | Pklr drops the constraints of such an alias on a parameter and a return type, and refuses a `= new {}` default of a constrained `Listing` alias. It does enforce the constraints on a property. | Defect pinned: `pklr_faults.rs`. Copies pinned: `schema_layers.rs`, `core_sysctl_file.rs` |
| Do not name a class of another module in a property type of a class that lives in a module served on the module path, if that class must keep its parent. Use a class of the same module and pass the foreign type through a function parameter. | Pklr loses the parent class of every class of such a module (`Holder` stops extending `Base`). The official evaluator keeps it. `Debian.pkl` and `Postgres.pkl` use `SecretAnswer`, `SecretPassword` and `SecretName` for this reason. | Defect pinned: `pklr_module_path_parent.rs`. The test fails when pklr fixes the defect. |
| When a class extends `alias.Parent` and the module names another member of that import, name `alias.Parent` in a type too. The layer modules declare `stepParent` for this. | Pklr loads only the members of an import that the module names, and does not count a parent class, so the class loses its parent. A recipe that imports Core and writes `extends core.Recipe` hits this and fails with ``Expected value of type `Core#Step` ``. A recipe that does `extends "modulepath:/ruxel/Core.pkl"` and writes `extends Recipe` does not. | Defect pinned: `pklr_unnamed_parent.rs` |
| Do not rely on a type constraint that calls a function. A served function whose constraint would call a helper takes `String` and checks in its body, as the 1Password functions of Core do. | Pklr looks up what a constraint calls in the calling module: a helper such as `isHttpsUrl`, or a method of the value such as `matches` or `contains`. On a parameter, a call through an amending module fails with `unknown method` for a helper. A function of that name in the caller, or in the amended object, replaces the helper or the method, so the constraint checks nothing. | Defect pinned: `pklr_faults.rs`, `secret_arguments.rs`. The next row closes the hole for the schema. |
| Do not declare a name that a constraint of the served modules calls: `matches`, `contains`, `startsWith`, `toList`, `isHttpsUrl`, `isBetween` and the rest of the list in `src/eval/reserved.rs`. Ruxel refuses a module that declares one: after `function`, `as` or `class`, before `=` or `:`, or as a bare parameter or `for` variable (`(name) -> …`, `for (name in …)`); a backtick name is the same identifier. A data key, such as a property of an inventory module, is a declaration too. `List` and `Regex` are not reserved: pklr resolves them before it looks at the scope, so no declaration replaces them (pinned). A name that binds a module or a type, an `import` without an alias or a `local typealias`, makes the constraint's call fail with an error, so it fails closed. A byte-identical copy of a served module is exempt: it declares only the schema's own helpers. | Because of the fault in the row above, such a declaration in a workflow, an amended object or a recipe class would replace the schema's own check. Official Pkl resolves a constraint where it is written and is unaffected; the rule costs nothing there. A test lists every name the schema's constraints call and fails when the list is short. One form is not closed, because it cannot be seen in the text: a `for` generator that writes a function under a computed key, `for (k in List("matches")) { [k] = (r) -> true }`, makes it a bare name that the constraint calls, and the old pklr did not. It needs pklr to resolve a constraint where it is declared; the test `a_generated_entry_can_replace_a_constraint_method` pins it. It is no privilege gain: the author already has `fnox` and `onePassword`, and a forged secret reference is the same value they can ask for. | `reserved_names.rs`, and two tests in `src/eval/reserved.rs`: one lists every name the constraints call, through the functions they call, and one pins that the served modules import only by `modulepath:` and read nothing, which keeps the exemption sound |
| Do not read a module property that an amendment can set through a `local` member. Use `hidden` for a property and a function for a computation. | In `name: String = "default"; local copy: String = name`, an amendment with `name = "set"` leaves `copy` at `"default"`, and nothing fails. No served module is exposed: authors amend only `Workflow.name` and `Workflow.stages`, and no `local` member reads either. | Defect pinned: `pklr_faults.rs` |
| Do not rely on the type or the constraint of a module property that an amending module overrides. Check it again in a thrown sentence. | Pklr checks neither: with `v: Int(this <= 10) = 0`, an amendment with `v = 20` passes. It does check a `Listing`. Of the served modules, only `Workflow.name` is exposed: Lowering refuses an empty name and types its parameter as `String`. `Workflow.stages` is a `Listing`. | Defect pinned: `pklr_faults.rs` |
| Do not extend, in a second module, a recipe base class that itself extends an imported class. Extend `Recipe` directly. | Pklr can lose the parent class at the second level. | Recorded |
| Write `new Listing {}`, not `new {}`, as a function argument. | Pklr makes `new {}` passed as an argument a `Dynamic`, not the parameter's type. A `Listing` parameter refuses it. A class parameter takes it and checks none of the class's constraints. For `onePassword`, pass `new OnePasswordOptions {}` or `new { section = "…" }`. | Defect pinned: `pklr_faults.rs` |
| Do not give a `Mapping` whose value type is a union of a `String` type and a class an explicit `= new {}` default. | Pklr cannot amend such a default. | Recorded: `Core.pkl` (`Action.environment`) |
| Do not rely on `split` keeping a trailing empty piece. Write checks that tolerate its absence. | Both evaluators drop it, as Java does. | Recorded: `Core.pkl` (`isIpv6Address`) |
| Do not write a recursive `local` function. Use a class method. | Pklr cannot find a `local` function from its own body. | Recorded: `Lowering.pkl` (`Walker`) |
| Write a constraint that reads a sibling property so that it forms no cycle. | The official evaluator evaluates the cycle eagerly and overflows the stack. Pklr tolerates it and hides the bug. | Recorded: `Engine.pkl` (`Lookup.reference`) |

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
   defect, so a pklr fix fails the test and the workaround can go.
