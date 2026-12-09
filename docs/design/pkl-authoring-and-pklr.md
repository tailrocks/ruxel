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
- **Recorded.** The schema source documents the workaround and the workflow
  tests exercise it. No test isolates the pklr behavior. No probe was run for
  this page, so re-check a recorded rule before you rely on it.

## Evaluator version and policy

- The default build uses the `donbeave/pklr` fork, version 5.2.3, pinned by
  revision in `crates/ruxel-config/Cargo.toml` and `Cargo.lock`. Upstream
  `jdx/pklr` is an optional dependency behind the `pklr-upstream-path` feature.
  Flipping to upstream does not compile yet: `src/upstream_pklr.rs` lists the
  capability families upstream still lacks (module path sources, module sources
  and source evaluation through custom capabilities).
- The evaluator reads only `file:` and `modulepath:` resources. It receives no
  environment variables, no external properties and no network. `https:` and
  `package://` imports, `env:` reads and `import*` and `read*` globs are
  refused, as are paths outside `--root-dir` and the `--module-path`
  directories. Source: `apply_policy` in `crates/ruxel-config/src/eval.rs` and
  the refusal list in `crates/ruxel-config/src/eval/templates/tests.rs`.
- Evaluation runs on a thread with a 64 MiB stack and a depth limit of 256
  (`MAX_DEPTH`). A recursive recipe or a long chain of steps that react to each
  other can hit the limit.
- The dual-evaluator tests evaluate the listed workflow examples with the
  official `pkl` CLI as well and require the same result. A workflow must
  evaluate under both.

## Rules and their evidence

| Rule | Why | Evidence |
|---|---|---|
| Do not reach a constrained typealias through a dotted import (`core.Static`). Each layer module keeps a local, byte-identical copy of the aliases it uses. | Pklr drops the constraints of such an alias. An annotation accepts everything and an `is` check answers false. | Workaround pinned: `schema_layers.rs`, `core_sysctl_file.rs` |
| Do not name a class of another module in a property type of a class that lives in a module served on the module path, if that class must keep its parent. Use a class of the same module and pass the foreign type through a function parameter. | Pklr loses the parent class of every class of such a module (`Holder` stops extending `Base`). The official evaluator keeps it. `Debian.pkl` and `Postgres.pkl` use `SecretAnswer`, `SecretPassword` and `SecretName` for this reason. | Defect pinned: `pklr_module_path_parent.rs`. The test fails when pklr fixes the defect. |
| Constrain a whole `Listing`, not its elements (`StaticList`). Give every property of such a type an explicit `= new {}` default. | Pklr does not check `Listing` element constraints or classes, and supplies no default for a constrained `Listing` typealias. | Recorded: `Core.pkl`, `Workflow.pkl` |
| Check a function parameter's constraint inside the function and `throw` a sentence. | Pklr does not check parameter constraints. | Recorded: `Core.pkl` (`fnoxKeyChecked`) |
| Put a rule between fields in `Lowering.pkl` as a thrown sentence, not as a type constraint. | Pklr reports a broken constraint without naming it. The official evaluator names it. | Recorded: `Lowering.pkl` |
| Do not write an entirely empty anonymous amend (`new {}`) where the type is inferred. Pass an options object with a named property, as `OnePasswordOptions` does. | Pklr cannot type it. | Recorded: `Core.pkl` (`onePassword`) |
| Call `core.fnox(...)` and the other secret functions through an import of Core, not through the workflow's own module. | A call through `module.fnox(...)` duplicates every play in the lowered configuration. | Recorded: `Core.pkl` (`File.content`, `Action.environment`) |
| Do not give a `Mapping` whose value type is a union with a `String` branch an explicit default. | Pklr cannot amend such a default. | Recorded: `Core.pkl` (`Action.environment`) |
| Do not rely on `split` keeping a trailing empty piece. Write checks that tolerate its absence. | Pklr, like Java, drops it. | Recorded: `Core.pkl` (`isIpv6Address`) |
| Do not use a stdlib function pklr lacks (`sort`, `sortBy`, `drop`). Write the algorithm in a class method or a table. | Pklr has no such function. | Recorded: `Lowering.pkl` |
| Recurse through a class method, not a module function inside a lambda. | Pklr cannot call a recursive module function inside a lambda. | Recorded: `Lowering.pkl` (`Walker`) |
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
