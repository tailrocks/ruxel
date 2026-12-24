# Contribute to Ruxel

Ruxel is a research project. A change may break the workflow language, and old forms are removed and not kept.
This repository is public. Never commit a real host name, address, or credential. Use the documentation addresses such as `192.0.2.10`.

## Set up

1. Install [mise](https://mise.jdx.dev/). It installs the pinned Rust toolchain and tools.

2. On Debian or Ubuntu, install the packages that the build needs:

   ```sh
   sudo apt-get install build-essential pkgconf libclang-dev curl ca-certificates xz-utils
   ```

3. Install the tools and build:

   ```sh
   mise run install
   mise run build
   ```

4. Install the Git hooks with `mise exec -- hk install --mise`.

These pages describe the code:

- [Architecture](ARCHITECTURE.md): the crates and what each one does
- [Execution model](design/execution-model.md): order, handlers, retries, and exit codes
- [Workflow language](design/workflow-language.md): principles and rules of evaluation
- [Idempotency and verification](design/idempotency-and-verification.md): repeated runs and stored results
- [Pkl authoring and pklr](design/pkl-authoring-and-pklr.md): rules for the schema
- [Building the agent](building-libblkid.md): the static build for servers

## Test

| Command | What it runs |
|---|---|
| `mise run test` | Unit and integration tests. |
| `mise run lint` | Clippy. Warnings are errors. |
| `mise run fmt` | The format check. |
| `mise run dual-evaluator` | Workflows under pklr and under the official `pkl`. |
| `mise run acceptance-local` | Workflows against real agent processes in temporary directories on your machine. |
| `mise run check` | All of the above and the other local checks, but not the [restart acceptance](../crates/ruxel-acceptance-restart-rootless/README.md). |

Some agent tests need Linux.
The acceptance suites use invented data only. Each crate `crates/ruxel-acceptance-*` has a README that states what it proves.
[Idempotency and verification](design/idempotency-and-verification.md#checklist-for-calling-a-capability-verified) lists what a new capability needs.

## Change the workflow language

1. Read the principles in [Workflow language](design/workflow-language.md) and the rules in [Pkl authoring and pklr](design/pkl-authoring-and-pklr.md).
2. Change the class in `schema/ruxel/`, and its translation in `schema/ruxel/internal/Lowering.pkl`.
3. Add a valid workflow to `tests/workflow/valid/` and an invalid one for each new rule to `tests/workflow/invalid/`.
4. In each invalid workflow, write a part of the error message in a line that starts with `// expect: `. When pklr words the error differently, add its words in a second line that starts with `// expect-pklr: `. To check the words of the official `pkl` too, add a line that starts with `// expect-pkl: `.
5. To compare a workflow under both evaluators, add it to `EXAMPLES` in `crates/ruxel-config/tests/dual_evaluator.rs`, and add each new file to `crates/ruxel-config/testdata/dual_evaluator_corpus_files.tsv`. A test fails when this list is not complete.
6. Update [Steps](reference/steps.md) and [Support](reference/support.md). A test fails when a step or a field is missing there.

A new kind of operation also needs these parts:

- a class in `schema/ruxel/engine/Engine.pkl`, and its name in the type `Operation` there
- an entry in `OPERATIONS` in `crates/ruxel-engine/src/model/operations.rs`
- for work on the server, a module in `crates/ruxel-agent/src/modules/`, declared and called in `mod.rs` there

An operation that runs on your machine, such as `Pause` or `Assert`, needs no module in the agent. Its code is in `crates/ruxel-engine/src/controller/`.

## Change the documentation

The tests in `crates/ruxel-config/tests/docs.rs` check the documentation. Each relative link must lead to a file, and a link to a heading of a Markdown page must lead to that heading. Each workflow in `examples/` must evaluate. An inventory or a recipe there is tested only through the workflows that import it. A Pkl block in the README must be a complete example. A Pkl block in any other page must be lines of an example.

## Open a pull request

- Sign off each commit with `git commit -s`.
- Do not edit `.github/workflows/ci.yml` by hand. `velnor-gen` writes it from the files in `.velnor/`.
- State what you tested and what you did not test.
