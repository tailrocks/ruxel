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

- [Architecture](docs/ARCHITECTURE.md): the crates and what each one does
- [Execution model](docs/design/execution-model.md): order, handlers, retries, and exit codes
- [Workflow language](docs/design/workflow-language.md): principles and rules of evaluation
- [Idempotency and verification](docs/design/idempotency-and-verification.md): repeated runs and stored results
- [Pkl authoring and pklr](docs/design/pkl-authoring-and-pklr.md): rules for the schema
- [Building the agent](docs/building-libblkid.md): the static build for servers

## Test

| Command | What it runs |
|---|---|
| `mise run test` | Unit and integration tests. |
| `mise run lint` | Clippy. Warnings are errors. |
| `mise run fmt` | The format check. |
| `mise run dual-evaluator` | Workflows under pklr and under the official `pkl`. |
| `mise run acceptance-local` | Workflows against real agent processes in temporary directories on your machine. |
| `mise run check` | Every local check. |

Some agent tests need Linux.
The acceptance suites use invented data only. Each crate `crates/ruxel-acceptance-*` has a README that states what it proves.
[Idempotency and verification](docs/design/idempotency-and-verification.md#checklist-for-calling-a-capability-verified) lists what a new capability needs.

## Change the workflow language

1. Read the principles in [Workflow language](docs/design/workflow-language.md) and the rules in [Pkl authoring and pklr](docs/design/pkl-authoring-and-pklr.md).
2. Change the class in `schema/ruxel/`, and its translation in `schema/ruxel/internal/Lowering.pkl`.
3. Add a valid workflow to `tests/workflow/valid/` and an invalid one for each new rule to `tests/workflow/invalid/`.
4. Update [Steps](docs/reference/steps.md) and [Support](docs/reference/support.md). A test fails when a step or a field is missing there.

A new kind of operation also needs a class in `schema/ruxel/engine/Engine.pkl` and a module in `crates/ruxel-agent/src/modules/`.

## Change the documentation

The tests in `crates/ruxel-config/tests/docs.rs` check the documentation. Each relative link must lead to a file and a heading. Each example in `examples/` must evaluate. A workflow in the README or the guide must have the text of an example.

## Open a pull request

- Sign off each commit with `git commit -s`.
- Do not edit `.github/workflows/ci.yml` by hand. `velnor-gen` writes it from the files in `.velnor/`.
- State what you tested and what you did not test.
